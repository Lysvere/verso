use std::{
    fs, io,
    os::unix::fs::MetadataExt,
    path::Path,
    time::{Duration, Instant},
};

const INTERVAL: Duration = Duration::from_millis(250);
const SETTLE: Duration = Duration::from_millis(80);

#[derive(PartialEq, Eq, Copy, Clone)]
struct Stamp(u64, u64, u64, i64, i64);

fn stamp(path: &Path) -> io::Result<Stamp> {
    let m = fs::metadata(path)?;
    if !m.is_file() {
        return Err(io::Error::other("expected regular file"));
    }
    Ok(Stamp(m.dev(), m.ino(), m.len(), m.ctime(), m.ctime_nsec()))
}

pub struct Watch {
    pub next: Instant,
    last: Option<Stamp>,
    pending: Option<Stamp>,
    source: String,
}

impl Watch {
    pub fn new(path: &Path) -> Option<Self> {
        Some(Self {
            next: Instant::now() + INTERVAL,
            last: Some(stamp(path).ok()?),
            pending: None,
            source: String::new(),
        })
    }

    pub fn settled(&self) -> bool {
        self.pending.is_none()
    }

    pub fn start(&mut self, source: String) {
        self.source = source;
    }

    pub fn check(&mut self, path: &Path, now: Instant) -> io::Result<Option<&str>> {
        self.next = now + INTERVAL;
        let current = stamp(path).inspect_err(|_| {
            self.last = None;
            self.pending = None;
        })?;
        if self.last == Some(current) {
            self.pending = None;
            return Ok(None);
        }
        // Wait for a stable path, including saves that rename a new file into place.
        if self.pending != Some(current) {
            self.pending = Some(current);
            self.next = now + SETTLE;
            return Ok(None);
        }
        let source = fs::read_to_string(path)?;
        if stamp(path)? != current {
            self.pending = None;
            self.next = now + SETTLE;
            return Ok(None);
        }
        self.pending = None;
        self.last = Some(current);
        if source == self.source {
            return Ok(None);
        }
        self.source = source;
        Ok(Some(&self.source))
    }
}
