//! screenshots.rs — makes the README screenshots (test builds only).
//!
//! The app draws into ratatui's in-memory test terminal, and every character
//! cell is written to an SVG picture with its colours. So the screenshots show
//! exactly what the code draws, and can be made again after any change:
//!
//!     cargo test write_screenshots -- --ignored
//!
//! Output: docs/screenshots/*.png. We draw an SVG first (easy to write), then
//! turn it into a PNG at double size with macOS's built-in `sips` tool. PNG
//! because mdviewer itself (and most viewers) can't show SVG files.
//! Pictures inside documents and your chosen iTerm2 font are drawn by iTerm2
//! itself, so they don't appear here.

use std::fs;
use std::path::Path;
use std::process::Command;

use ratatui::Terminal;
use ratatui::backend::TestBackend;
use ratatui::buffer::{Buffer, Cell};
use ratatui::crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
use ratatui::style::{Color, Modifier};

use crate::app::App;
use crate::config::Config;
use crate::theme::ThemeName;

/// Size of one character cell in the picture, in SVG units (pixels).
const CELL_WIDTH: f64 = 8.4;
const CELL_HEIGHT: f64 = 18.0;
const FONT_SIZE: f64 = 14.0;
const PADDING: f64 = 14.0;
const TITLE_BAR: f64 = 30.0;
/// The PNG is drawn at double size so text stays sharp on high-resolution screens.
const PIXEL_SCALE: f64 = 2.0;
/// Colours used where the dark theme leaves the terminal's own colours.
const TERMINAL_BACKGROUND: &str = "#1e2127";
const TERMINAL_TEXT: &str = "#d7dae0";

// ===========================================================================
// The scenes
// ===========================================================================

#[test]
#[ignore]
fn write_screenshots() {
    let folder = Path::new("docs/screenshots");
    fs::create_dir_all(folder).unwrap();

    // 1. A long document: ToC sidebar built from headings, alerts, inline styles.
    let mut app = open("samples/features.md");
    let mut terminal = new_terminal(120, 34);
    draw(&mut terminal, &mut app);
    save(&terminal, folder, "overview", "mdviewer samples/features.md");

    // 2. Tables, lists and highlighted code further down.
    jump_headings(&mut terminal, &mut app, 3); // to "Loose list with paragraphs"
    save(&terminal, folder, "lists-code-tables", "mdviewer — lists, code and tables");

    // 3. Search: all matches highlighted, the current one in pink.
    let mut app = open("samples/basic.md");
    let mut terminal = new_terminal(100, 28);
    draw(&mut terminal, &mut app);
    press(&mut app, KeyCode::Char('/'));
    type_text(&mut app, "section");
    press(&mut app, KeyCode::Enter);
    press(&mut app, KeyCode::Char('n'));
    draw(&mut terminal, &mut app);
    save(&terminal, folder, "search", "mdviewer — search");

    // 4. The hotkeys popup.
    let mut app = open("samples/features.md");
    let mut terminal = new_terminal(120, 34);
    draw(&mut terminal, &mut app);
    press(&mut app, KeyCode::Char('h'));
    draw(&mut terminal, &mut app);
    save(&terminal, folder, "hotkeys", "mdviewer — hotkeys (h)");

    // 5. Light theme, sidebar on the right.
    let mut app = open("samples/features.md");
    let mut terminal = new_terminal(120, 34);
    app.set_theme(ThemeName::Light);
    draw(&mut terminal, &mut app);
    press(&mut app, KeyCode::Char('T'));
    jump_headings(&mut terminal, &mut app, 3);
    save(&terminal, folder, "light-theme", "mdviewer — :theme light");
}

/// Open a sample with default settings, no pictures, and a short path in the status bar.
fn open(file: &str) -> App {
    let mut app = App::open(Path::new(file), Config::default()).unwrap();
    app.images_enabled = false; // pictures are drawn by iTerm2, not by us
    app.display_path = file.to_string();
    app
}

fn new_terminal(width: u16, height: u16) -> Terminal<TestBackend> {
    Terminal::new(TestBackend::new(width, height)).unwrap()
}

fn draw(terminal: &mut Terminal<TestBackend>, app: &mut App) {
    terminal.draw(|frame| crate::ui::draw(frame, app)).unwrap();
}

