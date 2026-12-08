//! app/keys.rs — what each key does.
//!
//! Keys go to the first of these that is active:
//!   1. the hotkeys popup  (only closing keys work)
//!   2. the `/` or `:` prompt (typing)
//!   3. the sidebar, when it has focus (Tab)
//!   4. the page
//!
//! When you add a key, also list it in src/ui/help.rs.

use ratatui::crossterm::event::{KeyCode, KeyEvent, KeyModifiers};

use super::{App, Prompt, PromptKind};
use crate::theme::ThemeName;

impl App {
    pub(crate) fn on_key(&mut self, key: KeyEvent) {
        // A status-bar message is shown until the next key press.
        self.message = None;

        if self.show_help {
            self.on_help_key(key);
            return;
        }
        if self.prompt.is_some() {
            self.on_prompt_key(key);
            return;
        }
        if self.sidebar.focused {
            let handled = self.on_sidebar_key(key);
            if handled {
                return;
            }
        }
        self.on_page_key(key);
    }

    /// While the hotkeys popup is open, keys only close it.
    fn on_help_key(&mut self, key: KeyEvent) {
        match key.code {
            KeyCode::Esc | KeyCode::Char('h') | KeyCode::Char('?') | KeyCode::Char('q') => {
                self.show_help = false;
            }
            _ => {}
        }
    }

    fn on_page_key(&mut self, key: KeyEvent) {
        let ctrl = key.modifiers.contains(KeyModifiers::CONTROL);
        let alt = key.modifiers.contains(KeyModifiers::ALT);
        let half_page = (self.view_height / 2).max(1) as isize;
        let has_sidebar = self.sidebar.toc.is_some();
        let sidebar_shown = self.sidebar.visible;

        match key.code {
            KeyCode::Char('q') => self.quit = true,
            KeyCode::Char('c') if ctrl => self.quit = true,

            // History. (Alt-← may arrive as Alt-b, depending on the iTerm2 profile.)
            KeyCode::Left if alt => self.go_back(),
            KeyCode::Right if alt => self.go_forward(),
            KeyCode::Char('b') if alt => self.go_back(),
            KeyCode::Char('f') if alt => self.go_forward(),
            KeyCode::Backspace | KeyCode::Char('H') => self.go_back(),
            KeyCode::Char('L') => self.go_forward(),

            // Scrolling and paging.
            KeyCode::Char('d') if ctrl => self.scroll_by(half_page),
            KeyCode::Char('u') if ctrl => self.scroll_by(-half_page),
            KeyCode::Down | KeyCode::Char('j') => self.scroll_by(1),
            KeyCode::Up | KeyCode::Char('k') => self.scroll_by(-1),
            KeyCode::PageDown | KeyCode::Char(' ') | KeyCode::Char('f') => self.page_down(),
            KeyCode::PageUp | KeyCode::Char('b') => self.page_up(),
            KeyCode::Home | KeyCode::Char('g') => self.scroll = 0,
            KeyCode::End | KeyCode::Char('G') => self.scroll = self.max_scroll(),
            KeyCode::Char(']') => self.next_heading(),
            KeyCode::Char('[') => self.previous_heading(),

            // Search.
            KeyCode::Char('/') => self.open_prompt(PromptKind::Search),
            KeyCode::Char('n') => self.next_match(),
            KeyCode::Char('N') => self.previous_match(),

            // Links.
            KeyCode::Char('.') => self.select_next_link(),
            KeyCode::Char(',') => self.select_previous_link(),
            KeyCode::Enter => self.follow_selected_link(),

            // Esc clears search highlights and the link selection.
            KeyCode::Esc => {
                self.clear_search();
                self.selected_link = None;
            }

            KeyCode::Char(':') => self.open_prompt(PromptKind::Command),
            KeyCode::Char('e') => self.request_edit(),

            // Font: F next font, + / - size. (`=` is `+` without Shift.)
            KeyCode::Char('F') => self.next_font(),
            KeyCode::Char('+') | KeyCode::Char('=') => self.change_font_size(1),
            KeyCode::Char('-') => self.change_font_size(-1),
            KeyCode::Char('h') | KeyCode::Char('?') => self.show_help = true,

            // Sidebar keys only do something in files that have a sidebar.
            KeyCode::Char('t') if has_sidebar => self.toggle_sidebar(),
            KeyCode::Char('T') if sidebar_shown => {
                self.switch_sidebar_side();
                self.remember_view_settings();
            }
            KeyCode::Tab if sidebar_shown => self.focus_sidebar(),

            _ => {} // any other key: ignore
        }
    }

    /// Keys while the sidebar has focus. Returns false for keys it doesn't use,
    /// so those still work on the page (e.g. Space for next page).
    fn on_sidebar_key(&mut self, key: KeyEvent) -> bool {
        let last_entry = self.toc_entry_count().saturating_sub(1);
        match key.code {
            KeyCode::Tab | KeyCode::Esc => self.sidebar.focused = false,
            KeyCode::Down | KeyCode::Char('j') => {
                self.sidebar.selected = (self.sidebar.selected + 1).min(last_entry);
            }
            KeyCode::Up | KeyCode::Char('k') => {
                self.sidebar.selected = self.sidebar.selected.saturating_sub(1);
            }
            KeyCode::Home | KeyCode::Char('g') => self.sidebar.selected = 0,
            KeyCode::End | KeyCode::Char('G') => self.sidebar.selected = last_entry,
            KeyCode::Enter => self.jump_to_entry(self.sidebar.selected),
            _ => return false,
        }
        true
    }

    // =======================================================================
    // The prompt: `/` search or `:` command
    // =======================================================================

    fn open_prompt(&mut self, kind: PromptKind) {
        self.prompt = Some(Prompt { kind, text: String::new() });
    }

    fn on_prompt_key(&mut self, key: KeyEvent) {
        let ctrl = key.modifiers.contains(KeyModifiers::CONTROL);
        let prompt = match &mut self.prompt {
            Some(prompt) => prompt,
            None => return,
        };
        match key.code {
            KeyCode::Esc => self.prompt = None,
            KeyCode::Char('c') if ctrl => self.prompt = None,
            KeyCode::Backspace => {
                // Backspace on an empty prompt closes it.
                if prompt.text.pop().is_none() {
                    self.prompt = None;
                }
            }
            KeyCode::Char(c) if !ctrl => prompt.text.push(c),
            KeyCode::Enter => self.submit_prompt(),
            _ => {}
        }
    }

    fn submit_prompt(&mut self) {
        // `take()` closes the prompt and gives us what was typed.
        let prompt = match self.prompt.take() {
            Some(prompt) => prompt,
            None => return,
        };
        match prompt.kind {
            PromptKind::Search => self.start_search(prompt.text),
            PromptKind::Command => self.run_command(prompt.text.trim()),
        }
    }

    /// `:` commands: `:42` goes to line 42, `:theme light` / `:theme dark`.
    fn run_command(&mut self, command: &str) {
        if command.is_empty() {
            return;
        }
        if let Ok(line_number) = command.parse::<usize>() {
            self.jump_to_line(line_number.saturating_sub(1)); // people count from 1
            return;
        }
        // Split "theme light" into the command word and the rest.
        let (word, argument) = match command.split_once(' ') {
            Some((word, rest)) => (word, rest.trim()),
            None => (command, ""),
        };
        match word {
            "theme" => match ThemeName::from_text(argument) {
                Some(name) => {
                    self.set_theme(name);
                    self.remember_view_settings();
                }
                None => self.message = Some("Use :theme dark or :theme light".to_string()),
            },
            _ => self.message = Some(format!("Unknown command: {command}")),
        }
    }
}
