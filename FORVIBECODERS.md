# For vibe coders

If you build with an AI and can't explain, line by line, what your change does and why it is
correct, please don't open a pull request. Reviewing it would take us longer than writing it, and an
AI-written patch that looks right is the hardest kind to review.

You can still help, and it is useful: have your AI audit the code and send us the audit.

## How

1. Clone the repository and open it in your agent (Claude Code, Codex, Cursor, Pled Harness, anything
   that can read files and run commands).
2. Pick a narrow scope: one crate, one platform backend, or a bug you ran into. A focused audit finds
   more than a sweep of the whole repository.
3. Give the agent the prompt below, with your scope filled in.
4. Read the report yourself. Delete whatever you can't confirm and whatever is only about style.
5. Open an issue titled `audit: <scope>` and attach the report as a `.md` file. Don't paste it into
   the issue body.

## The prompt

```text
Audit <scope> in this repository for real defects. This is GPUI, a GPU-accelerated UI framework in
Rust; packages are named pgpui-*, libraries keep the gpui names (`cargo test -p pgpui` tests `gpui`).

Look for: wrong behavior, panics and crashes, undefined behavior in unsafe code, resource leaks
(GPU memory, file descriptors, threads), unbounded memory or CPU use, platform breakage (Linux X11
and Wayland, macOS, Windows, Android), data races and deadlocks.

Skip: style, naming, formatting, missing docs, refactoring ideas, "consider adding tests".

For every finding: cite file and line, describe a concrete failure (this input or state leads to
that wrong result), rate it critical/high/medium/low, and say how you confirmed it (a test you ran,
a reproduction, or only reading). Mark anything you could not confirm as unconfirmed. Do not write
fixes beyond a two-line sketch. Write the report in the format below and nothing else.
```

## Report format

```markdown
# Audit: <scope>

- Commit: <output of `git rev-parse HEAD`>
- Model and tool: <for example claude-opus-5-5 in Claude Code>
- Date: <YYYY-MM-DD>

## Findings

### 1. <one line: what is wrong>
- Severity: critical | high | medium | low
- Where: `crates/gpui/src/....rs:123`
- What happens: <the failure, concretely>
- How to reproduce: <steps, a test, or a code path>
- Confirmed: yes (<how>) | no

## Looked at and found fine
- <what was checked, briefly>
```

## What happens next

We read every audit. A finding that holds up becomes a fix, and the issue says so.

If you do know what you are doing, pull requests are welcome: see [CONTRIBUTING.md](CONTRIBUTING.md).
