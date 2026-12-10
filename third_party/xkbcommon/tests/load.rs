//! Needs libxkbcommon (and libxkbcommon-x11 with the `x11` feature) installed.

use xkbcommon::xkb;

#[test]
fn functions_resolve_and_work_after_loading() {
    xkb::ffi::load().expect("libxkbcommon is installed");
    // Loading again is a no-op.
    xkb::ffi::load().expect("loading twice succeeds");

    let context = xkb::Context::new(xkb::CONTEXT_NO_DEFAULT_INCLUDES);
    drop(context);
    let keysym = xkb::keysym_from_name("a", xkb::KEYSYM_NO_FLAGS);
    assert_eq!(xkb::keysym_get_name(keysym), "a");
}

#[cfg(feature = "x11")]
#[test]
fn x11_helpers_resolve() {
    xkbcommon::xkb::x11::ffi::load().expect("libxkbcommon-x11 is installed");
}
