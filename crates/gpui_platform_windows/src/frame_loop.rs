use std::{
    sync::{
        Arc, Mutex, MutexGuard, PoisonError, Weak,
        mpsc::{Receiver, SyncSender, sync_channel},
    },
    time::{Duration, Instant},
};

pub(crate) type FrameClock = Arc<SyncSender<()>>;

// A single token covers every window. Dropping the session's only strong
// sender wakes a parked worker without joining it from the UI thread.
pub(crate) fn frame_clock() -> (FrameClock, Receiver<()>) {
    let (sender, receiver) = sync_channel(1);
    (Arc::new(sender), receiver)
}

pub(crate) fn needs_vsync(last: Option<Instant>, now: Instant, interval: Duration) -> bool {
    last.is_some_and(|last| now.duration_since(last) < interval)
}

#[derive(Clone, Copy, PartialEq)]
enum State {
    Hidden,
    Idle,
    Requested,
    Invalidated,
    Painting { again: bool },
}

pub(crate) struct FrameDemand {
    clock: Weak<SyncSender<()>>,
    state: Mutex<State>,
}

impl FrameDemand {
    pub(crate) fn new(clock: &FrameClock) -> Self {
        Self {
            clock: Arc::downgrade(clock),
            state: Mutex::new(State::Hidden),
        }
    }

    fn state(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }

    pub(crate) fn wake_worker(&self) {
        if let Some(clock) = self.clock.upgrade() {
            // Full means another window has already queued the wake.
            let _ = clock.try_send(());
        }
    }

    pub(crate) fn set_visible(&self, visible: bool) {
        let mut state = self.state();
        if !visible {
            *state = State::Hidden;
        } else if *state == State::Hidden {
            // Always paint on restore, including work accumulated while hidden.
            *state = State::Requested;
            self.wake_worker();
        }
    }

    pub(crate) fn request(&self) {
        let mut state = self.state();
        match *state {
            State::Idle => {
                *state = State::Requested;
                self.wake_worker();
            }
            State::Painting { .. } => *state = State::Painting { again: true },
            State::Hidden | State::Requested | State::Invalidated => {}
        }
    }

    pub(crate) fn requested(&self) -> bool {
        *self.state() == State::Requested
    }

    // Only the worker takes requests. Coalesce until WM_PAINT actually runs.
    pub(crate) fn take_request(&self) -> bool {
        let mut state = self.state();
        if *state != State::Requested {
            return false;
        }
        *state = State::Invalidated;
        true
    }

    pub(crate) fn defer_paint(&self) {
        // A nested message pump validated an update region without drawing it.
        let mut state = self.state();
        if *state == State::Invalidated {
            *state = State::Idle;
        }
        drop(state);
        self.request();
    }

    pub(crate) fn begin_paint(&self) -> bool {
        let mut state = self.state();
        if *state == State::Hidden {
            return false;
        }
        *state = State::Painting { again: false };
        true
    }

    pub(crate) fn did_draw(&self) {
        // GPUI flushes effects while the current frame still looks dirty.
        // It re-arms any remaining demand after presentation.
        let mut state = self.state();
        if let State::Painting { again } = &mut *state {
            *again = false;
        }
    }

    pub(crate) fn end_paint(&self) {
        let mut state = self.state();
        if let State::Painting { again } = *state {
            if again {
                *state = State::Requested;
                self.wake_worker();
            } else {
                *state = State::Idle;
            }
        }
    }
}
