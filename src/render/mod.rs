//! render/ — our Markdown renderer.
//!
//!   Document (from doc.rs) + screen width ──layout()──▶ Rendered { lines, headings }
//!
//! We lay out the whole document once per width. After that, scrolling, paging,
//! ToC jumps, search and link clicks are just "which line number?" questions on
//! `Rendered::lines`. We lay out again only when the width changes (resize,
//! sidebar shown/hidden).
//!
//! Files in this folder:
//!   mod.rs   — this file: one function per kind of block
//!   line.rs  — RLine, a single styled screen line
//!   wrap.rs  — word wrapping of paragraph text
//!   table.rs — tables
//!   highlight.rs — colours for code blocks

mod highlight;
mod line;
mod table;
mod wrap;

// Let other files write `render::RLine` instead of `render::line::RLine`.
pub use line::RLine;

use ratatui::style::Style;
use unicode_width::UnicodeWidthStr;

use std::collections::HashMap;
use std::path::PathBuf;

use crate::doc::{Block, Document, Inline, ListItem, QuoteKind, plain_text};
use crate::images::{CellSize, Placement, size_in_cells};
use crate::theme::Theme;
use highlight::Piece;
use wrap::{hard_wrap, hard_wrap_pieces, wrap};

/// Narrowest width we lay out for; narrower terminals just cut off the right side.
const MIN_WIDTH: usize = 20;

/// Bullet characters for nesting levels 1, 2, 3 (then they repeat).
const BULLETS: [&str; 3] = ["•", "◦", "▪"];

/// Where a heading ended up (used by the ToC sidebar and link jumps).
#[derive(Debug, Clone)]
pub struct HeadingPos {
    pub level: u8,
    pub title: String,
    pub anchor: String,
    /// Index into `Rendered::lines`.
    pub line: usize,
}

/// The result of laying out a document (or part of one).
#[derive(Debug, Default)]
pub struct Rendered {
    pub lines: Vec<RLine>,
    pub headings: Vec<HeadingPos>,
    /// Other link targets (footnotes): (anchor, line index).
    pub anchors: Vec<(String, usize)>,
    /// Pictures to draw over reserved blank lines (see images.rs).
    pub images: Vec<Placement>,
}

/// A local image file and its size in pixels.
#[derive(Debug, Clone)]
pub struct ImageFile {
    pub path: PathBuf,
    pub width: u32,
    pub height: u32,
}

/// What the renderer needs to make room for real pictures. Without it, images
/// are shown as a placeholder line.
pub struct ImageOptions<'a> {
    /// Image URL as written in the Markdown → the file and its size.
    pub files: &'a HashMap<String, ImageFile>,
    pub cell: CellSize,
    /// Tallest an image may be, in rows.
    pub max_rows: usize,
}

impl Rendered {
    fn add_line(&mut self, line: RLine) {
        self.lines.push(line);
    }

    fn add_lines(&mut self, lines: Vec<RLine>) {
        for line in lines {
            self.lines.push(line);
        }
    }

    fn add_blank_line(&mut self) {
        self.lines.push(RLine::new());
    }

    /// Add an already rendered part (e.g. a list item's content) with a prefix in
    /// front of each line: `first_prefix` on its first line ("• "), `prefix` on
    /// the others ("  "). Heading/anchor line numbers move down accordingly.
    fn add_indented(&mut self, part: Rendered, first_prefix: &RLine, prefix: &RLine) {
        let offset = self.lines.len();
        for (index, line) in part.lines.into_iter().enumerate() {
            let mut full_line = if index == 0 { first_prefix.clone() } else { prefix.clone() };
            full_line.append(line);
            self.lines.push(full_line);
        }
        for mut heading in part.headings {
            heading.line += offset;
            self.headings.push(heading);
        }
        for (anchor, line) in part.anchors {
            self.anchors.push((anchor, line + offset));
        }
        for mut image in part.images {
            // The image moves down with the part, and right by the prefix width.
            let prefix_width = if image.line == 0 { first_prefix.width() } else { prefix.width() };
            image.line += offset;
            image.column += prefix_width;
            self.images.push(image);
        }
    }
}

