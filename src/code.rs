use crate::markdown::{Row, clean};
use ratatui::prelude::*;
use std::sync::LazyLock;
use syntect::parsing::{ParseState, ScopeStack, SyntaxSet};

pub const BACKGROUND: Color = Color::Indexed(236);
pub const INLINE_TEXT: Color = Color::Rgb(212, 212, 212);

pub fn tint([r, g, b]: [u8; 3]) -> Color {
    let brightness = 299 * r as u32 + 587 * g as u32 + 114 * b as u32;
    let target = if brightness < 128_000 { 255u16 } else { 0 };
    let blend = |c: u8| ((92 * c as u16 + 8 * target + 50) / 100) as u8;
    Color::Rgb(blend(r), blend(g), blend(b))
}

static SYNTAX: LazyLock<SyntaxSet> = LazyLock::new(SyntaxSet::load_defaults_newlines);

fn color(scopes: &ScopeStack) -> Color {
    let mut color = Color::Gray;
    for scope in &scopes.scopes {
        let name = scope.build_string();
        if name.starts_with("comment") {
            return Color::DarkGray;
        }
        if name.starts_with("string") {
            return Color::Green;
        }
        if name.contains("numeric") {
            return Color::Indexed(208);
        }
        if !name.starts_with("meta.") && (name.contains("function") || name.contains("macro")) {
            color = Color::Blue
        }
        if name.starts_with("keyword.operator") {
            color = Color::Gray
        } else if name.starts_with("keyword") || name.starts_with("storage") {
            color = Color::Magenta
        } else if name.contains(".type.") || name.contains(".class.") {
            color = Color::Cyan
        }
    }
    color
}

pub fn highlight(language: &str, source: &str) -> Vec<Row> {
    let token = match language {
        "sh" | "shell" => "bash",
        "py" => "python",
        "rs" => "rust",
        "js" => "javascript",
        s => s,
    };
    let mut state = if token.is_empty() {
        None
    } else {
        SYNTAX.find_syntax_by_token(token).map(ParseState::new)
    };
    let mut stack = ScopeStack::new();
    let mut rows = vec![];
    for line in source.split_inclusive('\n') {
        let mut row = Row::default();
        if let Some(parser) = state.as_mut()
            && let Ok(ops) = parser.parse_line(line, &SYNTAX)
        {
            let mut start = 0;
            for (end, op) in ops {
                if end > start {
                    row.push_span(clean(&line[start..end]).fg(color(&stack)))
                }
                let _ = stack.apply(&op);
                start = end;
            }
            if start < line.len() {
                row.push_span(clean(&line[start..]).fg(color(&stack)))
            }
        } else {
            row.push_span(clean(line))
        }
        rows.push(row)
    }
    rows
}
