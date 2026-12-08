//! doc.rs — the Document model and the parser that builds it.
//!
//! How it fits in:
//!   file text ──parse()──▶ Document (this file) ──render::layout()──▶ screen lines
//!
//! The `pulldown-cmark` library reads Markdown and gives us a flat stream of
//! "events" such as: Start(Heading), Text("Hello"), End(Heading), Start(List), ...
//! This file turns that flat stream into a tree (a Document made of Blocks), which
//! is much easier for the renderer to lay out.

use std::collections::HashMap;

use pulldown_cmark::{Alignment as PAlign, BlockQuoteKind, CodeBlockKind, Event, Options, Parser, Tag, TagEnd};

// ===========================================================================
// The Document model
// ===========================================================================

/// Text styling that can be switched on inside a paragraph.
/// (`derive(...)` asks the compiler to write common helper code for us,
/// e.g. `Default` gives an all-false value, `PartialEq` allows `==`.)
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct InlineStyle {
    pub bold: bool,
    pub italic: bool,
    pub strike: bool,
    pub code: bool,
}

/// A piece of a paragraph: some text, an image, or a forced line break.
#[derive(Debug, Clone, PartialEq)]
pub enum Inline {
    Text {
        text: String,
        style: InlineStyle,
        /// Where the text links to, if it is part of a link.
        link: Option<String>,
    },
    Image {
        url: String,
        alt: String,
    },
    LineBreak,
}

/// Column alignment in a table.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Align {
    None,
    Left,
    Center,
    Right,
}

