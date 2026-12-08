//! fonts.rs — the viewer's own font, via iTerm2 profiles.
//!
//! A terminal program can't load a font itself: iTerm2 draws every character.
//! What it *can* do is ask iTerm2 to switch the window to another profile:
//!
//!     ESC ] 1337 ; SetProfile=<name> BEL
//!
//! So `mdviewer --install`:
//!   1. copies the fonts bundled in this program (JetBrains Mono, IBM Plex Mono)
//!      to ~/Library/Fonts, unless they are already installed (Monaco comes with macOS);
//!   2. writes three iTerm2 "dynamic profiles" — mdviewer-jetbrains, mdviewer-plex,
//!      mdviewer-monaco — that copy your current profile (colours etc.) and only
//!      change the font. iTerm2 picks the file up by itself.
//!
//! While the viewer runs, it switches to the chosen profile, and switches back to
//! your original profile when it quits (also after a crash, and while $EDITOR runs).
//! Font size changes rewrite the profiles file; iTerm2 reloads it.

use std::fs;
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::sync::Mutex;

/// The three fonts the user can pick.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FontChoice {
    JetBrains,
    Plex,
    Monaco,
}

pub const ALL_FONTS: [FontChoice; 3] = [FontChoice::JetBrains, FontChoice::Plex, FontChoice::Monaco];

impl FontChoice {
    /// Names accepted on the command line and in the config file.
    pub fn from_text(text: &str) -> Option<FontChoice> {
        match text.trim().to_lowercase().as_str() {
            "jetbrains" | "jetbrains-mono" | "jetbrainsmono" => Some(FontChoice::JetBrains),
            "plex" | "ibm-plex" | "ibm-plex-mono" | "ibmplexmono" => Some(FontChoice::Plex),
            "monaco" => Some(FontChoice::Monaco),
            _ => None,
        }
    }

    pub fn as_text(self) -> &'static str {
        match self {
            FontChoice::JetBrains => "jetbrains",
            FontChoice::Plex => "plex",
            FontChoice::Monaco => "monaco",
        }
    }

    pub fn display_name(self) -> &'static str {
        match self {
            FontChoice::JetBrains => "JetBrains Mono",
            FontChoice::Plex => "IBM Plex Mono",
            FontChoice::Monaco => "Monaco",
        }
    }

    /// The name iTerm2 uses for the font (read from the font files).
    fn postscript_name(self) -> &'static str {
        match self {
            FontChoice::JetBrains => "JetBrainsMono-Regular",
            FontChoice::Plex => "IBMPlexMono",
            FontChoice::Monaco => "Monaco",
        }
    }

    pub fn profile_name(self) -> String {
        format!("mdviewer-{}", self.as_text())
    }

    /// The next font, for the `F` key: JetBrains → Plex → Monaco → JetBrains.
    pub fn next(self) -> FontChoice {
        match self {
            FontChoice::JetBrains => FontChoice::Plex,
            FontChoice::Plex => FontChoice::Monaco,
            FontChoice::Monaco => FontChoice::JetBrains,
        }
    }
}

// ===========================================================================
// Fonts bundled inside the program
// ===========================================================================

struct BundledFont {
    file_name: &'static str,
    /// `include_bytes!` copies the file into the program when it is compiled.
    bytes: &'static [u8],
}

