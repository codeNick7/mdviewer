//! toc.rs — the table of contents shown in the sidebar.
//!
//! Rules (decided in docs/plan/PLAN.md §9–10):
//!   - The file has its own ToC → the sidebar shows it, and it is hidden from the page.
//!   - No own ToC and the document is longer than 2 pages → build one from headings.
//!   - Otherwise → no sidebar.
//!
//! The file on disk is never changed; "hidden" only means we don't lay it out.

use crate::doc::{Block, Document, Inline, ListItem, plain_text, slugify};
use crate::render::HeadingPos;

/// Heading titles that introduce a hand-written ToC (compared in lowercase).
const TOC_TITLES: [&str; 5] = ["table of contents", "contents", "toc", "on this page", "index"];

// A list *without* such a heading counts as a ToC only if it is
// near the top, has enough entries, and most entries link to "#sections".
const NEAR_TOP_BLOCKS: usize = 10;
const MIN_ENTRIES: usize = 3;
const MIN_ANCHOR_SHARE: f32 = 0.6;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TocSource {
    /// Written in the file.
    File,
    /// Built by us from the headings.
    Generated,
}

#[derive(Debug, Clone, PartialEq)]
pub struct TocEntry {
    /// Indent level, 0 = top.
    pub level: usize,
    pub title: String,
    /// Section anchor without the leading '#', e.g. "getting-started".
    pub target: Option<String>,
}

#[derive(Debug, Clone)]
pub struct Toc {
    pub source: TocSource,
    pub entries: Vec<TocEntry>,
}

// ===========================================================================
// Finding the file's own ToC
// ===========================================================================

/// Look for a ToC written in the file. If found, remove it from `doc` (so the page
/// doesn't show it twice) and return it.
pub fn extract_own_toc(doc: &mut Document) -> Option<Toc> {
    // Case (a): a heading like "## Table of Contents" followed by a list of links.
    if let Some(index) = find_titled_toc(&doc.blocks) {
        let entries = list_entries(&doc.blocks[index + 1]);
        doc.blocks.remove(index + 1); // the list
        doc.blocks.remove(index); // the heading
        return Some(Toc { source: TocSource::File, entries });
    }

    // Case (b): a list near the top whose items mostly link to sections.
    if let Some(index) = find_anchor_list(&doc.blocks) {
        let entries = list_entries(&doc.blocks[index]);
        doc.blocks.remove(index);
        return Some(Toc { source: TocSource::File, entries });
    }

    None
}

/// Index of a ToC heading that is directly followed by a list with section links.
fn find_titled_toc(blocks: &[Block]) -> Option<usize> {
    for index in 0..blocks.len().saturating_sub(1) {
        if !is_toc_heading(&blocks[index]) {
            continue;
        }
        let entries = list_entries(&blocks[index + 1]);
        if count_linked(&entries) > 0 {
            return Some(index);
        }
    }
    None
}

/// Index of a list near the top that looks like a ToC.
fn find_anchor_list(blocks: &[Block]) -> Option<usize> {
    let search_until = blocks.len().min(NEAR_TOP_BLOCKS);
    for index in 0..search_until {
        if !matches!(blocks[index], Block::List { .. }) {
            continue;
        }
        let entries = list_entries(&blocks[index]);
        let total = entries.len();
        let linked = count_linked(&entries);
        let mostly_linked = linked as f32 >= total as f32 * MIN_ANCHOR_SHARE;
        if total >= MIN_ENTRIES && mostly_linked {
            return Some(index);
        }
    }
    None
}

fn is_toc_heading(block: &Block) -> bool {
    match block {
        Block::Heading { inlines, .. } => {
            let title = plain_text(inlines).trim().to_lowercase();
            let title = title.trim_end_matches(':'); // "Contents:" counts too
            TOC_TITLES.contains(&title)
        }
        _ => false,
    }
}

/// How many entries link to a section.
fn count_linked(entries: &[TocEntry]) -> usize {
    let mut count = 0;
    for entry in entries {
        if entry.target.is_some() {
            count += 1;
        }
    }
    count
}

/// The entries of a list block (empty if the block is not a list).
fn list_entries(block: &Block) -> Vec<TocEntry> {
    match block {
        Block::List { items, .. } => flatten_items(items, 0),
        _ => Vec::new(),
    }
}

/// Turn a (possibly nested) list into a flat list of entries with indent levels.
/// Each item's first paragraph is its title; its first "#..." link is its target.
fn flatten_items(items: &[ListItem], level: usize) -> Vec<TocEntry> {
    let mut entries = Vec::new();
    for item in items {
        let mut have_title = false;
        for block in &item.blocks {
            match block {
                Block::Paragraph(runs) => {
                    if !have_title {
                        have_title = true;
                        entries.push(TocEntry {
                            level,
                            title: plain_text(runs).trim().to_string(),
                            target: first_section_link(runs),
                        });
                    }
                }
                Block::List { items: sub_items, .. } => {
                    // Nested list → entries one level deeper.
                    entries.extend(flatten_items(sub_items, level + 1));
                }
                _ => {}
            }
        }
    }
    entries
}

