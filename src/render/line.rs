//! A rendered screen line: styled spans + clickable link regions (in columns).

use ratatui::style::Style;
use ratatui::text::{Line, Span};
use unicode_width::UnicodeWidthStr;

#[derive(Debug, Clone, PartialEq)]
pub struct LinkRegion {
    pub start: usize,
    pub end: usize,
    pub target: String,
}

#[derive(Debug, Clone, Default)]
pub struct RLine {
    pub spans: Vec<Span<'static>>,
    pub links: Vec<LinkRegion>,
    width: usize,
}

impl RLine {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn styled(text: &str, style: Style) -> Self {
        let mut l = Self::new();
        l.push(text, style, None);
        l
    }

    pub fn width(&self) -> usize {
        self.width
    }

    pub fn is_empty(&self) -> bool {
        self.width == 0
    }

    pub fn push(&mut self, text: &str, style: Style, link: Option<&str>) {
        if text.is_empty() {
            return;
        }
        let w = text.width();
        if let Some(target) = link {
            match self.links.last_mut() {
                Some(last) if last.end == self.width && last.target == target => last.end += w,
                _ => self.links.push(LinkRegion {
                    start: self.width,
                    end: self.width + w,
                    target: target.to_string(),
                }),
            }
        }
        match self.spans.last_mut() {
            Some(last) if last.style == style => last.content.to_mut().push_str(text),
            _ => self.spans.push(Span::styled(text.to_string(), style)),
        }
        self.width += w;
    }

    /// Append another line to the right, shifting its link columns.
    pub fn append(&mut self, other: RLine) {
        let off = self.width;
        self.links.extend(other.links.into_iter().map(|mut l| {
            l.start += off;
            l.end += off;
            l
        }));
        for s in other.spans {
            let style = s.style;
            self.push_span(s.content.into_owned(), style);
        }
        self.width += other.width;
    }

    fn push_span(&mut self, text: String, style: Style) {
        match self.spans.last_mut() {
            Some(last) if last.style == style => last.content.to_mut().push_str(&text),
            _ => self.spans.push(Span::styled(text, style)),
        }
    }

    pub fn pad_to(&mut self, width: usize, style: Style) {
        if self.width < width {
            let n = width - self.width;
            self.push(&" ".repeat(n), style, None);
        }
    }

    #[allow(dead_code)] // used by search (Phase 5) and tests
    pub fn plain(&self) -> String {
        self.spans.iter().map(|s| s.content.as_ref()).collect()
    }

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
        assert_eq!(
            a.links,
            vec![LinkRegion {
                start: 3,
                end: 7,
                target: "#t".into()
            }]
        );
        assert_eq!(a.plain(), "abxlink");
    }
}
