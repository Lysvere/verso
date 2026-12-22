use crate::{app::App, layout::Page, markdown::parse, ui};
use crossterm::event::KeyCode::*;
use ratatui::{Terminal, backend::TestBackend, style::Color};
fn reader(s: &str) -> App {
    let mut a = App::default();
    a.reload(s);
    a
}
#[test]
fn render() {
    for (w, h) in [(1, 1), (10, 4), (40, 10), (120, 30)] {
        let mut t = Terminal::new(TestBackend::new(w, h)).unwrap();
        let mut a = reader("# Hello\n\n**world**");
        t.draw(|f| ui::draw(f, &mut a, &mut Default::default()))
            .unwrap();
        if w > 1 {
            let cell = &t.backend().buffer()[((w - a.width as u16) / 2, u16::from(h > 8))];
            assert_eq!(cell.symbol(), "H");
            assert_eq!(cell.fg, Color::Cyan);
        }
    }
}
#[test]
fn content() {
    let p = Page::new(
        &parse(
            "- [x] ok\n  - sub\n\n```\n  a  b\n```\n\n😀 café \x1b[31m [link](https://example.org/longpath)",
        ),
        8,
    );
    for part in ["[x] ok", "  • sub", "  a  b", "😀 café", "link"] {
        assert!(p.text.contains(part), "{}", p.text)
    }
    assert!(!p.text.contains('\x1b'));
    assert!(p.rows.iter().all(|r| r.width() <= 8))
}
#[test]
fn table() {
    let b = parse("|Name|Value|\n|---|---|\n|One|Two|");
    let narrow = Page::new(&b, 9);
    assert_eq!(narrow.rows[0].to_string(), "Name: One");
    let wide = Page::new(&b, 60);
    assert_eq!(
        wide.rows
            .iter()
            .map(ToString::to_string)
            .collect::<Vec<_>>(),
        [
            "┌──────┬───────┐",
            "│ Name │ Value │",
            "├──────┼───────┤",
            "│ One  │ Two   │",
            "└──────┴───────┘"
        ]
    );
    let header = wide.rows[1].spans[2].style;
    assert_eq!(header.fg, None);
    assert!(header.add_modifier.contains(ratatui::style::Modifier::BOLD));
    assert_eq!(wide.text, "name\nvalue\none\ntwo\n");
}
#[test]
fn search_and_reflow() {
    let mut a = reader(&format!(
        "Start\n\n{}\n\nTARGET\n\ntarget",
        "word ".repeat(100)
    ));
    a.resize(4, 3);
    for c in "/Target".chars() {
        a.key(Char(c).into());
    }
    a.key(Enter.into());
    assert_eq!(a.search.hits.len(), 2);
    assert!(a.top > 50);
    a.key(Char('N').into());
    assert_eq!(a.search.current, 1);
    a.resize(20, 3);
    assert_eq!(a.search.current, 1);
    assert!(a.top > 20);
    a.key(Char('n').into());
    assert_eq!(a.search.current, 0);
    a.key(Esc.into());
    assert!(a.search.hits.is_empty());
}
#[test]
fn large_document() {
    let mut a = reader(&"text\n\n".repeat(10000));
    a.resize(80, 20);
    for _ in 0..20000 {
        a.key(Down.into());
    }
    assert_eq!(a.top, 19979);
    a.key(Home.into());
    assert_eq!(a.top, 0);
}

#[test]
fn probe_preserves_navigation_keys_in_order() {
    let (_, keys) = crate::terminal::parse("\t\x1b[Z\x1b[D\x1b[C\x1bOH\x1bOF\r");
    assert_eq!(keys, [Tab, BackTab, Left, Right, Home, End, Enter]);
}

#[test]
fn fragmented_probe_replies_never_become_keys() {
    let mut input = crate::terminal::Input::default();
    let raw = "\t\x1b[?62;c\x1b[1;3Ré\x1b_Gi=31;OK\x1b\\/\x1b]11;rgb:0/0/f\x1b\\q";
    for byte in raw.bytes() {
        input.feed(&[byte]);
    }
    assert!(input.caps.graphics && input.caps.sizing);
    assert_eq!(input.caps.background, Some([0, 0, 255]));
    assert_eq!(input.keys, [Tab, Char('é'), Char('/'), Char('q')]);
}

#[test]
fn interrupted_probe_reply_does_not_swallow_ctrl_c() {
    for prefix in ["\x1b]11;rgb:0/", "\x1b_Gi=31;", "\x1b[1;"] {
        let (_, keys) = crate::terminal::parse(&format!("{prefix}\x03"));
        assert_eq!(keys, [Char('\x03')]);
    }
}

