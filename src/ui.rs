use crate::app::App;
use ratatui::prelude::*;
use unicode_segmentation::UnicodeSegmentation;
use unicode_width::UnicodeWidthStr;
pub fn draw(f: &mut Frame, a: &mut App, renderer: &mut crate::render::Renderer) {
    let r = f.area();
    if r.height < 2 || r.width < 2 {
        f.render_widget("…", r);
        return;
    }
    let w = r
        .width
        .saturating_sub(if r.width >= 24 { 4 } else { 0 })
        .min(90);
    let x = (r.width - w) / 2;
    let y = u16::from(r.height > 8);
    let h = r.height - y - 1;
    a.resize(w.into(), h.into());
    if a.help {
        let help = [
            "Shortcuts",
            "j/k  ↓/↑     Scroll",
            "Ctrl+D/U     Half page down/up",
            "Space/b      Page down/up",
            "g/G          Top/end",
            "/            Search",
            "n/N          Next/previous",
            "Tab/Shift+Tab Next/previous link",
            "←/→          Scroll URL",
            "Esc          Clear or close",
            "q            Quit",
        ];
        for (i, l) in help.iter().take(h.into()).enumerate() {
            f.render_widget(l.cyan(), Rect::new(x, y + i as u16, w, 1))
        }
    } else if a.page.rows.is_empty() {
        f.render_widget("Empty document".dim(), Rect::new(x, y, w, 1))
    } else {
        renderer.visible = true;
        renderer.origin = (x + 1, y + 1);
        for i in a.top..(a.top + a.height).min(a.page.rows.len()) {
            if a.page.headings.contains_key(&i) && i + 1 < a.top + a.height {
                continue;
            }
            let source = if i == a.top && i > 0 && a.page.headings.contains_key(&(i - 1)) {
                i - 1
            } else {
                i
            };
            a.page.color_code(&mut a.blocks, source);
            f.render_widget(
                a.search.highlight(&a.page, source),
                Rect::new(x, y + (i - a.top) as u16, w, 1),
            )
        }
    }
    status_bar(f, a, Rect::new(r.x, r.bottom() - 1, r.width, 1));
}

fn status_bar(f: &mut Frame, a: &App, area: Rect) {
    let width = usize::from(area.width);
    let style = if crossterm::style::Colored::ansi_color_disabled_memoized() {
        Style::default()
    } else {
        Style::default()
            .fg(Color::Rgb(205, 214, 244))
            .bg(Color::Rgb(30, 30, 46))
    };
    f.buffer_mut().set_style(area, style);
    let url = a.selected.and_then(|id| a.urls.get(id));
    let s = &a.search;
    let searching = s.editing || !s.query.is_empty();
    let mut right = if a.stale {
        match width {
            0..=12 => "! Reload",
            13..=27 => "Reload failed",
            _ => "Reload failed · retrying",
        }
        .to_owned()
    } else if url.is_some() {
        String::new()
    } else if searching {
        let current = if s.hits.is_empty() { 0 } else { s.current + 1 };
        format!("{current}/{}", s.hits.len())
    } else {
        let pct = if a.max() == 0 {
            100
        } else {
            a.top * 100 / a.max()
        };
        let mut progress = format!("{pct}%");
        let hint = "  │  ? Help";
        if width >= progress.len() + hint.width() + 4 {
            progress.push_str(hint);
        }
        progress
    };
    if !right.is_empty() && right.width() < width {
        right.push(' ');
    }
    let split = width.saturating_sub(right.width());
    f.render_widget(
        right,
        Rect::new(area.x + split as u16, area.y, area.width - split as u16, 1),
    );
    if let Some(url) = url {
        let start = url
            .grapheme_indices(true)
            .nth(a.url_offset)
            .map_or(0, |(i, _)| i);
        let space = split.saturating_sub(usize::from(a.stale));
        f.render_widget(&url[start..], Rect::new(area.x, area.y, space as u16, 1));
        return;
    }
    if split < 3 {
        return;
    }
    let available = split - 2;
    let mut left = if searching {
        format!("/{}{}", s.query, if s.editing { "▏" } else { "" })
    } else {
        a.name.clone()
    };
    if !searching
        && !left.is_empty()
        && available >= left.width() + 7
        && let Some((_, title)) = a.page.sections.range(..=a.top).next_back()
    {
        left.push_str("  ›  ");
        left.push_str(title);
    }
    if s.editing && left.width() > available {
        let prefix = match available {
            1 => "",
            2 => "/",
            _ => "/…",
        };
        let mut remaining = available - prefix.width() - 1;
        let mut start = s.query.len();
        for (index, cluster) in s.query.grapheme_indices(true).rev() {
            let Some(rest) = remaining.checked_sub(cluster.width()) else {
                break;
            };
            remaining = rest;
            start = index;
        }
        left = format!("{prefix}{}▏", &s.query[start..]);
    } else if left.width() > available {
        let mut remaining = available - 1;
        for (index, cluster) in left.grapheme_indices(true) {
            if cluster.width() > remaining {
                left.truncate(index);
                break;
            }
            remaining -= cluster.width();
        }
        left.push('…');
    }
    f.render_widget(left, Rect::new(area.x + 1, area.y, available as u16, 1));
}
