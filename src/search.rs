use crate::{layout::Page, markdown::Row};
use ratatui::prelude::*;
use unicode_segmentation::UnicodeSegmentation;

// Keep byte offsets independent of word, span and grapheme boundaries.
pub(crate) fn fold(text: &str) -> impl Iterator<Item = char> + '_ {
    text.chars()
        .flat_map(char::to_lowercase)
        .map(|c| if c == 'ς' { 'σ' } else { c })
}

pub(crate) fn folded_len(text: &str) -> usize {
    fold(text).map(char::len_utf8).sum()
}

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
        let q = fold(&self.query).collect::<String>();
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
            let mut run = String::new();
            let mut style = s.style;
            for g in s.content.graphemes(true) {
                while self.hits.get(k).is_some_and(|h| h + self.len <= pos) {
                    k += 1;
                }
                pos += folded_len(g);
                let next = if self.hits.get(k).is_some_and(|h| *h < pos) {
                    let active = self.current >= k && self.hits[self.current] < pos;
                    s.style
                        .black()
                        .bg(if active { Color::Yellow } else { Color::Cyan })
                        .not_reversed()
                } else {
                    s.style
                };
                if next != style && !run.is_empty() {
                    row.push_span(Span::styled(std::mem::take(&mut run), style));
                }
                style = next;
                run.push_str(g);
            }
            if !run.is_empty() {
                row.push_span(Span::styled(run, style));
            }
        }
        row
    }
}