#[test]
fn independent_probes() {
    use crate::terminal::parse;
    let (caps, keys) = parse("j\x1b[1;3R\x1b_Gi=31;OK\x1b\\\x1b[?62;c\x1b[B");
    assert!(caps.graphics && caps.sizing);
    assert_eq!(keys, [Char('j'), Down]);
    assert!(!parse("\x1b_Gi=31;OK").0.graphics);
    assert!(!parse("\x1b[1;1R").0.sizing);
    assert!(!parse("\x1b_Gi=31;OK\x1b\\").0.sizing);
}
#[test]
fn unicode_search_preserves_graphemes_and_groups_runs() {
    let page = Page::new(&parse("é A 👩‍💻 MARK-end"), 40);
    let mut search = crate::search::Search::default();
    for (query, expected) in [("MARK", "MARK"), ("💻", "👩‍💻"), ("́", "é")] {
        search.query = query.into();
        search.find(&page);
        let row = search.highlight(&page, 0);
        assert_eq!(row.to_string(), page.rows[0].to_string());
        assert!(row.spans.len() <= 3);
        let hit = row.spans.iter().find(|s| s.style.bg == Some(Color::Yellow));
        assert_eq!(hit.unwrap().content, expected);
    }
}
#[test]
fn unicode_search_matches_sigma_variants_after_expanding_lowercase() {
    let page = Page::new(&parse("İΟΣ\n\n|Name|\n|---|\n|İος|"), 40);
    let mut search = crate::search::Search::default();
    for query in ["ΟΣ", "οσ", "ος"] {
        search.query = query.into();
        search.find(&page);
        assert_eq!(search.hits.len(), 2);
        let mut matches = Vec::new();
        for i in 0..page.rows.len() {
            for span in search.highlight(&page, i).spans {
                if matches!(span.style.bg, Some(Color::Yellow | Color::Cyan)) {
                    matches.push(span.content.into_owned());
                }
            }
        }
        assert_eq!(matches, ["ΟΣ", "ος"]);
    }
}
#[test]
fn scaled_search() {
    let mut a = reader("# This heading is long enough to wrap\n\n## Hello");
    a.settings.caps.sizing = true;
    a.resize(40, 10);
    assert!(a.page.headings.len() >= 3);
    for c in "/heading".chars() {
        a.key(Char(c).into());
    }
    let mut out = vec![];
    crate::render::heading_with_color(&mut out, a.search.highlight(&a.page, 0), 1, true).unwrap();
    let s = String::from_utf8(out).unwrap();
    assert!(s.contains("66;s=2;") && s.contains("30;43"));
    a.resize(24, 8);
    assert!(a.page.headings.is_empty());
}
#[test]
fn graphics_and_caption() {
    let mut a = reader(
        "![Test](images/landscape.png)\n\nfoo ![Inline](images/portrait.jpg)\n\n![Outside](../README.md)",
    );
    a.settings.root = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("examples");
    a.settings.caps.graphics = true;
    a.settings.caps.cell = Some((9, 20));
    a.resize(80, 20);
    assert_eq!(a.page.pictures.len(), 2);
    assert!(a.page.text.contains("test") && a.page.text.contains("foo inline"));
    let mut r = crate::render::Renderer::default();
    r.visible = true;
    r.origin = (1, 1);
    let mut buf = vec![];
    r.paint(&mut buf, &mut a).unwrap();
    let s = String::from_utf8(buf).unwrap();
    assert!(s.contains("a=t") && s.contains("m=1") && s.contains("a=p"));
    let mut buf = vec![];
    r.clear(&mut buf).unwrap();
    r.visible = true;
    a.top = 1;
    r.paint(&mut buf, &mut a).unwrap();
    let s = String::from_utf8(buf).unwrap();
    assert!(s.contains("a=d") && s.contains("y=20,") && !s.contains("a=t"));
}
#[test]
fn reload_refreshes_replaced_image_but_reuses_unchanged_pixels() {
    let root = std::env::temp_dir().join(format!("verso-image-{}", std::process::id()));
    std::fs::create_dir(&root).unwrap();
    let path = root.join("pixel.png");
    let replacement = root.join("new.png");
    image::RgbImage::from_pixel(1, 1, image::Rgb([255, 0, 0]))
        .save(&path)
        .unwrap();
    image::RgbImage::from_pixel(1, 1, image::Rgb([0, 0, 255]))
        .save(&replacement)
        .unwrap();
    let mut a = reader("");
    a.settings.root = root.canonicalize().unwrap();
    a.settings.caps.graphics = true;
    a.settings.caps.cell = Some((9, 20));
    let mut cache = crate::images::Cache::default();
    let mut upload = |caption: &str| {
        a.reload(&format!("![{caption}](pixel.png)"));
        a.resize(80, 20);
        let mut out = vec![];
        let picture = &a.page.pictures[&0][0].picture;
        cache
            .load(&mut out, &a.settings.root, picture)
            .unwrap()
            .unwrap();
        String::from_utf8(out).unwrap()
    };
    let red = upload("first");
    let unchanged = upload("caption only");
    std::fs::rename(replacement, path).unwrap();
    let blue = upload("replacement");
    std::fs::remove_dir_all(root).unwrap();
    assert!(red.contains(";/wAA/w=="));
    assert!(unchanged.is_empty());
    assert!(blue.contains(";AAD//w=="));
}
#[test]
fn image_fallbacks() {
    let mut a = reader(
        "![Sun](images/portrait.jpg)\n\n![Missing](missing.png)\n\n![Remote](https://example.org/a.png)",
    );
    a.settings.root = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("examples");
    a.resize(60, 10);
    assert!(a.page.pictures.is_empty());
    a.settings.caps.graphics = true;
    a.resize(61, 10);
    assert!(a.page.pictures.is_empty());
    a.settings.caps.cell = Some((9, 20));
    a.resize(62, 10);
    assert_eq!(a.page.pictures.len(), 1);
    assert!(a.page.text.contains("[image] missing") && a.page.text.contains("[image] remote"));
    a.settings.root.push("images");
    assert!(
        a.settings
            .picture("../images/portrait.jpg", 60, 10)
            .is_some()
    );
    a.settings.root.push("subdirectory");
    assert!(a.settings.picture("/etc/passwd", 60, 10).is_none());
}

