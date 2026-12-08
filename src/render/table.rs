//! Table layout: fit columns to the width, wrap cells, draw with box characters.

use ratatui::style::Style;
use unicode_width::UnicodeWidthStr;

use super::line::RLine;
use super::wrap::wrap;
use crate::doc::{Align, Inline, Table, plain_text};
use crate::theme::Theme;

const MIN_COL: usize = 3;

pub fn table(t: &Table, width: usize, base: Style, th: &Theme) -> Vec<RLine> {
    let ncols = t
        .header
        .len()
        .max(t.rows.iter().map(|r| r.len()).max().unwrap_or(0));
    if ncols == 0 {
        return Vec::new();
    }

    // "│ a │ b │" → 3 columns of overhead per cell + 1.
    let overhead = 3 * ncols + 1;
    if width < overhead + MIN_COL * ncols {
        return fallback(t, width, base, th);
    }
    let avail = width - overhead;

    let all_rows = std::iter::once(&t.header).chain(t.rows.iter());
    let mut widths = vec![1usize; ncols];
    for row in all_rows {
        for (c, cell) in row.iter().enumerate() {
            widths[c] = widths[c].max(plain_text(cell).trim().width());
        }
    }
    // Shrink the widest column until everything fits.
    while widths.iter().sum::<usize>() > avail {
        let (i, _) = widths.iter().enumerate().max_by_key(|(_, w)| **w).unwrap();
        widths[i] -= 1;
    }

    let border = th.table_border;
    let rule = |l: &str, m: &str, r: &str| {
        let mut s = String::from(l);
        for (i, w) in widths.iter().enumerate() {
            s.push_str(&"─".repeat(w + 2));
            s.push_str(if i + 1 == ncols { r } else { m });
        }
        RLine::styled(&s, border)
    };

    let mut out = vec![rule("┌", "┬", "┐")];
    if !t.header.is_empty() {
        out.extend(row_lines(
            &t.header,
            &widths,
            &t.aligns,
            base.patch(th.table_header),
            th,
        ));
        out.push(rule("├", "┼", "┤"));
    }
    for row in &t.rows {
        out.extend(row_lines(row, &widths, &t.aligns, base, th));
    }
    out.push(rule("└", "┴", "┘"));
    out
}

fn row_lines(
    row: &[Vec<Inline>],
    widths: &[usize],
    aligns: &[Align],
    style: Style,
    th: &Theme,
) -> Vec<RLine> {
    let empty: Vec<Inline> = Vec::new();
    let cells: Vec<Vec<RLine>> = widths
        .iter()
        .enumerate()
        .map(|(c, &w)| wrap(row.get(c).unwrap_or(&empty), w, style, th))
        .collect();
    let height = cells.iter().map(|c| c.len()).max().unwrap_or(1).max(1);

    let border = th.table_border;
    (0..height)
        .map(|r| {
            let mut line = RLine::styled("│", border);
            for (c, &w) in widths.iter().enumerate() {
                line.push(" ", style, None);
                let cell = cells[c].get(r).cloned().unwrap_or_default();
                let pad = w.saturating_sub(cell.width());
                let (before, after) = match aligns.get(c).copied().unwrap_or(Align::None) {
                    Align::Right => (pad, 0),
                    Align::Center => (pad / 2, pad - pad / 2),
                    Align::Left | Align::None => (0, pad),
                };
                line.push(&" ".repeat(before), style, None);
                line.append(cell);
                line.push(&" ".repeat(after), style, None);
                line.push(" ", style, None);
                line.push("│", border, None);
            }
            line
        })
        .collect()
}

/// Too narrow for a grid: one wrapped line per row, cells separated by " │ ".
fn fallback(t: &Table, width: usize, base: Style, th: &Theme) -> Vec<RLine> {
    let sep = Inline::Text {
        text: " | ".into(),
        style: Default::default(),
        link: None,
    };
    std::iter::once(&t.header)
        .chain(t.rows.iter())
        .filter(|r| !r.is_empty())
        .flat_map(|row| {
            let mut runs = Vec::new();
            for (i, cell) in row.iter().enumerate() {
                if i > 0 {
                    runs.push(sep.clone());
                }
                runs.extend(cell.iter().cloned());
            }
            wrap(&runs, width, base, th)
        })
        .collect()
}