fn press(app: &mut App, code: KeyCode) {
    app.on_key(KeyEvent::new(code, KeyModifiers::NONE));
}

fn type_text(app: &mut App, text: &str) {
    for c in text.chars() {
        press(app, KeyCode::Char(c));
    }
}

/// Jump down `count` headings with `]`, then redraw.
fn jump_headings(terminal: &mut Terminal<TestBackend>, app: &mut App, count: usize) {
    for _ in 0..count {
        press(app, KeyCode::Char(']'));
    }
    draw(terminal, app);
}

/// Write the screen as docs/screenshots/<name>.png (via a temporary SVG).
fn save(terminal: &Terminal<TestBackend>, folder: &Path, name: &str, title: &str) {
    let svg = buffer_to_svg(terminal.backend().buffer(), title);
    let svg_file = std::env::temp_dir().join(format!("mdviewer-screenshot-{name}.svg"));
    fs::write(&svg_file, svg).unwrap();

    let png_file = folder.join(format!("{name}.png"));
    let status = Command::new("sips")
        .args(["-s", "format", "png"])
        .arg(&svg_file)
        .arg("--out")
        .arg(&png_file)
        .output()
        .expect("sips (comes with macOS) is needed to make the PNG screenshots");
    assert!(status.status.success(), "sips failed for {name}");
    fs::remove_file(&svg_file).unwrap();
}

// ===========================================================================
// Screen buffer → SVG
// ===========================================================================

/// Draw the buffer as a macOS-style terminal window.
fn buffer_to_svg(buffer: &Buffer, title: &str) -> String {
    let columns = buffer.area.width as usize;
    let rows = buffer.area.height as usize;
    let width = columns as f64 * CELL_WIDTH + 2.0 * PADDING;
    let height = rows as f64 * CELL_HEIGHT + 2.0 * PADDING + TITLE_BAR;

    let mut svg = String::new();
    svg.push_str(&format!(
        "<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"{:.0}\" height=\"{:.0}\" \
         viewBox=\"0 0 {width:.1} {height:.1}\">\n",
        width * PIXEL_SCALE,
        height * PIXEL_SCALE
    ));
    svg.push_str(&format!(
        "<style>text {{ font-family: 'JetBrains Mono', 'SF Mono', Menlo, Consolas, monospace; \
         font-size: {FONT_SIZE}px; white-space: pre; }}</style>\n"
    ));
    // Window with a title bar and the three coloured buttons.
    svg.push_str(&format!(
        "<rect width=\"{width:.1}\" height=\"{height:.1}\" rx=\"10\" fill=\"{TERMINAL_BACKGROUND}\"/>\n"
    ));
    svg.push_str(&format!("<rect width=\"{width:.1}\" height=\"{TITLE_BAR}\" rx=\"10\" fill=\"#2c313a\"/>\n"));
    svg.push_str(&format!("<rect y=\"{}\" width=\"{width:.1}\" height=\"10\" fill=\"#2c313a\"/>\n", TITLE_BAR - 10.0));
    let button_colours = ["#ff5f57", "#febc2e", "#28c840"];
    for (index, colour) in button_colours.iter().enumerate() {
        svg.push_str(&format!("<circle cx=\"{}\" cy=\"15\" r=\"6\" fill=\"{colour}\"/>\n", 20.0 + index as f64 * 20.0));
    }
    svg.push_str(&format!(
        "<text x=\"{:.1}\" y=\"20\" fill=\"#9da5b4\" text-anchor=\"middle\" style=\"font-size: 12px\">{}</text>\n",
        width / 2.0,
        xml_escape(title)
    ));

    for row in 0..rows {
        draw_row_backgrounds(&mut svg, buffer, row as u16);
    }
    for row in 0..rows {
        draw_row_text(&mut svg, buffer, row as u16);
    }
    svg.push_str("</svg>\n");
    svg
}

fn cell_left(column: u16) -> f64 {
    PADDING + column as f64 * CELL_WIDTH
}

fn cell_top(row: u16) -> f64 {
    TITLE_BAR + PADDING + row as f64 * CELL_HEIGHT
}

