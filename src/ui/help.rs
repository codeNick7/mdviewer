//! ui/help.rs — the hotkeys popup (opened with `h` or `?`, closed with `Esc`).
//!
//!        ╭──────────── Hotkeys ────────────╮
//!        │ Navigation                      │
//!        │   ↑ ↓  j k     scroll one line  │
//!        │   ...                           │
//!        ╰───────── Esc to close ──────────╯
//!
//! To add a key to the popup, add a line to one of the lists below.
//! (The key itself is handled in app.rs → on_key.)

use ratatui::Frame;
use ratatui::layout::{Alignment, Rect};
use ratatui::style::Modifier;
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, BorderType, Borders, Clear, Paragraph};
use unicode_width::UnicodeWidthStr;

use crate::app::App;

/// (keys, what they do)
type KeyLine = (&'static str, &'static str);

const NAVIGATION: [KeyLine; 7] = [
    ("↑ ↓   j k", "scroll one line"),
    ("mouse wheel", "scroll three lines"),
    ("Space  PgDn  f", "next page"),
    ("b  PgUp", "previous page"),
    ("Ctrl-d  Ctrl-u", "half page down / up"),
    ("g Home  /  G End", "top / bottom"),
    ("]  [", "next / previous heading"),
];

const SIDEBAR: [KeyLine; 5] = [
    ("t", "show / hide sidebar"),
    ("T", "move sidebar left / right"),
    ("Tab", "focus sidebar"),
    ("↑ ↓  Enter  Esc", "in sidebar: move, jump, back"),
    ("click", "jump to section"),
];

const SEARCH: [KeyLine; 3] =
    [("/", "search (Enter: go, Esc: cancel)"), ("n  N", "next / previous match"), ("Esc", "clear highlights")];

const LINKS: [KeyLine; 5] = [
    ("click", "follow link"),
    (".  ,", "select next / previous link"),
    ("Enter", "follow selected link"),
    ("Backspace  H", "back"),
    ("L", "forward"),
];

const FONT: [KeyLine; 2] = [("F", "next font (JetBrains, Plex, Monaco)"), ("+  -", "font size up / down")];

const GENERAL: [KeyLine; 5] = [
    (":42", "go to line 42"),
    (":theme light", "light theme (or dark)"),
    ("e", "edit in $EDITOR (reloads after)"),
    ("h  ?", "this help"),
    ("q  Ctrl-c", "quit"),
];

/// A section of the popup: its title and its key lines.
type Section = (&'static str, &'static [KeyLine]);

const SECTIONS: [Section; 6] = [
    ("Navigation", &NAVIGATION),
    ("Search", &SEARCH),
    ("Links", &LINKS),
    ("Sidebar", &SIDEBAR),
    ("Font", &FONT),
    ("General", &GENERAL),
];

/// Gap between the two columns, and the space for border + padding around them.
const COLUMN_GAP: usize = 4;
const FRAME_WIDTH: usize = 4;

/// One column of the popup, ready to draw.
struct Column<'a> {
    lines: Vec<Line<'a>>,
    width: usize,
}

pub fn draw(frame: &mut Frame, app: &App) {
    let theme = &app.theme;
    let screen = frame.area();

    // One column if it fits on the screen, otherwise two side by side.
    let mut columns: Vec<Column> = Vec::new();
    if sections_height(&SECTIONS) + 2 <= screen.height as usize {
        columns.push(build_column(&SECTIONS, app));
    } else {
        let split = best_split(&SECTIONS);
        columns.push(build_column(&SECTIONS[..split], app));
        columns.push(build_column(&SECTIONS[split..], app));
    }

    // Box size: columns + gaps + border and padding; centred on the screen.
    let mut content_width = 0;
    let mut tallest = 0;
    for column in &columns {
        content_width += column.width;
        tallest = tallest.max(column.lines.len());
    }
    content_width += (columns.len() - 1) * COLUMN_GAP;
    let width = ((content_width + FRAME_WIDTH) as u16).min(screen.width);
    let height = ((tallest + 2) as u16).min(screen.height);
    let area =
        Rect { x: screen.x + (screen.width - width) / 2, y: screen.y + (screen.height - height) / 2, width, height };

    let border = Block::new()
        .borders(Borders::ALL)
        .border_type(BorderType::Rounded)
        .border_style(theme.dim)
        .title(Line::styled(" Hotkeys ", theme.headings[0]).alignment(Alignment::Center))
        .title_bottom(Line::styled(" Esc to close ", theme.dim).alignment(Alignment::Center));

    frame.render_widget(Clear, area); // wipe what's underneath the box
    frame.render_widget(border.style(theme.background), area);

    // Draw the columns left to right inside the box.
    let right_edge = area.x + area.width.saturating_sub(2);
    let mut x = area.x + 2;
    for column in columns {
        let column_area = Rect {
            x,
            y: area.y + 1,
            width: (column.width as u16).min(right_edge.saturating_sub(x)),
            height: area.height.saturating_sub(2),
        };
        frame.render_widget(Paragraph::new(column.lines), column_area);
        x += (column.width + COLUMN_GAP) as u16;
    }
}

/// The lines of some sections, with the key column as wide as the widest key
/// *in these sections* (so each column is only as wide as it needs to be).
fn build_column<'a>(sections: &[Section], app: &'a App) -> Column<'a> {
    let theme = &app.theme;
    let mut key_width = 0;
    let mut action_width = 0;
    for (_, keys) in sections {
        for (key, action) in keys.iter() {
            key_width = key_width.max(key.width());
            action_width = action_width.max(action.width());
        }
    }
    key_width += 3; // space between keys and their description

    let mut lines: Vec<Line> = Vec::new();
    for (index, (title, keys)) in sections.iter().enumerate() {
        if index > 0 {
            lines.push(Line::raw(""));
        }
        lines.push(Line::styled(*title, theme.headings[2]));
        for (key, action) in keys.iter() {
            let padding = " ".repeat(key_width - key.width());
            lines.push(Line::from(vec![
                Span::styled(format!("  {key}{padding}"), theme.bullet.add_modifier(Modifier::BOLD)),
                Span::raw(*action),
            ]));
        }
    }
    Column { lines, width: 2 + key_width + action_width }
}

/// Rows needed for some sections: a title plus its keys each, blank lines between.
fn sections_height(sections: &[Section]) -> usize {
    let mut rows = 0;
    for (index, (_, keys)) in sections.iter().enumerate() {
        if index > 0 {
            rows += 1;
        }
        rows += 1 + keys.len();
    }
    rows
}

/// Where to split the sections into two columns so both are about equally tall.
fn best_split(sections: &[Section]) -> usize {
    let mut best = 1;
    let mut best_height = usize::MAX;
    for split in 1..sections.len() {
        let taller = sections_height(&sections[..split]).max(sections_height(&sections[split..]));
        if taller < best_height {
            best_height = taller;
            best = split;
        }
    }
    best
}