/// GitHub "alert" quotes: `> [!NOTE]`, `> [!WARNING]`, ...
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum QuoteKind {
    Note,
    Tip,
    Important,
    Warning,
    Caution,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ListItem {
    /// `Some(true)` = `- [x]`, `Some(false)` = `- [ ]`, `None` = normal item.
    pub task: Option<bool>,
    pub blocks: Vec<Block>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Table {
    pub aligns: Vec<Align>,
    /// One entry per column; each cell is a list of inlines.
    pub header: Vec<Vec<Inline>>,
    /// Rows → cells → inlines.
    pub rows: Vec<Vec<Vec<Inline>>>,
}

/// One block of the document. Lists, quotes and footnotes contain more blocks.
#[derive(Debug, Clone, PartialEq)]
pub enum Block {
    Heading {
        level: u8,
        inlines: Vec<Inline>,
        /// Link target for this heading, e.g. "getting-started".
        anchor: String,
    },
    Paragraph(Vec<Inline>),
    List {
        /// `Some(n)` for a numbered list starting at n, `None` for bullets.
        start: Option<u64>,
        items: Vec<ListItem>,
    },
    Quote {
        kind: Option<QuoteKind>,
        blocks: Vec<Block>,
    },
    Code {
        lang: String,
        text: String,
    },
    Table(Table),
    Image {
        url: String,
        alt: String,
    },
    Html(String),
    Footnote {
        label: String,
        blocks: Vec<Block>,
    },
    Rule,
}

#[derive(Debug, Default)]
pub struct Document {
    pub blocks: Vec<Block>,
}

// ===========================================================================
// Public helpers
// ===========================================================================

/// Parse Markdown text into a Document.
pub fn parse(src: &str) -> Document {
    // Turn on the GitHub extensions we support. `|` combines the option flags.
    let options = Options::ENABLE_TABLES
        | Options::ENABLE_STRIKETHROUGH
        | Options::ENABLE_TASKLISTS
        | Options::ENABLE_FOOTNOTES
        | Options::ENABLE_GFM
        | Options::ENABLE_YAML_STYLE_METADATA_BLOCKS;

    let mut builder = Builder::default();
    for event in Parser::new_ext(src, options) {
        builder.handle_event(event);
    }
    builder.finish()
}

/// The plain text of some inlines, without styling (for titles, slugs, sizing).
pub fn plain_text(inlines: &[Inline]) -> String {
    let mut text = String::new();
    for inline in inlines {
        match inline {
            Inline::Text { text: t, .. } => text.push_str(t),
            Inline::Image { alt, .. } => text.push_str(alt),
            Inline::LineBreak => text.push(' '),
        }
    }
    text
}

/// The URL of every image block in the document (also inside lists and quotes).
pub fn image_urls(doc: &Document) -> Vec<String> {
    let mut urls = Vec::new();
    collect_image_urls(&doc.blocks, &mut urls);
    urls
}

fn collect_image_urls(blocks: &[Block], urls: &mut Vec<String>) {
    for block in blocks {
        match block {
            Block::Image { url, .. } => urls.push(url.clone()),
            Block::Quote { blocks, .. } => collect_image_urls(blocks, urls),
            Block::Footnote { blocks, .. } => collect_image_urls(blocks, urls),
            Block::List { items, .. } => {
                for item in items {
                    collect_image_urls(&item.blocks, urls);
                }
            }
            _ => {}
        }
    }
}

/// GitHub-style heading anchor: "What's New?" → "whats-new".
/// Lowercase, spaces become '-', punctuation is dropped.
pub fn slugify(title: &str) -> String {
    let mut slug = String::new();
    for c in title.trim().to_lowercase().chars() {
        if c.is_alphanumeric() || c == '-' || c == '_' {
            slug.push(c);
        } else if c == ' ' {
            slug.push('-');
        }
        // anything else (punctuation) is skipped
    }
    slug
}

// ===========================================================================
// The Builder: turns the event stream into a tree
// ===========================================================================
//
// Idea: keep a stack of "open containers". Start(List) pushes a List container,
// End(List) pops it and adds the finished List block to whatever is now on top.
// Text inside a paragraph/heading is collected in `open_text` until it ends.

/// An open container on the builder's stack.
enum Container {
    Root(Vec<Block>),
    Quote { kind: Option<QuoteKind>, blocks: Vec<Block> },
    List { start: Option<u64>, items: Vec<ListItem> },
    Item { task: Option<bool>, blocks: Vec<Block> },
    Footnote { label: String, blocks: Vec<Block> },
}

/// What kind of block the text being collected belongs to.
enum TextKind {
    Paragraph,
    Heading(u8),
}

/// Text being collected for a paragraph or heading.
struct OpenText {
    kind: TextKind,
    runs: Vec<Inline>,
}

/// A fenced/indented code block being collected.
struct OpenCode {
    lang: String,
    text: String,
}

/// An image whose alt text is being collected (alt text arrives as Text events).
struct OpenImage {
    url: String,
    alt: String,
}

/// A table being collected, row by row, cell by cell.
struct OpenTable {
    aligns: Vec<Align>,
    header: Vec<Vec<Inline>>,
    rows: Vec<Vec<Vec<Inline>>>,
    current_row: Vec<Vec<Inline>>,
    current_cell: Option<Vec<Inline>>,
}

#[derive(Default)]
struct Builder {
    stack: Vec<Container>,
    open_text: Option<OpenText>,
    open_code: Option<OpenCode>,
    open_html: Option<String>,
    open_table: Option<OpenTable>,
    open_image: Option<OpenImage>,
    /// Counters, because emphasis can nest: **bold *both* bold**.
    bold_depth: u32,
    italic_depth: u32,
    strike_depth: u32,
    /// Links can nest in theory; the innermost one wins.
    link_stack: Vec<String>,
    /// Inside the YAML front matter at the top of the file (not shown).
    in_front_matter: bool,
    /// How many times each heading slug was used, to make anchors unique.
    slug_counts: HashMap<String, usize>,
}

impl Builder {
    /// Called after the last event: close everything and return the Document.
    fn finish(mut self) -> Document {
        self.close_text();
        // Malformed input may leave containers open; close them all.
        while self.stack.len() > 1 {
            self.close_container();
        }
        match self.stack.pop() {
            Some(Container::Root(blocks)) => Document { blocks },
            _ => Document::default(),
        }
    }

    /// The block list that new blocks should be added to (top of the stack).
    /// `&mut` means: we hand out a reference that the caller may change.
    fn current_blocks(&mut self) -> &mut Vec<Block> {
        if self.stack.is_empty() {
            self.stack.push(Container::Root(Vec::new()));
        }
        // `unwrap()` is safe here: we just made sure the stack is not empty.
        let top = self.stack.last_mut().unwrap();
        match top {
            Container::Root(blocks) => blocks,
            Container::Quote { blocks, .. } => blocks,
            Container::Item { blocks, .. } => blocks,
            Container::Footnote { blocks, .. } => blocks,
            Container::List { items, .. } => {
                // A block directly inside a list (should not happen): put it in an item.
                if items.is_empty() {
                    items.push(ListItem { task: None, blocks: Vec::new() });
                }
                // `unwrap()` is safe: the list has at least one item (see just above).
                let last_item = items.last_mut().unwrap();
                &mut last_item.blocks
            }
        }
    }

    fn add_block(&mut self, block: Block) {
        self.current_blocks().push(block);
    }

    /// Pop the top container and add it, as a finished block, to its parent.
    fn close_container(&mut self) {
        self.close_text();
        let container = match self.stack.pop() {
            Some(c) => c,
            None => return,
        };
        match container {
            Container::Root(blocks) => {
                // Never close the root: put it back.
                self.stack.push(Container::Root(blocks));
            }
            Container::Quote { kind, blocks } => {
                self.add_block(Block::Quote { kind, blocks });
            }
            Container::List { start, items } => {
                self.add_block(Block::List { start, items });
            }
            Container::Footnote { label, blocks } => {
                self.add_block(Block::Footnote { label, blocks });
            }
            Container::Item { task, blocks } => {
                // A finished item goes into the list that contains it.
                if let Some(Container::List { items, .. }) = self.stack.last_mut() {
                    items.push(ListItem { task, blocks });
                } else {
                    self.current_blocks().extend(blocks);
                }
            }
        }
    }

    /// The text style that applies right now (inside how many **, *, ~~).
    fn current_style(&self) -> InlineStyle {
        InlineStyle {
            bold: self.bold_depth > 0,
            italic: self.italic_depth > 0,
            strike: self.strike_depth > 0,
            code: false,
        }
    }

    /// Add an inline to whatever is collecting text right now.
    fn add_inline(&mut self, inline: Inline) {
        // Inside a table, text goes into the current cell.
        if let Some(table) = &mut self.open_table {
            if let Some(cell) = &mut table.current_cell {
                cell.push(inline);
            }
            return;
        }
        // Items of a "tight" list carry text without a Paragraph around it,
        // so start a paragraph if none is open.
        if self.open_text.is_none() {
            self.open_text = Some(OpenText { kind: TextKind::Paragraph, runs: Vec::new() });
        }
        if let Some(open) = &mut self.open_text {
            open.runs.push(inline);
        }
    }

    /// A piece of text arrived. Where it goes depends on what is open.
    fn add_text(&mut self, text: &str, is_code: bool) {
        if self.in_front_matter {
            return;
        }
        if let Some(image) = &mut self.open_image {
            image.alt.push_str(text);
            return;
        }
        if let Some(code) = &mut self.open_code {
            code.text.push_str(text);
            return;
        }
        if let Some(html) = &mut self.open_html {
            html.push_str(text);
            return;
        }
        let mut style = self.current_style();
        style.code = is_code;
        let link = self.link_stack.last().cloned();
        self.add_inline(Inline::Text { text: text.to_string(), style, link });
    }

    /// The paragraph or heading being collected is complete: turn it into a block.
    fn close_text(&mut self) {
        // `take()` moves the value out and leaves `None` behind.
        let open = match self.open_text.take() {
            Some(open) => open,
            None => return,
        };
        match open.kind {
            TextKind::Paragraph => self.finish_paragraph(open.runs),
            TextKind::Heading(level) => self.finish_heading(level, open.runs),
        }
    }

    fn finish_paragraph(&mut self, runs: Vec<Inline>) {
        // Ignore paragraphs that are only whitespace.
        let mut meaningful: Vec<&Inline> = Vec::new();
        for run in &runs {
            if !is_blank_text(run) {
                meaningful.push(run);
            }
        }
        if meaningful.is_empty() {
            return;
        }
        // A paragraph holding just one image becomes an image block (shown large).
        if meaningful.len() == 1 {
            if let Inline::Image { url, alt } = meaningful[0] {
                let block = Block::Image { url: url.clone(), alt: alt.clone() };
                self.add_block(block);
                return;
            }
        }
        self.add_block(Block::Paragraph(runs));
    }

    fn finish_heading(&mut self, level: u8, runs: Vec<Inline>) {
        // Same title twice → "title", "title-1", "title-2" (like GitHub).
        let base = slugify(&plain_text(&runs));
        let used_before = self.slug_counts.get(&base).copied().unwrap_or(0);
        self.slug_counts.insert(base.clone(), used_before + 1);
        let anchor = if used_before == 0 { base } else { format!("{base}-{used_before}") };
        self.add_block(Block::Heading { level, inlines: runs, anchor });
    }

    // ---- events ------------------------------------------------------------

    fn handle_event(&mut self, event: Event) {
        match event {
            Event::Start(tag) => self.handle_start(tag),
            Event::End(tag) => self.handle_end(tag),
            Event::Text(text) => self.add_text(&text, false),
            Event::Code(text) => self.add_text(&text, true),
            Event::InlineMath(text) => self.add_text(&text, true),
            Event::DisplayMath(text) => {
                self.close_text();
                self.add_block(Block::Code { lang: "math".to_string(), text: text.to_string() });
            }
            Event::Html(text) => {
                if let Some(html) = &mut self.open_html {
                    html.push_str(&text);
                }
            }
            Event::InlineHtml(tag) => {
                // Only <br> means something to us. Other inline tags (<kbd>, <sup>…)
                // are dropped; the text between them still shows.
                if tag.trim().to_ascii_lowercase().starts_with("<br") {
                    self.add_inline(Inline::LineBreak);
                }
            }
            Event::SoftBreak => self.add_text(" ", false),
            Event::HardBreak => self.add_inline(Inline::LineBreak),
            Event::Rule => {
                self.close_text();
                self.add_block(Block::Rule);
            }
            Event::FootnoteReference(label) => {
                let style = self.current_style();
                self.add_inline(Inline::Text { text: format!("[{label}]"), style, link: Some(format!("#fn-{label}")) });
            }
            Event::TaskListMarker(done) => {
                if let Some(Container::Item { task, .. }) = self.stack.last_mut() {
                    *task = Some(done);
                }
            }
        }
    }

    fn handle_start(&mut self, tag: Tag) {
        match tag {
            Tag::Paragraph => {
                // Table cells collect their own text; no paragraphs inside tables.
                if self.open_table.is_none() {
                    self.close_text();
                    self.open_text = Some(OpenText { kind: TextKind::Paragraph, runs: Vec::new() });
                }
            }
            Tag::Heading { level, .. } => {
                self.close_text();
                let level_number = level as u8;
                self.open_text = Some(OpenText { kind: TextKind::Heading(level_number), runs: Vec::new() });
            }
            Tag::BlockQuote(kind) => {
                self.close_text();
                let kind = convert_quote_kind(kind);
                self.stack.push(Container::Quote { kind, blocks: Vec::new() });
            }
            Tag::CodeBlock(kind) => {
                self.close_text();
                let lang = code_language(&kind);
                self.open_code = Some(OpenCode { lang, text: String::new() });
            }
            Tag::HtmlBlock => {
                self.close_text();
                self.open_html = Some(String::new());
            }
            Tag::List(start) => {
                self.close_text();
                self.stack.push(Container::List { start, items: Vec::new() });
            }
            Tag::Item => {
                self.close_text();
                self.stack.push(Container::Item { task: None, blocks: Vec::new() });
            }
            Tag::FootnoteDefinition(label) => {
                self.close_text();
                self.stack.push(Container::Footnote { label: label.to_string(), blocks: Vec::new() });
            }
            Tag::Table(source_aligns) => {
                self.close_text();
                let mut aligns = Vec::new();
                for a in source_aligns {
                    aligns.push(convert_align(a));
                }
                self.open_table = Some(OpenTable {
                    aligns,
                    header: Vec::new(),
                    rows: Vec::new(),
                    current_row: Vec::new(),
                    current_cell: None,
                });
            }
            Tag::TableHead | Tag::TableRow => {
                if let Some(table) = &mut self.open_table {
                    table.current_row.clear();
                }
            }
            Tag::TableCell => {
                if let Some(table) = &mut self.open_table {
                    table.current_cell = Some(Vec::new());
                }
            }
            Tag::Emphasis => self.italic_depth += 1,
            Tag::Strong => self.bold_depth += 1,
            Tag::Strikethrough => self.strike_depth += 1,
            Tag::Link { dest_url, .. } => self.link_stack.push(dest_url.to_string()),
            Tag::Image { dest_url, .. } => {
                self.open_image = Some(OpenImage { url: dest_url.to_string(), alt: String::new() });
            }
            Tag::MetadataBlock(_) => self.in_front_matter = true,
            _ => {} // tags we don't use (definition lists, sub/superscript…)
        }
    }

    fn handle_end(&mut self, tag: TagEnd) {
        match tag {
            TagEnd::Paragraph | TagEnd::Heading(_) => {
                if self.open_table.is_none() {
                    self.close_text();
                }
            }
            TagEnd::BlockQuote(_) | TagEnd::List(_) | TagEnd::Item | TagEnd::FootnoteDefinition => {
                self.close_container();
            }
            TagEnd::CodeBlock => {
                if let Some(mut code) = self.open_code.take() {
                    // The code text ends with a newline; drop it.
                    if code.text.ends_with('\n') {
                        code.text.pop();
                    }
                    self.add_block(Block::Code { lang: code.lang, text: code.text });
                }
            }
            TagEnd::HtmlBlock => {
                if let Some(html) = self.open_html.take() {
                    let html = html.trim_end().to_string();
                    if !html.is_empty() {
                        self.add_block(Block::Html(html));
                    }
                }
            }
            TagEnd::TableCell => {
                if let Some(table) = &mut self.open_table {
                    if let Some(cell) = table.current_cell.take() {
                        table.current_row.push(cell);
                    }
                }
            }
            TagEnd::TableHead => {
                if let Some(table) = &mut self.open_table {
                    // `mem::take` moves the row out and leaves an empty Vec behind.
                    table.header = std::mem::take(&mut table.current_row);
                }
            }
            TagEnd::TableRow => {
                if let Some(table) = &mut self.open_table {
                    let row = std::mem::take(&mut table.current_row);
                    table.rows.push(row);
                }
            }
            TagEnd::Table => {
                if let Some(table) = self.open_table.take() {
                    self.add_block(Block::Table(Table {
                        aligns: table.aligns,
                        header: table.header,
                        rows: table.rows,
                    }));
                }
            }
            TagEnd::Emphasis => self.italic_depth = self.italic_depth.saturating_sub(1),
            TagEnd::Strong => self.bold_depth = self.bold_depth.saturating_sub(1),
            TagEnd::Strikethrough => self.strike_depth = self.strike_depth.saturating_sub(1),
            TagEnd::Link => {
                self.link_stack.pop();
            }
            TagEnd::Image => {
                if let Some(image) = self.open_image.take() {
                    self.add_inline(Inline::Image { url: image.url, alt: image.alt });
                }
            }
            TagEnd::MetadataBlock(_) => self.in_front_matter = false,
            _ => {}
        }
    }
}

// ===========================================================================
// Small conversions from pulldown-cmark's types to ours
// ===========================================================================

fn is_blank_text(inline: &Inline) -> bool {
    match inline {
        Inline::Text { text, .. } => text.trim().is_empty(),
        _ => false,
    }
}

fn convert_quote_kind(kind: Option<BlockQuoteKind>) -> Option<QuoteKind> {
    match kind {
        None => None,
        Some(BlockQuoteKind::Note) => Some(QuoteKind::Note),
        Some(BlockQuoteKind::Tip) => Some(QuoteKind::Tip),
        Some(BlockQuoteKind::Important) => Some(QuoteKind::Important),
        Some(BlockQuoteKind::Warning) => Some(QuoteKind::Warning),
        Some(BlockQuoteKind::Caution) => Some(QuoteKind::Caution),
    }
}

fn convert_align(a: PAlign) -> Align {
    match a {
        PAlign::None => Align::None,
        PAlign::Left => Align::Left,
        PAlign::Center => Align::Center,
        PAlign::Right => Align::Right,
    }
}

/// "```rust title=x" → "rust". Indented code blocks have no language.
fn code_language(kind: &CodeBlockKind) -> String {
    match kind {
        CodeBlockKind::Fenced(info) => match info.split_whitespace().next() {
            Some(first_word) => first_word.to_string(),
            None => String::new(),
        },
        CodeBlockKind::Indented => String::new(),
    }
}

// ===========================================================================
// Tests — run with `cargo test`
// ===========================================================================

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn slugs() {
        assert_eq!(slugify("Hello World"), "hello-world");
        assert_eq!(slugify("What's new? (v2.0)"), "whats-new-v20");
        assert_eq!(slugify("  Keys & Mouse  "), "keys--mouse");
    }

    #[test]
    fn duplicate_headings_get_numbered_anchors() {
        let doc = parse("# A\n\n# A\n\n# A\n");
        let mut anchors: Vec<String> = Vec::new();
        for block in &doc.blocks {
            if let Block::Heading { anchor, .. } = block {
                anchors.push(anchor.clone());
            }
        }
        assert_eq!(anchors, ["a", "a-1", "a-2"]);
    }

    #[test]
    fn tight_list_with_task_and_nesting() {
        let doc = parse("- [x] done\n- open\n  - nested\n");
        match &doc.blocks[0] {
            Block::List { start: None, items } => {
                assert_eq!(items.len(), 2);
                assert_eq!(items[0].task, Some(true));
                assert!(matches!(items[1].blocks[0], Block::Paragraph(_)));
                assert!(matches!(items[1].blocks[1], Block::List { .. }));
            }
            other => panic!("expected a bullet list, got {other:?}"),
        }
    }

    #[test]
    fn table_and_image_and_code() {
        let doc = parse("| a | b |\n|---|--:|\n| 1 | 2 |\n\n![logo](x.png)\n\n```rust\nfn x(){}\n```\n");
        match &doc.blocks[0] {
            Block::Table(table) => {
                assert_eq!(table.header.len(), 2);
                assert_eq!(table.rows.len(), 1);
                assert_eq!(table.aligns[1], Align::Right);
            }
            other => panic!("expected a table, got {other:?}"),
        }
        assert_eq!(doc.blocks[1], Block::Image { url: "x.png".into(), alt: "logo".into() });
        assert_eq!(doc.blocks[2], Block::Code { lang: "rust".into(), text: "fn x(){}".into() });
    }

    #[test]
    fn front_matter_is_skipped() {
        let doc = parse("---\ntitle: x\n---\n\n# Hi\n");
        assert!(matches!(doc.blocks[0], Block::Heading { .. }));
        assert_eq!(doc.blocks.len(), 1);
    }
}