#[test]
fn half_page() {
    use crossterm::event::{KeyEvent, KeyModifiers};
    let ctrl = |c| KeyEvent::new(Char(c), KeyModifiers::CONTROL);
    let mut a = reader(&"abc\n\n".repeat(30));
    for height in [1, 7, 10] {
        a.resize(50, height);
        a.key(Home.into());
        a.key(ctrl('d'));
        assert_eq!(a.top, (height / 2).max(1));
        a.key(ctrl('u'));
        a.key(ctrl('u'));
        assert_eq!(a.top, 0);
        a.key(End.into());
        a.key(ctrl('d'));
        assert_eq!(a.top, a.max());
    }
    a.key(Char('/').into());
    a.key(ctrl('u'));
    assert!(a.search.query.is_empty());
    assert_eq!(a.top, a.max());
}

#[test]
fn large_fence_colors_visible_rows_without_reflowing_search() {
    let mut a = reader(&format!(
        "```rust\n/*\n{}continued */\nlet answer = 12345;\n```",
        "comment\n".repeat(512)
    ));
    let mut t = Terminal::new(TestBackend::new(16, 8)).unwrap();
    t.draw(|f| ui::draw(f, &mut a, &mut Default::default()))
        .unwrap();
    let colored = |i: usize, a: &App, color| {
        a.page.rows[i]
            .spans
            .iter()
            .any(|s| s.style.fg == Some(color))
    };
    assert!(colored(2, &a, Color::DarkGray));
    assert!(!colored(514, &a, Color::DarkGray));
    let offsets = a.page.offsets.clone();
    for c in "/12345".chars() {
        a.key(Char(c).into());
    }
    a.key(Enter.into());
    t.draw(|f| ui::draw(f, &mut a, &mut Default::default()))
        .unwrap();
    assert!(colored(514, &a, Color::DarkGray));
    assert!(colored(516, &a, Color::Indexed(208)));
    assert_eq!(a.page.offsets, offsets);
    assert_eq!(a.search.hits.len(), 1);
    assert!(a.page.rows.iter().all(|l| l.width() == 16));
    assert!(
        a.search
            .highlight(&a.page, 516)
            .spans
            .iter()
            .any(|s| s.content.contains('3') && s.style.bg == Some(Color::Yellow))
    );
    let mut wide = Terminal::new(TestBackend::new(40, 10)).unwrap();
    wide.draw(|f| ui::draw(f, &mut a, &mut Default::default()))
        .unwrap();
    assert!(colored(514, &a, Color::DarkGray));
    assert!(colored(515, &a, Color::Indexed(208)));
    assert_eq!(a.search.hits.len(), 1);
}