/// Lay out the whole document for a screen `width` columns wide.
/// `images`: None shows images as placeholders (terminals without image support, tests).
pub fn layout(doc: &Document, width: usize, theme: &Theme, images: Option<&ImageOptions>) -> Rendered {
    let renderer = Renderer { theme, images };
    let width = width.max(MIN_WIDTH);
    renderer.blocks(&doc.blocks, width, 0, theme.text, false)
}

/// Holds what every render function needs.
/// `<'a>` says: a Renderer borrows a Theme and must not outlive it.
struct Renderer<'a> {
    theme: &'a Theme,
    images: Option<&'a ImageOptions<'a>>,
}

impl Renderer<'_> {
    /// Render a list of blocks with a blank line between them.
    /// `depth` = list nesting level, `base` = text style to start from,
    /// `in_list_item` = these blocks are the content of a list item.
    fn blocks(&self, blocks: &[Block], width: usize, depth: usize, base: Style, in_list_item: bool) -> Rendered {
        let mut out = Rendered::default();
        for (index, block) in blocks.iter().enumerate() {
            // Inside a list item, a nested list follows the item's text without a gap.
            let is_list = matches!(block, Block::List { .. });
            let skip_gap = in_list_item && is_list;
            if index > 0 && !skip_gap {
                out.add_blank_line();
            }
            self.block(block, width, depth, base, &mut out);
        }
        out
    }

    /// Render one block by calling the function for its kind.
    fn block(&self, block: &Block, width: usize, depth: usize, base: Style, out: &mut Rendered) {
        match block {
            Block::Paragraph(runs) => out.add_lines(wrap(runs, width, base, self.theme)),
            Block::Heading { level, inlines, anchor } => self.heading(*level, inlines, anchor, width, out),
            Block::Quote { kind, blocks } => self.quote(*kind, blocks, width, depth, base, out),
            Block::List { start, items } => self.list(*start, items, width, depth, base, out),
            Block::Code { lang, text } => self.code(lang, text, width, out),
            Block::Table(t) => out.add_lines(table::table(t, width, base, self.theme)),
            Block::Image { url, alt } => self.image(url, alt, width, out),
            Block::Html(html) => self.html(html, width, out),
            Block::Footnote { label, blocks } => self.footnote(label, blocks, width, depth, base, out),
            Block::Rule => out.add_line(RLine::styled(&"─".repeat(width), self.theme.rule)),
        }
    }

    /// Heading text in its level's colour. H1 gets a thick underline, H2 a thin one.
    fn heading(&self, level: u8, inlines: &[Inline], anchor: &str, width: usize, out: &mut Rendered) {
        let theme = self.theme;
        let index = (level as usize).clamp(1, 6) - 1; // level 1..6 → array index 0..5
        let style = theme.headings[index];

        out.headings.push(HeadingPos {
            level,
            title: plain_text(inlines).trim().to_string(),
            anchor: anchor.to_string(),
            line: out.lines.len(),
        });
        out.add_lines(wrap(inlines, width, style, theme));

        if level == 1 {
            out.add_line(RLine::styled(&"━".repeat(width), style));
        } else if level == 2 {
            out.add_line(RLine::styled(&"─".repeat(width), theme.dim));
        }
    }

    /// A quote gets a "▎ " bar in front of every line.
    /// GitHub alerts (`> [!NOTE]`) get a coloured bar and a title line.
    fn quote(
        &self,
        kind: Option<QuoteKind>,
        blocks: &[Block],
        width: usize,
        depth: usize,
        base: Style,
        out: &mut Rendered,
    ) {
        let theme = self.theme;
        let bar_style = match kind {
            None => theme.quote_bar,
            Some(QuoteKind::Note) => theme.alert[0],
            Some(QuoteKind::Tip) => theme.alert[1],
            Some(QuoteKind::Important) => theme.alert[2],
            Some(QuoteKind::Warning) => theme.alert[3],
            Some(QuoteKind::Caution) => theme.alert[4],
        };
        let title = match kind {
            None => None,
            Some(QuoteKind::Note) => Some("Note"),
            Some(QuoteKind::Tip) => Some("Tip"),
            Some(QuoteKind::Important) => Some("Important"),
            Some(QuoteKind::Warning) => Some("Warning"),
            Some(QuoteKind::Caution) => Some("Caution"),
        };

        let bar = RLine::styled("▎ ", bar_style);
        if let Some(title) = title {
            let mut title_line = bar.clone();
            title_line.push(title, bar_style, None);
            out.add_line(title_line);
        }

        // Plain quotes are grey italic; alerts keep normal text.
        let text_style = if kind.is_some() { base } else { base.patch(theme.quote_text) };
        let inner_width = width.saturating_sub(2).max(1);
        let content = self.blocks(blocks, inner_width, depth, text_style, false);
        out.add_indented(content, &bar, &bar);
    }

    /// Bullet / numbered / task lists. Each item's content is rendered narrower
    /// and indented behind its marker ("• ", "2. ", "☑ ").
    fn list(
        &self,
        start: Option<u64>,
        items: &[ListItem],
        width: usize,
        depth: usize,
        base: Style,
        out: &mut Rendered,
    ) {
        let theme = self.theme;

        // 1. Work out every item's marker, and the widest one.
        let mut markers: Vec<String> = Vec::new();
        for (index, item) in items.iter().enumerate() {
            markers.push(list_marker(item, start, index, depth));
        }
        let mut widest_marker = 1;
        for marker in &markers {
            widest_marker = widest_marker.max(marker.width());
        }
        let marker_width = widest_marker + 1; // + one space after the marker
        let content_width = width.saturating_sub(marker_width).max(1);

        // 2. "Loose" list (an item has several paragraphs): blank line between items.
        let mut loose = false;
        for item in items {
            if item.blocks.len() > 1 && !matches!(item.blocks[1], Block::List { .. }) {
                loose = true;
            }
        }

        // 3. Render each item behind its marker.
        for (index, item) in items.iter().enumerate() {
            if loose && index > 0 {
                out.add_blank_line();
            }
            let marker = &markers[index];
            let padding = marker_width - marker.width();
            let is_numbered = start.is_some() && item.task.is_none();

            let mut first_prefix = RLine::new();
            if is_numbered {
                // Right-align numbers so " 9." and "10." line up.
                first_prefix.push(&" ".repeat(padding - 1), base, None);
                first_prefix.push(marker, theme.bullet, None);
                first_prefix.push(" ", base, None);
            } else {
                first_prefix.push(marker, theme.bullet, None);
                first_prefix.push(&" ".repeat(padding), base, None);
            }
            let other_prefix = RLine::styled(&" ".repeat(marker_width), base);

            let mut content = self.blocks(&item.blocks, content_width, depth + 1, base, true);
            if content.lines.is_empty() {
                content.add_blank_line(); // empty item: still show its marker
            }
            out.add_indented(content, &first_prefix, &other_prefix);
        }
    }

    /// Code block in a rounded box with the language in the top border:
    ///   ╭─ rust ─────╮
    ///   │ fn main()  │
    ///   ╰────────────╯
    fn code(&self, lang: &str, text: &str, width: usize, out: &mut Rendered) {
        let theme = self.theme;
        let text = text.replace('\t', "    ");

        // Too narrow for a box: just the code.
        if width < 8 {
            for source_line in text.lines() {
                for chunk in hard_wrap(source_line, width) {
                    out.add_line(RLine::styled(&chunk, theme.code_block));
                }
            }
            return;
        }

        let border = theme.code_border;
        let inner_width = width - 4; // "│ " + text + " │"

        // Top border with the language label.
        let mut top = RLine::styled("╭─", border);
        if !lang.is_empty() && lang.width() + 4 <= width {
            top.push(&format!(" {lang} "), theme.dim, None);
        }
        let fill = (width - 1).saturating_sub(top.width());
        top.push(&"─".repeat(fill), border, None);
        top.push("╮", border, None);
        out.add_line(top);

        // Colours per piece of each line (None: unknown language → one colour).
        let coloured = highlight::highlight(&text, lang, theme.syntax_theme);

        // Code lines; long lines are cut into several screen lines.
        let source_lines: Vec<&str> = if text.is_empty() { vec![""] } else { text.split('\n').collect() };
        for (index, source_line) in source_lines.iter().enumerate() {
            let pieces: Vec<Piece> = match &coloured {
                Some(lines) => lines.get(index).cloned().unwrap_or_default(),
                None => vec![(source_line.to_string(), Style::new())],
            };
            for chunk in hard_wrap_pieces(&pieces, inner_width) {
                let mut line = RLine::styled("│ ", border);
                for (text, style) in chunk {
                    line.push(&text, theme.code_block.patch(style), None);
                }
                line.pad_to(width - 2, theme.code_block);
                line.push(" │", border, None);
                out.add_line(line);
            }
        }

        out.add_line(RLine::styled(&format!("╰{}╯", "─".repeat(width - 2)), border));
    }

    /// A picture: blank lines are reserved and the picture is drawn over them
    /// after the frame (images.rs). Without image support, or for remote and
    /// unreadable images, a placeholder line is shown instead.
    fn image(&self, url: &str, alt: &str, width: usize, out: &mut Rendered) {
        let theme = self.theme;
        let label = if alt.is_empty() { "image" } else { alt };

        if let Some(options) = self.images {
            if let Some(file) = options.files.get(url) {
                let (columns, rows) = size_in_cells(file.width, file.height, options.cell, width, options.max_rows);
                out.images.push(Placement { line: out.lines.len(), column: 0, rows, columns, path: file.path.clone() });
                for _ in 0..rows {
                    out.add_blank_line();
                }
                if !alt.is_empty() {
                    for chunk in hard_wrap(alt, width) {
                        out.add_line(RLine::styled(&chunk, theme.dim)); // caption
                    }
                }
                return;
            }
        }

        for chunk in hard_wrap(&format!("🖼  {label}"), width) {
            out.add_line(RLine::styled(&chunk, theme.image));
        }
        let url_width = width.saturating_sub(3).max(1);
        for chunk in hard_wrap(url, url_width) {
            out.add_line(RLine::styled(&format!("   {chunk}"), theme.dim));
        }
    }

    /// Raw HTML is shown as-is, dimmed.
    fn html(&self, html: &str, width: usize, out: &mut Rendered) {
        for source_line in html.lines() {
            for chunk in hard_wrap(source_line, width) {
                out.add_line(RLine::styled(&chunk, self.theme.dim));
            }
        }
    }

    /// "[1] footnote text", dimmed, with an anchor so `[1]` links can jump here.
    fn footnote(&self, label: &str, blocks: &[Block], width: usize, depth: usize, base: Style, out: &mut Rendered) {
        let theme = self.theme;
        out.anchors.push((format!("fn-{label}"), out.lines.len()));

        let tag = format!("[{label}] ");
        let tag_width = tag.width();
        let content_width = width.saturating_sub(tag_width).max(1);
        let content = self.blocks(blocks, content_width, depth, base.patch(theme.dim), false);

        let first_prefix = RLine::styled(&tag, theme.dim);
        let other_prefix = RLine::styled(&" ".repeat(tag_width), theme.dim);
        out.add_indented(content, &first_prefix, &other_prefix);
    }
}

