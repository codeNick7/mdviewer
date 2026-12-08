//! wrap.rs — word wrapping of styled text.
//!
//! Input: the inlines of a paragraph (text runs with bold/italic/code/link).
//! Output: RLines that each fit in `width` columns.
//!
//! Two steps:
//!   1. tokenize(): cut the runs into Words, Spaces and Breaks.
//!      A word can be made of several styled pieces, e.g. `**bold**,` is the
//!      piece "bold" (bold) + the piece "," (normal) — one word, so the comma
//!      never ends up alone on the next line.
//!   2. wrap(): place words on lines; start a new line when the next word won't fit.
//!      A word wider than a whole line is split character by character.

use ratatui::style::{Modifier, Style};
use unicode_width::{UnicodeWidthChar, UnicodeWidthStr};

use super::line::RLine;
use crate::doc::{Inline, InlineStyle};
use crate::theme::Theme;

/// Part of a word with one style.
struct Piece {
    text: String,
    style: Style,
    link: Option<String>,
}

enum Token {
    Word(Vec<Piece>),
    /// A space between words. It keeps its style so underlined links stay
    /// underlined across the space ("[two words](url)").
    Space {
        style: Style,
        link: Option<String>,
    },
    /// Forced line break (`<br>` or two trailing spaces).
    Break,
}

/// The final screen style for a run of text.
pub fn inline_style(base: Style, inline: InlineStyle, is_link: bool, theme: &Theme) -> Style {
    let mut style = base;
    if inline.code {
        style = style.patch(theme.code_inline); // `patch` = lay these settings on top
    }
    if is_link {
        style = style.patch(theme.link);
    }
    if inline.bold {
        style = style.add_modifier(Modifier::BOLD);
    }
    if inline.italic {
        style = style.add_modifier(Modifier::ITALIC);
    }
    if inline.strike {
        style = style.add_modifier(Modifier::CROSSED_OUT);
    }
    style
}

// ---------------------------------------------------------------------------
// Step 1: tokenize
// ---------------------------------------------------------------------------

/// Collects tokens; the word being built lives in `word` until a space ends it.
struct Tokenizer {
    tokens: Vec<Token>,
    word: Vec<Piece>,
}

impl Tokenizer {
    /// The current word is complete: move it into the token list.
    fn end_word(&mut self) {
        if !self.word.is_empty() {
            let word = std::mem::take(&mut self.word);
            self.tokens.push(Token::Word(word));
        }
    }

    fn add_space(&mut self, style: Style, link: Option<String>) {
        self.end_word();
        // Several spaces in a row count as one.
        let last_is_space = matches!(self.tokens.last(), Some(Token::Space { .. }));
        if !last_is_space {
            self.tokens.push(Token::Space { style, link });
        }
    }

    fn add_break(&mut self) {
        self.end_word();
        self.tokens.push(Token::Break);
    }
}

fn tokenize(runs: &[Inline], base: Style, theme: &Theme) -> Vec<Token> {
    let mut t = Tokenizer { tokens: Vec::new(), word: Vec::new() };

    for run in runs {
        match run {
            Inline::LineBreak => t.add_break(),

            Inline::Image { alt, .. } => {
                // Images inside a sentence show as a small label.
                let label = if alt.is_empty() { "image" } else { alt.as_str() };
                t.word.push(Piece { text: format!("[🖼 {label}]"), style: base.patch(theme.image), link: None });
            }

            Inline::Text { text, style, link } => {
                let run_style = inline_style(base, *style, link.is_some(), theme);
                // A new run starts a new piece (even mid-word: "**bold**,").
                let mut piece_started = false;
                for ch in text.chars() {
                    if ch.is_whitespace() {
                        t.add_space(run_style, link.clone());
                        piece_started = false;
                        continue;
                    }
                    if !piece_started {
                        t.word.push(Piece { text: String::new(), style: run_style, link: link.clone() });
                        piece_started = true;
                    }
                    // `unwrap()` is safe: we pushed a piece just above if there was none.
                    t.word.last_mut().unwrap().text.push(ch);
                }
            }
        }
    }
    t.end_word();
    t.tokens
}

// ---------------------------------------------------------------------------
// Step 2: wrap
// ---------------------------------------------------------------------------

/// A space we have seen but not placed yet: it is only written if another word
/// follows on the same line (no trailing spaces at line ends).
struct PendingSpace {
    style: Style,
    link: Option<String>,
}

/// Wrap styled text to `width` columns.
pub fn wrap(runs: &[Inline], width: usize, base: Style, theme: &Theme) -> Vec<RLine> {
    let width = width.max(1);
    let mut lines: Vec<RLine> = Vec::new();
    let mut current = RLine::new();
    let mut pending_space: Option<PendingSpace> = None;

    for token in tokenize(runs, base, theme) {
        match token {
            Token::Space { style, link } => {
                // Spaces at the start of a line are dropped.
                if !current.is_empty() {
                    pending_space = Some(PendingSpace { style, link });
                }
            }

            Token::Break => {
                lines.push(std::mem::take(&mut current));
                pending_space = None;
            }

            Token::Word(pieces) => {
                let word_width = width_of_pieces(&pieces);
                let space_width = if pending_space.is_some() { 1 } else { 0 };

                if current.width() + space_width + word_width <= width {
                    // Fits on the current line.
                    if let Some(space) = pending_space.take() {
                        current.push(" ", space.style, space.link.as_deref());
                    }
                    push_pieces(&mut current, &pieces);
                } else if word_width <= width {
                    // Doesn't fit here, but fits on a fresh line.
                    lines.push(std::mem::take(&mut current));
                    push_pieces(&mut current, &pieces);
                } else {
                    // Wider than a whole line: split it character by character.
                    if let Some(space) = pending_space.take() {
                        if current.width() + 1 < width {
                            current.push(" ", space.style, space.link.as_deref());
                        }
                    }
                    split_long_word(&mut lines, &mut current, &pieces, width);
                }
                pending_space = None;
            }
        }
    }

    // Always return at least one line (an empty paragraph is one empty line).
    if !current.is_empty() || lines.is_empty() {
        lines.push(current);
    }
    lines
}