/// The first link in the text that points inside this file ("#section").
/// Links to other files or websites are skipped.
fn first_section_link(runs: &[Inline]) -> Option<String> {
    for run in runs {
        if let Inline::Text { link: Some(link), .. } = run {
            // `strip_prefix` gives Some("section") for "#section", None otherwise.
            if let Some(anchor) = link.strip_prefix('#') {
                return Some(anchor.to_string());
            }
        }
    }
    None
}

// ===========================================================================
// Building a ToC from headings
// ===========================================================================

/// ToC from the rendered headings. Levels are shifted so the top level is 0
/// (a file that starts at "##" doesn't get a useless first indent).
/// Returns None if there are no headings.
pub fn generated(headings: &[HeadingPos]) -> Option<Toc> {
    if headings.is_empty() {
        return None;
    }
    let mut top_level = headings[0].level;
    for heading in headings {
        top_level = top_level.min(heading.level);
    }

    let mut entries = Vec::new();
    for heading in headings {
        entries.push(TocEntry {
            level: (heading.level - top_level) as usize,
            title: heading.title.clone(),
            target: Some(heading.anchor.clone()),
        });
    }
    Some(Toc { source: TocSource::Generated, entries })
}

// ===========================================================================
// Finding where each entry is on screen
// ===========================================================================

/// For each entry, the rendered line of its heading (None if not found).
/// Tries, in order: exact anchor, anchor written as a title, then the title text.
pub fn resolve(entries: &[TocEntry], headings: &[HeadingPos]) -> Vec<Option<usize>> {
    let mut lines = Vec::new();
    for entry in entries {
        lines.push(find_heading_line(entry, headings));
    }
    lines
}

fn find_heading_line(entry: &TocEntry, headings: &[HeadingPos]) -> Option<usize> {
    if let Some(target) = &entry.target {
        // Exact anchor: "#getting-started".
        for heading in headings {
            if heading.anchor == *target {
                return Some(heading.line);
            }
        }
        // Anchor written loosely: "#Getting Started".
        let slug = slugify(target);
        for heading in headings {
            if heading.anchor == slug {
                return Some(heading.line);
            }
        }
    }
    // Last try: same title text.
    let title = entry.title.trim().to_lowercase();
    for heading in headings {
        if heading.title.to_lowercase() == title {
            return Some(heading.line);
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::doc::parse;

    fn entry(level: usize, title: &str, target: Option<&str>) -> TocEntry {
        TocEntry { level, title: title.to_string(), target: target.map(String::from) }
    }

    fn heading(level: u8, title: &str, anchor: &str, line: usize) -> HeadingPos {
        HeadingPos { level, title: title.to_string(), anchor: anchor.to_string(), line }
    }

    #[test]
    fn toc_under_heading_is_extracted_and_hidden() {
        let mut doc = parse("# Title\n\n## Contents\n\n- [A](#a)\n  - [B](#b)\n\n## A\n\n## B\n");
        let toc = extract_own_toc(&mut doc).expect("toc");
        assert_eq!(toc.source, TocSource::File);
        assert_eq!(toc.entries, vec![entry(0, "A", Some("a")), entry(1, "B", Some("b"))]);
        // "Contents" heading and its list are gone from the page; 3 headings remain.
        assert_eq!(doc.blocks.len(), 3);
    }

    #[test]
    fn anchor_list_near_top_is_a_toc() {
        let mut doc = parse("# T\n\n- [One](#one)\n- [Two](#two)\n- [Three](#three)\n\n## One\n");
        assert!(extract_own_toc(&mut doc).is_some());
        assert_eq!(doc.blocks.len(), 2);
    }

    #[test]
    fn ordinary_lists_are_not_a_toc() {
        let mut doc = parse("# T\n\n- apples\n- pears\n- [site](https://x.y)\n");
        assert!(extract_own_toc(&mut doc).is_none());
        assert_eq!(doc.blocks.len(), 2);
    }

    #[test]
    fn generated_levels_start_at_zero() {
        let headings = vec![heading(2, "A", "a", 0), heading(3, "B", "b", 4)];
        let toc = generated(&headings).unwrap();
        assert_eq!(toc.entries[0].level, 0);
        assert_eq!(toc.entries[1].level, 1);
        assert_eq!(resolve(&toc.entries, &headings), vec![Some(0), Some(4)]);
    }

    #[test]
    fn resolve_falls_back_to_title() {
        let headings = vec![heading(2, "Getting Started", "getting-started", 9)];
        let entries = vec![
            entry(0, "Getting Started", Some("Getting Started")),
            entry(0, "getting started", None),
            entry(0, "Missing", Some("nope")),
        ];
        assert_eq!(resolve(&entries, &headings), vec![Some(9), Some(9), None]);
    }
}
