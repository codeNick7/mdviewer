//! Our Markdown renderer: Document + width → flat list of styled screen lines.
//!
//! Rendering happens once per (document, width). Scrolling, paging, ToC jumps and
//! (later) search and link clicks are then just index math on `Rendered::lines`.

mod line;
mod table;
mod wrap;

pub use line::RLine;

use ratatui::style::Style;
use unicode_width::UnicodeWidthStr;

use crate::doc::{Block, Document, ListItem, QuoteKind, plain_text};
use crate::theme::Theme;
use wrap::{hard_wrap, wrap};

/// Narrowest width we lay out for; narrower terminals just clip.
const MIN_WIDTH: usize = 20;

#[derive(Debug, Clone)]
pub struct HeadingPos {
    #[allow(dead_code)] // used by the ToC sidebar (Phase 3)
    pub level: u8,
    #[allow(dead_code)]
    pub title: String,
    #[allow(dead_code)]
    pub anchor: String,
    pub line: usize,
}

#[derive(Debug, Default)]
pub struct Rendered {
    pub lines: Vec<RLine>,
    pub headings: Vec<HeadingPos>,
    /// Non-heading anchors (footnotes) → line index.
    pub anchors: Vec<(String, usize)>,
}

impl Rendered {
    fn push(&mut self, l: RLine) {
        self.lines.push(l);
    }

    fn blank(&mut self) {
        self.lines.push(RLine::new());
    }

    /// Append `other`, prefixing its first line with `first` and the rest with `rest`.
    fn extend_prefixed(&mut self, other: Rendered, first: &RLine, rest: &RLine) {
        let off = self.lines.len();
        for (i, l) in other.lines.into_iter().enumerate() {
            let mut p = if i == 0 { first.clone() } else { rest.clone() };
            p.append(l);
            self.lines.push(p);
        }
        self.headings
            .extend(other.headings.into_iter().map(|mut h| {
                h.line += off;
                h
            }));
        self.anchors
            .extend(other.anchors.into_iter().map(|(a, l)| (a, l + off)));
    }
}

pub fn layout(doc: &Document, width: usize, th: &Theme) -> Rendered {
    let ctx = Ctx { th };
    ctx.blocks(&doc.blocks, width.max(MIN_WIDTH), 0, th.text, false)
}

struct Ctx<'a> {
    th: &'a Theme,
}

