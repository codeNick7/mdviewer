//! ui/statusbar.rs — the bar at the bottom of the screen:
//!
//!  ~/docs/README.md │ 12.4 KB │ Ln 120/842 │ Pg 3/21 ........ mdviewer v0.1.0 │ © 2026 codeNick7

use ratatui::Frame;
use ratatui::layout::{Constraint, Layout, Rect};
use ratatui::style::Modifier;
use ratatui::text::{Line, Span};
use ratatui::widgets::Paragraph;
use unicode_width::UnicodeWidthStr;

use crate::app::{App, PromptKind};

const SEPARATOR: &str = " │ ";

pub fn draw(frame: &mut Frame, area: Rect, app: &App) {
    let bar = app.theme.status_bar;
    let dim = app.theme.status_dim;
    let accent = app.theme.status_accent;

    // While typing a search or command, the whole bar is the input line.
    if let Some(prompt) = &app.prompt {
        let symbol = match prompt.kind {
            PromptKind::Search => "/",
            PromptKind::Command => ":",
        };
        let line = Line::from(vec![
            Span::styled(format!(" {symbol}"), accent),
            Span::styled(prompt.text.clone(), bar),
            Span::styled("▏", accent), // cursor
        ]);
        frame.render_widget(Paragraph::new(line).style(bar), area);
        return;
    }

    // Left side: a message if there is one, otherwise file, size and position.
    let mut left: Vec<Span> = Vec::new();
    match &app.message {
        Some(message) => left.push(Span::styled(format!(" {message}"), accent)),
        None => {
            let top_line = if app.total_lines() == 0 { 0 } else { app.scroll + 1 }; // 1-based for humans
            left.push(Span::styled(format!(" {}", app.display_path), bar.add_modifier(Modifier::BOLD)));
            left.push(Span::styled(SEPARATOR, dim));
            left.push(Span::styled(app.size_text.clone(), bar));
            left.push(Span::styled(SEPARATOR, dim));
            left.push(Span::styled(format!("Ln {}/{}", top_line, app.total_lines()), bar));
            left.push(Span::styled(SEPARATOR, dim));
            left.push(Span::styled(format!("Pg {}/{}", app.current_page(), app.total_pages()), bar));
        }
    }
    // While a search is active: "Match 3/17".
    if !app.search.matches.is_empty() {
        let current = match app.search.current {
            Some(index) => (index + 1).to_string(),
            None => "-".to_string(),
        };
        left.push(Span::styled(SEPARATOR, dim));
        left.push(Span::styled(format!("Match {current}/{}", app.search.matches.len()), accent));
    }

    // Right side: version and copyright.
    let right = format!("{} v{}{SEPARATOR}{} ", crate::APP_NAME, crate::APP_VERSION, app.copyright);
    let right_width = right.width() as u16;

    // Split the bar: the right part gets exactly its width, the left gets the rest.
    let [left_area, right_area] = Layout::horizontal([Constraint::Min(0), Constraint::Length(right_width)]).areas(area);
    frame.render_widget(Paragraph::new(Line::from(left)).style(bar), left_area);
    frame.render_widget(Paragraph::new(Line::styled(right, dim)).style(bar), right_area);
}
