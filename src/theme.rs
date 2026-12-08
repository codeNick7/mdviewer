//! theme.rs — all colours in one place.
//!
//! Two themes:
//!   dark  — body text uses the terminal's own colours (follows your iTerm2 profile)
//!   light — paints its own light background, so it works in a dark terminal too
//!
//! To change a colour, edit `dark()` or `light()`.
//! Colours are `rgb(red, green, blue)`, each 0–255.

use ratatui::style::{Color, Modifier, Style};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ThemeName {
    Dark,
    Light,
}

impl ThemeName {
    /// "dark" / "light" → ThemeName (None for anything else).
    pub fn from_text(text: &str) -> Option<ThemeName> {
        match text.trim().to_lowercase().as_str() {
            "dark" => Some(ThemeName::Dark),
            "light" => Some(ThemeName::Light),
            _ => None,
        }
    }

    pub fn as_text(self) -> &'static str {
        match self {
            ThemeName::Dark => "dark",
            ThemeName::Light => "light",
        }
    }
}

pub struct Theme {
    pub name: ThemeName,
    /// Painted under everything (dark: nothing, keeps the terminal's background).
    pub background: Style,
    pub text: Style,
    pub dim: Style,
    pub headings: [Style; 6],
    pub link: Style,
    pub code_inline: Style,
    pub code_block: Style,
    pub code_border: Style,
    /// Colour scheme name for highlighted code (one of syntect's built-in themes).
    pub syntax_theme: &'static str,
    pub quote_bar: Style,
    pub quote_text: Style,
    pub bullet: Style,
    pub table_border: Style,
    pub table_header: Style,
    pub rule: Style,
    pub image: Style,
    pub alert: [Style; 5], // note, tip, important, warning, caution
    /// Search matches, and the one `n`/`N` moved to.
    pub search_match: Style,
    pub search_current: Style,
    /// The link picked with `.` / `,`.
    pub link_selected: Style,
    /// Status bar: normal text, dim parts (separators, version), highlights (messages).
    pub status_bar: Style,
    pub status_dim: Style,
    pub status_accent: Style,
}

/// Short name for an RGB colour.
const fn rgb(r: u8, g: u8, b: u8) -> Color {
    Color::Rgb(r, g, b)
}

impl Theme {
    pub fn named(name: ThemeName) -> Theme {
        match name {
            ThemeName::Dark => Theme::dark(),
            ThemeName::Light => Theme::light(),
        }
    }

    pub fn dark() -> Theme {
        let bold = Modifier::BOLD;
        let dim = Style::new().fg(rgb(110, 117, 130));
        let status_bar = Style::new().bg(rgb(40, 44, 52)).fg(rgb(200, 204, 212));
        Theme {
            name: ThemeName::Dark,
            background: Style::new(),
            text: Style::new(),
            dim,
            headings: [
                Style::new().fg(rgb(97, 175, 239)).add_modifier(bold),
                Style::new().fg(rgb(198, 120, 221)).add_modifier(bold),
                Style::new().fg(rgb(229, 192, 123)).add_modifier(bold),
                Style::new().fg(rgb(152, 195, 121)).add_modifier(bold),
                Style::new().fg(rgb(86, 182, 194)).add_modifier(bold),
                Style::new().fg(rgb(171, 178, 191)).add_modifier(bold | Modifier::ITALIC),
            ],
            link: Style::new().fg(rgb(97, 175, 239)).add_modifier(Modifier::UNDERLINED),
            code_inline: Style::new().fg(rgb(238, 110, 168)).bg(rgb(56, 60, 70)),
            code_block: Style::new().fg(rgb(190, 196, 206)),
            code_border: dim,
            syntax_theme: "base16-ocean.dark",
            quote_bar: Style::new().fg(rgb(92, 99, 112)),
            quote_text: Style::new().fg(rgb(150, 157, 171)).add_modifier(Modifier::ITALIC),
            bullet: Style::new().fg(rgb(97, 175, 239)),
            table_border: dim,
            table_header: Style::new().add_modifier(bold),
            rule: dim,
            image: Style::new().fg(rgb(152, 195, 121)),
            alert: [
                Style::new().fg(rgb(97, 175, 239)).add_modifier(bold),
                Style::new().fg(rgb(152, 195, 121)).add_modifier(bold),
                Style::new().fg(rgb(198, 120, 221)).add_modifier(bold),
                Style::new().fg(rgb(229, 192, 123)).add_modifier(bold),
                Style::new().fg(rgb(224, 108, 117)).add_modifier(bold),
            ],
            search_match: Style::new().fg(rgb(30, 30, 30)).bg(rgb(229, 192, 123)),
            search_current: Style::new().fg(rgb(30, 30, 30)).bg(rgb(238, 110, 168)).add_modifier(bold),
            link_selected: Style::new().add_modifier(Modifier::REVERSED),
            status_bar,
            status_dim: status_bar.fg(rgb(130, 137, 151)),
            status_accent: status_bar.fg(rgb(229, 192, 123)).add_modifier(bold),
        }
    }

