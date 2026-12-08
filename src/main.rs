//! main.rs — program start: read the command line, open the file, run the app.
//!
//! See docs/CODE-GUIDE.md for a map of all the files.

// Readability choices (docs/plan/READABILITY.md) that clippy would "correct":
// - plain index loops (`for i in 0..n`) instead of iterator chains
// - nested `if let { if ... }` instead of combined `if let ... && ...` chains
#![allow(clippy::needless_range_loop)]
#![allow(clippy::collapsible_if)]
#![allow(clippy::collapsible_match)]

// Every other .rs file is a "module" and must be listed here to be compiled.
mod app;
mod doc;
mod render;
mod theme;
mod toc;
mod ui;
mod util;

use std::path::PathBuf;

use anyhow::{Result, bail};
use ratatui::crossterm::event::{DisableMouseCapture, EnableMouseCapture};
use ratatui::crossterm::execute;

pub const APP_NAME: &str = "mdviewer";
/// Taken from `version = ...` in Cargo.toml at compile time.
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

/// What the command line asked for.
enum Command {
    /// Open this file in the viewer.
    View(PathBuf),
    /// Help or version was printed; nothing else to do.
    Done,
}

/// Read the command-line arguments. `bail!` returns an error with a message.
fn parse_args() -> Result<Command> {
    let mut path: Option<PathBuf> = None;

    // `.skip(1)`: the first argument is the program's own name.
    for arg in std::env::args().skip(1) {
        if arg == "-h" || arg == "--help" {
            print!("{}", usage());
            return Ok(Command::Done);
        }
        if arg == "-V" || arg == "--version" {
            println!("{APP_NAME} {APP_VERSION}");
            return Ok(Command::Done);
        }
        if arg.starts_with('-') {
            bail!("unknown option: {arg}\n\n{}", usage());
        }
        if path.is_some() {
            bail!("only one file can be opened at a time\n\n{}", usage());
        }
        path = Some(PathBuf::from(arg));
    }

    match path {
        Some(p) => Ok(Command::View(p)),
        None => bail!("no file given\n\n{}", usage()),
    }
}

/// `Result<()>`: either success with nothing to return, or an error, which Rust
/// prints for us when main returns it. The `?` after a call means: "if this
/// failed, stop here and return the error".
fn main() -> Result<()> {
    let path = match parse_args()? {
        Command::View(path) => path,
        Command::Done => return Ok(()),
    };

    // Load the file before taking over the terminal, so errors print normally.
    let mut app = app::App::open(&path)?;

    // Take over the terminal: full screen ("alternate screen"), raw key input.
    // ratatui::init also installs a crash handler that gives the screen back.
    let mut terminal = ratatui::init();
    execute!(std::io::stdout(), EnableMouseCapture)?;
    release_mouse_on_crash();

    let result = app.run(&mut terminal);

    // Give the terminal back exactly as it was (also when `run` failed).
    let _ = execute!(std::io::stdout(), DisableMouseCapture);
    ratatui::restore();
    result
}

/// If the app crashes ("panics"), also turn mouse reporting off, otherwise the
/// shell would receive garbage when you move the mouse.
fn release_mouse_on_crash() {
    let previous_handler = std::panic::take_hook();
    // A crash handler must be a closure (an inline function, `move |info| {...}`)
    // because it has to carry `previous_handler` with it.
    std::panic::set_hook(Box::new(move |info| {
        let _ = execute!(std::io::stdout(), DisableMouseCapture);
        previous_handler(info);
    }));
}