/// The marker in front of a list item: "☑", "☐", "3." or a bullet.
fn list_marker(item: &ListItem, start: Option<u64>, index: usize, depth: usize) -> String {
    match item.task {
        Some(true) => return "☑".to_string(),
        Some(false) => return "☐".to_string(),
        None => {}
    }
    match start {
        Some(first_number) => format!("{}.", first_number + index as u64),
        None => BULLETS[depth % BULLETS.len()].to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::doc::parse;

    fn plain_lines(rendered: &Rendered) -> Vec<String> {
        let mut out = Vec::new();
        for line in &rendered.lines {
            out.push(line.plain());
        }
        out
    }

    #[test]
    fn no_line_exceeds_width_for_samples() {
        let theme = Theme::dark();
        let samples = [include_str!("../../samples/basic.md"), include_str!("../../samples/features.md")];
        for source in samples {
            let doc = parse(source);
            for width in MIN_WIDTH..=140 {
                let rendered = layout(&doc, width, &theme, None);
                for (index, line) in rendered.lines.iter().enumerate() {
                    assert!(
                        line.width() <= width,
                        "width {width}, line {index} is {}: {:?}",
                        line.width(),
                        line.plain()
                    );
                }
            }
        }
    }

    /// Visual check: `cargo test dump_sample -- --ignored --nocapture`
    #[test]
    #[ignore]
    fn dump_sample() {
        let doc = parse(include_str!("../../samples/features.md"));
        for line in layout(&doc, 50, &Theme::dark(), None).lines {
            println!("|{}", line.plain());
        }
    }

    /// Timing on a large document (about 3 MB):
    /// `cargo test --release timing_large_document -- --ignored --nocapture`
    #[test]
    #[ignore]
    fn timing_large_document() {
        let sample = include_str!("../../samples/features.md");
        let mut big = String::new();
        for _ in 0..1500 {
            big.push_str(sample);
            big.push('\n');
        }
        let started = std::time::Instant::now();
        let doc = parse(&big);
        let parsed = started.elapsed();
        let rendered = layout(&doc, 100, &Theme::dark(), None);
        let laid_out = started.elapsed() - parsed;
        let found = crate::search::find_all(&rendered.lines, "description");
        let searched = started.elapsed() - parsed - laid_out;
        println!(
            "{:.1} MB, {} lines: parse {:?}, layout {:?}, search {:?} ({} matches)",
            big.len() as f64 / 1_048_576.0,
            rendered.lines.len(),
            parsed,
            laid_out,
            searched,
            found.len()
        );
    }

    #[test]
    fn headings_record_line_positions() {
        let doc = parse("# One\n\ntext\n\n## Two\n\n- item\n");
        let rendered = layout(&doc, 40, &Theme::dark(), None);
        // "# One" + underline + blank + "text" + blank → "## Two" at line 5
        assert_eq!(rendered.headings.len(), 2);
        assert_eq!((rendered.headings[0].level, rendered.headings[0].line), (1, 0));
        assert_eq!((rendered.headings[1].level, rendered.headings[1].line), (2, 5));
        assert_eq!(rendered.lines[5].plain(), "Two");
    }

    #[test]
    fn list_markers_and_nesting() {
        let doc = parse("1. a\n2. b\n   - c\n");
        let rendered = layout(&doc, 40, &Theme::dark(), None);
        assert_eq!(plain_lines(&rendered), ["1. a", "2. b", "   ◦ c"]);
    }

    #[test]
    fn code_block_box() {
        let doc = parse("```rs\nlet x = 1;\n```\n");
        let rendered = layout(&doc, 24, &Theme::dark(), None);
        let text = plain_lines(&rendered);
        assert_eq!(text[0], "╭─ rs ─────────────────╮");
        assert_eq!(text[1], "│ let x = 1;           │");
        assert_eq!(text[2], "╰──────────────────────╯");
    }

    #[test]
    fn images_reserve_rows_and_shift_with_indent() {
        let doc = parse("text\n\n- ![pic](a.png)\n");
        let mut files = HashMap::new();
        files.insert("a.png".to_string(), ImageFile { path: PathBuf::from("/x/a.png"), width: 80, height: 40 });
        let options = ImageOptions { files: &files, cell: CellSize { width: 8, height: 16 }, max_rows: 20 };
        let rendered = layout(&doc, 40, &Theme::dark(), Some(&options));
        // 80 px = 10 columns; 80×40 px at 8×16 cells → 40/16 = 2.5 → 3 rows.
        assert_eq!(rendered.images.len(), 1);
        let image = &rendered.images[0];
        assert_eq!((image.line, image.column, image.columns, image.rows), (2, 2, 10, 3));
        // 3 reserved rows + 1 caption row after "text" and a blank line.
        assert_eq!(rendered.lines.len(), 2 + 3 + 1);
    }

    #[test]
    fn table_grid() {
        let doc = parse("| a | bb |\n|---|---:|\n| 1 | 2 |\n");
        let rendered = layout(&doc, 40, &Theme::dark(), None);
        assert_eq!(plain_lines(&rendered), ["┌───┬────┐", "│ a │ bb │", "├───┼────┤", "│ 1 │  2 │", "└───┴────┘"]);
    }
}
