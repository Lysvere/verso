use crate::{
    app::App,
    images::{Cache, delete},
    markdown::Row,
};
use ratatui::style::{Color, Modifier};
use std::io::{self, Write};
use unicode_segmentation::UnicodeSegmentation;
use unicode_width::UnicodeWidthStr;
#[derive(Default)]
pub struct Renderer {
    cache: Cache,
    placed: Vec<u32>,
    old: Vec<(u16, u16, u16)>,
    pub origin: (u16, u16),
    pub visible: bool,
}
pub fn heading(out: &mut impl Write, row: Row, level: u8) -> io::Result<()> {
    heading_with_color(
        out,
        row,
        level,
        !crossterm::style::Colored::ansi_color_disabled_memoized(),
    )
}
pub(crate) fn heading_with_color(
    out: &mut impl Write,
    row: Row,
    level: u8,
    color: bool,
) -> io::Result<()> {
    let mut spans = row.spans.into_iter().peekable();
    while let Some(mut s) = spans.next() {
        if s.content.is_empty() {
            continue;
        }
        let rgb;
        let colors = match (color, s.style.bg) {
            (false, _) => "",
            (true, Some(Color::Yellow)) => ";30;43",
            (true, Some(Color::Cyan)) => ";30;46",
            (true, Some(Color::Rgb(r, g, b))) => {
                rgb = format!(";39;48;2;{r};{g};{b}");
                &rgb
            }
            (true, Some(crate::code::BACKGROUND)) => ";38;2;212;212;212;48;5;236",
            _ => ";36",
        };
        let italic = if s.style.add_modifier.contains(Modifier::ITALIC) {
            ";3"
        } else {
            ""
        };
        let reverse = if s.style.add_modifier.contains(Modifier::REVERSED) {
            ";7"
        } else {
            ""
        };
        write!(out, "\x1b[0;1{italic}{colors}{reverse}m")?;
        if level == 1 {
            write!(out, "\x1b]66;s=2;{}\x1b\\", s.content)?;
        } else {
            // Search highlighting can split a run into one span per character.
            while let Some(next) = spans.next_if(|next| next.style == s.style) {
                s.content.to_mut().push_str(&next.content);
            }
            subheading(out, &s.content)?;
        }
    }
    write!(out, "\x1b[0m")
}
fn subheading(out: &mut impl Write, text: &str) -> io::Result<()> {
    const PREFIX: &str = "\x1b]66;s=2:n=3:d=4:v=2";
    let mut glyphs = text.grapheme_indices(true).peekable();
    while let Some(&(start, glyph)) = glyphs.peek() {
        let mut count = 0;
        while count < 4
            && glyphs
                .next_if(|&(_, g)| g.chars().count() == 1 && g.width() == 1)
                .is_some()
        {
            count += 1;
        }
        if count == 0 {
            glyphs.next();
            write!(out, "{PREFIX};{glyph}\x1b\\")?;
        } else {
            // Kitty scales w by two. Four 1.5× glyphs fit in six cells.
            let end = glyphs.peek().map_or(text.len(), |&(i, _)| i);
            let width = count.min(3);
            write!(out, "{PREFIX}:w={width};{}\x1b\\", &text[start..end])?;
        }
    }
    Ok(())
}
impl Renderer {
    pub fn clear(&mut self, out: &mut impl Write) -> io::Result<()> {
        self.visible = false;
        for id in self.placed.drain(..) {
            delete(out, id, false)?
        }
        for (x, y, w) in self.old.drain(..) {
            write!(out, "\x1b[{y};{x}H\x1b[{w}X")?
        }
        Ok(())
    }
    pub fn paint(&mut self, out: &mut impl Write, a: &mut App) -> io::Result<bool> {
        if !self.visible {
            return Ok(false);
        }
        let (x, y) = self.origin;
        let bottom = a.top + a.height;
        for i in a.top..bottom.saturating_sub(1) {
            if let Some(&level) = a.page.headings.get(&i) {
                let row = y + (i - a.top) as u16;
                self.old.push((x, row, a.width as u16));
                write!(out, "\x1b[{row};{x}H")?;
                heading(out, a.search.highlight(&a.page, i), level)?;
            }
        }
        if let Some((_, ch)) = a.settings.caps.cell {
            for (&i, placements) in a.page.pictures.range(..bottom).rev() {
                if i + placements[0].picture.rows <= a.top {
                    break;
                }
                for placement in placements {
                    let p = &placement.picture;

                    let Some(id) = self.cache.load(out, &a.settings.root, p)? else {
                        a.settings.failed.insert(p.path.clone());
                        a.width = 0;
                        return Ok(true);
                    };
                    let row = y + i.saturating_sub(a.top) as u16;
                    let col = x + placement.column as u16;
                    let crop = a.top.saturating_sub(i) as u32 * ch;
                    let h = p.height.min((bottom - i) as u32 * ch) - crop;
                    write!(
                        out,
                        "\x1b[{row};{col}H\x1b_Ga=p,i={id},q=2,C=1,y={crop},w={},h={h};\x1b\\",
                        p.width
                    )?;
                    self.placed.push(id)
                }
            }
        }
        Ok(false)
    }
}
