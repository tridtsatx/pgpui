# Working on pgpui

pgpui is Pled's fork of GPUI, kept for Pled Harness and Pled IDE (see the [README](README.md)). These notes are for changes to this repository.

## Before you start

- Read [AGENTS.md](AGENTS.md): it lists the traps that past changes fell into, for the public API, the platform backends, unsafe code and rendering.
- Build the platform you change and run an example that exercises the change. The [installation guide](docs/src/installation.md) lists the system dependencies, and the [testing guide](docs/src/concepts/testing.md) explains how GPUI tests are written. For a Linux change, check `x11` and `wayland` independently.
- A larger feature starts from the [feature process](docs/feature-process.md): the context, integration points and design decisions to cover.

## Changes

- Keep each commit about one thing, and use Conventional Commits with the package as scope: `feat(gpui_platform_linux): ...`, `fix(gpui): ...`. The scope is the library name, spelled like the directory.
- Add an entry under **Unreleased** in [RELEASE_NOTES.md](RELEASE_NOTES.md) for any change an application could notice: public API, behavior, observable bug fixes, platform support. CI, tests, examples, internal refactoring and docs don't need one.
- Fix or extend docs and examples together with the code they describe. Write a test for a fix, and a benchmark for a performance change (see the `gpui-bench` skills in `.agents/skills`).
- Package names carry the `pgpui` prefix and library names do not: `cargo test -p pgpui` tests the library you import as `gpui`.
