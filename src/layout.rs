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
    pub links: std::collections::BTreeMap<usize, Vec<(usize, usize)>>,
    pub tables: crate::table::Index,
    pub code_rows: std::collections::HashSet<usize>,
    pub sections: std::collections::BTreeMap<usize, String>,
    pub headings: std::collections::HashMap<usize, u8>,
    pub pictures: std::collections::BTreeMap<usize, Vec<Placement>>,
    pub rows: Vec<Row>,
    pub offsets: Vec<usize>,
    pub text: String,
    // Block, logical table row, then byte offset or wrapped subrow.
    pub anchors: Vec<(usize, usize, usize)>,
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
        let tint = settings.caps.background.map(crate::code::tint);
        for (id, b) in blocks.iter().enumerate() {
            let start = p.rows.len();
            if let Block::Heading(_, line) = b {
                let title = line.to_string();
                if !title.trim().is_empty() {
                    p.sections.insert(start, title.trim().to_owned());
                }
            }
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
                        if span.style.bg == Some(crate::code::BACKGROUND) {
                            continue;
                        }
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
                    let style = match tint {
                        Some(bg) => Style::default().bg(bg).fg(Color::Reset),
                        None => Style::default().bg(crate::code::BACKGROUND).fg(Color::Gray),
                    };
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
                Block::Table(alignments, rows) => {
                    crate::table::render(&mut p, id, alignments, rows, width);
                    continue;
                }
            }
            // Anchor by byte position within the block so reflow preserves the reading position.
            p.anchors.extend(
                p.offsets[start..]
                    .iter()
                    .map(|offset| (id, 0, offset - p.offsets[start])),
            );
        }
        for (row, line) in p.rows.iter_mut().enumerate() {
            for (col, span) in line.spans.iter_mut().enumerate() {
                if let Some(bg) = tint {
                    if span.style.bg == Some(crate::code::BACKGROUND) {
                        span.style = span.style.bg(bg).fg(Color::Reset);
                    } else if p.code_rows.contains(&row) && span.style.fg == Some(Color::Gray) {
                        span.style.fg = None;
                    }
                }
                if let Some(Color::Rgb(r, g, b)) = span.style.underline_color.take() {
                    let id = u32::from_be_bytes([0, r, g, b]) as usize;
                    p.links.entry(id).or_default().push((row, col));
                }
            }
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
                row.push_span(Span::styled(
                    " ".repeat(cols),
                    Style {
                        underline_color: s.style.underline_color,
                        ..Default::default()
                    },
                ));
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