const BUNDLED_FONTS: [BundledFont; 8] = [
    BundledFont {
        file_name: "JetBrainsMono-Regular.ttf",
        bytes: include_bytes!("../assets/fonts/jetbrains-mono/JetBrainsMono-Regular.ttf"),
    },
    BundledFont {
        file_name: "JetBrainsMono-Bold.ttf",
        bytes: include_bytes!("../assets/fonts/jetbrains-mono/JetBrainsMono-Bold.ttf"),
    },
    BundledFont {
        file_name: "JetBrainsMono-Italic.ttf",
        bytes: include_bytes!("../assets/fonts/jetbrains-mono/JetBrainsMono-Italic.ttf"),
    },
    BundledFont {
        file_name: "JetBrainsMono-BoldItalic.ttf",
        bytes: include_bytes!("../assets/fonts/jetbrains-mono/JetBrainsMono-BoldItalic.ttf"),
    },
    BundledFont {
        file_name: "IBMPlexMono-Regular.ttf",
        bytes: include_bytes!("../assets/fonts/ibm-plex-mono/IBMPlexMono-Regular.ttf"),
    },
    BundledFont {
        file_name: "IBMPlexMono-Bold.ttf",
        bytes: include_bytes!("../assets/fonts/ibm-plex-mono/IBMPlexMono-Bold.ttf"),
    },
    BundledFont {
        file_name: "IBMPlexMono-Italic.ttf",
        bytes: include_bytes!("../assets/fonts/ibm-plex-mono/IBMPlexMono-Italic.ttf"),
    },
    BundledFont {
        file_name: "IBMPlexMono-BoldItalic.ttf",
        bytes: include_bytes!("../assets/fonts/ibm-plex-mono/IBMPlexMono-BoldItalic.ttf"),
    },
];

fn home() -> Option<PathBuf> {
    match std::env::var("HOME") {
        Ok(home) if !home.is_empty() => Some(PathBuf::from(home)),
        _ => None,
    }
}

/// Is a font file installed for this user or for everyone?
fn font_is_installed(file_name: &str, user_fonts: &Path) -> bool {
    let places = [user_fonts.to_path_buf(), PathBuf::from("/Library/Fonts"), PathBuf::from("/System/Library/Fonts")];
    for folder in places {
        if folder.join(file_name).exists() {
            return true;
        }
    }
    false
}

/// `mdviewer --install`: install missing fonts and write the iTerm2 profiles.
/// Returns a report, one line per step, for printing.
pub fn install(font_size: u16) -> io::Result<Vec<String>> {
    let home = match home() {
        Some(home) => home,
        None => return Err(io::Error::other("HOME is not set")),
    };
    let mut report = Vec::new();

    let user_fonts = home.join("Library").join("Fonts");
    fs::create_dir_all(&user_fonts)?;
    for font in &BUNDLED_FONTS {
        if font_is_installed(font.file_name, &user_fonts) {
            report.push(format!("  ✓ {} (already installed)", font.file_name));
        } else {
            fs::write(user_fonts.join(font.file_name), font.bytes)?;
            report.push(format!("  + {} (installed to ~/Library/Fonts)", font.file_name));
        }
    }
    if font_is_installed("Monaco.ttf", &user_fonts) {
        report.push("  ✓ Monaco.ttf (comes with macOS)".to_string());
    } else {
        report.push("  ! Monaco.ttf not found — the monaco choice will use iTerm2's fallback font".to_string());
    }

    let file = write_profiles(font_size)?;
    report.push(format!("  + iTerm2 profiles written: {}", file.display()));
    Ok(report)
}

// ===========================================================================
// iTerm2 dynamic profiles
// ===========================================================================

fn profiles_file() -> Option<PathBuf> {
    let home = home()?;
    Some(home.join("Library/Application Support/iTerm2/DynamicProfiles/mdviewer.json"))
}

pub fn profiles_installed() -> bool {
    match profiles_file() {
        Some(file) => file.exists(),
        None => false,
    }
}

/// The profile the user had when this terminal session started.
fn original_profile_name() -> String {
    match std::env::var("ITERM_PROFILE") {
        // Never inherit from our own profiles.
        Ok(name) if !name.is_empty() && !name.starts_with("mdviewer-") => name,
        _ => "Default".to_string(),
    }
}

/// Write (or rewrite) the three profiles with the given font size.
pub fn write_profiles(font_size: u16) -> io::Result<PathBuf> {
    let file = match profiles_file() {
        Some(file) => file,
        None => return Err(io::Error::other("HOME is not set")),
    };
    if let Some(folder) = file.parent() {
        fs::create_dir_all(folder)?;
    }
    fs::write(&file, profiles_json(&original_profile_name(), font_size))?;
    Ok(file)
}

