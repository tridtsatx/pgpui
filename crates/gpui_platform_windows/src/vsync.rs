use std::{
    sync::LazyLock,
    time::{Duration, Instant},
};

use crate::frame_loop::needs_vsync;
use crate::{WINDOW_CLASS_NAME, WM_GPUI_PRESENTABILITY_CHANGED};
use anyhow::{Context, Result};
use gpui::FrameRequestSource;
use gpui_util::ResultExt;
use windows::Win32::{
    Foundation::{HWND, LPARAM, WPARAM},
    Graphics::Dwm::{DWM_TIMING_INFO, DwmFlush, DwmGetCompositionTimingInfo},
    System::{Performance::QueryPerformanceFrequency, Threading::GetCurrentThreadId},
    UI::{
        Accessibility::{HWINEVENTHOOK, SetWinEventHook, UnhookWinEvent},
        WindowsAndMessaging::{
            EVENT_OBJECT_CLOAKED, EVENT_OBJECT_UNCLOAKED, GetClassNameW, PostMessageW,
            WINEVENT_OUTOFCONTEXT,
        },
    },
};

/// Virtual desktop switches change DWMWA_CLOAKED without a WM_SHOWWINDOW.
/// Listen on the UI thread instead of polling every window at every refresh.
pub(crate) struct CloakHook(HWINEVENTHOOK);

impl CloakHook {
    pub(crate) fn new() -> Result<Self> {
        let hook = unsafe {
            SetWinEventHook(
                EVENT_OBJECT_CLOAKED,
                EVENT_OBJECT_UNCLOAKED,
                None,
                Some(cloak_changed),
                0,
                GetCurrentThreadId(),
                WINEVENT_OUTOFCONTEXT,
            )
        };
        anyhow::ensure!(!hook.is_invalid(), "Failed to watch window cloaking");
        Ok(Self(hook))
    }
}

impl Drop for CloakHook {
    fn drop(&mut self) {
        unsafe { UnhookWinEvent(self.0).ok().log_err() };
    }
}

unsafe extern "system" fn cloak_changed(
    _: HWINEVENTHOOK,
    _: u32,
    hwnd: HWND,
    _: i32,
    _: i32,
    _: u32,
    _: u32,
) {
    // The thread also owns non-GPUI windows (e.g. COM infrastructure).
    let mut name = [0u16; 32];
    let len = unsafe { GetClassNameW(hwnd, &mut name) } as usize;
    if name.get(..len) == Some(unsafe { WINDOW_CLASS_NAME.as_wide() }) {
        unsafe {
            PostMessageW(
                Some(hwnd),
                WM_GPUI_PRESENTABILITY_CHANGED,
                WPARAM(0),
                LPARAM(0),
            )
            .log_err();
        }
    }
}

static QPC_TICKS_PER_SECOND: LazyLock<u64> = LazyLock::new(|| {
    let mut frequency = 0;
    // On systems that run Windows XP or later, the function will always succeed and
    // will thus never return zero.
    unsafe { QueryPerformanceFrequency(&mut frequency).unwrap() };
    frequency as u64
});

const VSYNC_INTERVAL_THRESHOLD: Duration = Duration::from_millis(1);
const DEFAULT_VSYNC_INTERVAL: Duration = Duration::from_micros(16_666); // ~60Hz

pub(crate) struct VSyncProvider {
    last_frame: Option<Instant>,
    interval: Duration,
    f: Box<dyn Fn() -> bool>,
}

impl VSyncProvider {
    pub(crate) fn new() -> Self {
        let interval = get_dwm_interval()
            .context("Failed to get DWM interval")
            .log_err()
            .unwrap_or(DEFAULT_VSYNC_INTERVAL);
        let f = Box::new(|| unsafe { DwmFlush().is_ok() });
        Self {
            last_frame: None,
            interval,
            f,
        }
    }

