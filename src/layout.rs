use crate::markdown::*;
use ratatui::prelude::*;
use unicode_segmentation::UnicodeSegmentation;
use unicode_width::UnicodeWidthStr;
pub struct Placement {
    pub picture: crate::images::Picture,
    pub column: usize,
    // Inline placements map a span of screen cells to the alt text's byte length.
    pub inline: Option<(usize, usize)>,
}
#[derive(Default)]
pub struct Page {
    pub code_rows: std::collections::HashSet<usize>,
    pub headings: std::collections::HashMap<usize, u8>,
    pub pictures: std::collections::BTreeMap<usize, Vec<Placement>>,
    pub rows: Vec<Row>,
    pub offsets: Vec<usize>,
    pub text: String,
    pub anchors: Vec<(usize, usize)>,
}
impl Page {
    #[cfg(test)]
    pub fn new(blocks: &[Block], width: usize) -> Self {
        Self::build(blocks, width, 24, &Default::default())
    }
    pub fn build(
        blocks: &[Block],
        width: usize,
        height: usize,
        settings: &crate::images::Settings,
    ) -> Self {
        let mut p = Self::default();
        for (id, b) in blocks.iter().enumerate() {
            let start = p.rows.len();
            match b {
                Block::Heading(level, l)
                    if settings.caps.sizing && width >= 40 && height >= 2 && *level <= 2 =>
                {
                    p.wrap(l, width / 2);
                    let lines = p.rows.split_off(start);
                    let offsets = p.offsets.split_off(start);
                    for (n, (mut line, off)) in
                        lines.into_iter().zip(offsets.iter().copied()).enumerate()
                    {
                        for s in &mut line.spans {
                            s.style = s.style.not_underlined()
                        }
                        p.headings.insert(p.rows.len(), *level);
                        p.rows.extend([line, Row::default()]);
                        p.offsets
                            .extend([off, offsets.get(n + 1).copied().unwrap_or(p.text.len() - 1)]);
                    }
                }
                Block::Heading(level, l) if settings.caps.sizing && *level >= 3 => {
                    let mut l = l.clone();
                    for span in &mut l.spans {
                        span.style = span.style.not_italic();
                        if *level >= 4 {
                            span.style.fg = None
                        }
                    }
                    p.wrap(&l, width)
                }
                Block::Heading(_, l) => p.wrap(l, width),
                Block::Image(src, alt) => {
                    if let Some(pic) = settings.picture(src, width, height) {
                        for _ in 0..pic.rows {
                            p.wrap(&Row::default(), width)
                        }
                        p.pictures.insert(
                            start,
                            vec![Placement {
                                column: (width - pic.cols) / 2,
                                picture: pic,
                                inline: None,
                            }],
                        );
                        if !alt.is_empty() {
                            let n = p.rows.len();
                            p.wrap(&Row::from(alt.clone().dim()), width);
                            for l in &mut p.rows[n..] {
                                l.alignment = Some(Alignment::Center)
                            }
                        }
                    } else {
                        p.wrap(&Row::from(format!("[image] {alt}").dim()), width)
                    }
                }
                Block::Mixed(line, images) => p.wrap_inline(line, width, images, settings),
                Block::Code { language, lines } => {
                    let pad = if width >= 6 { 2 } else { 0 };
                    let style = Style::default().bg(Color::Indexed(236)).fg(Color::Gray);
                    if let Some(language) = language {
                        // Reserve a blank searchable line so labels never count as matches.
                        p.offsets.push(p.text.len());
                        p.text.push('\n');
                        let mut remaining = width - 2 * pad;
                        let label: String = language
                            .graphemes(true)
                            .take_while(|g| {
                                if g.width() > remaining {
                                    return false;
                                }
                                remaining -= g.width();
                                true
                            })
                            .collect();
                        p.rows.push(
                            Row::from(format!(
                                "{}{}{}",
                                " ".repeat(pad + remaining),
                                label,
                                " ".repeat(pad)
                            ))
                            .style(style.dim()),
                        );
                    }
                    for line in lines {
                        let first = p.rows.len();
                        p.wrap(line, width - 2 * pad);
                        p.code_rows.extend(first..p.rows.len());
                        for row in &mut p.rows[first..] {
                            row.style = style;
                            let right = width.saturating_sub(row.width() + pad);
                            row.spans.insert(0, Span::raw(" ".repeat(pad)));
                            row.push_span(" ".repeat(right))
                        }
                    }
                }
                Block::Text(l) => p.wrap(l, width),
                Block::Rule => p.wrap(&Row::from("─".repeat(width).dim()), width),
                Block::Table(rows) => {
                    let mut sizes = vec![0; rows[0].len()];
                    for row in rows {
                        for (size, c) in sizes.iter_mut().zip(row) {
                            *size = (*size).max(c.width())
                        }
                    }
                    let fits =
                        sizes.iter().sum::<usize>() + 2 * sizes.len().saturating_sub(1) <= width;
                    for (i, row) in rows.iter().enumerate() {
                        let mut l = Row::default();
                        for (j, c) in row.iter().enumerate() {
                            if fits {
                                l.spans.extend(c.spans.clone());
                                if j + 1 < row.len() {
                                    l.push_span(" ".repeat(sizes[j] - c.width() + 2))
                                }
                            } else if i > 0 || rows.len() == 1 {
                                let mut field = rows[0][j].clone().bold();
                                field.push_span(": ");
                                field.spans.extend(c.spans.clone());
                                p.wrap(&field, width)
                            }
                        }
                        if fits {
                            if i == 0 {
                                l = l.bold()
                            }
                            p.wrap(&l, width)
                        } else if i > 0 && i + 1 < rows.len() {
                            p.wrap(&Row::default(), width)
                        }
                    }
                }
            }
            // Anchor by byte position within the block so reflow preserves the reading position.
            p.anchors.extend(
                p.offsets[start..]
                    .iter()
                    .map(|offset| (id, offset - p.offsets[start])),
            );
        }
        p
    }
    fn wrap(&mut self, line: &Row, width: usize) {
        self.wrap_inline(line, width, &[], &Default::default())
    }
    fn wrap_inline(
        &mut self,
        line: &Row,
        width: usize,
        images: &[InlineImage],
        settings: &crate::images::Settings,
    ) {
        let mut pending = images.iter().peekable();
        let mut row = Row::default();
        let mut used = 0;
        self.offsets.push(self.text.len());
        for (index, s) in line.spans.iter().enumerate() {
            if let Some(image) = pending.next_if(|image| image.span == index)
                && let Some(pic) = settings.picture(&image.source, width.min(8), 2)
            {
                if used + pic.cols > width {
                    self.rows.push(std::mem::take(&mut row));
                    self.offsets.push(self.text.len());
                    used = 0;
                }
                let alt = image.alt.to_lowercase();
                let cols = pic.cols;
                self.pictures
                    .entry(self.rows.len())
                    .or_default()
                    .push(Placement {
                        picture: pic,
                        column: used,
                        inline: Some((row.spans.len(), alt.len())),
                    });
                row.push_span(" ".repeat(cols));
                used += cols;
                self.text.push_str(&alt);
                continue;
            }
            let mut buf = String::new();
            for word in s.content.split_word_bounds() {
                let w = word.width();
                if used > 0 && w <= width && used + w > width && !word.trim().is_empty() {
                    row.push_span(Span::styled(std::mem::take(&mut buf), s.style));
                    self.rows.push(std::mem::take(&mut row));
                    self.offsets.push(self.text.len());
                    used = 0;
                }
                for g in word.graphemes(true) {
                    let n = g.width();
                    if used > 0 && used + n > width {
                        row.push_span(Span::styled(std::mem::take(&mut buf), s.style));
                        self.rows.push(std::mem::take(&mut row));
                        self.offsets.push(self.text.len());
                        used = 0;
                    }
                    used += n;
                    buf.push_str(g);
                    self.text.push_str(&g.to_lowercase());
                }
            }
            row.push_span(Span::styled(buf, s.style));
        }
        self.rows.push(row);
        self.text.push('\n');
    }
}