fn width_of_pieces(pieces: &[Piece]) -> usize {
    let mut total = 0;
    for piece in pieces {
        total += piece.text.width();
    }
    total
}

fn push_pieces(line: &mut RLine, pieces: &[Piece]) {
    for piece in pieces {
        // `as_deref()` turns Option<String> into Option<&str>.
        line.push(&piece.text, piece.style, piece.link.as_deref());
    }
}

fn split_long_word(lines: &mut Vec<RLine>, current: &mut RLine, pieces: &[Piece], width: usize) {
    for piece in pieces {
        for ch in piece.text.chars() {
            let char_width = ch.width().unwrap_or(0);
            if current.width() + char_width > width && !current.is_empty() {
                lines.push(std::mem::take(current));
            }
            current.push(&ch.to_string(), piece.style, piece.link.as_deref());
        }
    }
}

/// Split plain text into chunks no wider than `width` columns
/// (used for code blocks, HTML and URLs, where we don't look for spaces).
pub fn hard_wrap(text: &str, width: usize) -> Vec<String> {
    let width = width.max(1);
    let mut chunks: Vec<String> = Vec::new();
    let mut current = String::new();
    let mut current_width = 0;
    for ch in text.chars() {
        let char_width = ch.width().unwrap_or(0);
        if current_width + char_width > width && !current.is_empty() {
            chunks.push(std::mem::take(&mut current));
            current_width = 0;
        }
        current.push(ch);
        current_width += char_width;
    }
    chunks.push(current);
    chunks
}

/// Like `hard_wrap`, for coloured pieces of a code line: cut into chunks no
/// wider than `width`, keeping each character's colour. Always at least one chunk.
pub fn hard_wrap_pieces(pieces: &[(String, Style)], width: usize) -> Vec<Vec<(String, Style)>> {
    let width = width.max(1);
    let mut chunks: Vec<Vec<(String, Style)>> = Vec::new();
    let mut current: Vec<(String, Style)> = Vec::new();
    let mut current_width = 0;
    for (text, style) in pieces {
        for ch in text.chars() {
            let char_width = ch.width().unwrap_or(0);
            if current_width + char_width > width && current_width > 0 {
                chunks.push(std::mem::take(&mut current));
                current_width = 0;
            }
            // Same style as the last piece in this chunk? Extend it.
            let same_style = match current.last() {
                Some((_, last_style)) => last_style == style,
                None => false,
            };
            if same_style {
                current.last_mut().unwrap().0.push(ch); // safe: `same_style` means there is a last piece
            } else {
                current.push((ch.to_string(), *style));
            }
            current_width += char_width;
        }
    }
    chunks.push(current);
    chunks
}

#[cfg(test)]
mod tests {
    use super::*;

    fn text(s: &str) -> Inline {
        Inline::Text { text: s.into(), style: InlineStyle::default(), link: None }
    }

    fn plain(lines: &[RLine]) -> Vec<String> {
        let mut out = Vec::new();
        for line in lines {
            out.push(line.plain());
        }
        out
    }

    #[test]
    fn wraps_at_spaces() {
        let theme = Theme::dark();
        let lines = wrap(&[text("the quick brown fox jumps")], 10, Style::new(), &theme);
        assert_eq!(plain(&lines), ["the quick", "brown fox", "jumps"]);
    }

    #[test]
    fn words_across_runs_stay_together() {
        let theme = Theme::dark();
        let bold = Inline::Text {
            text: "bold".into(),
            style: InlineStyle { bold: true, italic: false, strike: false, code: false },
            link: None,
        };
        let lines = wrap(&[text("aaaa "), bold, text(", rest")], 9, Style::new(), &theme);
        assert_eq!(plain(&lines), ["aaaa", "bold,", "rest"]);
    }

    #[test]
    fn long_words_hard_split() {
        let theme = Theme::dark();
        let lines = wrap(&[text("abcdefghij")], 4, Style::new(), &theme);
        assert_eq!(plain(&lines), ["abcd", "efgh", "ij"]);
    }

    #[test]
    fn hard_wrap_keeps_piece_colours() {
        let red = Style::new().fg(ratatui::style::Color::Red);
        let blue = Style::new().fg(ratatui::style::Color::Blue);
        let pieces = vec![("abc".to_string(), red), ("defg".to_string(), blue)];
        let chunks = hard_wrap_pieces(&pieces, 5);
        assert_eq!(chunks.len(), 2);
        assert_eq!(chunks[0], vec![("abc".to_string(), red), ("de".to_string(), blue)]);
        assert_eq!(chunks[1], vec![("fg".to_string(), blue)]);
        assert_eq!(hard_wrap_pieces(&[], 5), vec![Vec::new()]);
    }

    #[test]
    fn hard_wrap_wide_chars() {
        assert_eq!(hard_wrap("日本語です", 4), ["日本", "語で", "す"]);
        assert_eq!(hard_wrap("", 4), [""]);
    }
}
