//! Screen layout: content area + status bar.

mod statusbar;

use ratatui::Frame;
use ratatui::layout::{Constraint, Layout};
use ratatui::text::Line;
use ratatui::widgets::Paragraph;

use crate::app::App;

pub fn draw(f: &mut Frame, app: &mut App) {
    let [content, status] =
        Layout::vertical([Constraint::Min(1), Constraint::Length(1)]).areas(f.area());

    app.view_height = content.height as usize;

    let end = (app.scroll + app.view_height).min(app.lines.len());
    let visible: Vec<Line> = app.lines[app.scroll.min(end)..end]
        .iter()
        .map(|l| Line::raw(l.as_str()))
        .collect();
    f.render_widget(Paragraph::new(visible), content);

    statusbar::draw(f, status, app);
}
