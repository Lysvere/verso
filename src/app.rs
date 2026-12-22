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
    pub reloaded: bool,
    pub has_block_images: bool,
}
impl App {
    pub fn reload(&mut self, source: &str) {
        self.reloaded = true;
        self.select(None);
        // A collapsed pane may keep receiving keys before the next layout.
        self.page.links.clear();
        self.settings.failed.clear();
        (self.blocks, self.urls) = crate::markdown::document(source);
        self.has_block_images = self.blocks.iter().any(|b| matches!(b, Block::Image(..)));
        self.width = 0;
    }

    pub fn max(&self) -> usize {
        self.page.rows.len().saturating_sub(self.height)
    }
    // Capture a short, wrap-independent sample and the active hit within it.
    fn context(&self) -> Option<(String, Option<usize>)> {
        let start = *self.page.offsets.get(self.top)?;
        let end = self
            .page
            .offsets
            .get(self.top + self.height)
            .copied()
            .unwrap_or(self.page.text.len());
        let text: String = self.page.text[start..end].chars().take(256).collect();
        let hit = self
            .search
            .hits
            .get(self.search.current)
            .and_then(|hit| hit.checked_sub(start))
            .filter(|&offset| offset < text.len());
        (!text.trim().is_empty()).then_some((text, hit))
    }
    pub fn resize(&mut self, w: usize, h: usize) {
        let changed = self.height != h;
        let reflow = changed
            && ((self.settings.caps.graphics && self.has_block_images)
                || (self.settings.caps.sizing && (self.height < 2) != (h < 2)));
        self.height = h;
        if reflow || self.width != w {
            let anchor = self.page.anchors.get(self.top).copied().unwrap_or_default();
            let context = if self.reloaded { self.context() } else { None };
            self.reloaded = false;
            // Release the old rows and search index before allocating the new ones.
            self.page = Page::default();
            let page = Page::build(&self.blocks, w, h, &self.settings);
            self.top = page
                .anchors
                .partition_point(|a| *a <= anchor)
                .saturating_sub(1);
            self.search.find(&page);
            if let Some((context, hit)) = context {
                // Repeated passages are ambiguous: keep the logical anchor instead.
                if let Some(pos) = page.text.find(&context)
                    && page.text.rfind(&context) == Some(pos)
                {
                    if page.offsets.get(self.top) != Some(&pos) {
                        self.top = page
                            .offsets
                            .partition_point(|&offset| offset <= pos)
                            .saturating_sub(1);
                    }
                    if let Some(offset) = hit
                        && let Ok(index) = self.search.hits.binary_search(&(pos + offset))
                    {
                        self.search.current = index;
                    }
                }
            }
            if self.top > 0 && page.headings.contains_key(&(self.top - 1)) {
                self.top -= 1;
            }
            self.page = page;
            let selected = self.selected.take();
            self.select(selected);
            self.width = w;
        } else if changed && let Some(id) = self.selected {
            let offset = self.url_offset;
            self.select(Some(id));
            self.url_offset = offset;
        }
        self.top = self.top.min(self.max());
    }
    fn select(&mut self, id: Option<usize>) {
        use ratatui::style::Modifier;
        let id = id.filter(|i| *i < self.urls.len() && self.page.links.contains_key(i));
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
                    let Some(url) = self.selected.and_then(|i| self.urls.get(i)) else {
                        self.select(None);
                        return false;
                    };
                    let n = url.graphemes(true).count();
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
