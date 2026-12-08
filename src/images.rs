//! images.rs — showing pictures with iTerm2's inline image protocol.
//!
//! How it works:
//!   1. When a file is opened, we read the size (in pixels) of every local image.
//!   2. The renderer reserves enough blank lines for each image (`Placement`).
//!   3. After each frame is drawn, we send iTerm2 a special escape code with the
//!      picture for every image on screen, and iTerm2 paints it over those blank
//!      cells. The code looks like this:
//!
//!      `ESC ] 1337 ; File=inline=1;width=COLS;height=ROWS;... : <base64 data> BEL`
//!
//!   4. A picture that is partly scrolled off screen is cropped first, so it never
//!      spills over the status bar.
//!   5. When pictures move (scrolling), the cells they used to cover are blanked,
//!      otherwise iTerm2 would keep showing the old picture there.
//!
//! Remote images (http…) are not downloaded; they show as a placeholder line.

use std::collections::HashMap;
use std::fs;
use std::io::{self, Write};
use std::path::{Path, PathBuf};

use image::{DynamicImage, ImageFormat};
use ratatui::buffer::Buffer;
use ratatui::layout::Rect;
use ratatui::style::Color;

/// Pixel size of one terminal cell (one character). Used to turn image pixels into rows/columns.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CellSize {
    pub width: u32,
    pub height: u32,
}

impl CellSize {
    /// Ask the terminal for its size in pixels and in cells. If it doesn't say,
    /// assume a typical 8×17 pixel cell.
    pub fn detect() -> CellSize {
        let fallback = CellSize { width: 8, height: 17 };
        let size = match ratatui::crossterm::terminal::window_size() {
            Ok(size) => size,
            Err(_) => return fallback,
        };
        if size.width == 0 || size.height == 0 || size.columns == 0 || size.rows == 0 {
            return fallback;
        }
        CellSize { width: (size.width / size.columns) as u32, height: (size.height / size.rows) as u32 }
    }
}

/// An image the renderer has placed in the document.
#[derive(Debug, Clone, PartialEq)]
pub struct Placement {
    /// First rendered line of the image, and its left column on that line.
    pub line: usize,
    pub column: usize,
    /// Size in cells.
    pub rows: usize,
    pub columns: usize,
    /// The file to show.
    pub path: PathBuf,
}

/// How many cells an image of `pixel_width × pixel_height` should take: as wide as
/// it naturally is (but at most `max_columns`), and at most `max_rows` tall,
/// keeping its proportions.
pub fn size_in_cells(
    pixel_width: u32,
    pixel_height: u32,
    cell: CellSize,
    max_columns: usize,
    max_rows: usize,
) -> (usize, usize) {
    if pixel_width == 0 || pixel_height == 0 {
        return (1, 1);
    }
    let natural_columns = pixel_width.div_ceil(cell.width) as usize;
    let mut columns = natural_columns.clamp(1, max_columns.max(1));
    let mut rows = rows_for_columns(columns, pixel_width, pixel_height, cell);

    if rows > max_rows {
        // Too tall: limit the height and make it narrower to keep the shape.
        rows = max_rows.max(1);
        let height_px = rows as f64 * cell.height as f64;
        let width_px = height_px * pixel_width as f64 / pixel_height as f64;
        columns = ((width_px / cell.width as f64).floor() as usize).max(1);
    }
    (columns, rows)
}

fn rows_for_columns(columns: usize, pixel_width: u32, pixel_height: u32, cell: CellSize) -> usize {
    let width_px = columns as f64 * cell.width as f64;
    let height_px = width_px * pixel_height as f64 / pixel_width as f64;
    ((height_px / cell.height as f64).ceil() as usize).max(1)
}

/// The part of an image that is on screen right now.
#[derive(Debug, Clone, PartialEq)]
pub struct OnScreen {
    pub path: PathBuf,
    /// Top-left screen cell where the visible part starts.
    pub x: u16,
    pub y: u16,
    pub columns: u16,
    /// Full image height, the rows cut off at the top, and the rows shown.
    pub total_rows: u16,
    pub hidden_top_rows: u16,
    pub visible_rows: u16,
}

impl OnScreen {
    pub fn area(&self) -> Rect {
        Rect { x: self.x, y: self.y, width: self.columns, height: self.visible_rows }
    }

