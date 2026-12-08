//! search.rs — find text in the rendered lines.
//!
//! We search what is on screen (the rendered lines), not the Markdown source, so
//! "**bold**" is found by typing "bold". A match is a line number plus a column
//! range, which the screen uses to highlight it.
//!
//! Smart case: an all-lowercase query ignores case ("rust" finds "Rust");
//! a query with a capital letter must match exactly ("Rust" doesn't find "rust").

use unicode_width::UnicodeWidthChar;

use crate::render::RLine;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Match {
    /// Index into the rendered lines.
    pub line: usize,
    /// Screen columns `start..end` within that line.
    pub start: usize,
    pub end: usize,
}

/// Every place `query` appears, in reading order.
pub fn find_all(lines: &[RLine], query: &str) -> Vec<Match> {
    let mut matches = Vec::new();
    if query.is_empty() {
        return matches;
    }
    let ignore_case = !has_uppercase(query);
    let query_chars = prepare(query, ignore_case);

    for (line_index, line) in lines.iter().enumerate() {
        let text = line.plain();
        let line_chars = prepare(&text, ignore_case);
        let columns = column_positions(&text);
        find_in_line(&line_chars, &query_chars, &columns, line_index, &mut matches);
    }
    matches
}

fn has_uppercase(text: &str) -> bool {
    for c in text.chars() {
        if c.is_uppercase() {
            return true;
        }
    }
    false
}

/// The characters to compare, lowercased when ignoring case.
fn prepare(text: &str, ignore_case: bool) -> Vec<char> {
    let mut chars = Vec::new();
    for c in text.chars() {
        if ignore_case {
            chars.push(lowercase(c));
        } else {
            chars.push(c);
        }
    }
    chars
}

/// Lowercase one character (keeps it one character, so positions stay the same).
fn lowercase(c: char) -> char {
    match c.to_lowercase().next() {
        Some(lower) => lower,
        None => c,
    }
}

/// `columns[i]` = screen column where character i starts; one extra entry for the end.
/// (Wide characters such as 日 take 2 columns.)
fn column_positions(text: &str) -> Vec<usize> {
    let mut columns = Vec::new();
    let mut column = 0;
    for c in text.chars() {
        columns.push(column);
        column += c.width().unwrap_or(0);
    }
    columns.push(column);
    columns
}

/// Simple search: try every starting position. Fast enough for documents of
/// thousands of lines.
fn find_in_line(line: &[char], query: &[char], columns: &[usize], line_index: usize, out: &mut Vec<Match>) {
    if query.len() > line.len() {
        return;
    }
    let mut start = 0;
    while start + query.len() <= line.len() {
        if line[start..start + query.len()] == *query {
            let end = start + query.len();
            out.push(Match { line: line_index, start: columns[start], end: columns[end] });
            start = end; // matches don't overlap
        } else {
            start += 1;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ratatui::style::Style;

    fn lines(texts: &[&str]) -> Vec<RLine> {
        let mut out = Vec::new();
        for text in texts {
            out.push(RLine::styled(text, Style::new()));
        }
        out
    }

    #[test]
    fn smart_case() {
        let doc = lines(&["Rust and rust", "RUST"]);
        assert_eq!(find_all(&doc, "rust").len(), 3); // lowercase: ignore case
        assert_eq!(find_all(&doc, "Rust"), vec![Match { line: 0, start: 0, end: 4 }]);
    }

    #[test]
    fn columns_count_wide_characters() {
        let doc = lines(&["日本 text"]);
        assert_eq!(find_all(&doc, "text"), vec![Match { line: 0, start: 5, end: 9 }]);
    }

    #[test]
    fn no_overlapping_matches() {
        let doc = lines(&["aaaa"]);
        assert_eq!(find_all(&doc, "aa").len(), 2);
        assert!(find_all(&doc, "").is_empty());
    }
}
