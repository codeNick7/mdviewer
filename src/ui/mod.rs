//! ui/ — draws one frame of the screen from the app's state.
//!
//!   ┌──────────┬──────────────────────────────┐
//!   │ sidebar  │  page (rendered lines)       │   sidebar can be left or right,
//!   │ (ToC)    │                              │   or hidden
//!   ├──────────┴──────────────────────────────┤
//!   │ status bar                              │
//!   └─────────────────────────────────────────┘
//!
//! `draw` is called by the main loop (app.rs) before waiting for each key/mouse
//! event. Drawing never changes the document; it only reads `App` (plus
//! remembers where things were drawn, for mouse clicks).

mod help;
pub mod sidebar;
mod statusbar;

use ratatui::Frame;
use ratatui::layout::{Constraint, Layout, Rect};
use ratatui::style::Style;
use ratatui::text::Line;
use ratatui::widgets::{Block, Paragraph};

use crate::app::{App, Side};

/// Blank columns on each side of the page text.
const PAGE_MARGIN: u16 = 2;

pub fn draw(frame: &mut Frame, app: &mut App) {
    // The theme's background under everything (the dark theme keeps the terminal's own).
    frame.render_widget(Block::new().style(app.theme.background), frame.area());

    // Bottom row for the status bar, the rest for sidebar + page.
    let [main_area, status_area] = Layout::vertical([Constraint::Min(1), Constraint::Length(1)]).areas(frame.area());

    // Decide once, when the file opens, whether there is a sidebar (needs the
    // screen size to know whether the document is longer than 2 pages).
    if !app.sidebar.decided {
        let full_width = main_area.width.saturating_sub(2 * PAGE_MARGIN) as usize;
        app.decide_sidebar(full_width, main_area.height as usize);
    }

    let (page_area, sidebar_area) = split_sidebar(app, main_area);
    app.sidebar.rect = sidebar_area.unwrap_or_default(); // remembered for mouse clicks

    // The page text, with a margin on both sides.
    let text_area = Rect {
        x: page_area.x + PAGE_MARGIN,
        y: page_area.y,
        width: page_area.width.saturating_sub(2 * PAGE_MARGIN),
        height: page_area.height,
    };
    app.view_height = text_area.height as usize;
    app.page_rect = text_area; // remembered for mouse clicks on links
    app.ensure_layout(text_area.width as usize); // re-wraps only if the width changed
    app.apply_pending_jump(); // e.g. "#section" of a file just opened from a link
    draw_page(frame, text_area, app);
    highlight_search_matches(frame, text_area, app);
    highlight_selected_link(frame, text_area, app);

    if let Some(area) = sidebar_area {
        sidebar::draw(frame, area, app);
    }
    statusbar::draw(frame, status_area, app);

    // The hotkeys popup is drawn last, on top of everything.
    if app.show_help {
        help::draw(frame, app);
    }
}

/// Split the main area into (page, sidebar). The sidebar is None when hidden.
fn split_sidebar(app: &App, main_area: Rect) -> (Rect, Option<Rect>) {
    if !app.sidebar.visible {
        return (main_area, None);
    }
    let width = sidebar::width(app, main_area.width);
    match app.sidebar.side {
        Side::Left => {
            let [sidebar_area, page_area] =
                Layout::horizontal([Constraint::Length(width), Constraint::Min(1)]).areas(main_area);
            (page_area, Some(sidebar_area))
        }
        Side::Right => {
            let [page_area, sidebar_area] =
                Layout::horizontal([Constraint::Min(1), Constraint::Length(width)]).areas(main_area);
            (page_area, Some(sidebar_area))
        }
    }
}

/// Draw the rendered lines that fit on screen, starting at `app.scroll`.
fn draw_page(frame: &mut Frame, area: Rect, app: &App) {
    let all_lines = &app.rendered.lines;
    let first = app.scroll.min(all_lines.len());
    let last = (app.scroll + app.view_height).min(all_lines.len());

    let mut visible: Vec<Line> = Vec::new();
    for index in first..last {
        visible.push(all_lines[index].to_line());
    }
    frame.render_widget(Paragraph::new(visible), area);
}