    pub fn light() -> Theme {
        let bold = Modifier::BOLD;
        let paper = rgb(250, 250, 247);
        let ink = rgb(36, 41, 47);
        let dim = Style::new().fg(rgb(120, 126, 136));
        let status_bar = Style::new().bg(rgb(226, 228, 232)).fg(rgb(50, 56, 64));
        Theme {
            name: ThemeName::Light,
            background: Style::new().bg(paper).fg(ink),
            text: Style::new().fg(ink),
            dim,
            headings: [
                Style::new().fg(rgb(9, 105, 218)).add_modifier(bold),
                Style::new().fg(rgb(130, 80, 223)).add_modifier(bold),
                Style::new().fg(rgb(154, 103, 0)).add_modifier(bold),
                Style::new().fg(rgb(26, 127, 55)).add_modifier(bold),
                Style::new().fg(rgb(27, 124, 131)).add_modifier(bold),
                Style::new().fg(rgb(87, 96, 106)).add_modifier(bold | Modifier::ITALIC),
            ],
            link: Style::new().fg(rgb(9, 105, 218)).add_modifier(Modifier::UNDERLINED),
            code_inline: Style::new().fg(rgb(191, 40, 110)).bg(rgb(234, 235, 238)),
            code_block: Style::new().fg(ink),
            code_border: dim,
            syntax_theme: "InspiredGitHub",
            quote_bar: Style::new().fg(rgb(190, 195, 202)),
            quote_text: Style::new().fg(rgb(96, 104, 114)).add_modifier(Modifier::ITALIC),
            bullet: Style::new().fg(rgb(9, 105, 218)),
            table_border: dim,
            table_header: Style::new().add_modifier(bold),
            rule: dim,
            image: Style::new().fg(rgb(26, 127, 55)),
            alert: [
                Style::new().fg(rgb(9, 105, 218)).add_modifier(bold),
                Style::new().fg(rgb(26, 127, 55)).add_modifier(bold),
                Style::new().fg(rgb(130, 80, 223)).add_modifier(bold),
                Style::new().fg(rgb(154, 103, 0)).add_modifier(bold),
                Style::new().fg(rgb(207, 34, 46)).add_modifier(bold),
            ],
            search_match: Style::new().fg(ink).bg(rgb(255, 223, 93)),
            search_current: Style::new().fg(rgb(255, 255, 255)).bg(rgb(191, 40, 110)).add_modifier(bold),
            link_selected: Style::new().add_modifier(Modifier::REVERSED),
            status_bar,
            status_dim: status_bar.fg(rgb(110, 116, 126)),
            status_accent: status_bar.fg(rgb(191, 40, 110)).add_modifier(bold),
        }
    }
}