#[test]
fn syntax() {
    for language in ["rs", "js", "sh", "py", "json"] {
        let lines = crate::code::highlight(language, "\"hello\"\n");
        assert!(
            lines[0]
                .spans
                .iter()
                .any(|s| s.style.fg == Some(Color::Green)),
            "{language}"
        );
    }
    let mut a = reader("```rust\n/* comment\ncontinued */\nlet x = 32;\n\n```");
    a.resize(30, 10);
    assert_eq!(a.page.rows[2].spans[1].style.fg, Some(Color::DarkGray));
    assert!(
        a.page.rows[3]
            .spans
            .iter()
            .any(|s| s.style.fg == Some(Color::Indexed(208)))
    );
    for c in "/32".chars() {
        a.key(Char(c).into());
    }
    assert!(
        a.search
            .highlight(&a.page, 3)
            .spans
            .iter()
            .any(|s| s.content == "32" && s.style.bg == Some(Color::Yellow))
    );
    a.resize(8, 10);
    assert_eq!(a.search.hits.len(), 1);
    assert!(a.page.rows.iter().all(|l| l.width() == 8));
    assert_eq!(
        crate::code::highlight("unknown-lang", "  raw")[0].to_string(),
        "  raw"
    );
}

#[test]
fn thumbnails() {
    let mut a = reader(
        "x ![one](images/transparent.png) ![longer](images/transparent.png) tail\n\n- ![list](images/portrait.jpg)\n\n> ![quote](images/portrait.jpg)",
    );
    a.settings.root = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("examples");
    a.settings.caps.graphics = true;
    a.settings.caps.cell = Some((9, 20));
    a.resize(50, 12);
    assert_eq!(a.page.pictures[&0].len(), 2);
    assert_eq!(a.page.pictures.len(), 3);
    assert_eq!(a.page.pictures[&0][0].column, 2);
    for c in "/longer tail".chars() {
        a.key(Char(c).into());
    }
    assert_eq!(a.search.hits.len(), 1);
    let row = a.search.highlight(&a.page, 0);
    assert!(
        row.spans
            .iter()
            .any(|s| s.content == " tail" && s.style.bg == Some(Color::Yellow))
    );
    assert!(
        row.spans
            .iter()
            .any(|s| s.content == "    " && s.style.bg == Some(Color::Yellow))
    );
    a.resize(7, 12);
    assert_eq!(a.page.pictures.len(), 4);
    assert!(
        a.page
            .pictures
            .values()
            .flatten()
            .all(|p| p.picture.rows == 1 && p.column + p.picture.cols <= 7)
    );
}

#[test]
fn code_labels() {
    for name in ["Rust", "python", "js", "sh", "json", "Unknown"] {
        let mut a = reader(&format!("```{name} extra\nbody\n```"));
        a.resize(20, 6);
        assert_eq!(
            a.page.rows[0].to_string(),
            format!("{:>18}  ", name.to_lowercase())
        );
        assert_eq!(a.page.rows[0].style.bg, a.page.rows[1].style.bg);
        assert_eq!(a.page.text, "\nbody\n");
        a.resize(6, 6);
        assert_eq!(a.page.rows[0].width(), 6);
        assert_eq!(a.top, 0);
    }
    for source in ["```\nbody\n```", "    body"] {
        assert_eq!(Page::new(&parse(source), 20).rows.len(), 1);
    }
    let p = Page::new(&parse("```日本語\nx\n```"), 7);
    assert_eq!(p.rows[0].to_string(), "   日  ");
}

#[test]
fn aligned_cells() {
    let b = parse("| Left | Mid | Count |\n|:---|:---:|---:|\n| **x** | y | 1 |\n| 東京 | | 😀 |");
    let p = Page::new(&b, 60);
    assert_eq!(p.rows[3].to_string(), "│ x    │  y  │     1 │");
    assert!(
        p.rows[3].spans[2]
            .style
            .add_modifier
            .contains(ratatui::style::Modifier::BOLD)
    );
    assert!(p.rows.iter().all(|r| r.width() == p.rows[0].width()));
    let header = parse("| First | Second |\n|---|---|");
    assert_eq!(Page::new(&header, 50).rows.len(), 3);
    assert_eq!(Page::new(&header, 8).text, "first\nsecond\n");
}

#[test]
fn table_wrap_search() {
    let mut a = reader(
        "| Key | Action |\n|---|---|\n| Short | alpha beta gamma |\n| Long | abcdefghijklmnopqrstuvwxyz |",
    );
    a.resize(18, 3);
    assert!(a.page.rows.iter().all(|r| r.width() == 18));
    assert_eq!(a.page.rows[4].to_string(), "│       │ beta   │");
    for c in "/beta gamma".chars() {
        a.key(Char(c).into());
    }
    a.key(Enter.into());
    assert_eq!(a.search.hits.len(), 1);
    assert_eq!(a.top, 3);
    for i in [4, 5] {
        let row = a.search.highlight(&a.page, i);
        assert!(row.spans.iter().any(|s| s.style.bg == Some(Color::Yellow)));
        assert_eq!(row.spans[0].style.bg, None);
    }
    a.resize(60, 3);
    assert_eq!(a.search.hits.len(), 1);
    assert!(a.page.rows[a.top].to_string().contains("alpha"));
    a.resize(12, 3);
    assert!(a.page.rows.iter().all(|r| r.width() <= 12));
    assert!(
        a.page
            .rows
            .iter()
            .any(|r| r.to_string().starts_with("        beta"))
    );
}

