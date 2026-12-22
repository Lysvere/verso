use crossterm::event::{self, Event, KeyCode};
use std::{
    io::{self, Write},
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

#[cfg(test)]
pub fn parse(raw: &str) -> (Caps, Vec<KeyCode>) {
    let mut input = Input::default();
    input.feed(raw.as_bytes());
    (input.caps, input.keys.into())
}

// Keep ownership of stdin across the first frame: crossterm decodes OSC and
// APC payloads as keystrokes and hides cursor reports from event::read().
#[derive(Default)]
pub struct Input {
    pub caps: Caps,
    pub keys: std::collections::VecDeque<KeyCode>,
    pending: Vec<u8>,
    da: bool,
    text: bool,
    images: bool,
    size: Option<(u16, u16, u16, u16)>,
}
impl Input {
    pub fn feed(&mut self, bytes: &[u8]) {
        self.pending.extend_from_slice(bytes);
        let n = match std::str::from_utf8(&self.pending) {
            Err(e) if e.error_len().is_none() => e.valid_up_to(),
            _ => self.pending.len(),
        };
        let raw = String::from_utf8_lossy(&self.pending[..n]);
        let mut rest = raw.as_ref();
        let caps = &mut self.caps;
        let keys = &mut self.keys;
        use KeyCode::*;
        while !rest.is_empty() {
            if matches!(rest, "\x1b" | "\x1b_") {
                break;
            }
            if let Some(r) = rest
                .strip_prefix("\x1b]")
                .or_else(|| rest.strip_prefix("\x1b_G"))
            {
                let Some(i) = r.find(char::is_control) else {
                    break;
                };
                let graphics = rest.starts_with("\x1b_G");
                let (msg, tail) = r.split_at(i);
                if tail == "\x1b" {
                    break;
                }
                rest = tail
                    .strip_prefix('\x07')
                    .or_else(|| tail.strip_prefix("\x1b\\"))
                    .unwrap_or(tail);
                if rest != tail {
                    if graphics {
                        caps.graphics |= msg == "i=31;OK";
                    } else if let Some(bg) = rgb(msg) {
                        caps.background = Some(bg);
                    }
                }
                continue;
            }
            if let Some(r) = rest
                .strip_prefix("\x1b[")
                .or_else(|| rest.strip_prefix("\x1bO"))
            {
                let Some(i) = r.find(|c: char| !(' '..='?').contains(&c)) else {
                    break;
                };
                if !r.as_bytes()[i].is_ascii_graphic() {
                    rest = &r[i..];
                    continue;
                }
                let seq = &r[..=i];
                rest = &r[i + 1..];
                match seq {
                    s if s.starts_with('?') && s.ends_with('c') => self.da = true,
                    "1;3R" => caps.sizing = true,
                    "A" => keys.push_back(Up),
                    "B" => keys.push_back(Down),
                    "C" => keys.push_back(Right),
                    "D" => keys.push_back(Left),
                    "Z" => keys.push_back(BackTab),
                    "H" | "1~" => keys.push_back(Home),
                    "F" | "4~" => keys.push_back(End),
                    "5~" => keys.push_back(PageUp),
                    "6~" => keys.push_back(PageDown),
                    _ => {}
                }
                continue;
            }
            let c = rest.chars().next().unwrap();
            rest = &rest[c.len_utf8()..];
            keys.push_back(match c {
                '\x1b' => Esc,
                '\r' => Enter,
                '\t' => Tab,
                '\x7f' => Backspace,
                c => Char(c),
            })
        }

        let leftover = rest.len();
        if leftover > 8192 {
            self.pending.clear();
        } else {
            self.pending.drain(..n.saturating_sub(leftover));
        }
    }

    fn receive(&mut self, wait: Duration) -> io::Result<()> {
        let mut fd = libc::pollfd {
            fd: 0,
            events: libc::POLLIN,
            revents: 0,
        };
        // SAFETY: fd is one initialized pollfd, borrowed only for this call.
        match unsafe { libc::poll(&mut fd, 1, wait.as_nanos().div_ceil(1_000_000) as i32) } {
            -1 => {
                let e = io::Error::last_os_error();
                if e.kind() != io::ErrorKind::Interrupted {
                    return Err(e);
                }
            }
            0 => {}
            _ => {
                let mut buf = [0u8; 1024];
                // SAFETY: read writes at most buf.len() bytes. Avoid Stdin's
                // read-ahead stranding keys when crossterm takes over.
                let n = unsafe { libc::read(0, buf.as_mut_ptr().cast(), buf.len()) };
                if n < 0 {
                    return Err(io::Error::last_os_error());
                }
                if n == 0 {
                    return Err(io::ErrorKind::UnexpectedEof.into());
                }
                self.feed(&buf[..n as usize]);
                self.caps.graphics &= self.images;
                self.caps.sizing &= self.text;
            }
        }
        Ok(())
    }

    pub fn next(&mut self, deadline: Option<Instant>) -> io::Result<Option<Event>> {
        let mut escape = None;
        loop {
            if let Some(k) = self.keys.pop_front() {
                let key = match k {
                    KeyCode::Char(c @ ('\x01'..='\x1a')) => event::KeyEvent::new(
                        KeyCode::Char((c as u8 + 96) as char),
                        event::KeyModifiers::CONTROL,
                    ),
                    _ => k.into(),
                };
                return Ok(Some(Event::Key(key)));
            }
            let wait = deadline.map(|d| d.saturating_duration_since(Instant::now()));
            if (!self.text && !self.images)
                || (self.da
                    && self.pending.is_empty()
                    && (!self.text || self.caps.sizing)
                    && (!self.images || self.caps.graphics)
                    && self.caps.background.is_some())
            {
                if let Some(timeout) = wait
                    && !event::poll(timeout)?
                {
                    return Ok(None);
                }
                return event::read().map(Some);
            }
            // While waiting for outstanding replies, don't let event::poll
            // read stdin. Check for window changes even without file watching.
            let size = dimensions();
            if self.size != size {
                self.size = size;
                if let Some((w, h, ..)) = size {
                    return Ok(Some(Event::Resize(w, h)));
                }
            }
            let mut timeout = wait.unwrap_or(Duration::MAX).min(Duration::from_millis(50));
            if timeout.is_zero() {
                return Ok(None);
            }
            if self.pending == b"\x1b" {
                let end = escape.get_or_insert_with(|| Instant::now() + Duration::from_millis(60));
                timeout = timeout.min(end.saturating_duration_since(Instant::now()));
                if timeout.is_zero() {
                    self.pending.clear();
                    escape = None;
                    self.keys.push_back(KeyCode::Esc);
                    continue;
                }
            }
            let before = self.caps;
            self.receive(timeout)?;
            if self.pending != b"\x1b" {
                escape = None;
            }
            if before != self.caps {
                return Ok(None);
            }
        }
    }
}
fn dimensions() -> Option<(u16, u16, u16, u16)> {
    let s = crossterm::terminal::window_size().ok()?;
    Some((s.columns, s.rows, s.width, s.height))
}
pub fn probe(text: bool, images: bool) -> io::Result<Input> {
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
    let mut input = Input {
        text,
        images,
        size: dimensions(),
        ..Default::default()
    };
    while Instant::now() < deadline && !input.da && input.keys.len() < 8192 {
        input.receive(deadline.saturating_duration_since(Instant::now()))?;
    }
    write!(out, "\x1b[H\x1b[2J")?;
    out.flush()?;
    input.caps.cell = cell();
    Ok(input)
}