impl Ctx<'_> {
    fn blocks(
        &self,
        blocks: &[Block],
        width: usize,
        depth: usize,
        base: Style,
        in_item: bool,
    ) -> Rendered {
        let mut out = Rendered::default();
        for (i, b) in blocks.iter().enumerate() {
            // Inside list items a nested list follows its text without a gap.
            let tight = in_item && matches!(b, Block::List { .. });
            if i > 0 && !tight {
                out.blank();
            }
            self.block(b, width, depth, base, &mut out);
        }
        out
    }

    fn block(&self, b: &Block, width: usize, depth: usize, base: Style, out: &mut Rendered) {
        let th = self.th;
        match b {
            Block::Paragraph(runs) => {
                for l in wrap(runs, width, base, th) {
                    out.push(l);
                }
            }
            Block::Heading {
                level,
                inlines,
                anchor,
            } => {
                let idx = (*level as usize).clamp(1, 6) - 1;
                let style = th.headings[idx];
                out.headings.push(HeadingPos {
                    level: *level,
                    title: plain_text(inlines).trim().to_string(),
                    anchor: anchor.clone(),
                    line: out.lines.len(),
                });
                for l in wrap(inlines, width, style, th) {
                    out.push(l);
                }
                match level {
                    1 => out.push(RLine::styled(&"━".repeat(width), style)),
                    2 => out.push(RLine::styled(&"─".repeat(width), th.dim)),
                    _ => {}
                }
            }
            Block::Quote { kind, blocks } => {
                let (bar, label) = match kind {
                    None => (th.quote_bar, None),
                    Some(k) => {
                        let (i, name) = match k {
                            QuoteKind::Note => (0, "Note"),
                            QuoteKind::Tip => (1, "Tip"),
                            QuoteKind::Important => (2, "Important"),
                            QuoteKind::Warning => (3, "Warning"),
                            QuoteKind::Caution => (4, "Caution"),
                        };
                        (th.alert[i], Some(name))
                    }
                };
                let prefix = RLine::styled("▎ ", bar);
                if let Some(name) = label {
                    let mut l = prefix.clone();
                    l.push(name, bar, None);
                    out.push(l);
                }
                let text = if kind.is_some() {
                    base
                } else {
                    base.patch(th.quote_text)
                };
                let inner = self.blocks(blocks, width.saturating_sub(2).max(1), depth, text, false);
                out.extend_prefixed(inner, &prefix, &prefix);
            }
            Block::List { start, items } => self.list(*start, items, width, depth, base, out),
            Block::Code { lang, text } => self.code(lang, text, width, out),
            Block::Table(t) => {
                for l in table::table(t, width, base, th) {
                    out.push(l);
                }
            }
            Block::Image { url, alt } => {
                let label = if alt.is_empty() {
                    "image"
                } else {
                    alt.as_str()
                };
                for chunk in hard_wrap(&format!("🖼  {label}"), width) {
                    out.push(RLine::styled(&chunk, th.image));
                }
                for chunk in hard_wrap(url, width.saturating_sub(3).max(1)) {
                    out.push(RLine::styled(&format!("   {chunk}"), th.dim));
                }
            }
            Block::Html(html) => {
                for src in html.lines() {
                    for chunk in hard_wrap(src, width) {
                        out.push(RLine::styled(&chunk, th.dim));
                    }
                }
            }
            Block::Footnote { label, blocks } => {
                out.anchors.push((format!("fn-{label}"), out.lines.len()));
                let tag = format!("[{label}] ");
                let w = tag.width();
                let inner = self.blocks(
                    blocks,
                    width.saturating_sub(w).max(1),
                    depth,
                    base.patch(th.dim),
                    false,
                );
                out.extend_prefixed(
                    inner,
                    &RLine::styled(&tag, th.dim),
                    &RLine::styled(&" ".repeat(w), th.dim),
                );
            }
            Block::Rule => out.push(RLine::styled(&"─".repeat(width), th.rule)),
        }
    }

    fn list(
        &self,
        start: Option<u64>,
        items: &[ListItem],
        width: usize,
        depth: usize,
        base: Style,
        out: &mut Rendered,
    ) {
        let th = self.th;
        const BULLETS: [&str; 3] = ["•", "◦", "▪"];
        let markers: Vec<String> = items
            .iter()
            .enumerate()
            .map(|(i, item)| match (item.task, start) {
                (Some(true), _) => "☑".to_string(),
                (Some(false), _) => "☐".to_string(),
                (None, Some(s)) => format!("{}.", s + i as u64),
                (None, None) => BULLETS[depth % BULLETS.len()].to_string(),
            })
            .collect();
        let marker_w = markers.iter().map(|m| m.width()).max().unwrap_or(1) + 1;
        let inner_w = width.saturating_sub(marker_w).max(1);

        // "Loose" list (an item holds several blocks): leave a gap between items.
        let loose = items
            .iter()
            .any(|i| i.blocks.len() > 1 && !matches!(i.blocks[1], Block::List { .. }));
        for (n, (item, marker)) in items.iter().zip(&markers).enumerate() {
            if loose && n > 0 {
                out.blank();
            }
            let pad = marker_w - marker.width();
            let first = if start.is_some() && item.task.is_none() {
                // Right-align numbers: " 9." / "10."
                let mut l = RLine::styled(&" ".repeat(pad - 1), base);
                l.push(marker, th.bullet, None);
                l.push(" ", base, None);
                l
            } else {
                let mut l = RLine::styled(marker, th.bullet);
                l.push(&" ".repeat(pad), base, None);
                l
            };
            let rest = RLine::styled(&" ".repeat(marker_w), base);
            let mut inner = self.blocks(&item.blocks, inner_w, depth + 1, base, true);
            if inner.lines.is_empty() {
                inner.blank();
            }
            out.extend_prefixed(inner, &first, &rest);
        }
    }

    fn code(&self, lang: &str, text: &str, width: usize, out: &mut Rendered) {
        let th = self.th;
        let text = text.replace('\t', "    ");
        if width < 8 {
            for src in text.lines() {
                for chunk in hard_wrap(src, width) {
                    out.push(RLine::styled(&chunk, th.code_block));
                }
            }
            return;
        }
        let inner = width - 4;
        let border = th.code_border;

        let mut top = RLine::styled("╭─", border);
        if !lang.is_empty() && lang.width() + 4 <= width {
            top.push(&format!(" {lang} "), th.dim, None);
        }
        let fill = (width - 1).saturating_sub(top.width());
        top.push(&"─".repeat(fill), border, None);
        top.push("╮", border, None);
        out.push(top);

        let src_lines: Vec<&str> = if text.is_empty() {
            vec![""]
        } else {
            text.split('\n').collect()
        };
        for src in src_lines {
            for chunk in hard_wrap(src, inner) {
                let mut l = RLine::styled("│ ", border);
                l.push(&chunk, th.code_block, None);
                l.pad_to(width - 2, th.code_block);
                l.push(" │", border, None);
                out.push(l);
            }
        }
        out.push(RLine::styled(
            &format!("╰{}╯", "─".repeat(width - 2)),
            border,
        ));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::doc::parse;

    #[test]
    fn no_line_exceeds_width_for_samples() {
        let th = Theme::dark();
        for src in [
            include_str!("../../samples/basic.md"),
            include_str!("../../samples/features.md"),
        ] {
            let doc = parse(src);
            for width in MIN_WIDTH..=140 {
                let r = layout(&doc, width, &th);
                for (i, l) in r.lines.iter().enumerate() {
                    assert!(
                        l.width() <= width,
                        "width {width}, line {i} is {}: {:?}",
                        l.width(),
                        l.plain()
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
        for l in layout(&doc, 50, &Theme::dark()).lines {
            println!("|{}", l.plain());
        }
    }

    #[test]
    fn headings_record_line_positions() {
        let doc = parse("# One\n\ntext\n\n## Two\n\n- item\n");
        let r = layout(&doc, 40, &Theme::dark());
        let pos: Vec<(u8, usize)> = r.headings.iter().map(|h| (h.level, h.line)).collect();
        // "# One" + underline + blank + "text" + blank → "## Two" at line 5
        assert_eq!(pos, [(1, 0), (2, 5)]);
        assert_eq!(r.lines[5].plain(), "Two");
    }

    #[test]
    fn list_markers_and_nesting() {
        let doc = parse("1. a\n2. b\n   - c\n");
        let r = layout(&doc, 40, &Theme::dark());
        let text: Vec<String> = r.lines.iter().map(|l| l.plain()).collect();
        assert_eq!(text, ["1. a", "2. b", "   ◦ c"]);
    }

    #[test]
    fn code_block_box() {
        let doc = parse("```rs\nlet x = 1;\n```\n");
        let r = layout(&doc, 24, &Theme::dark());
        let text: Vec<String> = r.lines.iter().map(|l| l.plain()).collect();
        assert_eq!(text[0], "╭─ rs ─────────────────╮");
        assert_eq!(text[1], "│ let x = 1;           │");
        assert_eq!(text[2], "╰──────────────────────╯");
    }

    #[test]
    fn table_grid() {
        let doc = parse("| a | bb |\n|---|---:|\n| 1 | 2 |\n");
        let r = layout(&doc, 40, &Theme::dark());
        let text: Vec<String> = r.lines.iter().map(|l| l.plain()).collect();
        assert_eq!(
            text,
            [
                "┌───┬────┐",
                "│ a │ bb │",
                "├───┼────┤",
                "│ 1 │  2 │",
                "└───┴────┘"
            ]
        );
    }
}
