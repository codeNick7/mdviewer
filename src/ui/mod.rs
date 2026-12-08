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

pub mod sidebar;
mod statusbar;

use ratatui::Frame;
use ratatui::layout::{Constraint, Layout, Rect};
use ratatui::text::Line;
use ratatui::widgets::Paragraph;

use crate::app::{App, Side};

/// Blank columns on each side of the page text.
const PAGE_MARGIN: u16 = 2;

pub fn draw(frame: &mut Frame, app: &mut App) {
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
    app.ensure_layout(text_area.width as usize); // re-wraps only if the width changed
    draw_page(frame, text_area, app);

    if let Some(area) = sidebar_area {
        sidebar::draw(frame, area, app);
    }
    statusbar::draw(frame, status_area, app);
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
