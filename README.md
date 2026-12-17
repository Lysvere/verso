# Verso

Verso is a full-screen Markdown reader for the terminal. Search across wrapped
lines, read syntax-highlighted code, and resize the window without losing
table columns. Terminals that support Kitty graphics can also show local images.

![Verso displaying the Field notes sample with highlighted Rust code and a sunset over mountain ridges](docs/verso.png)

## Quick start

### Prebuilt binary for Linux x86_64

Download the [latest release](https://github.com/Lysvere/verso/releases/latest)
without installing Rust. Run these commands in a temporary directory.

```sh
curl -fLO https://github.com/Lysvere/verso/releases/latest/download/verso-linux-x86_64 &&
curl -fLO https://github.com/Lysvere/verso/releases/latest/download/verso-linux-x86_64.sha256 &&
sha256sum -c verso-linux-x86_64.sha256 &&
install -Dm755 verso-linux-x86_64 ~/.local/bin/verso
```

If needed, add `export PATH="$HOME/.local/bin:$PATH"` to your shell profile
and restart your shell. Run `verso --version` to check the installation,
then open a document with `verso README.md` from its directory.

### Build from source on Linux or macOS

Install a recent stable [Rust toolchain](https://rustup.rs/).

```sh
git clone https://github.com/Lysvere/verso.git
cd verso
cargo install --path . --locked
verso README.md
```

### Try the sample

From the project directory, open the [sample document](examples/showcase.md)
without installing Verso:

```sh
cargo run --locked -- examples/showcase.md
```

Press `/`, type `palette`, and press `Enter` to jump to the **Palette**
heading. Press `?` for shortcuts or `q` to quit.

### Reading files

Verso opens one local UTF-8 file in an interactive terminal. It loads the
file into memory and never modifies it. By default, Verso reloads saved
changes automatically and keeps your reading position as closely as possible.
Appending text won't pull you to the bottom. If the file becomes unreadable,
Verso keeps the last readable version on screen and retries automatically.
Use `verso --no-watch README.md` to keep the original view.

## Controls

| Move | Down | Up |
| --- | --- | --- |
| One line | `j` or `↓` | `k` or `↑` |
| Half a page | `Ctrl+D` | `Ctrl+U` |
| One page | `Space` or `PageDown` | `b` or `PageUp` |
| To the end or start | `G` or `End` | `g` or `Home` |

| Key                 | Action                                                   |
| ------------------- | -------------------------------------------------------- |
| `/`                 | Type a search term, then press `Enter`                   |
| `n` / `N`           | Jump to the next / previous match, wrapping around       |
| `Tab` / `Shift+Tab` | Select the next / previous link and show its destination |
| `←` / `→`           | Scroll a selected destination horizontally               |
| `Esc`               | Deselect a link, cancel a search or clear highlights     |
| `?`                 | Show shortcuts                                           |
| `q` or `Ctrl+C`     | Quit (use `Ctrl+C` while typing a search)                |

Search ignores case and includes headings, captions, and image alt text.
A phrase can span lines that Verso wraps to fit the window, but it can't
cross a hard line break.

## How Markdown appears

Verso wraps prose at 90 columns or the available width, whichever is smaller.
Tables preserve column alignment and wrap long cells. When the window is too
narrow for a table, Verso shows each row as labeled fields instead.
Links show their labels. Standalone HTTP and HTTPS URLs show only the
hostname. Press `Tab` to see the selected link’s destination in the footer.
Search matches the visible text. Code and raw HTML remain literal.

### Code blocks

Add a language after the opening backticks to enable syntax highlighting,
for example `rust`, `py`, `js`, `sh` or `json`. Unknown languages and
indented code stay uncolored. A label in the upper-right corner shows the
lowercase language tag, even for unknown languages. Search skips these labels.

Code blocks and inline code use a subtle tint of your terminal background.
Restart Verso after changing themes. If the terminal does not report its
background or you use `--plain`, Verso keeps the default gray code background.

`--plain` keeps syntax highlighting. If your environment sets `NO_COLOR`,
try `env -u NO_COLOR verso examples/showcase.md` to enable colors for one run.

## Terminal options

Verso checks the terminal background, Kitty text sizing, and graphics at startup.
Run `verso --diagnostics` to see what your terminal supports, or use
`verso --plain README.md` to skip all checks.

| Flag | Effect |
| --- | --- |
| `--no-watch` | Disable automatic reloads |
| `--plain` | Skip probes and use native text throughout |
| `--no-images` | Show alt text instead of images |
| `--no-text-sizing` | Keep headings at the normal font size |

With text sizing available, first and second level headings use 2× and
1.5× text when the reading column has at least 40 cells. Partly clipped
heading lines use the normal size.

### Local images

Verso resolves image paths relative to the Markdown file. It only loads
images in that directory or its subdirectories and never fetches remote URLs.
It supports PNG, JPEG, WebP, and the first frame of a GIF.

Images in paragraphs, lists, and quotes appear as one-row thumbnails up to
eight cells wide. Headings and tables always use alt text. Verso also shows
alt text if an image is missing or unsupported, or if the terminal lacks
graphics support or doesn't report cell dimensions.

Source images are limited to 32 MiB and 40 megapixels. The reader uploads
visible images on demand and budgets 64 MiB for cached RGBA pixel data.
This budget excludes temporary decoding memory and terminal overhead.
