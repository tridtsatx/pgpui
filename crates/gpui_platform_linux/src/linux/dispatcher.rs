use calloop::{
    EventLoop, LoopHandle,
    channel::{self, Sender},
    timer::TimeoutAction,
};
use gpui_util::ResultExt;

use std::{
    cell::RefCell,
    mem::MaybeUninit,
    rc::Rc,
    sync::{
        Arc,
        atomic::{AtomicUsize, Ordering},
    },
    thread,
    time::{Duration, Instant},
};

use gpui::{
    PlatformDispatcher, Priority, PriorityQueueReceiver, PriorityQueueSender, RunnableVariant,
    profiler,
};

struct TimerAfter {
    duration: Duration,
    runnable: RunnableVariant,
}

pub(crate) struct LinuxDispatcher {
    main_sender: PriorityQueueCalloopSender<RunnableVariant>,
    timer_sender: Sender<TimerAfter>,
    background_sender: PriorityQueueSender<RunnableVariant>,
    _background_threads: Vec<thread::JoinHandle<()>>,
    main_thread_id: thread::ThreadId,
}

const MIN_THREADS: usize = 2;

impl LinuxDispatcher {
    pub fn new(main_sender: PriorityQueueCalloopSender<RunnableVariant>) -> Self {
        let (background_sender, background_receiver) = PriorityQueueReceiver::new();
        let thread_count =
            std::thread::available_parallelism().map_or(MIN_THREADS, |i| i.get().max(MIN_THREADS));

        let mut background_threads = (0..thread_count)
            .map(|i| {
                let receiver: PriorityQueueReceiver<RunnableVariant> = background_receiver.clone();
                std::thread::Builder::new()
                    .name(format!("Worker-{i}"))
                    .spawn(move || {
                        for runnable in receiver.iter() {
                            let location = runnable.metadata().location;
                            let spawned = runnable.metadata().spawned;
                            profiler::update_running_task(spawned, location);
                            runnable.run();
                            profiler::save_task_timing();
                        }
                    })
                    .unwrap()
            })
            .collect::<Vec<_>>();

        let (timer_sender, timer_channel) = calloop::channel::channel::<TimerAfter>();
        let timer_thread = std::thread::Builder::new()
            .name("Timer".to_owned())
            .spawn(move || {
                let mut event_loop: EventLoop<()> =
                    EventLoop::try_new().expect("Failed to initialize timer loop!");

                let handle = event_loop.handle();
                let timer_handle = event_loop.handle();
                let signal = event_loop.get_signal();
                handle
                    .insert_source(timer_channel, move |e, _, _| {
                        // The dispatcher owning the sender is gone; timers already
                        // scheduled would run tasks nothing can observe.
                        if let channel::Event::Closed = e {
                            signal.stop();
                        }
                        if let channel::Event::Msg(timer) = e {
                            let mut runnable = Some(timer.runnable);
                            timer_handle
                                .insert_source(
                                    calloop::timer::Timer::from_duration(timer.duration),
                                    move |_, _, _| {
                                        if let Some(runnable) = runnable.take() {
                                            let location = runnable.metadata().location;
                                            let spawned = runnable.metadata().spawned;
                                            profiler::update_running_task(spawned, location);
                                            runnable.run();
                                            profiler::save_task_timing();
                                        }
                                        TimeoutAction::Drop
                                    },
                                )
                                .expect("Failed to start timer");
                        }
                    })
                    .expect("Failed to start timer thread");

                event_loop.run(None, &mut (), |_| {}).log_err();
            })
            .unwrap();

        background_threads.push(timer_thread);

        Self {
            main_sender,
            timer_sender,
            background_sender,
            _background_threads: background_threads,
            main_thread_id: thread::current().id(),
        }
    }
}

impl PlatformDispatcher for LinuxDispatcher {
    fn is_main_thread(&self) -> bool {
        thread::current().id() == self.main_thread_id
    }

    fn dispatch(&self, runnable: RunnableVariant, priority: Priority) {
        self.background_sender
            .send(priority, runnable)
            .unwrap_or_else(|_| panic!("blocking sender returned without value"));
    }

    fn dispatch_on_main_thread(&self, runnable: RunnableVariant, priority: Priority) {
        self.main_sender
            .send(priority, runnable)
            .unwrap_or_else(|runnable| {
                // NOTE: Runnable may wrap a Future that is !Send.
                //
                // This is usually safe because we only poll it on the main thread.
                // However if the send fails, we know that:
                // 1. main_receiver has been dropped (which implies the app is shutting down)
                // 2. we are on a background thread.
                // It is not safe to drop something !Send on the wrong thread, and
                // the app will exit soon anyway, so we must forget the runnable.
                std::mem::forget(runnable);
            });
    }

