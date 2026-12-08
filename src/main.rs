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
mod config;
mod doc;
mod fonts;
mod images;
mod render;
#[cfg(test)]
mod screenshots; // makes the README screenshots: cargo test write_screenshots -- --ignored
mod search;
mod theme;
mod toc;
mod ui;
mod util;

use std::path::PathBuf;

use anyhow::{Result, bail};
use ratatui::crossterm::event::{DisableMouseCapture, EnableMouseCapture};
use ratatui::crossterm::execute;

use crate::config::Config;
use crate::fonts::FontChoice;

pub const APP_NAME: &str = "mdviewer";
/// Taken from `version = ...` in Cargo.toml at compile time.
pub const APP_VERSION: &str = env!("CARGO_PKG_VERSION");
pub const COPYRIGHT_HOLDER: &str = "codeNick7";

fn usage() -> String {
    format!(
        "{APP_NAME} {APP_VERSION} — Markdown viewer for iTerm2\n\n\
         Usage:\n  \
         {APP_NAME} <file.md>          View a file (press h inside for hotkeys)\n  \
         {APP_NAME} --install          Install the fonts and iTerm2 profiles (run once)\n\n\
         Options:\n  \
         --font <name>      Use this font and remember it: jetbrains, plex, monaco\n  \
         --no-font          Keep the terminal's own font this time\n  \
         -h, --help         Show this help\n  \
         -V, --version      Show version\n\n\
         Settings are kept in ~/.config/mdviewer/config.toml\n"
    )
}

/// What the command line asked for.
enum Command {
    /// Open this file in the viewer.
    View { path: PathBuf, font: Option<FontChoice>, no_font: bool },
    /// Install fonts and profiles.
    Install,
    /// Help or version was printed; nothing else to do.
    Done,
}

/// Read the command-line arguments. `bail!` returns an error with a message.
fn parse_args() -> Result<Command> {
    let mut path: Option<PathBuf> = None;
    let mut font: Option<FontChoice> = None;
    let mut no_font = false;

    // `.skip(1)`: the first argument is the program's own name.
    let arguments: Vec<String> = std::env::args().skip(1).collect();
    let mut i = 0;
    while i < arguments.len() {
        let arg = arguments[i].as_str();
        match arg {
            "-h" | "--help" => {
                print!("{}", usage());
                return Ok(Command::Done);
            }
            "-V" | "--version" => {
                println!("{APP_NAME} {APP_VERSION}");
                return Ok(Command::Done);
            }
            "--install" => return Ok(Command::Install),
            "--no-font" => no_font = true,
            "--font" => {
                i += 1; // the font name is the next argument
                let name = match arguments.get(i) {
                    Some(name) => name,
                    None => bail!("--font needs a name: jetbrains, plex or monaco"),
                };
                match FontChoice::from_text(name) {
                    Some(choice) => font = Some(choice),
                    None => bail!("unknown font '{name}': use jetbrains, plex or monaco"),
                }
            }
            _ if arg.starts_with('-') => bail!("unknown option: {arg}\n\n{}", usage()),
            _ => {
                if path.is_some() {
                    bail!("only one file can be opened at a time\n\n{}", usage());
                }
                path = Some(PathBuf::from(arg));
            }
        }
        i += 1;
    }

    match path {
        Some(path) => Ok(Command::View { path, font, no_font }),
        None => bail!("no file given\n\n{}", usage()),
    }
}

/// `Result<()>`: either success with nothing to return, or an error, which Rust
/// prints for us when main returns it. The `?` after a call means: "if this
/// failed, stop here and return the error".
fn main() -> Result<()> {
    let mut config = Config::load();

    let (path, font, no_font) = match parse_args()? {
        Command::View { path, font, no_font } => (path, font, no_font),
        Command::Install => return install(&config),
        Command::Done => return Ok(()),
    };

    // `--font` is remembered for next time.
    if let Some(font) = font {
        config.font = font;
        if let Err(error) = config.save() {
            eprintln!("warning: could not save settings: {error}");
        }
    }

    // Load the file before taking over the terminal, so errors print normally.
    let use_own_font = !no_font && fonts::can_switch();
    let mut app = app::App::open(&path, config)?;
    app.fonts_active = use_own_font;
    if !no_font && images::terminal_supports_images() && !fonts::profiles_installed() {
        app.message = Some(format!("Tip: run `{APP_NAME} --install` once to use the viewer's own fonts"));
    }

    // Take over the terminal: full screen ("alternate screen"), raw key input.
    // ratatui::init also installs a crash handler that gives the screen back.
    let mut terminal = ratatui::init();
    execute!(std::io::stdout(), EnableMouseCapture)?;
    restore_terminal_on_crash();
    if use_own_font {
        fonts::use_font(app.config.font);
    }

    let result = app.run(&mut terminal);

    // Give the terminal back exactly as it was (also when `run` failed).
    fonts::restore_original();
    let _ = execute!(std::io::stdout(), DisableMouseCapture);
    ratatui::restore();
    result
}

/// `mdviewer --install`
fn install(config: &Config) -> Result<()> {
    println!("Installing {APP_NAME} fonts and iTerm2 profiles:");
    let report = fonts::install(config.font_size)?;
    for line in report {
        println!("{line}");
    }
    println!(
        "\nDone. Font: {} {}pt (change it inside the viewer with F, + and -).",
        config.font.display_name(),
        config.font_size
    );
    Ok(())
}

/// If the app crashes ("panics"), also turn mouse reporting off and switch back
/// to the user's own iTerm2 profile, otherwise the shell would be left in a
/// strange state.
fn restore_terminal_on_crash() {
    let previous_handler = std::panic::take_hook();
    // A crash handler must be a closure (an inline function, `move |info| {...}`)
    // because it has to carry `previous_handler` with it.
    std::panic::set_hook(Box::new(move |info| {
        fonts::restore_original();
        let _ = execute!(std::io::stdout(), DisableMouseCapture);
        previous_handler(info);
    }));
}
