use pulldown_cmark::{Event::*, Options, Parser, Tag::*, TagEnd as EndTag};
use ratatui::prelude::*;
pub type Row = Line<'static>;
pub struct InlineImage {
    pub span: usize,
    pub source: String,
    pub alt: String,
}
pub enum Block {
    Mixed(Row, Vec<InlineImage>),
    Code {
        language: Option<String>,
        lines: Vec<Row>,
        deferred: Option<Box<crate::code::Deferred>>,
    },
    Heading(u8, Row),
    Image(String, String),
    Text(Row),
    Rule,
    Table(Vec<pulldown_cmark::Alignment>, Vec<Vec<Row>>),
}
pub fn clean(s: &str) -> String {
    s.chars().filter(|c| !c.is_control()).collect()
}
#[cfg(test)]
pub fn parse(src: &str) -> Vec<Block> {
    document(src).0
}

// Ratatui preserves underline color when splitting spans during layout.
// Reserve it for occurrence IDs until Page extracts them before rendering.
fn link_style(style: Style, urls: &mut Vec<String>, url: String) -> Style {
    let [_, r, g, b] = (urls.len() as u32).to_be_bytes();
    urls.push(url);
    style
        .cyan()
        .underlined()
        .underline_color(Color::Rgb(r, g, b))
}
fn hostname(url: &str) -> Option<&str> {
    let (scheme, rest) = url.split_once("://")?;
    if !scheme.eq_ignore_ascii_case("http") && !scheme.eq_ignore_ascii_case("https") {
        return None;
    }
    let authority = rest.split(['/', '?', '#']).next()?.rsplit('@').next()?;
    let host = if authority.starts_with('[') {
        &authority[..=authority.find(']')?]
    } else {
        authority.split(':').next()?
    };
    (!host.is_empty()).then_some(host)
}
pub fn document(src: &str) -> (Vec<Block>, Vec<String>) {
    let mut out = vec![];
    let mut line = Row::default();
    let mut table: Vec<Vec<Row>> = vec![];
    let mut lists: Vec<Option<u64>> = vec![];
    let mut urls = Vec::new();
    let mut in_link = false;
    let finder = linkify::LinkFinder::new();
    let mut quote = 0;
    let mut images = vec![];
    let mut style = Style::default();
    let mut stack = vec![];
    let flush = |out: &mut Vec<Block>, l: &mut Row, images: &mut Vec<InlineImage>| {
        if !images.is_empty() {
            out.push(Block::Mixed(std::mem::take(l), std::mem::take(images)));
            return;
        }
        if !l.spans.is_empty() {
            out.push(Block::Text(std::mem::take(l)))
        }
    };
    let gap = |out: &mut Vec<Block>| {
        if !out.is_empty() && !matches!(out.last(),Some(Block::Text(l)) if l.spans.is_empty()) {
            out.push(Block::Text(Row::default()))
        }
    };
    let mut events = pulldown_cmark::TextMergeStream::new(Parser::new_ext(
        src,
        Options::ENABLE_TABLES | Options::ENABLE_TASKLISTS | Options::ENABLE_STRIKETHROUGH,
    ))
    .peekable();
    let mut heading = 0;
    let mut emphasis = 0;
    let mut alignments = Vec::new();
    let mut paragraph_start = false;
    while let Some(e) = events.next() {
        let first = std::mem::take(&mut paragraph_start);
        match e {
            Start(t) => {
                stack.push(style);
                match t {
                    Paragraph => paragraph_start = stack.len() == 1,
                    Heading { level, .. } => {
                        heading = level as u8;
                        flush(&mut out, &mut line, &mut images);
                        gap(&mut out);
                        style = style.cyan().bold();
                        if level as usize > 2 {
                            style = style.italic()
                        } else if level as usize == 1 {
                            style = style.underlined()
                        }
                    }
                    Strong => style = style.bold(),
                    Emphasis => {
                        emphasis += 1;
                        style = style.italic()
                    }
                    Strikethrough => style = style.crossed_out(),
                    Link { dest_url, .. } => {
                        in_link = true;
                        style = link_style(style, &mut urls, clean(&dest_url));
                        if matches!(events.peek(), Some(End(EndTag::Link))) {
                            line.push_span(Span::styled("link", style));
                        }
                    }
                    Image { dest_url, .. } => {
                        stack.pop();
                        let mut alt = String::new();
                        let mut depth = 1;
                        for part in events.by_ref() {
                            match part {
                                Start(Image { .. }) => depth += 1,
                                End(EndTag::Image) => {
                                    depth -= 1;
                                    if depth == 0 {
                                        break;
                                    }
                                }
                                Text(t) | Code(t) => alt.push_str(&clean(&t)),
                                SoftBreak | HardBreak => alt.push(' '),
                                _ => {}
                            }
                        }
                        if first && matches!(events.peek(), Some(End(EndTag::Paragraph))) {
                            out.push(Block::Image(dest_url.into_string(), alt))
                        } else {
                            if quote > 0 && line.spans.is_empty() {
                                line.push_span("│ ".repeat(quote).dim())
                            }
                            if heading == 0 && alignments.is_empty() {
                                images.push(InlineImage {
                                    span: line.spans.len(),
                                    source: dest_url.into_string(),
                                    alt: alt.clone(),
                                });
                            }
                            line.push_span(Span::styled(format!("[image] {alt}"), style.dim()))
                        }
                    }
                    Table(cols) => alignments = cols,
                    BlockQuote(_) => {
                        quote += 1;
                        style = style.dim()
                    }
                    CodeBlock(kind) => {
                        stack.pop();
                        flush(&mut out, &mut line, &mut images);
                        let language = match kind {
                            pulldown_cmark::CodeBlockKind::Fenced(info) => info
                                .split_whitespace()
                                .next()
                                .map(|name| clean(name).to_lowercase())
                                .filter(|name| !name.is_empty()),
                            _ => None,
                        };
                        let mut source = String::new();
                        for event in events.by_ref() {
                            match event {
                                Text(t) => source.push_str(&t),
                                End(EndTag::CodeBlock) => break,
                                _ => {}
                            }
                        }
                        let (lines, deferred) = crate::code::Deferred::prepare(
                            language.as_deref().unwrap_or_default(),
                            source.replace('\t', "    "),
                        );
                        out.push(Block::Code {
                            language,
                            lines,
                            deferred,
                        });
                        gap(&mut out);
                    }
                    List(n) => {
                        flush(&mut out, &mut line, &mut images);
                        lists.push(n)
                    }
                    Item => {
                        flush(&mut out, &mut line, &mut images);
                        line.push_span("  ".repeat(lists.len() - 1));
                        line.push_span(if let Some(Some(n)) = lists.last_mut() {
                            let s = format!("{n}. ");
                            *n = n.saturating_add(1);
                            s
                        } else {
                            "• ".into()
                        })
                    }
                    TableHead | TableRow => table.push(vec![]),
                    _ => {}
                }
            }
            End(t) => {
                style = stack.pop().unwrap();
                match t {
                    EndTag::Emphasis => emphasis -= 1,
                    EndTag::Heading(_) => {
                        out.push(Block::Heading(heading, std::mem::take(&mut line)));
                        heading = 0;
                        gap(&mut out)
                    }
                    EndTag::Link => in_link = false,
                    EndTag::TableCell => table.last_mut().unwrap().push(std::mem::take(&mut line)),
                    EndTag::Table => {
                        out.push(Block::Table(
                            std::mem::take(&mut alignments),
                            std::mem::take(&mut table),
                        ));
                        gap(&mut out)
                    }
                    EndTag::Item => flush(&mut out, &mut line, &mut images),
                    EndTag::List(_) => {
                        lists.pop();
                        if lists.is_empty() {
                            gap(&mut out)
                        }
                    }
                    EndTag::BlockQuote(_) => {
                        quote -= 1;
                        gap(&mut out)
                    }
                    EndTag::Paragraph | EndTag::CodeBlock | EndTag::HtmlBlock => {
                        flush(&mut out, &mut line, &mut images);
                        gap(&mut out)
                    }
                    _ => {}
                }
            }
            Text(ref s) | Html(ref s) | InlineHtml(ref s) => {
                for part in s.split_inclusive('\n') {
                    if line.spans.is_empty() && quote > 0 {
                        line.push_span("│ ".repeat(quote).dim())
                    }

                    let text = clean(&part.replace('\t', "    "));
                    if in_link {
                        let label = if urls.last() == Some(&text) {
                            hostname(&text).unwrap_or(&text)
                        } else {
                            &text
                        };
                        line.push_span(Span::styled(label.to_owned(), style));
                    } else if matches!(e, Text(_)) {
                        for piece in finder.spans(&text) {
                            let raw = piece.as_str();
                            if piece.kind().is_some()
                                && let Some(host) = hostname(raw)
                            {
                                line.push_span(Span::styled(
                                    host.to_owned(),
                                    link_style(style, &mut urls, raw.to_owned()),
                                ));
                            } else {
                                line.push_span(Span::styled(raw.to_owned(), style));
                            }
                        }
                    } else {
                        line.push_span(Span::styled(text, style));
                    }
                    if part.ends_with('\n') {
                        flush(&mut out, &mut line, &mut images)
                    }
                }
            }
            Code(s) => {
                let mut inline = style
                    .fg(crate::code::INLINE_TEXT)
                    .bg(crate::code::BACKGROUND)
                    .not_dim();
                if emphasis == 0 {
                    inline = inline.not_italic()
                }
                line.push_span(Span::styled(clean(&s), inline))
            }
            HardBreak => flush(&mut out, &mut line, &mut images),
            SoftBreak => line.push_span(" "),
            TaskListMarker(done) => line.push_span(if done { "[x] " } else { "[ ] " }),
            Rule => {
                out.push(Block::Rule);
                gap(&mut out)
            }
            _ => {}
        }
    }
    flush(&mut out, &mut line, &mut images);
    if matches!(out.last(),Some(Block::Text(l)) if l.spans.is_empty()) {
        out.pop();
    }
    (out, urls)
}
