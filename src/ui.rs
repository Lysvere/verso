use crate::app::App;
use ratatui::prelude::*;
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
            f.render_widget(
                a.search.highlight(&a.page, source),
                Rect::new(x, y + (i - a.top) as u16, w, 1),
            )
        }
    }
    let s = &a.search;
    let pct = if a.max() == 0 {
        100
    } else {
        a.top * 100 / a.max()
    };
    let (left, right) = if s.editing || !s.query.is_empty() {
        (
            format!("/{}{}", s.query, if s.editing { "▏" } else { "" }),
            format!(
                " {}/{} ",
                if s.hits.is_empty() { 0 } else { s.current + 1 },
                s.hits.len()
            ),
        )
    } else {
        (a.name.clone(), format!(" {pct}%  ? help "))
    };
    let right = if a.stale {
        " Reload failed · retrying ".to_owned()
    } else {
        right
    };
    let right = Line::from(right).dim();
    let split = r.width.saturating_sub(right.width() as u16);
    f.render_widget(left.dim(), Rect::new(0, r.height - 1, split, 1));
    f.render_widget(right, Rect::new(split, r.height - 1, r.width - split, 1))
}
