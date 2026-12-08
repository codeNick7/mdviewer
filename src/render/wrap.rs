//! Word wrapping of styled inline runs.
//!
//! Text is split into words (which may span several styled runs, e.g. `**bold**,`)
//! and spaces. Lines only break at spaces; a word wider than the line is hard-split.

use ratatui::style::{Modifier, Style};
use unicode_width::{UnicodeWidthChar, UnicodeWidthStr};

use super::line::RLine;
use crate::doc::{Inline, InlineStyle};
use crate::theme::Theme;

struct Seg {
    text: String,
    style: Style,
    link: Option<String>,
}

enum Tok {
    Word(Vec<Seg>),
    Space(Style, Option<String>),
    Break,
}

pub fn inline_style(base: Style, st: InlineStyle, is_link: bool, th: &Theme) -> Style {
    let mut s = if st.code {
        base.patch(th.code_inline)
    } else {
        base
    };
    if is_link {
        s = s.patch(th.link);
    }
    if st.bold {
        s = s.add_modifier(Modifier::BOLD);
    }
    if st.italic {
        s = s.add_modifier(Modifier::ITALIC);
    }
    if st.strike {
        s = s.add_modifier(Modifier::CROSSED_OUT);
    }
    s
}

fn tokenize(runs: &[Inline], base: Style, th: &Theme) -> Vec<Tok> {
    let mut toks = Vec::new();
    let mut word: Vec<Seg> = Vec::new();

    fn flush(word: &mut Vec<Seg>, toks: &mut Vec<Tok>) {
        if !word.is_empty() {
            toks.push(Tok::Word(std::mem::take(word)));
        }
    }

    for run in runs {
        match run {
            Inline::LineBreak => {
                flush(&mut word, &mut toks);
                toks.push(Tok::Break);
            }
            Inline::Image { alt, .. } => {
                let label = if alt.is_empty() {
                    "image"
                } else {
                    alt.as_str()
                };
                word.push(Seg {
                    text: format!("[🖼 {label}]"),
                    style: base.patch(th.image),
                    link: None,
                });
            }
            Inline::Text { text, style, link } => {
                let st = inline_style(base, *style, link.is_some(), th);
                let mut started_seg = false;
                for ch in text.chars() {
                    if ch.is_whitespace() {
                        flush(&mut word, &mut toks);
                        started_seg = false;
                        if !matches!(toks.last(), Some(Tok::Space(..))) {
                            toks.push(Tok::Space(st, link.clone()));
                        }
                    } else {
                        if !started_seg {
                            word.push(Seg {
                                text: String::new(),
                                style: st,
                                link: link.clone(),
                            });
                            started_seg = true;
                        }
                        word.last_mut().unwrap().text.push(ch);
                    }
                }
            }
        }
    }
    flush(&mut word, &mut toks);
    toks
}

pub fn wrap(runs: &[Inline], width: usize, base: Style, th: &Theme) -> Vec<RLine> {
    let width = width.max(1);
    let mut lines = Vec::new();
    let mut cur = RLine::new();
    let mut pending: Option<(Style, Option<String>)> = None;

    for tok in tokenize(runs, base, th) {
        match tok {
            Tok::Space(st, link) => {
                if !cur.is_empty() {
                    pending = Some((st, link));
                }
            }
            Tok::Break => {
                lines.push(std::mem::take(&mut cur));
                pending = None;
            }
            Tok::Word(segs) => {
                let w: usize = segs.iter().map(|s| s.text.width()).sum();
                let space = usize::from(pending.is_some());
                if cur.width() + space + w <= width {
                    if let Some((st, link)) = pending.take() {
                        cur.push(" ", st, link.as_deref());
                    }
                    for s in &segs {
                        cur.push(&s.text, s.style, s.link.as_deref());
                    }
                } else if w <= width {
                    lines.push(std::mem::take(&mut cur));
                    for s in &segs {
                        cur.push(&s.text, s.style, s.link.as_deref());
                    }
                } else {
                    // Word longer than a whole line: hard split, char by char.
                    if let Some((st, link)) = pending.take()
                        && cur.width() + 1 < width
                    {
                        cur.push(" ", st, link.as_deref());
                    }
                    for s in &segs {
                        let mut buf = [0u8; 4];
                        for ch in s.text.chars() {
                            let cw = ch.width().unwrap_or(0);
                            if cur.width() + cw > width && !cur.is_empty() {
                                lines.push(std::mem::take(&mut cur));
                            }
                            cur.push(ch.encode_utf8(&mut buf), s.style, s.link.as_deref());
                        }
                    }
                }
                pending = None;
            }
        }
    }
    if !cur.is_empty() || lines.is_empty() {
        lines.push(cur);
    }
    lines
}

/// Split plain text into chunks no wider than `width` columns (for code, html, urls).
pub fn hard_wrap(text: &str, width: usize) -> Vec<String> {
    let width = width.max(1);
    let mut out = Vec::new();
    let mut cur = String::new();
    let mut w = 0;
    for ch in text.chars() {
        let cw = ch.width().unwrap_or(0);
        if w + cw > width && !cur.is_empty() {
            out.push(std::mem::take(&mut cur));
            w = 0;
        }
        cur.push(ch);
        w += cw;
    }
    out.push(cur);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn t(s: &str) -> Inline {
        Inline::Text {
            text: s.into(),
            style: InlineStyle::default(),
            link: None,
        }
    }

    fn plain(lines: &[RLine]) -> Vec<String> {
        lines.iter().map(|l| l.plain()).collect()
    }

    #[test]
    fn wraps_at_spaces() {
        let th = Theme::dark();
        let l = wrap(&[t("the quick brown fox jumps")], 10, Style::new(), &th);
        assert_eq!(plain(&l), ["the quick", "brown fox", "jumps"]);
    }

    #[test]
    fn words_across_runs_stay_together() {
        let th = Theme::dark();
        let bold = Inline::Text {
            text: "bold".into(),
            style: InlineStyle {
                bold: true,
                ..Default::default()
            },
            link: None,
        };
        let l = wrap(&[t("aaaa "), bold, t(", rest")], 9, Style::new(), &th);
        assert_eq!(plain(&l), ["aaaa", "bold,", "rest"]);
    }

    #[test]
    fn long_words_hard_split() {
        let th = Theme::dark();
        let l = wrap(&[t("abcdefghij")], 4, Style::new(), &th);
        assert_eq!(plain(&l), ["abcd", "efgh", "ij"]);
    }

    #[test]
    fn hard_wrap_wide_chars() {
        assert_eq!(hard_wrap("日本語です", 4), ["日本", "語で", "す"]);
        assert_eq!(hard_wrap("", 4), [""]);
    }
}