    fn dispatch_after(&self, duration: Duration, runnable: RunnableVariant) {
        if let Err(err) = self.timer_sender.send(TimerAfter { duration, runnable }) {
            // The timer thread has shut down. Dropping a scheduled runnable cancels its task
            // and makes the next poll of any awaiter panic. Leaking leaves the task pending,
            // which is acceptable during shutdown.
            std::mem::forget(err);
        }
    }

    fn spawn_realtime(&self, f: Box<dyn FnOnce() + Send>) {
        std::thread::spawn(move || {
            // SAFETY: always safe to call
            let thread_id = unsafe { libc::pthread_self() };

            let policy = libc::SCHED_FIFO;
            let sched_priority = 65;

            // SAFETY: all sched_param members are valid when initialized to zero.
            let mut sched_param =
                unsafe { MaybeUninit::<libc::sched_param>::zeroed().assume_init() };
            sched_param.sched_priority = sched_priority;
            // SAFETY: sched_param is a valid initialized structure
            let result = unsafe { libc::pthread_setschedparam(thread_id, policy, &sched_param) };
            if result != 0 {
                log::warn!("failed to set realtime thread priority");
            }

            f();
        });
    }
}

// Poll input and display events between slices of foreground work, as in Zed's calloop fork.
const FOREGROUND_DISPATCH_BUDGET: Duration = Duration::from_millis(10);

struct ForegroundWake {
    ping: calloop::ping::Ping,
    // Includes the running batch until it yields, so sends during it don't post extra pings.
    pending: AtomicUsize,
}

pub(crate) struct PriorityQueueCalloopSender<T> {
    sender: PriorityQueueSender<T>,
    wake: Arc<ForegroundWake>,
}

impl<T> PriorityQueueCalloopSender<T> {
    fn send(&self, priority: Priority, item: T) -> Result<(), gpui::queue::SendError<T>> {
        self.sender.send(priority, item)?;
        if self.wake.pending.fetch_add(1, Ordering::Release) == 0 {
            self.wake.ping.ping();
        }
        Ok(())
    }
}

pub(crate) struct PriorityQueueCalloopReceiver<T> {
    receiver: PriorityQueueReceiver<T>,
    source: calloop::ping::PingSource,
    wake: Arc<ForegroundWake>,
}

impl<T: 'static> PriorityQueueCalloopReceiver<T> {
    pub fn new() -> (PriorityQueueCalloopSender<T>, Self) {
        let (ping, source) = calloop::ping::make_ping().expect("Failed to create a Ping.");
        let (sender, receiver) = PriorityQueueReceiver::new();
        let wake = Arc::new(ForegroundWake {
            ping,
            pending: AtomicUsize::new(0),
        });
        (
            PriorityQueueCalloopSender {
                sender,
                wake: wake.clone(),
            },
            Self {
                receiver,
                source,
                wake,
            },
        )
    }

    pub fn register<Data: 'static>(
        self,
        handle: &LoopHandle<'static, Data>,
        run: impl Fn(T, &mut Data) + 'static,
    ) -> calloop::Result<()> {
        let receiver = RefCell::new(self.receiver);
        let wake = self.wake;
        let drain = Rc::new(move |data: &mut Data| {
            let start = Instant::now();
            let batch = wake.pending.load(Ordering::Acquire);
            let mut completed = 0;
            while completed < batch {
                // The borrow ends before the task runs: a task may re-enter the loop.
                let Ok(Some(task)) = receiver.borrow_mut().try_pop() else {
                    break;
                };
                run(task, data);
                completed += 1;
                if start.elapsed() >= FOREGROUND_DISPATCH_BUDGET {
                    break;
                }
            }

            // A racing send either contributes to this remainder or sees zero and pings itself.
            if wake.pending.fetch_sub(completed, Ordering::AcqRel) > completed {
                wake.ping.ping();
            }
        });

        let weak_handle = handle.downgrade();
        handle.insert_source(self.source, move |(), _, _| {
            if let Some(handle) = weak_handle.upgrade() {
                let drain = drain.clone();
                handle.insert_idle(move |data| drain(data));
            }
        })?;
        Ok(())
    }
}

#[cfg(test)]
#[path = "dispatcher_tests.rs"]
mod tests;
