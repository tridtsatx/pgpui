# Release Notes

This file records changes that affect applications using GPUI's published
crates. Each release's notes are copied from here into the
[GitHub release](https://github.com/zed-industries/gpui/releases).

## Adding an entry

Add an entry under **Unreleased** in the same pull request as any change that
an application using GPUI could notice:

- Public API additions, removals, and signature changes.
- Behavior changes, including on a single platform or display backend.
- Bug fixes that applications could observe.
- New platform support, or changes to system requirements or dependencies.

Changes to CI, tests, examples, internal refactoring, and documentation don't
need an entry.

Write one line per change, prefixed with the main crate, in the section that
fits:

- **Breaking changes**: anything that can stop existing code from compiling or
  change its behavior. Say how to migrate.
- **Added**: new APIs and features.
- **Changed**: other changes to existing behavior.
- **Fixed**: bug fixes.

```markdown
- gpui_platform_windows: Apply mouse wheel setting changes without restarting the app. ([#123](https://github.com/zed-industries/gpui/pull/123))
```

Link the pull request once it's open. When a release is cut, the maintainer
renames **Unreleased** to the version and date, and starts a new empty
**Unreleased** section above it.

## Unreleased

## 0.3.0-pled.2 (2026-12-13)

### Changed

- pgpui-platform-linux: The foreground dispatcher runs queued tasks for at most about 10 ms per event-loop dispatch, then lets input and display events through, on the plain crates.io `calloop`. Applications no longer need the `calloop` `[patch]`.

## 0.3.0-pled.1 (2026-12-13)

### Breaking changes

- gpui_platform: Rename the platform backend and renderer crates: `gpui_macos`, `gpui_windows`, `gpui_linux`, `gpui_ios`, `gpui_web` and `gpui_apple` are now `gpui_platform_macos`, `gpui_platform_windows`, `gpui_platform_linux`, `gpui_platform_ios`, `gpui_platform_web` and `gpui_platform_apple`; `gpui_wgpu` and `gpui_d3d11` are now `gpui_renderer_wgpu` and `gpui_renderer_d3d11`; and `scheduler` is now `gpui_scheduler`. Update dependencies and `use` paths that name these crates directly. ([#284](https://github.com/zed-industries/gpui/pull/284))
- pgpui: Every package has the `pgpui` prefix (`gpui` is now `pgpui`, `gpui_platform` is `pgpui-platform`, `gpui_platform_linux` is `pgpui-platform-linux`, `gpui-macros` is `pgpui-macros`, and so on) and is versioned `0.3.0-pled.1`. Library names are unchanged, so `use gpui::*;` keeps working. Depend on the packages with `gpui = { package = "pgpui", ... }`, or without renaming the key: Cargo imports a dependency under its library name.
- pgpui-platform-linux: The workspace's `xkbcommon` is `pgpui-xkbcommon`, a patched copy that loads libxkbcommon and libxkbcommon-x11 with `dlopen`, and libxcb is loaded with `dlopen` too. The binary no longer lists them as needed libraries; a window needs them at run time, and `pgpui-platform`'s `check_display_libraries` reports what is missing.

### Added

- gpui_platform: `current_headless_renderer` returns a Direct3D 11 renderer on Windows, so headless screenshot tests and GPU benchmarks run there with the same pipelines that draw windows. ([#282](https://github.com/zed-industries/gpui/pull/282))
- pgpui-platform-android: An Android platform backend on `GameActivity` and wgpu, with touch input, the soft keyboard (IME), window insets, the system clipboard and the back key. `pgpui-platform` selects it for `target_os = "android"`. Its library name is `gpui_android`.
- pgpui-platform, pgpui-platform-linux: The `no-system-fonts` feature uses only the fonts registered with `TextSystem::add_fonts`, with no fontconfig scan and no fallback to installed fonts.
- pgpui-platform: `check_display_libraries` loads the display libraries a window needs and returns what is missing as an error.
- pgpui-renderer-wgpu: `CosmicTextSystem::new_with_font_dirs` builds a text system over the fonts of the given directories.

### Changed

- gpui_platform_linux: No longer depends on `smol`, and `gpui`'s `hot-reload` feature uses `async-io` directly instead of `smol`. The Linux sleep and wake listener now runs on GPUI's background executor instead of smol's global executor. ([#297](https://github.com/zed-industries/gpui/pull/297))
- pgpui-renderer-wgpu: A Vulkan-only instance with hardware adapters is tried before Vulkan and GL, so Mesa does not initialize EGL when Vulkan is used. Device memory is sub-allocated in 4 to 8 MiB blocks.
- pgpui: The element arena trims capacity that stayed unused for 120 clears and keeps no drop metadata for values without destructors. A wrapped line keeps one decoration run inline.
- pgpui-platform-linux: The Secret Service label of the credentials API is `pled-credentials`.

### Fixed

- pgpui-platform-windows: Idle windows no longer wake the application at the monitor's refresh rate.
- pgpui-platform-linux: Idle X11 windows no longer wake the main thread at the monitor's refresh rate.
- pgpui-platform-macos: On macOS versions before 14, idle windows stop requesting display refreshes.
- gpui: `#[gpui::bench]`, `bench_group!`, and `bench_main!` reach Criterion through gpui, so a benchmark crate no longer needs its own `criterion` dependency to use them. ([#286](https://github.com/zed-industries/gpui/pull/286))
- gpui: `actions!` and the code generated by gpui's derive and attribute macros name gpui by absolute path, so a local item called `gpui` no longer breaks them. ([#286](https://github.com/zed-industries/gpui/pull/286))
- gpui_util: `debug_panic!` no longer requires the calling crate to depend on `log`. ([#286](https://github.com/zed-industries/gpui/pull/286))
- pgpui-platform-linux: A missing libwayland-client is an error from the platform, not a panic. Wayland key and modifier events that arrive before a keymap are ignored instead of panicking.
- pgpui-platform-apple: The build script follows the target OS, not the host, so an Apple target can be checked from Linux.
