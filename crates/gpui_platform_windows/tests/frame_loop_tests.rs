// The platform crate itself is cfg(windows); exercise its real scheduler on any host.
#[path = "../src/frame_loop.rs"]
mod frame_loop;

use frame_loop::{FrameDemand, frame_clock, needs_vsync};
use std::{
    sync::mpsc::TryRecvError,
    time::{Duration, Instant},
};

#[test]
fn first_frame_after_idle_does_not_wait_for_an_extra_refresh() {
    let now = Instant::now();
    let interval = Duration::from_millis(16);
    assert!(!needs_vsync(None, now, interval));
    assert!(needs_vsync(Some(now), now + interval / 2, interval));
    assert!(!needs_vsync(Some(now), now + interval, interval));
    assert!(!needs_vsync(
        Some(now),
        now + Duration::from_secs(30),
        interval
    ));
}

#[test]
fn requests_coalesce_through_delivery_and_park_after_paint() {
    let (clock, wake) = frame_clock();
    let window = FrameDemand::new(&clock);
    window.set_visible(true);
    window.request();
    assert_eq!(wake.try_recv(), Ok(()));
    assert!(window.requested());
    assert!(window.take_request());
    window.request();
    assert!(!window.take_request());
    assert!(window.begin_paint());
    window.request(); // flush_effects still sees the dirty frame
    window.did_draw();
    window.end_paint();
    assert_eq!(wake.try_recv(), Err(TryRecvError::Empty));
    window.request();
    assert_eq!(wake.try_recv(), Ok(()));
    assert!(window.take_request());
}

#[test]
fn animation_throttle_and_reentrant_requests_survive_the_current_paint() {
    let (clock, wake) = frame_clock();
    let window = FrameDemand::new(&clock);
    window.set_visible(true);
    for draw in [true, false, true] {
        assert_eq!(wake.try_recv(), Ok(()));
        assert!(window.take_request());
        assert!(window.begin_paint());
        if draw {
            window.did_draw();
        }
        window.request();
        window.request();
        assert_eq!(wake.try_recv(), Err(TryRecvError::Empty));
        window.end_paint();
    }
    assert_eq!(wake.try_recv(), Ok(()));
    assert!(window.take_request());
    assert!(window.begin_paint());
    window.end_paint();
    assert_eq!(wake.try_recv(), Err(TryRecvError::Empty));
}

#[test]
fn native_resize_paint_consumes_only_its_own_request() {
    let (clock, wake) = frame_clock();
    let a = FrameDemand::new(&clock);
    let b = FrameDemand::new(&clock);
    a.set_visible(true);
    b.set_visible(true);
    assert!(a.begin_paint());
    a.did_draw();
    a.end_paint();
    assert_eq!(wake.try_recv(), Ok(()));
    assert!(!a.take_request());
    assert!(b.take_request());
    assert_eq!(wake.try_recv(), Err(TryRecvError::Empty));
    a.request(); // arrives after the worker already visited a
    assert_eq!(wake.try_recv(), Ok(()));
    assert!(a.take_request());
    assert!(!b.take_request());
}

#[test]
fn nested_pump_validating_a_second_window_must_retry_it() {
    let (clock, wake) = frame_clock();
    let window = FrameDemand::new(&clock);
    window.set_visible(true);
    assert_eq!(wake.try_recv(), Ok(()));
    assert!(window.take_request());
    window.defer_paint();
    assert_eq!(wake.try_recv(), Ok(()));
    assert!(window.take_request());
    assert!(window.begin_paint());
    window.did_draw();
    window.end_paint();
    assert_eq!(wake.try_recv(), Err(TryRecvError::Empty));
}

#[test]
fn minimize_or_cloak_cancels_pending_work_and_restore_rearms_once() {
    let (clock, wake) = frame_clock();
    let window = FrameDemand::new(&clock);
    window.set_visible(true);
    assert_eq!(wake.try_recv(), Ok(()));
    window.set_visible(false);
    window.request();
    assert!(!window.take_request());
    assert!(!window.begin_paint());
    assert_eq!(wake.try_recv(), Err(TryRecvError::Empty));
    window.set_visible(true);
    assert_eq!(wake.try_recv(), Ok(()));
    assert!(window.take_request());
    assert!(window.begin_paint());
    window.request();
    window.set_visible(false);
    window.end_paint();
    assert_eq!(wake.try_recv(), Err(TryRecvError::Empty));
    window.set_visible(true);
    assert_eq!(wake.try_recv(), Ok(()));
    assert!(window.take_request());
}

#[test]
fn detaching_a_parked_session_disconnects_even_with_surviving_windows() {
    let (clock, wake) = frame_clock();
    let window = FrameDemand::new(&clock);
    drop(clock);
    window.set_visible(true);
    assert_eq!(wake.try_recv(), Err(TryRecvError::Disconnected));
}
