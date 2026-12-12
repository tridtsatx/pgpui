use calloop::{
    LoopHandle, RegistrationToken,
    timer::{TimeoutAction, Timer},
};
use std::{
    cell::{Cell, OnceCell, RefCell},
    rc::Rc,
    time::{Duration, Instant},
};

enum FrameState {
    Hidden { pending: bool },
    Parked(Instant),
    Scheduled,
    Ticking,
    RescheduleRequested,
}

impl FrameState {
    fn request(&mut self) -> Option<Instant> {
        match *self {
            Self::Hidden { .. } => *self = Self::Hidden { pending: true },
            Self::Parked(not_before) => {
                *self = Self::Scheduled;
                return Some(not_before);
            }
            Self::Ticking => *self = Self::RescheduleRequested,
            Self::Scheduled | Self::RescheduleRequested => {}
        }
        None
    }

    fn begin_tick(&mut self) {
        *self = Self::Ticking;
    }

    fn end_tick(&mut self, deadline: Instant, now: Instant, interval: Duration) -> Option<Instant> {
        let mut next = deadline + interval;
        match self {
            Self::RescheduleRequested => {
                // Keep the monitor's phase without catching up missed frames.
                while next <= now {
                    next += interval;
                }
                *self = Self::Scheduled;
                Some(next)
            }
            Self::Ticking => {
                *self = Self::Parked(next);
                None
            }
            // X events drained by the tick can hide, remap or close the window.
            _ => None,
        }
    }
}

/// The waker can run while GPUI already holds a client or window borrow.
pub(super) struct FrameLoop {
    handle: LoopHandle<'static, ()>,
    refresh: Box<dyn Fn(Instant)>,
    interval: OnceCell<Duration>,
    state: RefCell<FrameState>,
    timer: Cell<Option<RegistrationToken>>,
}

impl FrameLoop {
    pub(super) fn new(
        handle: LoopHandle<'static, ()>,
        refresh: impl Fn(Instant) + 'static,
    ) -> Rc<Self> {
        Rc::new(Self {
            handle,
            refresh: Box::new(refresh),
            interval: OnceCell::new(),
            state: RefCell::new(FrameState::Hidden { pending: false }),
            timer: Cell::new(None),
        })
    }

    pub(super) fn show(self: &Rc<Self>, interval: impl FnOnce() -> Duration) {
        let FrameState::Hidden { pending } = *self.state.borrow() else {
            return;
        };
        self.interval.get_or_init(interval);
        self.state.replace(FrameState::Parked(Instant::now()));
        if pending {
            self.request();
        }
    }

    pub(super) fn hide(&self) {
        let pending = matches!(
            *self.state.borrow(),
            FrameState::Hidden { pending: true }
                | FrameState::Scheduled
                | FrameState::RescheduleRequested
        );
        self.state.replace(FrameState::Hidden { pending });
        self.cancel_timer();
    }

    fn cancel_timer(&self) {
        if let Some(token) = self.timer.take() {
            self.handle.remove(token);
        }
    }

    pub(super) fn request(self: &Rc<Self>) {
        let Some(not_before) = self.state.borrow_mut().request() else {
            return;
        };
        let weak = Rc::downgrade(self);
        let timer = Timer::from_deadline(Instant::now().max(not_before));
        let token = self
            .handle
            .insert_source(timer, move |deadline, (), _| {
                let Some(frames) = weak.upgrade() else {
                    return TimeoutAction::Drop;
                };
                let token = frames.timer.take();
                frames.state.borrow_mut().begin_tick();
                (frames.refresh)(deadline);
                let interval = *frames.interval.get().unwrap();
                let next = frames
                    .state
                    .borrow_mut()
                    .end_tick(deadline, Instant::now(), interval);
                if let Some(next) = next {
                    frames.timer.set(token);
                    TimeoutAction::ToInstant(next)
                } else {
                    TimeoutAction::Drop
                }
            })
            .expect("Failed to initialize window refresh timer");
        self.timer.set(Some(token));
    }