#[test]
fn table_keeps_shortcuts_and_punctuation_together() {
    let page = Page::new(
        &parse(
            "| Action |\n|---|\n| Quit (use Ctrl+C while typing) |\n| previous match, wrapping around |",
        ),
        18,
    );
    let rows: Vec<_> = page.rows.iter().map(ToString::to_string).collect();
    assert!(rows.iter().any(|line| line.contains("Ctrl+C")));
    assert!(rows.iter().any(|line| line.contains("match,")));
}

#[test]
fn inline_code_styles_and_search() {
    use ratatui::style::Modifier;
    let mut a = reader(
        "Run **`cmd`** or *`cmd`*.\n\n- `cmd`\n\n> `cmd`\n\n#### `cmd`\n\n| `cmd` |\n|---|\n| `cmd` |",
    );
    a.settings.caps.sizing = true;
    a.resize(60, 20);
    let spans: Vec<_> = a
        .page
        .rows
        .iter()
        .flat_map(|r| &r.spans)
        .filter(|s| s.content == "cmd")
        .collect();
    assert_eq!(spans.len(), 7);
    for s in &spans {
        assert_eq!(s.style.bg, Some(Color::Indexed(236)));
        assert_eq!(s.style.fg, Some(Color::Rgb(212, 212, 212)));
        assert!(!s.style.add_modifier.contains(Modifier::REVERSED));
    }
    assert!(spans[0].style.add_modifier.contains(Modifier::BOLD));
    assert!(spans[1].style.add_modifier.contains(Modifier::ITALIC));
    assert!(!spans[4].style.add_modifier.contains(Modifier::ITALIC));
    let mut a = reader("Try ``a`b abcdefghijk``.");
    a.resize(8, 6);
    assert_eq!(a.page.text, "try a`b abcdefghijk.\n");
    for c in "/abcdefghijk".chars() {
        a.key(Char(c).into());
    }
    assert_eq!(a.search.hits.len(), 1);
    let count: usize = (0..a.page.rows.len())
        .map(|i| {
            a.search
                .highlight(&a.page, i)
                .spans
                .iter()
                .filter(|s| s.style.bg == Some(Color::Yellow))
                .map(|s| s.content.len())
                .sum::<usize>()
        })
        .sum();
    assert_eq!(count, 11);
}

#[test]
fn heading_spacing() {
    use crate::markdown::Row;
    use ratatui::prelude::*;
    let render = |row: Row, level| {
        let mut buf = vec![];
        crate::render::heading_with_color(&mut buf, row, level, true).unwrap();
        String::from_utf8(buf).unwrap()
    };
    let h1 = render(Row::from("Field notes"), 1);
    assert!(h1.contains("66;s=2;Field notes\x1b\\"));
    let h2 = render(Row::from("Evening light"), 2);
    assert!(h2.contains("66;s=2:n=3:d=4:v=2:w=3;Even\x1b\\"));
    assert_eq!(h2.matches(":w=3;").count(), 3);
    assert!(h2.contains(":w=1;t\x1b\\"));

    let styled = render(
        Row::from(vec![
            "ab".yellow(),
            "cd".yellow(),
            "hi".bg(Color::Yellow),
            "xyz".italic(),
            "code".bg(crate::code::BACKGROUND),
        ]),
        2,
    );
    assert!(styled.contains(":w=3;abcd\x1b\\"));
    assert!(styled.contains("30;43m\x1b]66;s=2:n=3:d=4:v=2:w=2;hi"));
    assert!(styled.contains(";3;36m\x1b]66;s=2:n=3:d=4:v=2:w=3;xyz"));
    assert!(styled.contains("48;5;236m\x1b]66;s=2:n=3:d=4:v=2:w=3;code"));
    let unicode = render(Row::from("café東京e\u{301}🌄"), 2);
    assert!(unicode.contains(":w=3;café\x1b\\"));
    for cluster in ["東", "京", "e\u{301}", "🌄"] {
        assert!(unicode.contains(&format!(":v=2;{cluster}\x1b\\")));
    }
}

