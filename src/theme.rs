//! theme.rs — all colours in one place.
//!
//! Body text uses the terminal's own text colour (so it follows your iTerm2
//! profile); everything else is styled here. To change a colour, edit `dark()`.
//! Colours are `rgb(red, green, blue)`, each 0–255.

use ratatui::style::{Color, Modifier, Style};

pub struct Theme {
    pub text: Style,
    pub dim: Style,
    pub headings: [Style; 6],
    pub link: Style,
    pub code_inline: Style,
    pub code_block: Style,
    pub code_border: Style,
    pub quote_bar: Style,
    pub quote_text: Style,
    pub bullet: Style,
    pub table_border: Style,
    pub table_header: Style,
    pub rule: Style,
    pub image: Style,
    pub alert: [Style; 5], // note, tip, important, warning, caution
}

/// Short name for an RGB colour.
const fn rgb(r: u8, g: u8, b: u8) -> Color {
    Color::Rgb(r, g, b)
}

impl Theme {
    pub fn dark() -> Self {
        let bold = Modifier::BOLD;
        let dim = Style::new().fg(rgb(110, 117, 130));
        Self {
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
        }
    }
}
