//! ui/sidebar.rs — draws the table-of-contents sidebar.
//!
//!   │ CONTENTS (auto)      │
//!   │                      │
//!   │ Introduction         │
//!  ▌│   Installing         │  ← "▌" marks the section you are reading
//!   │   Keys               │
//!
//! The sidebar's state (which entry is selected, its scroll offset, left/right)
//! lives in `app.sidebar` (app.rs). This file only draws it.

use ratatui::Frame;
use ratatui::layout::Rect;
use ratatui::style::{Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, Borders, Paragraph};
use unicode_width::{UnicodeWidthChar, UnicodeWidthStr};

use crate::app::{App, Side};
use crate::toc::{TocEntry, TocSource};

const MIN_WIDTH: u16 = 20;
const MAX_WIDTH: u16 = 40;

/// Sidebar width: wide enough for the longest entry, but between 20 and 40
/// columns and never more than a third of the screen.
pub fn width(app: &App, screen_width: u16) -> u16 {
    let mut longest = 0;
    if let Some(toc) = &app.sidebar.toc {
        for entry in &toc.entries {
            let entry_width = entry.level * 2 + entry.title.width(); // 2 spaces per indent
            longest = longest.max(entry_width);
        }
    }
    let limit = (screen_width / 3).clamp(MIN_WIDTH, MAX_WIDTH);
    let wanted = (longest + 4) as u16; // + marker, padding and border
    wanted.clamp(MIN_WIDTH, limit)
}

pub fn draw(frame: &mut Frame, area: Rect, app: &mut App) {
    // A border line on the side that faces the page.
    let border_side = match app.sidebar.side {
        Side::Left => Borders::RIGHT,
        Side::Right => Borders::LEFT,
    };
    let border = Block::new().borders(border_side).border_style(app.theme.dim);
    let inner = border.inner(area);
    frame.render_widget(border, area);
    if inner.height < 2 || inner.width < 4 {
        return; // too small to show anything useful
    }

    draw_header(frame, inner, app);

    // The entry list starts 2 rows down (header + blank row).
    let list_area = Rect { x: inner.x, y: inner.y + 2, width: inner.width, height: inner.height.saturating_sub(2) };
    app.sidebar.list_rect = list_area; // remembered for mouse clicks

    // First update the sidebar's scroll position, then draw.
    // (Rust doesn't let us change `app` while we hold references into it for
    // drawing, so the two steps are kept apart.)
    keep_highlight_visible(app, list_area.height as usize);
    draw_entries(frame, list_area, app);
}

fn draw_header(frame: &mut Frame, inner: Rect, app: &App) {
    let theme = &app.theme;
    let style = if app.sidebar.focused {
        theme.headings[0] // bright when the sidebar has keyboard focus
    } else {
        theme.dim.add_modifier(Modifier::BOLD)
    };
    let mut title = " CONTENTS (auto)";
    if let Some(toc) = &app.sidebar.toc {
        if toc.source == TocSource::File {
            title = " CONTENTS";
        }
    }
    let header_area = Rect { x: inner.x, y: inner.y, width: inner.width, height: 1 };
    frame.render_widget(Paragraph::new(Line::styled(title, style)), header_area);
}

/// Scroll the sidebar list so the highlighted entry is on screen.
/// Highlighted = the selected entry when the sidebar has focus, otherwise the
/// section currently being read.
fn keep_highlight_visible(app: &mut App, rows: usize) {
    let entry_count = match &app.sidebar.toc {
        Some(toc) => toc.entries.len(),
        None => 0,
    };
    let highlight = if app.sidebar.focused { Some(app.sidebar.selected) } else { app.current_entry() };

    let sidebar = &mut app.sidebar;
    if let Some(index) = highlight {
        if index < sidebar.offset {
            sidebar.offset = index; // above the visible part: scroll up
        } else if rows > 0 && index >= sidebar.offset + rows {
            sidebar.offset = index + 1 - rows; // below: scroll down
        }
    }
    // Don't scroll past the end of the list.
    sidebar.offset = sidebar.offset.min(entry_count.saturating_sub(rows));
}

fn draw_entries(frame: &mut Frame, area: Rect, app: &App) {
    let toc = match &app.sidebar.toc {
        Some(toc) => toc,
        None => return,
    };
    let current = app.current_entry();
    let rows = area.height as usize;
    let first = app.sidebar.offset;
    let last = (first + rows).min(toc.entries.len());
    let text_width = area.width.saturating_sub(1) as usize; // 1 column for the "▌" marker

    let mut lines: Vec<Line> = Vec::new();
    for index in first..last {
        let entry = &toc.entries[index];
        let is_current = current == Some(index);
        let is_selected = app.sidebar.focused && index == app.sidebar.selected;
        let found_on_page = matches!(app.sidebar.lines.get(index), Some(Some(_)));

        let style = entry_style(app, entry, is_current, is_selected, found_on_page);
        let marker = if is_current { Span::styled("▌", app.theme.bullet) } else { Span::raw(" ") };
        let indented_title = format!("{}{}", "  ".repeat(entry.level), entry.title);
        let text = truncate(&indented_title, text_width);
        lines.push(Line::from(vec![marker, Span::styled(text, style)]));
    }
    frame.render_widget(Paragraph::new(lines), area);
}

fn entry_style(app: &App, entry: &TocEntry, is_current: bool, is_selected: bool, found_on_page: bool) -> Style {
    let theme = &app.theme;
    let mut style = if !found_on_page {
        theme.dim // link target not found: grey, clicking does nothing
    } else if is_current {
        theme.headings[0]
    } else if entry.level == 0 {
        Style::new()
    } else {
        theme.quote_text.remove_modifier(Modifier::ITALIC) // sub-entries a bit dimmer
    };
    if is_selected {
        style = style.add_modifier(Modifier::REVERSED);
    }
    style
}

/// Cut `text` to `max` columns, ending with '…' when it had to be shortened.
fn truncate(text: &str, max: usize) -> String {
    if text.width() <= max {
        return text.to_string();
    }
    let mut out = String::new();
    let mut used = 0;
    for ch in text.chars() {
        let char_width = ch.width().unwrap_or(0);
        if used + char_width + 1 > max {
            break; // +1 leaves room for the '…'
        }
        out.push(ch);
        used += char_width;
    }
    out.push('…');
    out
}

#[cfg(test)]
mod tests {
    use super::truncate;

    #[test]
    fn truncation() {
        assert_eq!(truncate("short", 10), "short");
        assert_eq!(truncate("a long title", 6), "a lon…");
        assert_eq!(truncate("日本語です", 5), "日本…");
    }
}
