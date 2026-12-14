# Verso

Read a local Markdown file in a full-screen terminal. The reader uses your
terminal colors, wraps prose at 90 columns and reflows on resize.

## Install

With a recent stable Rust toolchain on Linux or macOS, run these commands
from the project directory.

```sh
cargo install --path . --locked
verso README.md
```

You can also run `cargo run -- README.md` without installing.

## Controls

| Key | Action |
| --- | --- |
| j / k or ↓ / ↑ | Scroll one line |
| Ctrl+D / Ctrl+U | Scroll down / up half a page |
| Space / b or PageDown / PageUp | Scroll one page |
| g / G or Home / End | Jump to start or end |
| / then Enter | Find text, ignoring case |
| n / N | Next or previous match, wrapping around |
| Esc | Cancel search or clear highlights |
| ? | Show shortcuts |
| q or Ctrl+C | Quit (use Ctrl+C while typing) |

Search covers visible text across soft wraps. Hard line breaks separate
searchable lines. Links show their destinations.
HTML is displayed as text. Tables follow Markdown column alignment and wrap long cells. Very narrow views switch to labeled fields.

The reader expects one UTF-8 file and an interactive terminal. It loads
the document into memory and never modifies the file.

## Code blocks

Add a language after the opening backticks to enable syntax highlighting,
for example `rust`, `py`, `js`, `sh` or `json`. Unknown languages and
indented code stay uncolored. A label in the upper-right corner shows the
lowercase language tag, even for unknown languages. Search skips these labels. Highlighting works with `--plain` and
requires no Kitty extensions. If your environment sets `NO_COLOR`, try
`env -u NO_COLOR verso examples/showcase.md` to enable colors for one run.

## Kitty rendering

Try `verso examples/showcase.md`. The reader probes text sizing and
graphics independently at startup. Use `verso --diagnostics` to see
which capabilities your terminal reports.

| Flag | Effect |
| --- | --- |
| `--plain` | Skip probes and use native text throughout |
| `--no-images` | Keep image descriptions in the text |
| `--no-text-sizing` | Keep headings at the normal font size |

With text sizing available, first and second level headings use 2× and
1.5× text when the reading column has at least 40 cells. Partly clipped
heading lines use the normal size. Search includes headings and captions.

Standalone images can display as PNG, JPEG, WebP or GIF (first frame).
The reader resolves paths from the document directory and only loads files
inside that directory tree. Images in paragraphs, lists and quotes appear
as one-row thumbnails up to eight cells wide. Search matches their alt
text. Headings and tables keep text descriptions. Missing files, remote URLs, unsupported formats and terminals
without graphics or cell dimensions fall back to alt text.

Source images are limited to 32 MiB and 40 megapixels. The reader uploads
visible images on demand and budgets 64 MiB for cached RGBA pixel data.
This budget excludes temporary decoding memory and terminal overhead.
