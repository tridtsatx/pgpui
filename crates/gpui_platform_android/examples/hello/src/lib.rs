//! Spike app: a GPUI window on Android. Build and install with `build.sh`.

#[cfg(target_os = "android")]
mod app;

/// The `GameActivity` loads this library and calls `android_main` on its own thread.
#[cfg(target_os = "android")]
#[unsafe(no_mangle)]
fn android_main(app: gpui_android::AndroidApp) {
    gpui_android::init(app);
    app::run();
}
