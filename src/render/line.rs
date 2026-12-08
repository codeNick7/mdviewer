//! line.rs — RLine, one rendered screen line.
//!
//! An RLine is a row of styled text pieces ("spans") plus the column ranges that
//! are links (so a mouse click at column X can be mapped to a link later).
//! Every part of the renderer produces RLines; the screen draws them.

use ratatui::style::Style;
use ratatui::text::{Line, Span};
use unicode_width::UnicodeWidthStr;

/// Columns `start..end` of a line link to `target`.
#[derive(Debug, Clone, PartialEq)]
pub struct LinkRegion {
    pub start: usize,
    pub end: usize,
    pub target: String,
}

/// `Span<'static>`: a styled piece of text that owns its string
/// (`'static` = it doesn't borrow from anything that could go away).
#[derive(Debug, Clone, Default)]
pub struct RLine {
    pub spans: Vec<Span<'static>>,
    pub links: Vec<LinkRegion>,
    /// Width in terminal columns (CJK and emoji count as 2).
    width: usize,
}

impl RLine {
    /// An empty line.
    pub fn new() -> Self {
        RLine::default()
    }

    /// A line holding one piece of styled text.
    pub fn styled(text: &str, style: Style) -> Self {
        let mut line = RLine::new();
        line.push(text, style, None);
        line
    }

    pub fn width(&self) -> usize {
        self.width
    }

    pub fn is_empty(&self) -> bool {
        self.width == 0
    }

    /// Add text at the end of the line. `link` is the target if the text is a link.
    pub fn push(&mut self, text: &str, style: Style, link: Option<&str>) {
        if text.is_empty() {
            return;
        }
        let text_width = text.width();
        if let Some(target) = link {
            self.add_link_columns(target, text_width);
        }
        self.add_text(text, style);
        self.width += text_width;
    }

    /// Record that the next `text_width` columns link to `target`.
    /// If the previous link region is the same link and touches, just extend it.
    fn add_link_columns(&mut self, target: &str, text_width: usize) {
        if let Some(last) = self.links.last_mut() {
            if last.end == self.width && last.target == target {
                last.end += text_width;
                return;
            }
        }
        self.links.push(LinkRegion { start: self.width, end: self.width + text_width, target: target.to_string() });
    }

    /// Add text as a span; merge with the previous span if the style is the same
    /// (fewer spans = faster drawing).
    fn add_text(&mut self, text: &str, style: Style) {
        if let Some(last) = self.spans.last_mut() {
            if last.style == style {
                last.content.to_mut().push_str(text);
                return;
            }
        }
        self.spans.push(Span::styled(text.to_string(), style));
    }

    /// Glue `other` onto the right end of this line.
    /// Its link columns move right by our current width.
    pub fn append(&mut self, other: RLine) {
        let shift = self.width;
        for mut link in other.links {
            link.start += shift;
            link.end += shift;
            self.links.push(link);
        }
        for span in other.spans {
            self.add_text(&span.content, span.style);
        }
        self.width += other.width;
    }

    /// Add spaces until the line is `width` columns wide.
    pub fn pad_to(&mut self, width: usize, style: Style) {
        if self.width < width {
            let missing = width - self.width;
            self.push(&" ".repeat(missing), style, None);
        }
    }

    /// The text without styling.
    #[allow(dead_code)] // used by search (Phase 5) and tests
    pub fn plain(&self) -> String {
        let mut text = String::new();
        for span in &self.spans {
            text.push_str(&span.content);
        }
        text
    }

    /// Convert to the type the drawing library (ratatui) understands.
    pub fn to_line(&self) -> Line<'static> {
        Line::from(self.spans.clone())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn links_shift_on_append() {
        let mut a = RLine::styled("ab", Style::new());
        let mut b = RLine::new();
        b.push("x", Style::new(), None);
        b.push("link", Style::new(), Some("#t"));
        a.append(b);
        assert_eq!(a.width(), 7);
        assert_eq!(a.links, vec![LinkRegion { start: 3, end: 7, target: "#t".into() }]);
        assert_eq!(a.plain(), "abxlink");
    }
}
