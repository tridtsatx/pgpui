//! GPUI on Android.
//!
//! The app is a `GameActivity` (the Java half comes from `androidx.games:games-activity`) whose
//! native side is Rust: [`android_activity`] owns the activity glue and the main looper, this
//! crate turns it into a GPUI [`Platform`]:
//!
//! - **Event loop**: [`Platform::run`] drives `AndroidApp::poll_events` on the `android_main`
//!   thread. Foreground tasks, touch input, lifecycle commands and frames are all handled there;
//!   other threads wake the looper through `AndroidAppWaker`. The loop blocks when there is
//!   nothing to do, there are no timers at rest.
//! - **Rendering**: `gpui_renderer_wgpu` on the `ANativeWindow` (Vulkan first, GLES as a fallback, the
//!   selection lives in `gpui_renderer_wgpu::WgpuContext`). The surface is dropped on `TerminateWindow`
//!   and recreated on `InitWindow` while the device, pipelines and glyph atlas survive.
//! - **Input**: raw `MotionEvent`s become `PlatformInput::Touch`; GPUI's portable recognizers turn
//!   them into taps, scrolls and flings. The back key feeds `Window::set_back_handler`.
//! - **Text**: `gpui_renderer_wgpu::CosmicTextSystem` over the fonts in `/system/fonts`.
//!
//! An app's entry point:
//!
//! ```ignore
//! #[unsafe(no_mangle)]
//! fn android_main(app: gpui_android::AndroidApp) {
//!     gpui_android::init(app);
//!     gpui_platform::application().run(|cx| { /* open_window(...) */ });
//! }
//! ```

#[cfg(target_os = "android")]
mod callback_slot;
#[cfg(target_os = "android")]
mod dispatcher;
#[cfg(target_os = "android")]
mod display;
#[cfg(target_os = "android")]
mod keys;
#[cfg(target_os = "android")]
mod platform;
#[cfg(target_os = "android")]
mod touch;
#[cfg(target_os = "android")]
mod window;

#[cfg(target_os = "android")]
pub use android_activity::AndroidApp;
#[cfg(target_os = "android")]
pub use platform::{AndroidPlatform, current_platform, init};
