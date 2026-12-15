mod code;
mod images;
mod render;
mod table;
mod terminal;
use std::io::Write;
mod app;
mod layout;
mod markdown;
mod search;
mod ui;
mod watch;
use crossterm::{
    event::{self, Event, KeyEventKind},
    execute,
    terminal::*,
};
use std::{
    env, fs,
    io::{self, IsTerminal},
    process::ExitCode,
};
const USAGE: &str = "Usage: verso [--no-watch] [--plain] [--no-images] [--no-text-sizing] <file>\n       verso --diagnostics\n       verso --help | --version\n\nPress ? for shortcuts and q to quit.";
struct Update;
impl Drop for Update {
    fn drop(&mut self) {
        let _ = execute!(io::stdout(), EndSynchronizedUpdate);
    }
}
struct Screen;
impl Drop for Screen {
    fn drop(&mut self) {
        let _ = execute!(io::stdout(), LeaveAlternateScreen, crossterm::cursor::Show);
        let _ = disable_raw_mode();
    }
}
fn run() -> Result<(), Box<dyn std::error::Error>> {
    let (mut sizing, mut images, mut diag) = (true, true, false);
    let mut file = None;
    let mut live = true;
    let mut flags = true;
    for arg in env::args_os().skip(1) {
        match if flags { arg.to_str() } else { None } {
            Some("--") => flags = false,
            Some("--no-watch") => live = false,
            Some("--plain") => {
                sizing = false;
                images = false
            }
            Some("--no-images") => images = false,
            Some("--no-text-sizing") => sizing = false,
            Some("--diagnostics") => diag = true,
            Some("-h" | "--help") => {
                println!("{USAGE}");
                return Ok(());
            }
            Some("--version") => {
                println!("verso {}", env!("CARGO_PKG_VERSION"));
                return Ok(());
            }
            Some(s) if s.starts_with('-') => return Err(USAGE.into()),
            _ => {
                if file.replace(std::path::PathBuf::from(arg)).is_some() {
                    return Err(USAGE.into());
                }
            }
        }
    }
    if diag == file.is_some() {
        return Err(USAGE.into());
    }
    let path = file.unwrap_or_default();
    let mut watcher = if live && !diag {
        watch::Watch::new(&path)
    } else {
        None
    };
    let src = if diag {
        String::new()
    } else {
        fs::read_to_string(&path)
            .map_err(|e| format!("{}: {e}", markdown::clean(&path.to_string_lossy())))?
    };
    if !io::stdin().is_terminal() || !io::stdout().is_terminal() {
        return Err("requires an interactive terminal".into());
    }
    let mut a = app::App {
        name: markdown::clean(&path.file_name().unwrap_or_default().to_string_lossy()),
        blocks: markdown::parse(&src),
        ..Default::default()
    };
    if let Some(w) = &mut watcher {
        w.start(src);
    }
    let hook = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        drop(Screen);
        hook(info)
    }));
    enable_raw_mode()?;
    let screen = Screen;
    execute!(io::stdout(), EnterAlternateScreen)?;
    let (caps, keys) = terminal::probe(sizing, images)?;
    if diag {
        drop(screen);
        println!(
            "Terminal    {}\nGraphics    {}\nText sizing {}\nCell size   {}\nRenderer    {}",
            markdown::clean(&env::var("TERM").unwrap_or_default()),
            caps.graphics,
            caps.sizing,
            caps.cell
                .map_or("unknown".into(), |(x, y)| format!("{x} × {y} px")),
            if caps.sizing || caps.graphics && caps.cell.is_some() {
                "hybrid"
            } else {
                "native"
            }
        );
        return Ok(());
    }
    a.settings.root = path
        .canonicalize()
        .ok()
        .and_then(|p| p.parent().map(ToOwned::to_owned))
        .unwrap_or_default();
    a.settings.caps = caps;
    let mut pending = keys.into_iter();
    let mut renderer = render::Renderer::default();
    let mut term = ratatui::Terminal::new(ratatui::backend::CrosstermBackend::new(io::stdout()))?;
    'draw: loop {
        let mut out = io::stdout();
        let sync = caps.sizing || caps.graphics;
        if sync {
            execute!(out, BeginSynchronizedUpdate)?
        }
        let update = sync.then_some(()).map(|_| Update);
        renderer.clear(&mut out)?;
        term.draw(|f| ui::draw(f, &mut a, &mut renderer))?;
        let retry = renderer.paint(&mut out, &mut a)?;
        drop(update);
        out.flush()?;
        if retry {
            continue;
        }
        if let Some(k) = pending.next() {
            let key = match k {
                event::KeyCode::Char(c @ ('\x03' | '\x04' | '\x15')) => event::KeyEvent::new(
                    event::KeyCode::Char((c as u8 + 96) as char),
                    event::KeyModifiers::CONTROL,
                ),
                _ => k.into(),
            };
            if a.key(key) {
                break;
            }
            continue;
        }
        if let Some(w) = &mut watcher {
            loop {
                let now = std::time::Instant::now();
                if now >= w.next {
                    let result = w.check(&path, now);
                    let was_stale = a.stale;
                    if let Ok(Some(source)) = result {
                        a.stale = false;
                        a.reload(source);
                        continue 'draw;
                    }
                    if result.is_err() {
                        a.stale = true;
                    } else if w.settled() {
                        a.stale = false;
                    }
                    if a.stale != was_stale {
                        continue 'draw;
                    }
                }
                if event::poll(w.next.saturating_duration_since(std::time::Instant::now()))? {
                    break;
                }
            }
        }
        let input = event::read()?;
        if matches!(input, Event::Resize(..)) {
            a.settings.caps.cell = terminal::cell();
            a.width = 0;
        }
        if let Event::Key(k) = input
            && k.kind != KeyEventKind::Release
            && a.key(k)
        {
            break;
        }
    }
    Ok(())
}
fn main() -> ExitCode {
    match run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("verso: {e}");
            ExitCode::FAILURE
        }
    }
}

#[cfg(test)]
mod tests;
