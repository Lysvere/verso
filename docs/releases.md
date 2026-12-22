# Publishing Verso

The first release, v0.6.0, includes terminal-aware code backgrounds and a
static Linux x86_64 executable. Asset names stay constant so the latest
download links in the README work across releases.

For each release, update the package version in Cargo.toml, run `cargo check`
to refresh Cargo.lock, and review the diff. Run `cargo fmt --check` and
`cargo test --locked`. Commit both files with the release notes here.
From the tested main commit, substitute the new version in these commands.

```sh
git push origin main
git tag -a v0.7.0 -m "Verso v0.7.0"
git push origin v0.7.0
```

The Release workflow tests and builds for x86_64-unknown-linux-musl.
It checks static linking, the tag against the binary version, and the
SHA-256 checksum before publishing. Watch the run in GitHub Actions,
then follow the README download steps and check `verso --version`.
Retry transient failures from Actions. For code fixes, publish a fresh
patch version and leave existing tags in place.

If a tag push produces no run, confirm the release is still unpublished,
then run `gh workflow run release.yml --ref main -f tag=v0.6.0` with the
intended tag. This uses the workflow on main to build the tagged source.

The v0.6.0 tag predates a test correction for double-width filenames.
Ratatui resets the continuation cell, so only the leading cell carries
the glyph style. This tag runs tests with NO_COLOR=1. Later releases
use the corrected color assertions. The build itself is unchanged.

## v0.6.1

Tables now use a muted grid and bold neutral headers. Separators between
rows make wrapped descriptions easier to follow.

## v0.6.2

Reloads preserve reading position across edits, refresh replaced images,
and no longer crash when a link disappears in a collapsed pane. Late
terminal replies no longer open search. Search preserves accents and joined
emoji, matches Greek sigma consistently, and keeps the caret visible.
Reload warnings remain visible during link previews.

Large code blocks open faster by highlighting lines on demand. Resizing
uses less memory and skips reflow when only the viewport height changes
and the layout can be reused.