    fn is_cropped(&self) -> bool {
        self.visible_rows < self.total_rows
    }
}

/// Which parts of the placements are visible when line `scroll` is at the top of `page`.
pub fn visible_parts(placements: &[Placement], scroll: usize, page: Rect) -> Vec<OnScreen> {
    let mut visible = Vec::new();
    let screen_top = scroll;
    let screen_bottom = scroll + page.height as usize; // first line below the screen
    for placement in placements {
        let image_top = placement.line;
        let image_bottom = placement.line + placement.rows;
        if image_bottom <= screen_top || image_top >= screen_bottom {
            continue; // entirely off screen
        }
        if placement.column >= page.width as usize {
            continue;
        }
        let first_visible = image_top.max(screen_top);
        let last_visible = image_bottom.min(screen_bottom); // exclusive
        let columns = placement.columns.min(page.width as usize - placement.column);
        visible.push(OnScreen {
            path: placement.path.clone(),
            x: page.x + placement.column as u16,
            y: page.y + (first_visible - scroll) as u16,
            columns: columns as u16,
            total_rows: placement.rows as u16,
            hidden_top_rows: (first_visible - image_top) as u16,
            visible_rows: (last_visible - first_visible) as u16,
        });
    }
    visible
}

/// Keeps what's on screen and caches decoded pictures between frames.
#[derive(Default)]
pub struct ImageDrawer {
    /// What we drew last time, and the screen layout it was drawn for.
    shown: Vec<OnScreen>,
    shown_for: String,
    /// Decoded pictures (only needed for cropping).
    decoded: HashMap<PathBuf, DynamicImage>,
    /// Ready-to-send escape codes for cropped pictures, by (path, size, crop).
    cropped: HashMap<String, String>,
}

impl ImageDrawer {
    /// Called after every frame. `layout_key` describes anything that may have
    /// drawn over the images (popup open, sidebar moved…): if it changes, the
    /// images are sent again even if they didn't move.
    pub fn update(&mut self, now: Vec<OnScreen>, layout_key: String, buffer: &Buffer) -> io::Result<()> {
        if now == self.shown && layout_key == self.shown_for {
            return Ok(()); // nothing moved: iTerm2 still shows them
        }
        let mut out = io::stdout().lock();
        self.erase_old(&now, buffer, &mut out)?;
        for image in &now {
            let code = self.escape_code(image);
            if let Some(code) = code {
                // Move the cursor to the image's top-left cell, then send the picture.
                write!(out, "\x1b[{};{}H", image.y + 1, image.x + 1)?;
                out.write_all(code.as_bytes())?;
            }
        }
        out.flush()?;
        self.shown = now;
        self.shown_for = layout_key;
        Ok(())
    }

    /// Forget what is on screen (e.g. after the editor ran or the screen was cleared).
    pub fn forget_screen(&mut self) {
        self.shown.clear();
        self.shown_for.clear();
    }

    /// Blank the cells old pictures covered, where the new frame has nothing.
    /// (Cells where the new frame has text were already overwritten by ratatui.)
    fn erase_old(&self, now: &[OnScreen], buffer: &Buffer, out: &mut impl Write) -> io::Result<()> {
        for old in &self.shown {
            let area = old.area().intersection(buffer.area);
            for y in area.top()..area.bottom() {
                for x in area.left()..area.right() {
                    if is_inside_any(x, y, now) {
                        continue; // a picture will be drawn here again anyway
                    }
                    let cell = &buffer[(x, y)];
                    if cell.symbol() != " " {
                        continue;
                    }
                    write!(out, "\x1b[{};{}H", y + 1, x + 1)?;
                    write_background(out, cell.bg)?;
                    out.write_all(b" \x1b[0m")?;
                }
            }
        }
        Ok(())
    }

