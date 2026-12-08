//! render/highlight.rs — colours for code blocks, using the `syntect` library
//! (the same grammars many editors use).
//!
//! `highlight("fn main() {}", "rust", theme)` gives, for every line of code, a
//! list of (text, style) pieces. Unknown languages give None and the code is
//! shown in one colour.

use std::sync::OnceLock;

use ratatui::style::{Color, Modifier, Style};
use syntect::easy::HighlightLines;
use syntect::highlighting::{FontStyle, ThemeSet};
use syntect::parsing::SyntaxSet;
use syntect::util::LinesWithEndings;

/// One coloured piece of a code line.
pub type Piece = (String, Style);

// Loading the grammars takes a moment, so it's done once, the first time
// highlighting is needed. `OnceLock` = "a value that is set once, then shared".
static SYNTAXES: OnceLock<SyntaxSet> = OnceLock::new();
static THEMES: OnceLock<ThemeSet> = OnceLock::new();

fn syntaxes() -> &'static SyntaxSet {
    SYNTAXES.get_or_init(SyntaxSet::load_defaults_newlines)
}

fn themes() -> &'static ThemeSet {
    THEMES.get_or_init(ThemeSet::load_defaults)
}

/// Common names that syntect knows under another name.
fn language_alias(lang: &str) -> &str {
    match lang {
        "sh" | "shell" | "zsh" | "fish" | "console" => "bash",
        "js" | "jsx" | "ts" | "tsx" | "typescript" => "javascript",
        "py" => "python",
        "rs" => "rust",
        "yml" => "yaml",
        "md" => "markdown",
        "c++" => "cpp",
        _ => lang,
    }
}

pub fn highlight(code: &str, lang: &str, theme_name: &str) -> Option<Vec<Vec<Piece>>> {
    if lang.is_empty() {
        return None;
    }
    let lang = lang.to_lowercase();
    let syntax_set = syntaxes();
    let syntax = syntax_set.find_syntax_by_token(language_alias(&lang))?;
    let theme = themes().themes.get(theme_name)?;

    let mut highlighter = HighlightLines::new(syntax, theme);
    let mut lines: Vec<Vec<Piece>> = Vec::new();
    for source_line in LinesWithEndings::from(code) {
        let regions = highlighter.highlight_line(source_line, syntax_set).ok()?;
        let mut pieces: Vec<Piece> = Vec::new();
        for (syntect_style, text) in regions {
            let text = text.trim_end_matches(['\n', '\r']);
            if !text.is_empty() {
                pieces.push((text.to_string(), convert_style(syntect_style)));
            }
        }
        lines.push(pieces);
    }
    Some(lines)
}

/// syntect's style → our (ratatui) style. Only the text colour and bold/italic/
/// underline are used; the block keeps our own background.
fn convert_style(style: syntect::highlighting::Style) -> Style {
    let color = style.foreground;
    let mut converted = Style::new().fg(Color::Rgb(color.r, color.g, color.b));
    if style.font_style.contains(FontStyle::BOLD) {
        converted = converted.add_modifier(Modifier::BOLD);
    }
    if style.font_style.contains(FontStyle::ITALIC) {
        converted = converted.add_modifier(Modifier::ITALIC);
    }
    if style.font_style.contains(FontStyle::UNDERLINE) {
        converted = converted.add_modifier(Modifier::UNDERLINED);
    }
    converted
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn known_language_gets_several_colours() {
        let lines = highlight("fn main() {\n    let x = 1;\n}", "rust", "base16-ocean.dark").unwrap();
        assert_eq!(lines.len(), 3);
        let mut colours = Vec::new();
        for piece in &lines[1] {
            if !colours.contains(&piece.1) {
                colours.push(piece.1);
            }
        }
        assert!(colours.len() >= 2, "expected several colours, got {colours:?}");
        // The text itself is unchanged.
        let mut text = String::new();
        for piece in &lines[1] {
            text.push_str(&piece.0);
        }
        assert_eq!(text, "    let x = 1;");
    }

    #[test]
    fn aliases_and_unknown_languages() {
        assert!(highlight("echo hi", "sh", "InspiredGitHub").is_some());
        assert!(highlight("x", "no-such-language", "InspiredGitHub").is_none());
        assert!(highlight("x", "", "InspiredGitHub").is_none());
    }
}
