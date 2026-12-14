use crate::{layout::Page, markdown::Row};
use pulldown_cmark::Alignment;
use ratatui::prelude::{Color, Span, Style, Stylize};
use std::collections::{BTreeMap, HashMap};
use unicode_segmentation::UnicodeSegmentation;
use unicode_width::UnicodeWidthStr;

// Search text follows cells, while the screen interleaves their wrapped lines.
#[derive(Default)]
pub struct Index {
    pub spans: HashMap<usize, HashMap<usize, usize>>,
    ranges: BTreeMap<usize, (usize, usize)>,
}
impl Index {
    pub fn row_for(&self, hit: usize) -> Option<usize> {
        let (_, &(end, row)) = self.ranges.range(..=hit).next_back()?;
        (hit < end).then_some(row)
    }
}

#[derive(Default)]
struct Line {
    row: Row,
    starts: HashMap<usize, usize>,
}
impl Line {
    fn add(&mut self, mut other: Line) {
        let base = self.row.spans.len();
        self.starts
            .extend(other.starts.drain().map(|(i, pos)| (i + base, pos)));
        self.row.spans.append(&mut other.row.spans)
    }
    fn space(&mut self, n: usize) {
        if n > 0 {
            self.row.push_span(" ".repeat(n))
        }
    }
    fn border(&mut self, s: String) {
        self.row.push_span(s.dim())
    }
    fn emit(self, p: &mut Page, anchor: (usize, usize, usize), offset: usize) {
        let i = p.rows.len();
        for (&index, &start) in &self.starts {
            let span = &self.row.spans[index];
            let end = start
                + span
                    .content
                    .chars()
                    .flat_map(char::to_lowercase)
                    .map(char::len_utf8)
                    .sum::<usize>();
            p.tables.ranges.insert(start, (end, i));
        }
        p.tables.spans.insert(i, self.starts);
        p.offsets.push(offset);
        p.anchors.push(anchor);
        p.rows.push(self.row);
    }
}

fn widths(rows: &[Vec<Row>], width: usize) -> Option<Vec<usize>> {
    let mut sizes = vec![1; rows[0].len()];
    for row in rows {
        for (size, cell) in sizes.iter_mut().zip(row) {
            *size = (*size).max(cell.width())
        }
    }
    let budget = width.checked_sub(3 * sizes.len() + 1)?;
    if sizes.iter().map(|s| (*s).min(6)).sum::<usize>() > budget {
        return None;
    }
    // Cap very long cells before distributing the available space.
    for size in &mut sizes {
        *size = (*size).min(budget)
    }
    let total: usize = sizes.iter().sum();
    for _ in budget..total {
        let largest = sizes.iter_mut().max().unwrap();
        *largest -= 1;
    }
    Some(sizes)
}

fn rule(sizes: &[usize], left: char, middle: char, right: char) -> Line {
    let mut line = Line::default();
    let body = sizes
        .iter()
        .map(|w| "─".repeat(w + 2))
        .collect::<Vec<_>>()
        .join(&middle.to_string());
    line.border(format!("{left}{body}{right}"));
    line
}

fn wrap(text: &mut String, cell: &Row, width: usize, style: Style) -> Vec<Line> {
    let mut lines = vec![];
    let mut line = Line::default();
    let mut used = 0;
    for span in &cell.spans {
        let mut buf = String::new();
        let mut start = text.len();
        let flush = |line: &mut Line, buf: &mut String, start| {
            if !buf.is_empty() {
                line.starts.insert(line.row.spans.len(), start);
                line.row
                    .push_span(Span::styled(std::mem::take(buf), style.patch(span.style)));
            }
        };
        for word in span.content.split_inclusive(char::is_whitespace) {
            let word_width = word.trim_end().width();
            let mut break_before = used > 0
                && word_width <= width
                && used + word_width > width
                && !word.trim().is_empty();
            for g in word.graphemes(true) {
                let n = g.width();
                if used == width && g == " " {
                    flush(&mut line, &mut buf, start);
                    text.push(' ');
                    start = text.len();
                    continue;
                }
                if break_before || (used > 0 && used + n > width) {
                    flush(&mut line, &mut buf, start);
                    lines.push(std::mem::take(&mut line));
                    used = 0;
                    start = text.len();
                }
                break_before = false;
                buf.push_str(g);
                used += n;
                text.push_str(&g.to_lowercase());
            }
        }
        flush(&mut line, &mut buf, start);
    }
    lines.push(line);
    text.push('\n');
    lines
}

