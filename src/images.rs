use base64::{Engine, engine::general_purpose::STANDARD};
use image::{ImageFormat, ImageReader};
use lru::LruCache;
use std::{
    collections::HashSet,
    fs::File,
    io::{self, BufReader, Write},
    os::unix::fs::MetadataExt,
    path::{Path, PathBuf},
};
const LIMIT: u64 = 32 << 20;
const BUDGET: usize = 64 << 20;
#[derive(Clone, Hash, PartialEq, Eq, Debug)]
struct Stamp(u64, u64, u64, i64, i64);

fn reader(root: &Path, path: &Path) -> Option<(ImageReader<BufReader<File>>, Stamp)> {
    let path = path.canonicalize().ok()?;
    if !path.starts_with(root) {
        return None;
    }
    let m = path.metadata().ok()?;
    if !m.is_file() || m.len() > LIMIT {
        return None;
    }
    let mut r = ImageReader::open(path).ok()?.with_guessed_format().ok()?;
    if !matches!(
        r.format()?,
        ImageFormat::Png | ImageFormat::Jpeg | ImageFormat::WebP | ImageFormat::Gif
    ) {
        return None;
    }
    let mut limits = image::Limits::default();
    limits.max_alloc = Some(256 << 20);
    r.limits(limits);
    Some((
        r,
        Stamp(m.dev(), m.ino(), m.len(), m.ctime(), m.ctime_nsec()),
    ))
}
#[derive(Clone, Hash, PartialEq, Eq, Debug)]
pub struct Picture {
    stamp: Stamp,
    pub path: PathBuf,
    pub width: u32,
    pub height: u32,
    pub cols: usize,
    pub rows: usize,
}
#[derive(Default)]
pub struct Settings {
    pub root: PathBuf,
    pub caps: crate::terminal::Caps,
    pub failed: HashSet<PathBuf>,
}
impl Settings {
    pub fn picture(&self, src: &str, w: usize, h: usize) -> Option<Picture> {
        if !self.caps.graphics
            || src.contains(':')
            || src.starts_with("//")
            || self.root.as_os_str().is_empty()
        {
            return None;
        }
        let (cw, ch) = self.caps.cell?;
        let path = self.root.join(src);
        if self.failed.contains(&path) {
            return None;
        }
        let (image, stamp) = reader(&self.root, &path)?;
        let (x, y) = image.into_dimensions().ok()?;
        if x == 0 || y == 0 || x as u64 * y as u64 > 40_000_000 || h < 2 {
            return None;
        }
        let factor = 1f64
            .min(w as f64 * cw as f64 / x as f64)
            .min((h * 3 / 5) as f64 * ch as f64 / y as f64)
            .min((16000000. / (x as f64 * y as f64)).sqrt());
        let width = ((x as f64 * factor) as u32).max(1);
        let height = ((y as f64 * factor) as u32).max(1);
        Some(Picture {
            stamp,
            path,
            width,
            height,
            cols: width.div_ceil(cw) as usize,
            rows: height.div_ceil(ch) as usize,
        })
    }
}
pub struct Cache {
    entries: LruCache<Picture, (u32, usize)>,
    bytes: usize,
    next: u32,
}
impl Default for Cache {
    fn default() -> Self {
        Self {
            entries: LruCache::unbounded(),
            bytes: 0,
            next: std::process::id().wrapping_mul(65537),
        }
    }
}
pub fn delete(out: &mut impl Write, id: u32, free: bool) -> io::Result<()> {
    write!(
        out,
        "\x1b_Ga=d,d={},i={id},q=2;\x1b\\",
        if free { 'I' } else { 'i' }
    )
}
impl Cache {
    pub fn load(
        &mut self,
        out: &mut impl Write,
        root: &Path,
        p: &Picture,
    ) -> io::Result<Option<u32>> {
        if let Some(&(id, _)) = self.entries.get(p) {
            return Ok(Some(id));
        }
        let Some(img) = reader(root, &p.path).and_then(|(r, _)| r.decode().ok()) else {
            return Ok(None);
        };
        let data = img
            .resize_exact(p.width, p.height, image::imageops::FilterType::Triangle)
            .into_rgba8();
        while self.bytes + data.len() > BUDGET {
            let (_, (id, n)) = self.entries.pop_lru().unwrap();
            delete(out, id, true)?;
            self.bytes -= n;
        }
        self.next = self.next.wrapping_add(1).max(1);
        let id = self.next;
        self.entries.put(p.clone(), (id, data.len()));
        self.bytes += data.len();
        for (i, chunk) in data.chunks(3072).enumerate() {
            write!(out, "\x1b_G")?;
            if i == 0 {
                write!(out, "a=t,f=32,s={},v={},i={id},q=2,", p.width, p.height)?
            }
            write!(
                out,
                "m={};{}\x1b\\",
                usize::from((i + 1) * 3072 < data.len()),
                STANDARD.encode(chunk)
            )?
        }
        Ok(Some(id))
    }
}
#[cfg(not(test))]
impl Drop for Cache {
    fn drop(&mut self) {
        for (_, &(id, _)) in self.entries.iter() {
            let _ = delete(&mut io::stdout(), id, true);
        }
    }
}