#[test]
fn scaled_inline_code() {
    let mut a = reader("# Run `verso`");
    a.settings.caps.sizing = true;
    a.resize(60, 8);
    for color in [true, false] {
        let mut buf = vec![];
        crate::render::heading_with_color(&mut buf, a.page.rows[0].clone(), 1, color).unwrap();
        let output = String::from_utf8(buf).unwrap();
        assert_eq!(output.contains("38;2;212;212;212;48;5;236"), color);
        assert_eq!(output.contains(";36m"), color);
        assert!(output.contains("verso"));
    }
}

#[test]
fn height_only_resize_reuses_text_layout() {
    let mut a = reader(&"text\n\n".repeat(100));
    a.resize(50, 12);
    a.top = a.max();
    let rows = a.page.rows.as_ptr();
    a.resize(50, 20);
    assert_eq!(rows, a.page.rows.as_ptr());
    assert_eq!(a.top, a.max());
}

#[test]
fn reload_invalidates_links_before_next_draw() {
    let mut a = reader("[label](url)");
    a.resize(40, 10);
    a.reload("no links");
    for key in [Tab, BackTab, Right] {
        a.key(key.into());
        assert_eq!(a.selected, None);
    }
    a.resize(40, 10);
    assert!(a.page.links.is_empty());
}

#[test]
fn reload_keeps_active_match_when_another_is_inserted_above() {
    let original = (0..40)
        .map(|n| format!("Part{n:03}\n\n"))
        .collect::<String>();
    let mut a = reader(&original);
    a.resize(40, 6);
    for c in "/Part".chars() {
        a.key(Char(c).into());
    }
    a.key(Enter.into());
    for _ in 0..10 {
        a.key(Char('n').into());
    }
    a.reload(&format!("Part added\n\n{original}"));
    a.resize(40, 6);
    assert_eq!(a.search.current, 11);
    assert_eq!(a.page.rows[a.top + 2].to_string(), "Part010");
}

#[test]
fn reload_tracks_visible_text_after_insertions_and_deletions() {
    let original = (0..100)
        .map(|n| format!("Part{n:03}\n\n"))
        .collect::<String>();
    let mut a = reader(&original);
    a.resize(40, 8);
    a.top = 97; // blank line preceding Part049
    for source in [format!("{}{original}", "intro\n\n".repeat(12)), original] {
        a.reload(&source);
        a.resize(40, 8);
        assert_eq!(a.page.rows[a.top + 1].to_string(), "Part049");
    }
}

#[test]
fn reload_keeps_position_when_passage_matches_overlap() {
    let source = "x".repeat(300);
    let mut a = reader(&source);
    a.resize(20, 13);
    a.top = 1;
    a.reload(&format!("{source}\n\nmore"));
    a.resize(20, 13);
    assert_eq!(a.top, 1);
}

#[test]
fn reload_keeps_position_and_refreshes_search() {
    let source = "match\n\n".repeat(30);
    let mut a = reader(&source);
    a.search.query = "match".into();
    a.search.editing = true;
    a.help = true;
    a.resize(40, 6);
    a.top = a.max();
    let top = a.top;
    a.reload(&(source + "match\n\nmore"));
    a.resize(40, 6);
    assert_eq!(a.top, top);
    assert!(a.top < a.max());
    assert!(a.help && a.search.editing);
    assert_eq!(a.search.hits.len(), 31);
    a.reload("");
    a.resize(40, 6);
    assert_eq!(a.top, 0);
    assert!(a.search.hits.is_empty());
}

#[test]
fn watch_debounces_and_recovers() {
    use std::fs;
    let dir = std::env::temp_dir().join(format!("verso-watch-{}", std::process::id()));
    fs::create_dir(&dir).unwrap();
    let path = dir.join("test.md");
    fs::write(&path, "one").unwrap();
    let mut w = crate::watch::Watch::new(&path).unwrap();
    w.start("one".into());
    assert_eq!(w.check(&path, w.next).unwrap(), None);
    fs::write(&path, "partial").unwrap();
    assert_eq!(w.check(&path, w.next).unwrap(), None);
    let tmp = dir.join("new");
    fs::write(&tmp, "two").unwrap();
    fs::rename(tmp, &path).unwrap();
    assert_eq!(w.check(&path, w.next).unwrap(), None);
    assert_eq!(w.check(&path, w.next).unwrap(), Some("two"));
    fs::remove_file(&path).unwrap();
    assert!(w.check(&path, w.next).is_err());
    fs::write(&path, [0xff]).unwrap();
    assert_eq!(w.check(&path, w.next).unwrap(), None);
    assert!(w.check(&path, w.next).is_err());
    fs::write(&path, "two").unwrap();
    assert_eq!(w.check(&path, w.next).unwrap(), None);
    assert_eq!(w.check(&path, w.next).unwrap(), None);
    assert!(w.settled());
    fs::remove_file(path).unwrap();
    fs::remove_dir(dir).unwrap();
}

