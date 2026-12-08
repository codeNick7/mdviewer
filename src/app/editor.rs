//! app/editor.rs — live reload, and `e` to edit the file in your editor.
//!
//! Live reload: the main loop wakes up every half second; if the file's
//! "last modified" time changed, the file is read again and the view stays at
//! the same place.
//!
//! Editing: the viewer gives the terminal back (normal screen, normal font),
//! runs $VISUAL or $EDITOR (or `vi`), waits for it to close, takes the terminal
//! again and reloads the file.

use std::io;
use std::process::Command;

use anyhow::Result;
use ratatui::DefaultTerminal;
use ratatui::crossterm::event::{DisableMouseCapture, EnableMouseCapture};
use ratatui::crossterm::execute;
use ratatui::crossterm::terminal::{EnterAlternateScreen, LeaveAlternateScreen, disable_raw_mode, enable_raw_mode};

use super::{App, Jump, modified_time};
use crate::fonts;

impl App {
    /// Reload the file if it changed on disk since we read it.
    pub(super) fn reload_if_changed(&mut self) {
        let now = modified_time(&self.path);
        if now.is_none() || now == self.modified {
            return; // unchanged, or deleted (keep showing what we have)
        }
        self.reload();
        self.message = Some("File changed on disk — reloaded".to_string());
    }

    /// Read the file again, keeping the reading position and sidebar choices.
    fn reload(&mut self) {
        let scroll = self.scroll;
        let sidebar_visible = self.sidebar.visible;
        let path = self.path.clone();
        match self.load(&path) {
            Ok(()) => {
                self.pending_jump = Some(Jump::Line(scroll));
                // Keep the sidebar hidden if the user hid it. (A new sidebar
                // decision is still made for the new content.)
                if !sidebar_visible && self.sidebar.toc.is_some() {
                    self.sidebar.visible = false;
                }
            }
            Err(error) => self.message = Some(format!("Reload failed: {error}")),
        }
    }

    pub(super) fn request_edit(&mut self) {
        self.edit_requested = true;
    }

    /// Suspend the viewer, run the editor on the file, then come back.
    pub(super) fn open_in_editor(&mut self, terminal: &mut DefaultTerminal) -> Result<()> {
        let (program, arguments) = editor_command();

        // The editor runs with your own profile (font), then ours comes back.
        fonts::restore_original();
        leave_terminal()?;
        let result = Command::new(&program).args(&arguments).arg(&self.path).status();
        enter_terminal()?;
        if self.fonts_active {
            fonts::use_font(self.config.font);
        }
        terminal.clear()?; // redraw everything
        self.image_drawer.forget_screen();

        match result {
            Ok(_) => {
                self.reload();
            }
            Err(error) => self.message = Some(format!("Could not start editor '{program}': {error}")),
        }
        Ok(())
    }
}

/// The editor to run: $VISUAL, else $EDITOR, else `vi`. A value like
/// "code --wait" is split into the program and its arguments.
fn editor_command() -> (String, Vec<String>) {
    let mut setting = String::new();
    for variable in ["VISUAL", "EDITOR"] {
        if let Ok(value) = std::env::var(variable) {
            if !value.trim().is_empty() {
                setting = value;
                break;
            }
        }
    }
    if setting.is_empty() {
        setting = "vi".to_string();
    }
    let mut words = Vec::new();
    for word in setting.split_whitespace() {
        words.push(word.to_string());
    }
    let program = words.remove(0); // safe: `setting` is not empty, so there is a first word
    (program, words)
}

/// Give the terminal back to the shell for a while (same as on quit).
fn leave_terminal() -> io::Result<()> {
    execute!(io::stdout(), DisableMouseCapture, LeaveAlternateScreen)?;
    disable_raw_mode()
}

/// Take the terminal again (same as at start).
fn enter_terminal() -> io::Result<()> {
    enable_raw_mode()?;
    execute!(io::stdout(), EnterAlternateScreen, EnableMouseCapture)
}
