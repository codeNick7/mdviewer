//! ui/statusbar.rs — the bar at the bottom of the screen:
//!
//!  ~/docs/README.md │ 12.4 KB │ Ln 120/842 │ Pg 3/21 ........ mdviewer v0.1.0 │ © 2026 codeNick7

use ratatui::Frame;
use ratatui::layout::{Constraint, Layout, Rect};
use ratatui::style::{Color, Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::Paragraph;
use unicode_width::UnicodeWidthStr;

use crate::app::App;

const SEPARATOR: &str = " │ ";

pub fn draw(frame: &mut Frame, area: Rect, app: &App) {
    let bar = Style::new().bg(Color::Rgb(40, 44, 52)).fg(Color::Rgb(200, 204, 212));
    let dim = bar.fg(Color::Rgb(130, 137, 151));

    // Left side: file, size, position.
    let top_line = if app.total_lines() == 0 { 0 } else { app.scroll + 1 }; // 1-based for humans
    let left = vec![
        Span::styled(format!(" {}", app.display_path), bar.add_modifier(Modifier::BOLD)),
        Span::styled(SEPARATOR, dim),
        Span::styled(app.size_text.clone(), bar),
        Span::styled(SEPARATOR, dim),
        Span::styled(format!("Ln {}/{}", top_line, app.total_lines()), bar),
        Span::styled(SEPARATOR, dim),
        Span::styled(format!("Pg {}/{}", app.current_page(), app.total_pages()), bar),
    ];

    // Right side: version and copyright.
    let right = format!("{} v{}{SEPARATOR}{} ", crate::APP_NAME, crate::APP_VERSION, app.copyright);
    let right_width = right.width() as u16;

    // Split the bar: the right part gets exactly its width, the left gets the rest.
    let [left_area, right_area] = Layout::horizontal([Constraint::Min(0), Constraint::Length(right_width)]).areas(area);
    frame.render_widget(Paragraph::new(Line::from(left)).style(bar), left_area);
    frame.render_widget(Paragraph::new(Line::styled(right, dim)).style(bar), right_area);
}
