//! Screen layout: content area + status bar.

mod statusbar;

use ratatui::Frame;
use ratatui::layout::{Constraint, Layout, Margin};
use ratatui::text::Line;
use ratatui::widgets::Paragraph;

use crate::app::App;

/// Blank columns on each side of the text.
const SIDE_MARGIN: u16 = 2;

pub fn draw(f: &mut Frame, app: &mut App) {
    let [content, status] =
        Layout::vertical([Constraint::Min(1), Constraint::Length(1)]).areas(f.area());
    let text_area = content.inner(Margin {
        horizontal: SIDE_MARGIN,
        vertical: 0,
    });

    app.ensure_layout(text_area.width as usize);
    app.view_height = text_area.height as usize;

    let lines = &app.rendered.lines;
    let end = (app.scroll + app.view_height).min(lines.len());
    let visible: Vec<Line> = lines[app.scroll.min(end)..end]
        .iter()
        .map(|l| l.to_line())
        .collect();
    f.render_widget(Paragraph::new(visible), text_area);

    statusbar::draw(f, status, app);
}