/// Paint the search matches that are on screen (the current one stands out).
fn highlight_search_matches(frame: &mut Frame, area: Rect, app: &App) {
    for (index, found) in app.search.matches.iter().enumerate() {
        let is_current = app.search.current == Some(index);
        let style = if is_current { app.theme.search_current } else { app.theme.search_match };
        paint_columns(frame, area, app, found.line, found.start, found.end, style);
    }
}

/// Paint the link picked with `.` / `,`.
fn highlight_selected_link(frame: &mut Frame, area: Rect, app: &App) {
    let selected = match app.selected_link {
        Some(link) => link,
        None => return,
    };
    let link = &app.rendered.lines[selected.line].links[selected.index];
    paint_columns(frame, area, app, selected.line, link.start, link.end, app.theme.link_selected);
}

/// Restyle columns `start..end` of rendered line `line`, if it is on screen.
/// This changes the colours already drawn, not the text.
fn paint_columns(frame: &mut Frame, area: Rect, app: &App, line: usize, start: usize, end: usize, style: Style) {
    let on_screen = line >= app.scroll && line < app.scroll + area.height as usize;
    if !on_screen || start >= area.width as usize {
        return;
    }
    let end = end.min(area.width as usize);
    let cells = Rect {
        x: area.x + start as u16,
        y: area.y + (line - app.scroll) as u16,
        width: (end - start) as u16,
        height: 1,
    };
    frame.buffer_mut().set_style(cells, style);
}

#[cfg(test)]
mod tests {
    use std::path::Path;

    use ratatui::Terminal;
    use ratatui::backend::TestBackend;

    use crate::app::App;
    use crate::config::Config;
    use crate::theme::ThemeName;

    /// Everything on screen as plain text.
    fn screen_text(terminal: &Terminal<TestBackend>) -> String {
        let buffer = terminal.backend().buffer();
        let mut text = String::new();
        for y in 0..buffer.area.height {
            for x in 0..buffer.area.width {
                text.push_str(buffer[(x, y)].symbol());
            }
            text.push('\n');
        }
        text
    }

    /// Draw every sample at many screen sizes, with popup, sidebar and both
    /// themes: nothing may crash (e.g. a width calculation going below zero).
    #[test]
    fn draws_at_all_sizes_without_crashing() {
        let sizes = [(10, 4), (24, 8), (40, 12), (80, 24), (120, 40), (200, 60)];
        for file in ["samples/basic.md", "samples/features.md", "samples/second.md"] {
            for (width, height) in sizes {
                let mut app = App::open(Path::new(file), Config::default()).unwrap();
                let mut terminal = Terminal::new(TestBackend::new(width, height)).unwrap();
                terminal.draw(|frame| super::draw(frame, &mut app)).unwrap();
                app.show_help = true;
                terminal.draw(|frame| super::draw(frame, &mut app)).unwrap();
                app.show_help = false;
                app.set_theme(ThemeName::Light);
                terminal.draw(|frame| super::draw(frame, &mut app)).unwrap();
            }
        }
    }

    #[test]
    fn help_popup_uses_two_columns_on_short_screens() {
        let mut app = App::open(Path::new("samples/basic.md"), Config::default()).unwrap();
        app.show_help = true;

        let mut tall = Terminal::new(TestBackend::new(100, 60)).unwrap();
        tall.draw(|frame| super::draw(frame, &mut app)).unwrap();
        let text = screen_text(&tall);
        assert!(text.contains("Navigation") && text.contains("General"));

        let mut short = Terminal::new(TestBackend::new(140, 30)).unwrap();
        short.draw(|frame| super::draw(frame, &mut app)).unwrap();
        let text = screen_text(&short);
        // Both the first and the last section fit, because of the two columns.
        assert!(text.contains("Navigation") && text.contains("General"), "{text}");
    }

    #[test]
    fn status_bar_and_sidebar_show_up() {
        let mut app = App::open(Path::new("samples/features.md"), Config::default()).unwrap();
        let mut terminal = Terminal::new(TestBackend::new(100, 20)).unwrap();
        terminal.draw(|frame| super::draw(frame, &mut app)).unwrap();
        let text = screen_text(&terminal);
        assert!(text.contains("features.md"));
        assert!(text.contains("mdviewer v"));
        assert!(text.contains("CONTENTS (auto)"), "features.md is > 2 pages at 20 rows:\n{text}");
    }
}