    pub(crate) fn next_frame(&mut self) -> FrameRequestSource {
        let now = Instant::now();
        if self.last_frame.is_some() && !needs_vsync(self.last_frame, now, self.interval) {
            // The refresh rate may have changed while parked.
            self.interval = get_dwm_interval().unwrap_or(DEFAULT_VSYNC_INTERVAL);
        }
        let source = if needs_vsync(self.last_frame, now, self.interval) {
            self.wait_for_vsync()
        } else {
            // A parked source has no outstanding refresh to wait for.
            FrameRequestSource::LocalSchedule
        };
        self.last_frame = Some(Instant::now());
        source
    }

    fn wait_for_vsync(&self) -> FrameRequestSource {
        let vsync_start = Instant::now();
        let wait_succeeded = (self.f)();
        let elapsed = vsync_start.elapsed();
        // DwmFlush and DCompositionWaitForCompositorClock returns very early
        // instead of waiting until vblank when the monitor goes to sleep or is
        // unplugged (nothing to present due to desktop occlusion). We use 1ms as
        // a threshold for the duration of the wait functions and fallback to
        // Sleep() if it returns before that. This could happen during normal
        // operation for the first call after the vsync thread becomes non-idle,
        // but it shouldn't happen often.
        if !wait_succeeded || elapsed < VSYNC_INTERVAL_THRESHOLD {
            log::trace!("VSyncProvider::wait_for_vsync() took less time than expected");
            // The UI may already have spent most of this interval drawing.
            let elapsed = self.last_frame.map_or(elapsed, |last| last.elapsed());
            std::thread::sleep(self.interval.saturating_sub(elapsed));
            FrameRequestSource::LocalSchedule
        } else {
            FrameRequestSource::NativeCallback
        }
    }
}

fn get_dwm_interval() -> Result<Duration> {
    let mut timing_info = DWM_TIMING_INFO {
        cbSize: std::mem::size_of::<DWM_TIMING_INFO>() as u32,
        ..Default::default()
    };
    unsafe { DwmGetCompositionTimingInfo(HWND::default(), &mut timing_info) }?;
    let interval = retrieve_duration(timing_info.qpcRefreshPeriod, *QPC_TICKS_PER_SECOND);
    // Check for interval values that are impossibly low. A 29 microsecond
    // interval was seen (from a qpcRefreshPeriod of 60).
    if interval < VSYNC_INTERVAL_THRESHOLD {
        let rate = timing_info.rateRefresh;
        anyhow::ensure!(
            rate.uiNumerator != 0 && rate.uiDenominator != 0,
            "Invalid DWM refresh rate"
        );
        Ok(Duration::from_secs_f64(
            f64::from(rate.uiDenominator) / f64::from(rate.uiNumerator),
        ))
    } else {
        Ok(interval)
    }
}

#[inline]
fn retrieve_duration(counts: u64, ticks_per_second: u64) -> Duration {
    let ticks_per_microsecond = ticks_per_second / 1_000_000;
    Duration::from_micros(counts / ticks_per_microsecond)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn first_frame_does_not_call_dwm_flush() {
        let mut provider = VSyncProvider {
            last_frame: None,
            interval: DEFAULT_VSYNC_INTERVAL,
            f: Box::new(|| panic!("unexpected compositor wait")),
        };
        assert_eq!(provider.next_frame(), FrameRequestSource::LocalSchedule);
    }

    #[test]
    fn successful_compositor_wait_reports_native_callback() {
        let provider = VSyncProvider {
            last_frame: None,
            interval: Duration::ZERO,
            f: Box::new(|| {
                std::thread::sleep(VSYNC_INTERVAL_THRESHOLD * 2);
                true
            }),
        };

        assert_eq!(
            provider.wait_for_vsync(),
            FrameRequestSource::NativeCallback
        );
    }

    #[test]
    fn failed_compositor_wait_reports_local_schedule_even_after_threshold() {
        let provider = VSyncProvider {
            last_frame: None,
            interval: Duration::ZERO,
            f: Box::new(|| {
                std::thread::sleep(VSYNC_INTERVAL_THRESHOLD * 2);
                false
            }),
        };

        assert_eq!(provider.wait_for_vsync(), FrameRequestSource::LocalSchedule);
    }
}