    /// The iTerm2 escape code for one visible image (None if it can't be read).
    fn escape_code(&mut self, image: &OnScreen) -> Option<String> {
        if !image.is_cropped() {
            // Fully visible: send the original file; iTerm2 scales it.
            let bytes = fs::read(&image.path).ok()?;
            return Some(iterm_image(&bytes, &file_name(&image.path), image.columns, image.visible_rows));
        }
        let key = format!(
            "{}|{}|{}|{}|{}",
            image.path.display(),
            image.columns,
            image.total_rows,
            image.hidden_top_rows,
            image.visible_rows
        );
        if let Some(code) = self.cropped.get(&key) {
            return Some(code.clone());
        }
        let png = self.crop(image)?;
        let code = iterm_image(&png, &file_name(&image.path), image.columns, image.visible_rows);
        if self.cropped.len() > 64 {
            self.cropped.clear(); // keep memory use small
        }
        self.cropped.insert(key, code.clone());
        Some(code)
    }

    /// Cut out the visible rows of the picture and encode them as PNG.
    fn crop(&mut self, image: &OnScreen) -> Option<Vec<u8>> {
        if !self.decoded.contains_key(&image.path) {
            let picture = image::open(&image.path).ok()?;
            self.decoded.insert(image.path.clone(), picture);
        }
        let picture = self.decoded.get(&image.path)?;
        // Which pixel rows of the original correspond to the visible cell rows?
        let height = picture.height() as f64;
        let top = (height * image.hidden_top_rows as f64 / image.total_rows as f64).floor() as u32;
        let rows = (height * image.visible_rows as f64 / image.total_rows as f64).ceil() as u32;
        let rows = rows.clamp(1, picture.height().saturating_sub(top).max(1));
        let part = picture.crop_imm(0, top, picture.width(), rows);

        let mut png: Vec<u8> = Vec::new();
        part.write_to(&mut io::Cursor::new(&mut png), ImageFormat::Png).ok()?;
        Some(png)
    }
}

fn is_inside_any(x: u16, y: u16, images: &[OnScreen]) -> bool {
    for image in images {
        let area = image.area();
        if x >= area.left() && x < area.right() && y >= area.top() && y < area.bottom() {
            return true;
        }
    }
    false
}

/// Set the background colour for the next character (only the kinds of colour our themes use).
fn write_background(out: &mut impl Write, color: Color) -> io::Result<()> {
    out.write_all(b"\x1b[0m")?;
    if let Color::Rgb(red, green, blue) = color {
        write!(out, "\x1b[48;2;{red};{green};{blue}m")?;
    }
    Ok(())
}

/// The file name shown by iTerm2 (e.g. in its "Allow Terminal-Initiated Display?" question).
fn file_name(path: &Path) -> String {
    match path.file_name() {
        Some(name) => name.to_string_lossy().to_string(),
        None => "image".to_string(),
    }
}

/// iTerm2's inline image escape code. The picture is stretched to exactly
/// `columns × rows` cells (we already computed the right proportions), and the
/// cursor doesn't move, so nothing scrolls. `name` must be base64 in the code.
pub fn iterm_image(bytes: &[u8], name: &str, columns: u16, rows: u16) -> String {
    format!(
        "\x1b]1337;File=name={};inline=1;size={};width={};height={};preserveAspectRatio=0;doNotMoveCursor=1:{}\x07",
        base64(name.as_bytes()),
        bytes.len(),
        columns,
        rows,
        base64(bytes)
    )
}

/// Standard base64 (as used by iTerm2): every 3 bytes become 4 letters.
pub fn base64(bytes: &[u8]) -> String {
    const LETTERS: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(bytes.len().div_ceil(3) * 4);
    let mut i = 0;
    while i < bytes.len() {
        // Take up to 3 bytes = 24 bits, split into four 6-bit numbers.
        let b0 = bytes[i] as u32;
        let b1 = if i + 1 < bytes.len() { bytes[i + 1] as u32 } else { 0 };
        let b2 = if i + 2 < bytes.len() { bytes[i + 2] as u32 } else { 0 };
        let group = (b0 << 16) | (b1 << 8) | b2;

        out.push(LETTERS[((group >> 18) & 63) as usize] as char);
        out.push(LETTERS[((group >> 12) & 63) as usize] as char);
        if i + 1 < bytes.len() {
            out.push(LETTERS[((group >> 6) & 63) as usize] as char);
        } else {
            out.push('='); // padding: fewer than 3 bytes left
        }
        if i + 2 < bytes.len() {
            out.push(LETTERS[(group & 63) as usize] as char);
        } else {
            out.push('=');
        }
        i += 3;
    }
    out
}

