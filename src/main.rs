//! mdviewer — a full-screen Markdown viewer for iTerm2 on macOS.

mod app;
mod doc;
mod render;
mod theme;
mod ui;
mod util;

use std::path::PathBuf;

use anyhow::{Result, bail};
use ratatui::crossterm::{
    event::{DisableMouseCapture, EnableMouseCapture},
    execute,
};

pub const APP_NAME: &str = "mdviewer";
pub const APP_VERSION: &str = env!("CARGO_PKG_VERSION");
pub const COPYRIGHT_HOLDER: &str = "codeNick7";

fn usage() -> String {
    format!(
        "{APP_NAME} {APP_VERSION}\n\
         Usage: {APP_NAME} <file.md>\n\n\
         Options:\n  \
         -h, --help       Show this help\n  \
         -V, --version    Show version\n"
    )
}

fn parse_args() -> Result<Option<PathBuf>> {
    let mut path: Option<PathBuf> = None;
    for arg in std::env::args().skip(1) {
        match arg.as_str() {
            "-h" | "--help" => {
                print!("{}", usage());
                return Ok(None);
            }
            "-V" | "--version" => {
                println!("{APP_NAME} {APP_VERSION}");
                return Ok(None);
            }
            s if s.starts_with('-') => bail!("unknown option: {s}\n\n{}", usage()),
            s => {
                if path.is_some() {
                    bail!("only one file can be opened at a time\n\n{}", usage());
                }
                path = Some(PathBuf::from(s));
            }
        }
    }
    match path {
        Some(p) => Ok(Some(p)),
        None => bail!("no file given\n\n{}", usage()),
    }
}

fn main() -> Result<()> {
    let Some(path) = parse_args()? else {
        return Ok(());
    };

    // Load before touching the terminal so errors print normally.
    let mut app = app::App::open(&path)?;

    // ratatui::init: raw mode + alternate screen + panic hook that restores both.
    let mut terminal = ratatui::init();
    execute!(std::io::stdout(), EnableMouseCapture)?;

    // Chain our own panic hook so mouse capture is also released on a crash.
    let prev_hook = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        let _ = execute!(std::io::stdout(), DisableMouseCapture);
        prev_hook(info);
    }));

    let result = app.run(&mut terminal);

    let _ = execute!(std::io::stdout(), DisableMouseCapture);
    ratatui::restore();
    result
}
