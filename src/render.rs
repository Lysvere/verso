use crate::{
    app::App,
    images::{Cache, delete},
    markdown::Row,
};
use ratatui::style::{Color, Modifier};
use std::io::{self, Write};
#[derive(Default)]
pub struct Renderer {
    cache: Cache,
    placed: Vec<u32>,
    old: Vec<(u16, u16, u16)>,
    pub origin: (u16, u16),
    pub visible: bool,
}
pub fn heading(out: &mut impl Write, row: Row, level: u8) -> io::Result<()> {
    let scale = if level == 1 { "s=2" } else { "s=2:n=3:d=4:v=2" };
    for s in row.spans {
        if s.content.is_empty() {
            continue;
        }
        let bg = match s.style.bg {
            Some(Color::Yellow) => ";30;43",
            Some(Color::Cyan) => ";30;46",
            _ => "",
        };
        let italic = if s.style.add_modifier.contains(Modifier::ITALIC) {
            ";3"
        } else {
            ""
        };
        let rev = if s.style.add_modifier.contains(Modifier::REVERSED) {
            ";7"
        } else {
            ""
        };
        write!(
            out,
            "\x1b[0;1;36{italic}{rev}{bg}m\x1b]66;{scale};{}\x1b\\",
            s.content
        )?
    }
    write!(out, "\x1b[0m")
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