#[test]
fn status_bar() {
    fn bar(a: &mut App, width: u16) -> String {
        let mut t = Terminal::new(TestBackend::new(width, 5)).unwrap();
        t.draw(|f| ui::draw(f, a, &mut Default::default())).unwrap();
        let buf = t.backend().buffer();
        if !crossterm::style::Colored::ansi_color_disabled_memoized() {
            for x in 0..width {
                // Ratatui resets the trailing cell of each double-width glyph.
                if x > 0 && unicode_width::UnicodeWidthStr::width(buf[(x - 1, 4)].symbol()) == 2 {
                    continue;
                }
                assert_eq!(buf[(x, 4)].bg, Color::Rgb(30, 30, 46));
                assert_eq!(buf[(x, 4)].fg, Color::Rgb(205, 214, 244));
            }
        }
        (0..width).map(|x| buf[(x, 4)].symbol()).collect()
    }
    let mut a = reader(&format!(
        "Intro\n\n## Quick **start**\n\n### Details\n\n{}",
        "body\n\n".repeat(12)
    ));
    a.name = "README.md".into();
    let first = bar(&mut a, 66);
    assert!(first.starts_with(" README.md  "));
    assert!(!first.contains('›'));
    assert!(first.ends_with(" 0%  │  ? Help "));
    a.top = *a.page.sections.keys().next().unwrap();
    assert!(bar(&mut a, 66).starts_with(" README.md  ›  Quick start "));
    a.top = a.max();
    assert!(bar(&mut a, 50).contains("›  Details"));
    assert!(!bar(&mut a, 30).contains('›'));
    assert!(bar(&mut a, 14).ends_with(" 100% "));
    a.name = "ab界界界界.md".into();
    assert!(bar(&mut a, 13).starts_with(" ab界 …"));
    a.search.editing = true;
    a.search.query = "missing".into();
    let query = bar(&mut a, 50);
    assert!(query.starts_with(" /missing▏"));
    assert!(query.ends_with(" 0/0 "));
    a.search.query = "abcdefghijklmnopqrstuvwxyz東京".into();
    let tail = bar(&mut a, 18);
    assert!(tail.contains("…") && tail.contains("z東 京 ▏"), "{tail}");
    a.stale = true;
    assert!(bar(&mut a, 50).ends_with(" Reload failed · retrying "));
    let mut a = reader("[test](https://a.test)");
    a.resize(46, 4);
    a.key(Tab.into());
    a.stale = true;
    let warning = bar(&mut a, 50);
    assert!(warning.contains("https://a.test") && warning.contains("Reload failed"));
    assert!(bar(&mut a, 18).contains("Reload failed"));
}

#[test]
fn compact_urls() {
    let mut a = reader(
        "[**Read** this](https://example.org/hidden) (https://example.org/a?q=1), <https://rust-lang.org/book>\n\n`https://example.org/code`\n\n~~~\nhttps://example.org/block\n~~~",
    );
    a.resize(80, 20);
    assert!(
        a.page
            .text
            .contains("read this (example.org), rust-lang.org"),
        "{}",
        a.page.text
    );
    assert_eq!(
        a.urls,
        [
            "https://example.org/hidden",
            "https://example.org/a?q=1",
            "https://rust-lang.org/book"
        ]
    );
    assert!(a.page.text.contains("https://example.org/code"));
    assert!(a.page.text.contains("https://example.org/block"));
    a.search.query = "hidden".into();
    a.search.find(&a.page);
    assert!(a.search.hits.is_empty());
}
#[test]
fn link_focus() {
    use ratatui::style::Modifier;
    let mut a = reader(
        "# [repeated label](one)\n\n| A | B |\n|---|---|\n| [repeated label](two) | [three](one) |",
    );
    a.resize(8, 4);
    assert_eq!(a.page.links.len(), 3);
    a.key(Tab.into());
    assert_eq!(a.selected, Some(0));
    assert!(a.page.links[&0].len() > 1);
    for &(r, c) in &a.page.links[&0] {
        assert!(
            a.page.rows[r].spans[c]
                .style
                .add_modifier
                .contains(Modifier::REVERSED)
        );
    }
    a.key(BackTab.into());
    assert_eq!(a.selected, Some(2));
    assert!(a.top > 0);
    a.key(BackTab.into());
    a.resize(60, 20);
    assert_eq!(a.selected, Some(1));
    a.key(Esc.into());
    assert_eq!(a.selected, None);
    a.key(Tab.into());
    a.key(Down.into());
    assert_eq!(a.selected, None);
    a.key(Tab.into());
    a.key(Char('/').into());
    assert_eq!(a.selected, None);
    a.key(Esc.into());
    a.key(Tab.into());
    a.reload("text");
    assert_eq!(a.selected, None);
}
#[test]
fn url_footer() {
    let mut a = reader("[go](https://example.org/path)");
    let mut t = Terminal::new(TestBackend::new(10, 4)).unwrap();
    let mut footer = |a: &mut App| {
        t.draw(|f| ui::draw(f, a, &mut Default::default())).unwrap();
        (0..10)
            .map(|x| t.backend().buffer()[(x, 3)].symbol())
            .collect::<String>()
    };
    footer(&mut a);
    a.key(Tab.into());
    assert_eq!(footer(&mut a), "https://ex");
    a.key(Right.into());
    assert_eq!(footer(&mut a), "ttps://exa");
    a.key(Left.into());
    assert_eq!(footer(&mut a), "https://ex");
}

