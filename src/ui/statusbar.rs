//! Bottom status bar: path │ size │ Ln │ Pg ............ version │ ©

use ratatui::Frame;
use ratatui::layout::{Constraint, Layout, Rect};
use ratatui::style::{Color, Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::Paragraph;
use unicode_width::UnicodeWidthStr;

use crate::app::App;

const SEP: &str = " │ ";

pub fn draw(f: &mut Frame, area: Rect, app: &App) {
    let bar = Style::default()
        .bg(Color::Rgb(40, 44, 52))
        .fg(Color::Rgb(200, 204, 212));
    let dim = bar.fg(Color::Rgb(130, 137, 151));

    let top_line = if app.total_lines() == 0 {
        0
    } else {
        app.scroll + 1
    };
    let left = vec![
        Span::styled(
            format!(" {}", app.display_path),
            bar.add_modifier(Modifier::BOLD),
        ),
        Span::styled(SEP, dim),
        Span::styled(app.size_text.clone(), bar),
        Span::styled(SEP, dim),
        Span::styled(format!("Ln {}/{}", top_line, app.total_lines()), bar),
        Span::styled(SEP, dim),
        Span::styled(
            format!("Pg {}/{}", app.current_page(), app.total_pages()),
            bar,
        ),
    ];
    let right_text = format!(
        "{} v{}{SEP}{} ",
        crate::APP_NAME,
        crate::APP_VERSION,
        app.copyright
    );
    let right_w = right_text.width() as u16;

    let [l, r] = Layout::horizontal([Constraint::Min(0), Constraint::Length(right_w)]).areas(area);
    f.render_widget(Paragraph::new(Line::from(left)).style(bar), l);
    f.render_widget(Paragraph::new(Line::styled(right_text, dim)).style(bar), r);
}