    pub(super) fn did_draw(&self) {
        // GPUI flushes effects before drawing, while the current frame still
        // looks dirty. It re-requests outstanding work after presentation.
        let mut state = self.state.borrow_mut();
        match *state {
            FrameState::RescheduleRequested => *state = FrameState::Ticking,
            FrameState::Scheduled | FrameState::Parked(_) => {
                // A native Expose can serve the request before the timer.
                self.cancel_timer();
                *state = FrameState::Parked(Instant::now() + *self.interval.get().unwrap());
            }
            FrameState::Ticking | FrameState::Hidden { .. } => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use calloop::EventLoop;

    const INTERVAL: Duration = Duration::from_millis(10);

    #[test]
    fn idle_window_has_no_timer() {
        let mut event_loop = EventLoop::try_new().unwrap();
        let frames = FrameLoop::new(event_loop.handle(), |_| panic!("idle tick"));
        frames.show(|| INTERVAL);
        event_loop.dispatch(Duration::ZERO, &mut ()).unwrap();
        assert!(frames.timer.get().is_none());
    }

    #[test]
    fn invalidations_coalesce_and_park_after_one_frame() {
        let mut event_loop = EventLoop::try_new().unwrap();
        let count = Rc::new(Cell::new(0));
        let frames = FrameLoop::new(event_loop.handle(), {
            let count = count.clone();
            move |_| count.set(count.get() + 1)
        });
        frames.show(|| INTERVAL);
        frames.request();
        frames.request();
        event_loop.dispatch(Duration::ZERO, &mut ()).unwrap();
        assert_eq!(count.get(), 1);
        assert!(frames.timer.get().is_none());
    }

    #[test]
    fn animation_keeps_its_phase_skips_missed_ticks_and_stops() {
        let start = Instant::now();
        let mut state = FrameState::Parked(start);
        assert_eq!(state.request(), Some(start));
        for (tick, finished, next) in [(0, 0, 1), (1, 1, 2), (2, 5, 6)] {
            state.begin_tick();
            assert_eq!(state.request(), None);
            let deadline = state.end_tick(
                start + INTERVAL * tick,
                start + INTERVAL * finished,
                INTERVAL,
            );
            assert_eq!(deadline, Some(start + INTERVAL * next));
        }
        state.begin_tick();
        assert_eq!(
            state.end_tick(start + INTERVAL * 6, start + INTERVAL * 6, INTERVAL),
            None
        );
        assert_eq!(state.request(), Some(start + INTERVAL * 7));
    }

    #[test]
    fn expose_serves_only_its_own_windows_pending_frame() {
        let mut event_loop = EventLoop::try_new().unwrap();
        let first = FrameLoop::new(event_loop.handle(), |_| panic!("redundant tick"));
        let drawn = Rc::new(Cell::new(false));
        let second = FrameLoop::new(event_loop.handle(), {
            let drawn = drawn.clone();
            move |_| drawn.set(true)
        });
        for frames in [&first, &second] {
            frames.request();
            frames.show(|| INTERVAL);
        }
        first.did_draw();
        event_loop.dispatch(Duration::ZERO, &mut ()).unwrap();
        assert!(drawn.get());
        assert!(first.timer.get().is_none());
    }

    #[test]
    fn drawing_consumes_early_wakes_but_not_follow_up_requests() {
        let event_loop = EventLoop::try_new().unwrap();
        let frames = FrameLoop::new(event_loop.handle(), |_| unreachable!());
        let now = Instant::now();
        frames.state.borrow_mut().begin_tick();
        frames.request();
        frames.did_draw();
        assert_eq!(frames.state.borrow_mut().end_tick(now, now, INTERVAL), None);
        frames.state.borrow_mut().begin_tick();
        frames.did_draw();
        frames.request();
        assert_eq!(
            frames.state.borrow_mut().end_tick(now, now, INTERVAL),
            Some(now + INTERVAL)
        );
    }

    #[test]
    fn hidden_window_cancels_its_timer_and_keeps_demand_until_shown() {
        let mut event_loop = EventLoop::try_new().unwrap();
        let count = Rc::new(Cell::new(0));
        let frames = FrameLoop::new(event_loop.handle(), {
            let count = count.clone();
            move |_| count.set(count.get() + 1)
        });
        frames.show(|| INTERVAL);
        frames.request();
        frames.hide();
        frames.request();
        event_loop.dispatch(Duration::ZERO, &mut ()).unwrap();
        assert_eq!(count.get(), 0);
        assert!(frames.timer.get().is_none());
        frames.show(|| INTERVAL);
        event_loop.dispatch(Duration::ZERO, &mut ()).unwrap();
        assert_eq!(count.get(), 1);
        assert!(frames.timer.get().is_none());
    }
}
