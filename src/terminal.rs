use crossterm::event::KeyCode;
use std::{
    io::{self, Read, Write},
    time::{Duration, Instant},
};
#[derive(Default, Clone, Copy, Debug, PartialEq)]
pub struct Caps {
    pub background: Option<[u8; 3]>,
    pub sizing: bool,
    pub graphics: bool,
    pub cell: Option<(u32, u32)>,
}
pub fn cell() -> Option<(u32, u32)> {
    let s = crossterm::terminal::window_size().ok()?;
    let pair = (
        s.width.checked_div(s.columns)? as u32,
        s.height.checked_div(s.rows)? as u32,
    );
    (pair.0 > 0 && pair.1 > 0).then_some(pair)
}
fn rgb(value: &str) -> Option<[u8; 3]> {
    let mut parts = value.strip_prefix("11;rgb:")?.split('/');
    let mut result = [0; 3];
    for channel in &mut result {
        let part = parts.next()?;
        if !(1..=4).contains(&part.len()) || !part.bytes().all(|b| b.is_ascii_hexdigit()) {
            return None;
        }
        let max = (1u32 << (4 * part.len())) - 1;
        *channel = ((u32::from_str_radix(part, 16).ok()? * 255 + max / 2) / max) as u8;
    }
    parts.next().is_none().then_some(result)
}

pub fn parse(raw: &str) -> (Caps, Vec<KeyCode>) {
    use KeyCode::*;
    let mut caps = Caps::default();
    let mut keys = vec![];
    let mut rest = raw;
    while !rest.is_empty() {
        if let Some(r) = rest.strip_prefix("\x1b]") {
            let Some(i) = r.find(['\x07', '\x1b']) else {
                break;
            };
            let (msg, tail) = r.split_at(i);
            rest = tail
                .strip_prefix('\x07')
                .or_else(|| tail.strip_prefix("\x1b\\"))
                .unwrap_or(tail);
            if rest != tail
                && let Some(bg) = rgb(msg)
            {
                caps.background = Some(bg);
            }
            continue;
        }
        if let Some(r) = rest.strip_prefix("\x1b_G") {
            let Some((msg, next)) = r.split_once("\x1b\\") else {
                break;
            };
            caps.graphics |= msg == "i=31;OK";
            rest = next;
            continue;
        }
        if let Some(r) = rest.strip_prefix("\x1b[") {
            let Some(i) = r.find(|c: char| c.is_ascii_alphabetic() || c == '~') else {
                break;
            };
            let seq = &r[..=i];
            rest = &r[i + 1..];
            match seq {
                "1;3R" => caps.sizing = true,
                "A" => keys.push(Up),
                "B" => keys.push(Down),
                "H" | "1~" => keys.push(Home),
                "F" | "4~" => keys.push(End),
                "5~" => keys.push(PageUp),
                "6~" => keys.push(PageDown),
                _ => {}
            }
            continue;
        }
        let c = rest.chars().next().unwrap();
        rest = &rest[c.len_utf8()..];
        keys.push(match c {
            '\x1b' => Esc,
            '\r' => Enter,
            '\x7f' => Backspace,
            c => Char(c),
        })
    }
    (caps, keys)
}
pub fn probe(text: bool, images: bool) -> io::Result<(Caps, Vec<KeyCode>)> {
    if !text && !images {
        return Ok(Default::default());
    }
    let mut out = io::stdout();
    if text {
        write!(out, "\x1b[H\x1b]66;w=2; \x1b\\\x1b[6n")?
    }
    if images {
        write!(out, "\x1b_Gi=31,s=1,v=1,a=q,t=d,f=24;AAAA\x1b\\")?
    }
    write!(out, "\x1b]11;?\x1b\\\x1b[c")?;
    out.flush()?;
    let deadline = Instant::now() + Duration::from_millis(150);
    let mut bytes = vec![];
    while Instant::now() < deadline && bytes.len() < 8192 {
        let mut fd = libc::pollfd {
            fd: 0,
            events: libc::POLLIN,
            revents: 0,
        };
        // SAFETY: fd is one initialized pollfd, borrowed only for this call.
        if unsafe { libc::poll(&mut fd, 1, (deadline - Instant::now()).as_millis() as i32) } <= 0 {
            break;
        }
        let mut buf = [0; 512];
        let n = io::stdin().read(&mut buf)?;
        if n == 0 {
            break;
        }
        bytes.extend_from_slice(&buf[..n]);
        if bytes
            .windows(3)
            .position(|s| s == b"\x1b[?")
            .is_some_and(|i| bytes[i + 3..].contains(&b'c'))
        {
            break;
        }
    }
    write!(out, "\x1b[H\x1b[2J")?;
    out.flush()?;
    let (mut caps, keys) = parse(&String::from_utf8_lossy(&bytes));
    caps.graphics &= images;
    caps.sizing &= text;
    caps.cell = cell();
    Ok((caps, keys))
}