/// Pixel size of a local image file, without decoding all of it (None if unreadable).
pub fn pixel_size(path: &Path) -> Option<(u32, u32)> {
    image::image_dimensions(path).ok()
}

/// True when running inside iTerm2 (the only terminal we draw pictures in).
pub fn terminal_supports_images() -> bool {
    match std::env::var("TERM_PROGRAM") {
        Ok(program) => program == "iTerm.app",
        Err(_) => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn base64_matches_known_values() {
        assert_eq!(base64(b""), "");
        assert_eq!(base64(b"f"), "Zg==");
        assert_eq!(base64(b"fo"), "Zm8=");
        assert_eq!(base64(b"foo"), "Zm9v");
        assert_eq!(base64(b"foobar"), "Zm9vYmFy");
        assert_eq!(base64(&[0xff, 0xfe, 0xfd]), "//79");
    }

    #[test]
    fn image_sizes_keep_proportions() {
        let cell = CellSize { width: 10, height: 20 };
        // 200×100 px = 20 columns; 20 cols × 10 px = 200 px wide → 100 px tall → 5 rows.
        assert_eq!(size_in_cells(200, 100, cell, 80, 30), (20, 5));
        // Wider than the page: limited to 50 columns = 500 px → 50 px tall → 2.5 → 3 rows.
        assert_eq!(size_in_cells(1000, 100, cell, 50, 30), (50, 3));
        // Exactly fits 10 rows.
        assert_eq!(size_in_cells(100, 200, cell, 80, 10), (10, 10));
        // Too tall: 100×400 px would be 20 rows; limited to 10 rows = 200 px high,
        // so 50 px wide = 5 columns.
        assert_eq!(size_in_cells(100, 400, cell, 80, 10), (5, 10));
    }

    #[test]
    fn reads_and_crops_the_sample_image() {
        let path = PathBuf::from("samples/images/logo.png");
        assert_eq!(pixel_size(&path), Some((320, 160)));

        // 8 rows tall, top 2 hidden, 4 shown → pixel rows 40..120 of 160.
        let part = OnScreen { path, x: 0, y: 0, columns: 40, total_rows: 8, hidden_top_rows: 2, visible_rows: 4 };
        let mut drawer = ImageDrawer::default();
        let png = drawer.crop(&part).expect("cropped");
        let cropped = image::load_from_memory(&png).unwrap();
        assert_eq!((cropped.width(), cropped.height()), (320, 80));

        let code = drawer.escape_code(&part).unwrap();
        // name=bG9nby5wbmc= is "logo.png" in base64.
        assert!(code.starts_with("\x1b]1337;File=name=bG9nby5wbmc=;inline=1;"), "{}", &code[..60]);
        assert!(code.contains(";width=40;height=4;"));
        assert!(code.ends_with('\x07'));
    }

    #[test]
    fn svg_images_are_not_readable() {
        // The `image` library has no SVG support, so SVGs show as a placeholder.
        // (That's why the README screenshots are PNG files.)
        let file = std::env::temp_dir().join(format!("mdviewer-test-{}.svg", std::process::id()));
        fs::write(&file, "<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"10\" height=\"10\"/>").unwrap();
        assert_eq!(pixel_size(&file), None);
        fs::remove_file(&file).unwrap();
        // The README screenshots are readable.
        assert_eq!(pixel_size(Path::new("docs/screenshots/overview.png")), Some((2072, 1340)));
    }

    #[test]
    fn visible_parts_are_cropped_at_the_edges() {
        let placements = vec![Placement { line: 8, column: 2, rows: 6, columns: 10, path: PathBuf::from("x.png") }];
        let page = Rect { x: 1, y: 0, width: 40, height: 10 };
        // Screen shows lines 5..15: the image (8..14) is fully visible.
        let full = visible_parts(&placements, 5, page);
        assert_eq!((full[0].y, full[0].hidden_top_rows, full[0].visible_rows), (3, 0, 6));
        // Screen shows lines 10..20: the top 2 rows are cut off.
        let cut = visible_parts(&placements, 10, page);
        assert_eq!((cut[0].y, cut[0].hidden_top_rows, cut[0].visible_rows), (0, 2, 4));
        assert_eq!(cut[0].x, 3);
        // Screen shows lines 20..30: not visible.
        assert!(visible_parts(&placements, 20, page).is_empty());
    }
}
