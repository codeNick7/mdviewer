//! app/font_keys.rs — `F` switches font, `+` / `-` change its size, and settings
//! changed in the app are saved to the config file (config.rs).
//!
//! The font itself is switched by iTerm2 (see fonts.rs). When the font or its
//! size changes, the character cells change size, the terminal reports a resize,
//! and the document is laid out again by itself.

use std::time::{Duration, Instant};

use super::App;
use crate::config::{MAX_FONT_SIZE, MIN_FONT_SIZE};
use crate::fonts;

impl App {
    /// `F`: JetBrains Mono → IBM Plex Mono → Monaco → …
    pub(super) fn next_font(&mut self) {
        self.config.font = self.config.font.next();
        self.save_config();
        if self.fonts_active {
            fonts::use_font(self.config.font);
        }
        self.show_font_message();
    }

    /// `+` / `-`: change the font size by `step` points.
    pub(super) fn change_font_size(&mut self, step: i32) {
        let new_size = (self.config.font_size as i32 + step).clamp(MIN_FONT_SIZE as i32, MAX_FONT_SIZE as i32);
        if new_size as u16 == self.config.font_size {
            return; // already at the smallest / largest size
        }
        self.config.font_size = new_size as u16;
        self.save_config();
        if self.fonts_active {
            // iTerm2 reloads the rewritten profiles file by itself; we also
            // re-select the profile a moment later so the new size is used.
            match fonts::write_profiles(self.config.font_size) {
                Ok(_) => self.profile_refresh_at = Some(Instant::now() + Duration::from_millis(600)),
                Err(error) => self.message = Some(format!("Could not update the font size: {error}")),
            }
        }
        if self.message.is_none() {
            self.show_font_message();
        }
    }

    /// Called by the main loop: re-select our profile once iTerm2 has had time
    /// to reload it after a size change.
    pub(super) fn refresh_profile_if_due(&mut self) {
        if let Some(due) = self.profile_refresh_at {
            if Instant::now() >= due {
                self.profile_refresh_at = None;
                fonts::use_font(self.config.font);
            }
        }
    }

    fn show_font_message(&mut self) {
        let mut text = format!("Font: {} {}pt", self.config.font.display_name(), self.config.font_size);
        if !self.fonts_active {
            text.push_str(" (saved; shown in iTerm2 after `mdviewer --install`)");
        }
        self.message = Some(text);
    }

    /// Remember sidebar side and theme in the config, then save it.
    pub(super) fn remember_view_settings(&mut self) {
        self.config.sidebar = self.sidebar.side;
        self.config.theme = self.theme.name;
        self.save_config();
    }

    fn save_config(&mut self) {
        if let Err(error) = self.config.save() {
            self.message = Some(format!("Could not save settings: {error}"));
        }
    }
}