#[test]
fn background_replies_preserve_keys() {
    for end in ["\x07", "\x1b\\"] {
        let (caps, keys) =
            crate::terminal::parse(&format!("j\x1b]11;rgb:c/80/ffff{end}\x1b[?62;cq"));
        assert_eq!(caps.background, Some([204, 128, 255]));
        assert_eq!(keys, [Char('j'), Char('q')]);
    }
    for bad in ["zz/00/00", "00/00", "0/0/0/0", "00000/0/0"] {
        let (caps, keys) = crate::terminal::parse(&format!("\x1b]11;rgb:{bad}\x07q"));
        assert_eq!(caps.background, None);
        assert_eq!(keys, [Char('q')]);
    }
}

#[test]
fn code_tint_follows_terminal_on_reflow() {
    use crate::code::tint;
    assert_eq!(tint([0; 3]), Color::Rgb(20, 20, 20));
    assert_eq!(tint([255; 3]), Color::Rgb(235, 235, 235));
    let bg = Color::Rgb(48, 48, 63);
    assert_eq!(tint([30, 30, 46]), bg);
    let mut a = reader("# `cmd`\n\nRun `cmd`\n\n```rust\nlet number = 32;\n\n```\n\n    indented");
    a.settings.caps.background = Some([30, 30, 46]);
    a.settings.caps.sizing = true;
    a.resize(60, 20);
    let mut output = vec![];
    crate::render::heading_with_color(&mut output, a.page.rows[0].clone(), 1, true).unwrap();
    assert!(String::from_utf8(output).unwrap().contains("48;2;48;48;63"));
    assert_eq!(
        a.page
            .rows
            .iter()
            .flat_map(|row| &row.spans)
            .filter(|s| s.content == "cmd"
                && s.style.bg == Some(bg)
                && s.style.fg == Some(Color::Reset))
            .count(),
        2
    );
    assert!(
        a.page
            .rows
            .iter()
            .any(|row| row.to_string().trim() == "rust" && row.style.bg == Some(bg))
    );
    for c in "/32".chars() {
        a.key(Char(c).into());
    }
    for width in [60, 10] {
        a.resize(width, 20);
        assert!(a.page.code_rows.len() >= 3);
        for &i in &a.page.code_rows {
            assert_eq!(a.page.rows[i].style.bg, Some(bg));
        }
        assert!(a.page.code_rows.iter().any(|&i| {
            a.search
                .highlight(&a.page, i)
                .spans
                .iter()
                .any(|s| s.style.bg == Some(Color::Yellow))
        }));
    }
}

#[test]
fn table_grid_separates_logical_rows_only() {
    let page = Page::new(
        &parse("| Key | Action |\n|---|---|\n| A | alpha beta |\n| B | next |\n| C | last |"),
        16,
    );
    let rows: Vec<_> = page.rows.iter().map(ToString::to_string).collect();
    assert_eq!(
        rows,
        [
            "┌─────┬────────┐",
            "│ Key │ Action │",
            "├─────┼────────┤",
            "│ A   │ alpha  │",
            "│     │ beta   │",
            "├─────┼────────┤",
            "│ B   │ next   │",
            "├─────┼────────┤",
            "│ C   │ last   │",
            "└─────┴────────┘",
        ]
    );
    for row in &page.rows {
        assert_eq!(row.spans[0].style.fg, Some(Color::Rgb(69, 69, 80)));
    }
    assert_eq!(page.text, "key\naction\na\nalpha beta\nb\nnext\nc\nlast\n");
    assert_eq!(
        page.tables.row_for(page.text.find("next").unwrap()),
        Some(6)
    );
    assert!(page.anchors.is_sorted());
}
