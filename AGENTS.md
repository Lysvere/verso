# Repository Guidelines

## Project Structure

Verso is a terminal Markdown reader built as a single Rust binary. Start in `src/main.rs` for command-line options and the event loop. Follow document processing through `markdown.rs`, `layout.rs`, and `render.rs`. Reader state lives in `app.rs`. Check `terminal.rs` for terminal capabilities and `watch.rs` for file reloads.

Keep unit tests in `src/tests.rs`. Use `examples/showcase.md` and its relative assets in `examples/images/` for visual checks. The README preview and feature notes live in `docs/`.

## Build and Run

- `cargo build --locked` builds the debug binary using the committed lockfile.
- `cargo run --locked -- examples/showcase.md` opens the sample document. Press `?` for shortcuts and `q` to quit.
- `cargo run --locked -- --diagnostics` reports terminal capabilities. Include the output when reporting display problems.

## Coding Style

Use four-space indentation and Rust naming conventions. Write modules, functions, and variables in `snake_case`, types in `UpperCamelCase`, and constants in `SCREAMING_SNAKE_CASE`. Run `cargo fmt` to format changes and `cargo fmt --check` to verify them.

## Testing

Run Rust’s built-in test suite with `cargo test --locked`. Name each `#[test]` after the behavior it exercises. For example, `cargo test --locked search_and_reflow` runs the focused reflow test. Add regression tests alongside fixes. For layout changes, resize the terminal while viewing the showcase and check wrapping, selection, and reading position.

## Commits and Pull Requests

Keep each working change, its tests, and its record in `docs/` together. Use a lowercase imperative Conventional Commit subject of at most 72 characters without a trailing period, such as `fix: preserve selection across line wraps`. Explain what changed and why in the body. For breaking changes, add `!` before the colon and a `BREAKING CHANGE:` footer with migration steps.

In pull requests, describe the user-visible effect, link relevant issues, and list checks run. For visual changes, include before-and-after screenshots at the same terminal width.
