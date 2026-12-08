//! Document model + parser.
//!
//! pulldown-cmark only gives us a stream of events; this module turns that stream into
//! our own tree of blocks, which the renderer lays out for a given screen width.

use std::collections::HashMap;

use pulldown_cmark::{
    Alignment as PAlign, BlockQuoteKind, CodeBlockKind, Event, Options, Parser, Tag, TagEnd,
};

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct InlineStyle {
    pub bold: bool,
    pub italic: bool,
    pub strike: bool,
    pub code: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Inline {
    Text {
        text: String,
        style: InlineStyle,
        link: Option<String>,
    },
    Image {
        url: String,
        alt: String,
    },
    LineBreak,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Align {
    None,
    Left,
    Center,
    Right,
}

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
    pub task: Option<bool>,
    pub blocks: Vec<Block>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Table {
    pub aligns: Vec<Align>,
    pub header: Vec<Vec<Inline>>,
    pub rows: Vec<Vec<Vec<Inline>>>,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Block {
    Heading {
        level: u8,
        inlines: Vec<Inline>,
        anchor: String,
    },
    Paragraph(Vec<Inline>),
    List {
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

pub fn parse(src: &str) -> Document {
    let opts = Options::ENABLE_TABLES
        | Options::ENABLE_STRIKETHROUGH
        | Options::ENABLE_TASKLISTS
        | Options::ENABLE_FOOTNOTES
        | Options::ENABLE_GFM
        | Options::ENABLE_YAML_STYLE_METADATA_BLOCKS;
    let mut b = Builder::default();
    for ev in Parser::new_ext(src, opts) {
        b.event(ev);
    }
    b.finish()
}

/// Plain text of a run of inlines (used for heading titles, slugs, table sizing).
pub fn plain_text(inlines: &[Inline]) -> String {
    let mut s = String::new();
    for i in inlines {
        match i {
            Inline::Text { text, .. } => s.push_str(text),
            Inline::Image { alt, .. } => s.push_str(alt),
            Inline::LineBreak => s.push(' '),
        }
    }
    s
}

/// GitHub-style heading anchor: lowercase, drop punctuation, spaces → '-'.
pub fn slugify(title: &str) -> String {
    title
        .trim()
        .to_lowercase()
        .chars()
        .filter_map(|c| {
            if c.is_alphanumeric() || c == '-' || c == '_' {
                Some(c)
            } else if c == ' ' {
                Some('-')
            } else {
                None
            }
        })
        .collect()
}

// ---------------------------------------------------------------------------

enum Frame {
    Root(Vec<Block>),
    Quote {
        kind: Option<QuoteKind>,
        blocks: Vec<Block>,
    },
    List {
        start: Option<u64>,
        items: Vec<ListItem>,
    },
    Item {
        task: Option<bool>,
        blocks: Vec<Block>,
    },
    Footnote {
        label: String,
        blocks: Vec<Block>,
    },
}

enum InlineKind {
    Paragraph,
    Heading(u8),
}

struct TableBuilder {
    aligns: Vec<Align>,
    header: Vec<Vec<Inline>>,
    rows: Vec<Vec<Vec<Inline>>>,
    row: Vec<Vec<Inline>>,
    cell: Option<Vec<Inline>>,
}

#[derive(Default)]
struct Builder {
    stack: Vec<Frame>,
    inline: Option<(InlineKind, Vec<Inline>)>,
    bold: u32,
    italic: u32,
    strike: u32,
    links: Vec<String>,
    code: Option<(String, String)>,
    html: Option<String>,
    table: Option<TableBuilder>,
    image: Option<(String, String)>,
    in_metadata: bool,
    slugs: HashMap<String, usize>,
}

impl Builder {
    fn finish(mut self) -> Document {
        self.close_inline();
        // Unwind anything left open (malformed input) into the root.
        while self.stack.len() > 1 {
            self.pop_frame();
        }
        match self.stack.pop() {
            Some(Frame::Root(blocks)) => Document { blocks },
            _ => Document::default(),
        }
    }

    fn blocks_mut(&mut self) -> &mut Vec<Block> {
        if self.stack.is_empty() {
            self.stack.push(Frame::Root(Vec::new()));
        }
        match self.stack.last_mut().unwrap() {
            Frame::Root(b) | Frame::Quote { blocks: b, .. } | Frame::Item { blocks: b, .. } => b,
            Frame::Footnote { blocks: b, .. } => b,
            Frame::List { items, .. } => {
                // Blocks directly inside a list (shouldn't happen) go into a new item.
                if items.is_empty() {
                    items.push(ListItem {
                        task: None,
                        blocks: Vec::new(),
                    });
                }
                &mut items.last_mut().unwrap().blocks
            }
        }
    }

    fn push_block(&mut self, b: Block) {
        self.blocks_mut().push(b);
    }

    fn pop_frame(&mut self) {
        self.close_inline();
        let Some(frame) = self.stack.pop() else {
            return;
        };
        match frame {
            Frame::Root(blocks) => self.stack.push(Frame::Root(blocks)),
            Frame::Quote { kind, blocks } => self.push_block(Block::Quote { kind, blocks }),
            Frame::List { start, items } => self.push_block(Block::List { start, items }),
            Frame::Footnote { label, blocks } => self.push_block(Block::Footnote { label, blocks }),
            Frame::Item { task, blocks } => {
                if let Some(Frame::List { items, .. }) = self.stack.last_mut() {
                    items.push(ListItem { task, blocks });
                } else {
                    self.blocks_mut().extend(blocks);
                }
            }
        }
    }

    fn style(&self) -> InlineStyle {
        InlineStyle {
            bold: self.bold > 0,
            italic: self.italic > 0,
            strike: self.strike > 0,
            code: false,
        }
    }

    fn push_inline(&mut self, inline: Inline) {
        if let Some(t) = &mut self.table {
            if let Some(cell) = &mut t.cell {
                cell.push(inline);
            }
            return;
        }
        if self.inline.is_none() {
            // Tight list items carry text without a Paragraph wrapper.
            self.inline = Some((InlineKind::Paragraph, Vec::new()));
        }
        self.inline.as_mut().unwrap().1.push(inline);
    }

    fn text(&mut self, text: &str, code: bool) {
        if self.in_metadata {
            return;
        }
        if let Some((_, alt)) = &mut self.image {
            alt.push_str(text);
            return;
        }
        if let Some((_, body)) = &mut self.code {
            body.push_str(text);
            return;
        }
        if let Some(h) = &mut self.html {
            h.push_str(text);
            return;
        }
        let mut style = self.style();
        style.code = code;
        self.push_inline(Inline::Text {
            text: text.to_string(),
            style,
            link: self.links.last().cloned(),
        });
    }

    fn close_inline(&mut self) {
        let Some((kind, runs)) = self.inline.take() else {
            return;
        };
        match kind {
            InlineKind::Paragraph => {
                let meaningful: Vec<&Inline> = runs
                    .iter()
                    .filter(|i| !matches!(i, Inline::Text { text, .. } if text.trim().is_empty()))
                    .collect();
                if meaningful.is_empty() {
                    return;
                }
                if let [Inline::Image { url, alt }] = meaningful.as_slice() {
                    let b = Block::Image {
                        url: url.clone(),
                        alt: alt.clone(),
                    };
                    self.push_block(b);
                } else {
                    self.push_block(Block::Paragraph(runs));
                }
            }
            InlineKind::Heading(level) => {
                let base = slugify(&plain_text(&runs));
                let n = self.slugs.entry(base.clone()).or_insert(0);
                let anchor = if *n == 0 { base } else { format!("{base}-{n}") };
                *n += 1;
                self.push_block(Block::Heading {
                    level,
                    inlines: runs,
                    anchor,
                });
            }
        }
    }

    fn event(&mut self, ev: Event) {
        match ev {
            Event::Start(tag) => self.start(tag),
            Event::End(tag) => self.end(tag),
            Event::Text(t) => self.text(&t, false),
            Event::Code(t) | Event::InlineMath(t) => self.text(&t, true),
            Event::DisplayMath(t) => {
                self.close_inline();
                self.push_block(Block::Code {
                    lang: "math".into(),
                    text: t.to_string(),
                });
            }
            Event::Html(t) => {
                if let Some(h) = &mut self.html {
                    h.push_str(&t);
                }
            }
            Event::InlineHtml(t) => {
                let tag = t.trim().to_ascii_lowercase();
                if tag.starts_with("<br") {
                    self.push_inline(Inline::LineBreak);
                }
                // Other inline tags (<kbd>, <sup>, …) are dropped; their text still shows.
            }
            Event::SoftBreak => self.text(" ", false),
            Event::HardBreak => self.push_inline(Inline::LineBreak),
            Event::Rule => {
                self.close_inline();
                self.push_block(Block::Rule);
            }
            Event::FootnoteReference(label) => {
                let mut style = self.style();
                style.code = false;
                self.push_inline(Inline::Text {
                    text: format!("[{label}]"),
                    style,
                    link: Some(format!("#fn-{label}")),
                });
            }
            Event::TaskListMarker(done) => {
                if let Some(Frame::Item { task, .. }) = self.stack.last_mut() {
                    *task = Some(done);
                }
            }
        }
    }

    fn start(&mut self, tag: Tag) {
        match tag {
            Tag::Paragraph => {
                if self.table.is_none() {
                    self.close_inline();
                    self.inline = Some((InlineKind::Paragraph, Vec::new()));
                }
            }
            Tag::Heading { level, .. } => {
                self.close_inline();
                self.inline = Some((InlineKind::Heading(level as u8), Vec::new()));
            }
            Tag::BlockQuote(kind) => {
                self.close_inline();
                let kind = kind.map(|k| match k {
                    BlockQuoteKind::Note => QuoteKind::Note,
                    BlockQuoteKind::Tip => QuoteKind::Tip,
                    BlockQuoteKind::Important => QuoteKind::Important,
                    BlockQuoteKind::Warning => QuoteKind::Warning,
                    BlockQuoteKind::Caution => QuoteKind::Caution,
                });
                self.stack.push(Frame::Quote {
                    kind,
                    blocks: Vec::new(),
                });
            }
            Tag::CodeBlock(kind) => {
                self.close_inline();
                let lang = match kind {
                    CodeBlockKind::Fenced(info) => {
                        info.split_whitespace().next().unwrap_or("").to_string()
                    }
                    CodeBlockKind::Indented => String::new(),
                };
                self.code = Some((lang, String::new()));
            }
            Tag::HtmlBlock => {
                self.close_inline();
                self.html = Some(String::new());
            }
            Tag::List(start) => {
                self.close_inline();
                self.stack.push(Frame::List {
                    start,
                    items: Vec::new(),
                });
            }
            Tag::Item => {
                self.close_inline();
                self.stack.push(Frame::Item {
                    task: None,
                    blocks: Vec::new(),
                });
            }
            Tag::FootnoteDefinition(label) => {
                self.close_inline();
                self.stack.push(Frame::Footnote {
                    label: label.to_string(),
                    blocks: Vec::new(),
                });
            }
            Tag::Table(aligns) => {
                self.close_inline();
                self.table = Some(TableBuilder {
                    aligns: aligns
                        .into_iter()
                        .map(|a| match a {
                            PAlign::None => Align::None,
                            PAlign::Left => Align::Left,
                            PAlign::Center => Align::Center,
                            PAlign::Right => Align::Right,
                        })
                        .collect(),
                    header: Vec::new(),
                    rows: Vec::new(),
                    row: Vec::new(),
                    cell: None,
                });
            }
            Tag::TableHead | Tag::TableRow => {
                if let Some(t) = &mut self.table {
                    t.row.clear();
                }
            }
            Tag::TableCell => {
                if let Some(t) = &mut self.table {
                    t.cell = Some(Vec::new());
                }
            }
            Tag::Emphasis => self.italic += 1,
            Tag::Strong => self.bold += 1,
            Tag::Strikethrough => self.strike += 1,
            Tag::Link { dest_url, .. } => self.links.push(dest_url.to_string()),
            Tag::Image { dest_url, .. } => self.image = Some((dest_url.to_string(), String::new())),
            Tag::MetadataBlock(_) => self.in_metadata = true,
            _ => {}
        }
    }

    fn end(&mut self, tag: TagEnd) {
        match tag {
            TagEnd::Paragraph | TagEnd::Heading(_) => {
                if self.table.is_none() {
                    self.close_inline();
                }
            }
            TagEnd::BlockQuote(_) | TagEnd::List(_) | TagEnd::Item | TagEnd::FootnoteDefinition => {
                self.pop_frame()
            }
            TagEnd::CodeBlock => {
                if let Some((lang, mut text)) = self.code.take() {
                    if text.ends_with('\n') {
                        text.pop();
                    }
                    self.push_block(Block::Code { lang, text });
                }
            }
            TagEnd::HtmlBlock => {
                if let Some(h) = self.html.take() {
                    let h = h.trim_end().to_string();
                    if !h.is_empty() {
                        self.push_block(Block::Html(h));
                    }
                }
            }
            TagEnd::TableCell => {
                if let Some(t) = &mut self.table
                    && let Some(cell) = t.cell.take()
                {
                    t.row.push(cell);
                }
            }
            TagEnd::TableHead => {
                if let Some(t) = &mut self.table {
                    t.header = std::mem::take(&mut t.row);
                }
            }
            TagEnd::TableRow => {
                if let Some(t) = &mut self.table {
                    let row = std::mem::take(&mut t.row);
                    t.rows.push(row);
                }
            }
            TagEnd::Table => {
                if let Some(t) = self.table.take() {
                    self.push_block(Block::Table(Table {
                        aligns: t.aligns,
                        header: t.header,
                        rows: t.rows,
                    }));
                }
            }
            TagEnd::Emphasis => self.italic = self.italic.saturating_sub(1),
            TagEnd::Strong => self.bold = self.bold.saturating_sub(1),
            TagEnd::Strikethrough => self.strike = self.strike.saturating_sub(1),
            TagEnd::Link => {
                self.links.pop();
            }
            TagEnd::Image => {
                if let Some((url, alt)) = self.image.take() {
                    self.push_inline(Inline::Image { url, alt });
                }
            }
            TagEnd::MetadataBlock(_) => self.in_metadata = false,
            _ => {}
        }
    }
}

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
        let d = parse("# A\n\n# A\n\n# A\n");
        let anchors: Vec<_> = d
            .blocks
            .iter()
            .filter_map(|b| match b {
                Block::Heading { anchor, .. } => Some(anchor.as_str()),
                _ => None,
            })
            .collect();
        assert_eq!(anchors, ["a", "a-1", "a-2"]);
    }

    #[test]
    fn tight_list_with_task_and_nesting() {
        let d = parse("- [x] done\n- open\n  - nested\n");
        let Block::List { start: None, items } = &d.blocks[0] else {
            panic!("{:?}", d.blocks)
        };
        assert_eq!(items.len(), 2);
        assert_eq!(items[0].task, Some(true));
        assert!(matches!(items[1].blocks[0], Block::Paragraph(_)));
        assert!(matches!(items[1].blocks[1], Block::List { .. }));
    }

    #[test]
    fn table_and_image_and_code() {
        let d =
            parse("| a | b |\n|---|--:|\n| 1 | 2 |\n\n![logo](x.png)\n\n```rust\nfn x(){}\n```\n");
        let Block::Table(t) = &d.blocks[0] else {
            panic!()
        };
        assert_eq!(t.header.len(), 2);
        assert_eq!(t.rows.len(), 1);
        assert_eq!(t.aligns[1], Align::Right);
        assert_eq!(
            d.blocks[1],
            Block::Image {
                url: "x.png".into(),
                alt: "logo".into()
            }
        );
        assert_eq!(
            d.blocks[2],
            Block::Code {
                lang: "rust".into(),
                text: "fn x(){}".into()
            }
        );
    }

    #[test]
    fn front_matter_is_skipped() {
        let d = parse("---\ntitle: x\n---\n\n# Hi\n");
        assert!(matches!(d.blocks[0], Block::Heading { .. }));
        assert_eq!(d.blocks.len(), 1);
    }
}