/// Background colours: one rectangle per run of cells with the same colour.
fn draw_row_backgrounds(svg: &mut String, buffer: &Buffer, row: u16) {
    let mut column = 0;
    while column < buffer.area.width {
        let colour = background_of(&buffer[(column, row)]);
        let start = column;
        while column < buffer.area.width && background_of(&buffer[(column, row)]) == colour {
            column += 1;
        }
        if colour != TERMINAL_BACKGROUND {
            let run_width = (column - start) as f64 * CELL_WIDTH;
            svg.push_str(&format!(
                "<rect x=\"{:.1}\" y=\"{:.1}\" width=\"{run_width:.1}\" height=\"{CELL_HEIGHT}\" fill=\"{colour}\"/>\n",
                cell_left(start),
                cell_top(row)
            ));
        }
    }
}

/// Text: one <text> per run of cells with the same look. Every character gets
/// its own x position, so columns line up whatever font the viewer has.
fn draw_row_text(svg: &mut String, buffer: &Buffer, row: u16) {
    let mut column = 0;
    while column < buffer.area.width {
        let cell = &buffer[(column, row)];
        if cell.symbol() == " " || cell.symbol().is_empty() {
            column += 1;
            continue;
        }
        let look = text_look(cell);
        let mut text = String::new();
        let mut positions: Vec<String> = Vec::new();
        while column < buffer.area.width {
            let cell = &buffer[(column, row)];
            if cell.symbol().is_empty() {
                column += 1; // the second half of a wide character (日)
                continue;
            }
            if cell.symbol() == " " || text_look(cell) != look {
                break;
            }
            text.push_str(&xml_escape(cell.symbol()));
            positions.push(format!("{:.1}", cell_left(column)));
            column += 1;
        }
        let baseline = cell_top(row) + CELL_HEIGHT * 0.74;
        svg.push_str(&format!(
            "<text x=\"{}\" y=\"{baseline:.1}\" fill=\"{}\"{}>{}</text>\n",
            positions.join(" "),
            look.colour,
            look.attributes,
            text
        ));
    }
}

#[derive(PartialEq)]
struct TextLook {
    colour: String,
    attributes: String,
}

fn text_look(cell: &Cell) -> TextLook {
    let mut attributes = String::new();
    if cell.modifier.contains(Modifier::BOLD) {
        attributes.push_str(" font-weight=\"bold\"");
    }
    if cell.modifier.contains(Modifier::ITALIC) {
        attributes.push_str(" font-style=\"italic\"");
    }
    if cell.modifier.contains(Modifier::UNDERLINED) {
        attributes.push_str(" text-decoration=\"underline\"");
    } else if cell.modifier.contains(Modifier::CROSSED_OUT) {
        attributes.push_str(" text-decoration=\"line-through\"");
    }
    let colour = if cell.modifier.contains(Modifier::REVERSED) {
        colour_hex(cell.bg, TERMINAL_BACKGROUND)
    } else {
        colour_hex(cell.fg, TERMINAL_TEXT)
    };
    TextLook { colour, attributes }
}

fn background_of(cell: &Cell) -> String {
    if cell.modifier.contains(Modifier::REVERSED) {
        colour_hex(cell.fg, TERMINAL_TEXT)
    } else {
        colour_hex(cell.bg, TERMINAL_BACKGROUND)
    }
}

/// ratatui colour → "#rrggbb". `Reset` means "the terminal's own colour".
fn colour_hex(colour: Color, terminal_default: &str) -> String {
    match colour {
        Color::Rgb(red, green, blue) => format!("#{red:02x}{green:02x}{blue:02x}"),
        Color::Black => "#1e2127".to_string(),
        Color::Red => "#e06c75".to_string(),
        Color::Green => "#98c379".to_string(),
        Color::Yellow => "#e5c07b".to_string(),
        Color::Blue => "#61afef".to_string(),
        Color::Magenta => "#c678dd".to_string(),
        Color::Cyan => "#56b6c2".to_string(),
        Color::White | Color::Gray => "#d7dae0".to_string(),
        _ => terminal_default.to_string(),
    }
}

fn xml_escape(text: &str) -> String {
    let mut out = String::new();
    for c in text.chars() {
        match c {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            c => out.push(c),
        }
    }
    out
}
