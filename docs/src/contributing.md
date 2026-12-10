---
title: Contributing to GPUI
description: Report a problem and preview a change to the GPUI book.
---

# Contributing to GPUI

Report bugs in the [GPUI issue tracker](https://github.com/tridtsatx/pgpui/issues).
Include the steps to reproduce the bug, what you expected, and what happened.
To propose a framework change, follow the
[contribution guide](https://github.com/tridtsatx/pgpui/blob/main/CONTRIBUTING.md).

## Change the book {#change-the-book}

Read the
[writing guide](https://github.com/tridtsatx/pgpui/blob/main/docs/WRITING.md)
before editing a chapter in `docs/src/`. Chapters draw on the framework examples
in `crates/gpui/examples/`. Edit the Quick Start's two standalone programs
directly in `docs/src/quick-start.md`.

The chapters are plain Markdown: read the changed chapter in your editor's
preview and follow its links. From the repository root, check the Markdown
formatting:

```sh
cd docs
npx prettier --check src/
```
