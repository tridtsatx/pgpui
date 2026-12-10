# GPUI docs

## Read the docs

The chapters in [`src`](src) are Markdown with `{{#include path:from:to}}`
directives that quote lines of the Rust examples ([`SUMMARY.md`](src/SUMMARY.md) is
the table of contents), so [mdBook](https://rust-lang.github.io/mdBook/) can build
them. When you change an example, check that the quoted line ranges still show
what the chapter says.

## Check a chapter

From the repository root, check Markdown formatting with Prettier:

```sh
cd docs
npx --yes prettier@3.5.0 --check src/
```

## Page metadata

Start each chapter with YAML frontmatter as shown in the [writing guide](WRITING.md).
Both `title` and `description` are required and must be nonempty strings. `title`
sets the browser tab title, while the H1 in Markdown sets the visible heading.
`description` sets the page's HTML meta description.

## Check a Rust example

From the repository root, build the examples and run the testing guide's tests:

```sh
cargo build --locked -p pgpui --examples
cargo test --locked -p pgpui --example testing --features test-support
```

The examples need the native build dependencies for your platform.
[`linux-deps`](../.github/actions/linux-deps/action.yml) lists the packages CI
installs on Ubuntu.

## Add a chapter

See the [writing guide](WRITING.md) before adding a chapter. Add pages to
[`src/SUMMARY.md`](src/SUMMARY.md) with paths relative to that file. A summary
that links to a missing chapter fails the mdBook build.
