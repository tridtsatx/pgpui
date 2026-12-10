# xkbcommon (patched copy)

Copy of [xkbcommon 0.8.0](https://github.com/rust-x-bindings/xkbcommon-rs) (MIT, see `LICENSE`)
with one change: libxkbcommon and libxkbcommon-x11 are loaded with `dlopen` instead of being
linked, so a binary that embeds this crate starts on a machine without them (a headless server
running only the terminal UI) and reports the missing library when the GUI asks for it.

- `src/dynamic.rs` (new): the loader and the `dynamic_functions!` macro.
- `src/xkb/ffi.rs`, `src/xkb/x11/ffi.rs`: the `extern "C"` blocks became `dynamic_functions!`
  tables; wrappers keep the upstream names and signatures. `xkb_state_mod_names_are_active` and
  `xkb_state_mod_index_are_active` (variadic, unused) are not declared.
- `xkb::ffi::load()`, `xkb::x11::ffi::load()`: load eagerly and return the error. Without them the
  first call of a function loads the library and panics if that fails.
- `Cargo.toml`: `libloading` added; docs, examples and the `evdev` dev-dependency dropped.

- `src/lib.rs`: `LoadError` is re-exported and a lint is allowed crate-wide.

Everything else is upstream, byte for byte.
