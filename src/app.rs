use crate::{layout::Page, markdown::Block, search::Search};
use crossterm::event::{KeyCode::*, KeyEvent, KeyModifiers};
#[derive(Default)]
pub struct App {
    pub urls: Vec<String>,
    pub selected: Option<usize>,
    pub url_offset: usize,
    pub settings: crate::images::Settings,
    pub blocks: Vec<Block>,
    pub page: Page,
    pub search: Search,
    pub top: usize,
    pub height: usize,
    pub width: usize,
    pub stale: bool,
    pub help: bool,
    pub name: String,
}
impl App {
    pub fn reload(&mut self, source: &str) {
        self.select(None);
        (self.blocks, self.urls) = crate::markdown::document(source);
        self.width = 0;
    }

    pub fn max(&self) -> usize {
        self.page.rows.len().saturating_sub(self.height)
    }
    pub fn resize(&mut self, w: usize, h: usize) {
        let changed = self.height != h;
        self.height = h;
        if changed || self.width != w {
            let anchor = self.page.anchors.get(self.top).copied().unwrap_or_default();
            let page = Page::build(&self.blocks, w, h, &self.settings);
            self.top = page
                .anchors
                .partition_point(|a| *a <= anchor)
                .saturating_sub(1);
            if self.top > 0 && page.headings.contains_key(&(self.top - 1)) {
                self.top -= 1;
            }
            self.page = page;
            let selected = self.selected.take();
            self.select(selected);
            self.width = w;
            self.search.find(&self.page);
        }
        self.top = self.top.min(self.max());
    }
    fn select(&mut self, id: Option<usize>) {
        use ratatui::style::Modifier;
        for (key, on) in [(self.selected, false), (id, true)] {
            if let Some(parts) = key.and_then(|k| self.page.links.get(&k)) {
                for &(r, c) in parts {
                    self.page.rows[r].spans[c]
                        .style
                        .add_modifier
                        .set(Modifier::REVERSED, on);
                }
            }
        }
        if let Some(parts) = id.and_then(|k| self.page.links.get(&k)) {
            let row = parts[0].0;
            if row >= self.top + self.height || parts.last().unwrap().0 < self.top {
                self.top = row.saturating_sub(self.height / 3).min(self.max());
            }
        }
        self.selected = id;
        self.url_offset = 0;
    }
    fn cycle(&mut self, back: bool) {
        let links = &self.page.links;
        let target = if back {
            links
                .iter()
                .rev()
                .find(|&(&i, parts)| {
                    self.selected
                        .map_or(parts[0].0 < self.top + self.height, |current| i < current)
                })
                .or_else(|| links.last_key_value())
        } else {
            links
                .iter()
                .find(|&(&i, parts)| {
                    self.selected
                        .map_or(parts.last().unwrap().0 >= self.top, |current| i > current)
                })
                .or_else(|| links.first_key_value())
        };
        if let Some((&id, _)) = target {
            self.select(Some(id));
        }
    }
    fn jump(&mut self) {
        if let Some(hit) = self.search.hits.get(self.search.current) {
            let i = self.page.tables.row_for(*hit).unwrap_or_else(|| {
                self.page
                    .offsets
                    .partition_point(|a| a <= hit)
                    .saturating_sub(1)
            });
            self.top = i.saturating_sub(self.height / 3).min(self.max())
        }
    }
    pub fn key(&mut self, k: KeyEvent) -> bool {
        if k.code == Char('c') && k.modifiers.contains(KeyModifiers::CONTROL) {
            return true;
        }
        if k.modifiers.contains(KeyModifiers::CONTROL) {
            if !self.search.editing && !self.help {
                if matches!(k.code, Char('u' | 'd')) {
                    self.select(None)
                }
                let half = (self.height / 2).max(1);
                match k.code {
                    Char('u') => self.top = self.top.saturating_sub(half),
                    Char('d') => self.top = (self.top + half).min(self.max()),
                    _ => {}
                }
            }
            return false;
        }
        if !self.search.editing && !self.help {
            match k.code {
                Tab | BackTab => {
                    self.cycle(k.code == BackTab || k.modifiers.contains(KeyModifiers::SHIFT));
                    return false;
                }
                Left | Right if self.selected.is_some() => {
                    use unicode_segmentation::UnicodeSegmentation;
                    let n = self.urls[self.selected.unwrap()].graphemes(true).count();
                    self.url_offset = if k.code == Left {
                        self.url_offset.saturating_sub(1)
                    } else {
                        (self.url_offset + 1).min(n.saturating_sub(1))
                    };
                    return false;
                }
                Esc if self.selected.is_some() => {
                    self.select(None);
                    return false;
                }
                _ => self.select(None),
            }
        }
        let s = &mut self.search;
        if s.editing {
            match k.code {
                Esc => *s = Search::default(),
                Enter => {
                    s.editing = false;
                    self.jump()
                }
                Backspace => {
                    s.query.pop();
                }
                Char(c) if !c.is_control() => s.query.push(c),
                _ => {}
            }
            if self.search.editing {
                self.search.current = 0;
                self.search.find(&self.page)
            }
            return false;
        }
        if self.help {
            self.help = false;
            return k.code == Char('q');
        }
        let n = s.hits.len();
        match k.code {
            Char('q') => return true,
            Char('?') => self.help = true,
            Char('/') => {
                *s = Search {
                    editing: true,
                    ..Default::default()
                }
            }
            Esc => *s = Search::default(),
            Char('n' | 'N') if n > 0 => {
                s.current = (s.current + if k.code == Char('n') { 1 } else { n - 1 }) % n;
                self.jump()
            }
            Home | Char('g') => self.top = 0,
            End | Char('G') => self.top = self.max(),
            Up | Char('k') => self.top = self.top.saturating_sub(1),
            Down | Char('j') => self.top = (self.top + 1).min(self.max()),
            PageUp | Char('b') => self.top = self.top.saturating_sub(self.height),
            PageDown | Char(' ') => self.top = (self.top + self.height).min(self.max()),
            _ => {}
        }
        false
    }
}