/// The JSON text iTerm2 expects. Written by hand: it's small and fixed.
fn profiles_json(parent: &str, font_size: u16) -> String {
    let mut profiles = Vec::new();
    for font in ALL_FONTS {
        let font_setting = format!("{} {}", font.postscript_name(), font_size);
        profiles.push(format!(
            "    {{\n      \"Name\": \"{name}\",\n      \"Guid\": \"{name}\",\n      \
             \"Dynamic Profile Parent Name\": \"{parent}\",\n      \"Normal Font\": \"{font}\",\n      \
             \"Non Ascii Font\": \"{font}\",\n      \"Tags\": [\"mdviewer\"]\n    }}",
            name = font.profile_name(),
            parent = json_escape(parent),
            font = font_setting,
        ));
    }
    format!("{{\n  \"Profiles\": [\n{}\n  ]\n}}\n", profiles.join(",\n"))
}

fn json_escape(text: &str) -> String {
    let mut out = String::new();
    for c in text.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            c if (c as u32) < 0x20 => out.push(' '),
            c => out.push(c),
        }
    }
    out
}

// ===========================================================================
// Switching profiles while running
// ===========================================================================

/// The profile to go back to. Kept in a global so the crash handler can reach it.
/// (`Mutex` = safe to use from anywhere; None = we never switched.)
static RESTORE_TO: Mutex<Option<String>> = Mutex::new(None);

/// Ask iTerm2 to switch this window to `profile`.
fn set_profile(profile: &str) {
    let mut out = io::stdout();
    let _ = write!(out, "\x1b]1337;SetProfile={profile}\x07");
    let _ = out.flush();
}

/// Switch to the viewer's font. Remembers the original profile the first time.
pub fn use_font(font: FontChoice) {
    if let Ok(mut restore_to) = RESTORE_TO.lock() {
        if restore_to.is_none() {
            *restore_to = Some(original_profile_name());
        }
    }
    set_profile(&font.profile_name());
}

/// Switch back to the user's own profile (on quit, on crash, before $EDITOR).
pub fn restore_original() {
    if let Ok(restore_to) = RESTORE_TO.lock() {
        if let Some(profile) = restore_to.as_ref() {
            set_profile(profile);
        }
    }
}

/// True when we may switch fonts: inside iTerm2, profiles installed.
pub fn can_switch() -> bool {
    crate::images::terminal_supports_images() && profiles_installed()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_and_cycling() {
        assert_eq!(FontChoice::from_text("JetBrains-Mono"), Some(FontChoice::JetBrains));
        assert_eq!(FontChoice::from_text("ibm-plex-mono"), Some(FontChoice::Plex));
        assert_eq!(FontChoice::from_text("comic"), None);
        assert_eq!(FontChoice::JetBrains.next().next().next(), FontChoice::JetBrains);
        assert_eq!(FontChoice::Plex.profile_name(), "mdviewer-plex");
    }

    #[test]
    fn profiles_json_has_three_profiles_with_size() {
        let json = profiles_json("My \"Work\" Profile", 15);
        assert_eq!(json.matches("\"Name\": \"mdviewer-").count(), 3);
        assert!(json.contains("\"Normal Font\": \"JetBrainsMono-Regular 15\""));
        assert!(json.contains("\"Normal Font\": \"IBMPlexMono 15\""));
        assert!(json.contains("\"Normal Font\": \"Monaco 15\""));
        assert!(json.contains("\"Dynamic Profile Parent Name\": \"My \\\"Work\\\" Profile\""));
    }

    /// Prints the profiles JSON, to check it with a JSON tool:
    /// `cargo test print_profiles_json -- --ignored --nocapture`
    #[test]
    #[ignore]
    fn print_profiles_json() {
        println!("{}", profiles_json("Default", 14));
    }

    #[test]
    fn bundled_fonts_are_real_font_files() {
        for font in &BUNDLED_FONTS {
            // TrueType files start with 00 01 00 00.
            assert_eq!(&font.bytes[0..4], &[0, 1, 0, 0], "{}", font.file_name);
        }
    }
}
