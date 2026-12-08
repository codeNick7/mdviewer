//! config.rs — the settings file, ~/.config/mdviewer/config.toml
//!
//! It looks like this (a tiny subset of the TOML format, read and written by us):
//!
//!   font = "jetbrains"     # jetbrains, plex or monaco
//!   font_size = 14
//!   theme = "dark"         # dark or light
//!   sidebar = "left"       # left or right
//!
//! Settings changed inside the app (font, size, theme, sidebar side) are saved
//! back here, so the next start looks the same. A missing file or a line we
//! don't understand just means "use the default".

use std::fs;
use std::io;
use std::path::PathBuf;

use crate::app::Side;
use crate::fonts::FontChoice;
use crate::theme::ThemeName;

pub const MIN_FONT_SIZE: u16 = 8;
pub const MAX_FONT_SIZE: u16 = 36;

#[derive(Debug, Clone, PartialEq)]
pub struct Config {
    pub font: FontChoice,
    pub font_size: u16,
    pub theme: ThemeName,
    pub sidebar: Side,
    /// Where to save. None = don't save (used by tests).
    pub file: Option<PathBuf>,
}

impl Default for Config {
    fn default() -> Config {
        Config { font: FontChoice::JetBrains, font_size: 14, theme: ThemeName::Dark, sidebar: Side::Left, file: None }
    }
}

impl Config {
    /// Read the settings file (defaults for anything missing).
    pub fn load() -> Config {
        let file = config_file_path();
        let mut config = Config { file: file.clone(), ..Config::default() };
        if let Some(path) = &file {
            if let Ok(text) = fs::read_to_string(path) {
                config.apply_text(&text);
            }
        }
        config
    }

    /// Save the settings (does nothing for a config without a file, e.g. in tests).
    pub fn save(&self) -> io::Result<()> {
        let path = match &self.file {
            Some(path) => path,
            None => return Ok(()),
        };
        if let Some(folder) = path.parent() {
            fs::create_dir_all(folder)?;
        }
        fs::write(path, self.to_text())
    }

    /// Read `key = value` lines. Unknown keys and bad values are skipped.
    fn apply_text(&mut self, text: &str) {
        for line in text.lines() {
            let line = strip_comment(line).trim();
            let (key, value) = match line.split_once('=') {
                Some((key, value)) => (key.trim(), unquote(value.trim())),
                None => continue,
            };
            match key {
                "font" => {
                    if let Some(font) = FontChoice::from_text(&value) {
                        self.font = font;
                    }
                }
                "font_size" => {
                    if let Ok(size) = value.parse::<u16>() {
                        self.font_size = size.clamp(MIN_FONT_SIZE, MAX_FONT_SIZE);
                    }
                }
                "theme" => {
                    if let Some(theme) = ThemeName::from_text(&value) {
                        self.theme = theme;
                    }
                }
                "sidebar" => match value.as_str() {
                    "left" => self.sidebar = Side::Left,
                    "right" => self.sidebar = Side::Right,
                    _ => {}
                },
                _ => {} // unknown setting: ignore
            }
        }
    }

    fn to_text(&self) -> String {
        let sidebar = match self.sidebar {
            Side::Left => "left",
            Side::Right => "right",
        };
        format!(
            "# mdviewer settings (also changed from inside the app)\n\
             font = \"{}\"       # jetbrains, plex or monaco\n\
             font_size = {}\n\
             theme = \"{}\"           # dark or light\n\
             sidebar = \"{}\"         # left or right\n",
            self.font.as_text(),
            self.font_size,
            self.theme.as_text(),
            sidebar
        )
    }
}

/// ~/.config/mdviewer/config.toml (or $XDG_CONFIG_HOME/mdviewer/config.toml).
fn config_file_path() -> Option<PathBuf> {
    if let Ok(folder) = std::env::var("XDG_CONFIG_HOME") {
        if !folder.is_empty() {
            return Some(PathBuf::from(folder).join("mdviewer").join("config.toml"));
        }
    }
    let home = std::env::var("HOME").ok()?; // `?`: no HOME → no config file
    Some(PathBuf::from(home).join(".config").join("mdviewer").join("config.toml"))
}

/// Everything before a '#' that is not inside quotes.
fn strip_comment(line: &str) -> &str {
    let mut in_quotes = false;
    for (index, c) in line.char_indices() {
        if c == '"' {
            in_quotes = !in_quotes;
        } else if c == '#' && !in_quotes {
            return &line[..index];
        }
    }
    line
}

/// `"dark"` → `dark`.
fn unquote(value: &str) -> String {
    let trimmed = value.trim();
    if trimmed.len() >= 2 && trimmed.starts_with('"') && trimmed.ends_with('"') {
        return trimmed[1..trimmed.len() - 1].to_string();
    }
    trimmed.to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_settings_and_ignores_junk() {
        let mut config = Config::default();
        config.apply_text(
            "# comment\nfont = \"plex\"  # nice\nfont_size = 99\ntheme = 'x'\ntheme = \"light\"\nsidebar = right\nnonsense\ncolour = blue\n",
        );
        assert_eq!(config.font, FontChoice::Plex);
        assert_eq!(config.font_size, MAX_FONT_SIZE); // 99 is clamped
        assert_eq!(config.theme, ThemeName::Light);
        assert_eq!(config.sidebar, Side::Right);
    }

    #[test]
    fn written_text_reads_back_the_same() {
        let config = Config {
            font: FontChoice::Monaco,
            font_size: 17,
            theme: ThemeName::Light,
            sidebar: Side::Right,
            file: None,
        };
        let mut read_back = Config::default();
        read_back.apply_text(&config.to_text());
        assert_eq!(read_back, config);
    }

    #[test]
    fn saving_without_a_file_does_nothing() {
        assert!(Config::default().save().is_ok());
    }
}
