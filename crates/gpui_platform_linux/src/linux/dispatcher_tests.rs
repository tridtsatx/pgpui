use super::*;
use std::os::fd::AsRawFd;

// A zero-timeout dispatch runs idles even without a wake. Check the poller itself.
fn ready<T>(event_loop: &EventLoop<'_, T>) -> bool {
    let mut fd = libc::pollfd {
        fd: event_loop.as_raw_fd(),
        events: libc::POLLIN,
        revents: 0,
    };
    // SAFETY: fd is a single writable pollfd and the loop keeps its descriptor alive.
    let result = unsafe { libc::poll(&mut fd, 1, 0) };
    assert!(result >= 0, "{}", std::io::Error::last_os_error());
    result == 1
}

#[test]
fn foreground_preserves_priority_and_fifo_within_a_priority() {
    let mut event_loop = EventLoop::<Vec<usize>>::try_new().unwrap();
    let (tx, rx) = PriorityQueueCalloopReceiver::new();
    rx.register(&event_loop.handle(), |task, ran| ran.push(task))
        .unwrap();

    for id in 0..32 {
        tx.send(Priority::Low, id).unwrap();
    }
    tx.send(Priority::High, 32).unwrap();
    drop(tx);

    let mut ran = Vec::new();
    for _ in 0..33 {
        if !ready(&event_loop) {
            break;
        }
        event_loop.dispatch(Duration::ZERO, &mut ran).unwrap();
    }
    // GPUI uses seeded, weighted selection, not strict priority.
    let high = ran.iter().position(|&id| id == 32).unwrap();
    assert!(high < 32);
    ran.remove(high);
    assert!(ran.into_iter().eq(0..32));
}

#[test]
fn foreground_flood_yields_to_ready_events_between_batches() {
    let mut event_loop = EventLoop::<Vec<usize>>::try_new().unwrap();
    let handle = event_loop.handle();
    let (tx, rx) = PriorityQueueCalloopReceiver::new();
    rx.register(&handle, |task, ran| {
        ran.push(task);
        // Two tasks exhaust the budget even if the OS wakes us promptly.
        thread::sleep(Duration::from_millis(6));
    })
    .unwrap();
    let (input, source) = calloop::ping::make_ping().unwrap();
    handle
        .insert_source(source, |(), _, ran| ran.push(0))
        .unwrap();

    for task in 1..=8 {
        tx.send(Priority::Medium, task).unwrap();
    }
    let mut next = 1;
    while next <= 8 {
        assert!(ready(&event_loop), "remaining tasks must wake the poller");
        input.ping();
        let mut batch = Vec::new();
        event_loop.dispatch(Duration::ZERO, &mut batch).unwrap();
        assert_eq!(batch.first(), Some(&0), "input must run before tasks");
        assert!((1..=2).contains(&(batch.len() - 1)), "{batch:?}");
        for &task in &batch[1..] {
            assert_eq!(task, next);
            next += 1;
        }
    }
    assert_eq!(next, 9);
    assert!(!ready(&event_loop));
}

#[test]
fn cross_thread_send_rearms_during_a_batch_and_after_it_drains() {
    let mut event_loop = EventLoop::<Vec<usize>>::try_new().unwrap();
    let (tx, rx) = PriorityQueueCalloopReceiver::new();
    let tx = Arc::new(tx);
    let worker_tx = tx.clone();
    rx.register(&event_loop.handle(), move |task, ran| {
        ran.push(task);
        if task == 1 {
            thread::scope(|scope| {
                scope.spawn(|| worker_tx.send(Priority::Medium, 2).unwrap());
            });
        }
    })
    .unwrap();

    let mut ran = Vec::new();
    tx.send(Priority::Medium, 1).unwrap();
    event_loop.dispatch(Duration::ZERO, &mut ran).unwrap();
    assert_eq!(ran, [1]);
    assert!(ready(&event_loop));
    event_loop.dispatch(Duration::ZERO, &mut ran).unwrap();
    assert_eq!(ran, [1, 2]);
    assert!(!ready(&event_loop));

    thread::spawn(move || tx.send(Priority::Medium, 3).unwrap())
        .join()
        .unwrap();
    assert!(ready(&event_loop));
    event_loop.dispatch(Duration::ZERO, &mut ran).unwrap();
    assert_eq!(ran, [1, 2, 3]);
    assert!(!ready(&event_loop));
}

#[test]
fn empty_queue_does_not_wake_and_dropping_the_loop_disconnects_the_sender() {
    let mut event_loop = EventLoop::try_new().unwrap();
    let (tx, rx) = PriorityQueueCalloopReceiver::new();
    rx.register(&event_loop.handle(), |(), ran| *ran = true)
        .unwrap();
    assert!(!ready(&event_loop));
    tx.send(Priority::Medium, ()).unwrap();
    let mut ran = false;
    event_loop.dispatch(Duration::ZERO, &mut ran).unwrap();
    assert!(ran);
    assert!(!ready(&event_loop));

    drop(event_loop);
    assert!(tx.send(Priority::Medium, ()).is_err());
}
