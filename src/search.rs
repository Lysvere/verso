use crate::{layout::Page, markdown::Row};
use ratatui::prelude::*;
#[derive(Default)]
pub struct Search {
    pub editing: bool,
    pub query: String,
    pub hits: Vec<usize>,
    pub current: usize,
    pub(crate) len: usize,
}
impl Search {
    pub fn find(&mut self, page: &Page) {
        let q = self.query.to_lowercase();
        self.len = q.len();
        self.hits.clear();
        if !q.is_empty() {
            self.hits
                .extend(page.text.match_indices(&q).map(|(i, _)| i))
        }
        self.current = self.current.min(self.hits.len().saturating_sub(1));
    }
    pub fn highlight(&self, page: &Page, i: usize) -> Row {
        let l = &page.rows[i];
        let table = page.tables.spans.get(&i);
        let mut pos = page.offsets[i];
        let mut k = self.hits.partition_point(|h| h + self.len <= pos);
        if k == self.hits.len()
            || (table.is_none()
                && self.hits[k] >= page.offsets.get(i + 1).copied().unwrap_or(page.text.len()))
        {
            return l.clone();
        }
        let mut row = Row::default().style(l.style);
        row.alignment = l.alignment;
        let mut inline = page
            .pictures
            .get(&i)
            .into_iter()
            .flatten()
            .filter_map(|p| p.inline)
            .peekable();
        for (index, s) in l.spans.iter().enumerate() {
            if let Some(mapping) = table {
                let Some(start) = mapping.get(&index) else {
                    row.push_span(s.clone());
                    continue;
                };
                pos = *start;
                k = self.hits.partition_point(|h| h + self.len <= pos);
            }
            if page.code_rows.contains(&i) && (index == 0 || index + 1 == l.spans.len()) {
                row.push_span(s.clone());
                continue;
            }
            while self.hits.get(k).is_some_and(|h| *h + self.len <= pos) {
                k += 1
            }
            if let Some((_, len)) = inline.next_if(|(n, _)| *n == index) {
                let mut span = s.clone();
                if len > 0 && self.hits.get(k).is_some_and(|h| *h < pos + len) {
                    span.style = span.style.bg(if k == self.current {
                        Color::Yellow
                    } else {
                        Color::Cyan
                    });
                }
                row.push_span(span);
                pos += len;
                while self.hits.get(k).is_some_and(|h| *h + self.len <= pos) {
                    k += 1
                }
                continue;
            }
            for c in s.content.chars() {
                if self.hits.get(k).is_some_and(|h| h + self.len <= pos) {
                    k += 1
                }
                let mut style = s.style;
                if self.hits.get(k).is_some_and(|h| *h <= pos) {
                    style = style
                        .black()
                        .bg(if k == self.current {
                            Color::Yellow
                        } else {
                            Color::Cyan
                        })
                        .not_reversed()
                }
                row.push_span(Span::styled(c.to_string(), style));
                pos += c.to_lowercase().map(char::len_utf8).sum::<usize>();
            }
        }
        row
    }
}