fn stacked(p: &mut Page, id: usize, rows: &[Vec<Row>], width: usize) {
    for (r, row) in rows.iter().enumerate() {
        if r > 1 {
            Line::default().emit(p, (id, r, 0), p.text.len());
        }
        let mut n = 1;
        for (j, cell) in row.iter().enumerate() {
            let offset = p.text.len();
            let label = &rows[0][j];
            let lines = if r == 0 {
                if rows.len() > 1 {
                    continue;
                }
                wrap(&mut p.text, label, width, Style::default().bold())
            } else {
                let indent = label.width() + 2;
                let mut labels = wrap(&mut p.text, label, width, Style::default().bold());
                let fits = indent + 2 <= width;
                let pad = if fits { indent } else { 0 };
                let values = wrap(&mut p.text, cell, width - pad, Style::default());
                if fits {
                    let last = labels.last_mut().unwrap();
                    last.row.push_span(": ");
                } else if labels.last().unwrap().row.width() < width {
                    labels.last_mut().unwrap().row.push_span(":")
                }
                for (i, value) in values.into_iter().enumerate() {
                    if fits && i == 0 {
                        labels.last_mut().unwrap().add(value)
                    } else {
                        let mut line = Line::default();
                        line.space(pad);
                        line.add(value);
                        labels.push(line)
                    }
                }
                labels
            };
            for line in lines {
                line.emit(p, (id, r, n), offset);
                n += 1
            }
        }
    }
}

pub fn render(p: &mut Page, id: usize, align: &[Alignment], rows: &[Vec<Row>], width: usize) {
    let Some(sizes) = widths(rows, width) else {
        return stacked(p, id, rows, width);
    };
    rule(&sizes, '╭', '┬', '╮').emit(p, (id, 0, 0), p.text.len());
    for (r, row) in rows.iter().enumerate() {
        let offset = p.text.len();
        let style = if r == 0 {
            Style::default().bold().fg(Color::Cyan)
        } else {
            Style::default()
        };
        let cells: Vec<_> = row
            .iter()
            .zip(&sizes)
            .map(|(cell, &w)| wrap(&mut p.text, cell, w, style))
            .collect();
        let height = cells.iter().map(Vec::len).max().unwrap_or(1);
        let mut lines: Vec<_> = (0..height).map(|_| Line::default()).collect();
        for (j, cell) in cells.into_iter().enumerate() {
            let mut parts = cell.into_iter();
            for line in &mut lines {
                let part = parts.next().unwrap_or_default();
                let slack = sizes[j].saturating_sub(part.row.width());
                let left = match align[j] {
                    Alignment::Right => slack,
                    Alignment::Center => slack / 2,
                    _ => 0,
                };
                line.border("│".into());
                line.space(left + 1);
                line.add(part);
                line.space(slack - left + 1);
            }
        }
        for (n, mut line) in lines.into_iter().enumerate() {
            line.border("│".into());
            line.emit(p, (id, r, n + 1), offset)
        }
        if r == 0 && rows.len() > 1 {
            rule(&sizes, '├', '┼', '┤').emit(p, (id, 0, height + 1), p.text.len())
        }
    }
    rule(&sizes, '╰', '┴', '╯').emit(p, (id, rows.len(), 0), p.text.len())
}
