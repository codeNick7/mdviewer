//! table.rs — draws a Markdown table with box characters.
//!
//!   ┌─────┬────────┐
//!   │ Key │ Action │   ← header (bold)
//!   ├─────┼────────┤
//!   │ q   │ quit   │
//!   └─────┴────────┘
//!
//! Steps: measure each column's natural width → shrink the widest columns until the
//! table fits the screen → wrap each cell to its column → draw row by row.

use ratatui::style::Style;
use unicode_width::UnicodeWidthStr;

use super::line::RLine;
use super::wrap::wrap;
use crate::doc::{Align, Inline, Table, plain_text};
use crate::theme::Theme;

/// Columns never get narrower than this.
const MIN_COLUMN_WIDTH: usize = 3;

pub fn table(table: &Table, width: usize, base: Style, theme: &Theme) -> Vec<RLine> {
    let column_count = count_columns(table);
    if column_count == 0 {
        return Vec::new();
    }

    // Each column costs 3 extra characters ("│ " before, " " after) plus the final "│".
    let border_columns = 3 * column_count + 1;
    if width < border_columns + MIN_COLUMN_WIDTH * column_count {
        return too_narrow_fallback(table, width, base, theme);
    }
    let space_for_text = width - border_columns;
    let widths = column_widths(table, column_count, space_for_text);

    let mut lines: Vec<RLine> = Vec::new();
    lines.push(border_line(&widths, "┌", "┬", "┐", theme));
    if !table.header.is_empty() {
        let header_style = base.patch(theme.table_header);
        lines.extend(row_lines(&table.header, &widths, &table.aligns, header_style, theme));
        lines.push(border_line(&widths, "├", "┼", "┤", theme));
    }
    for row in &table.rows {
        lines.extend(row_lines(row, &widths, &table.aligns, base, theme));
    }
    lines.push(border_line(&widths, "└", "┴", "┘", theme));
    lines
}

/// The widest row decides how many columns there are.
fn count_columns(table: &Table) -> usize {
    let mut count = table.header.len();
    for row in &table.rows {
        count = count.max(row.len());
    }
    count
}

/// Natural width of each column (its widest cell), shrunk to fit `available`.
fn column_widths(table: &Table, column_count: usize, available: usize) -> Vec<usize> {
    let mut widths = vec![1; column_count];
    widen_for_row(&mut widths, &table.header);
    for row in &table.rows {
        widen_for_row(&mut widths, row);
    }

    // Too wide? Take one column at a time from the widest column until it fits.
    // (Cells in narrowed columns will wrap onto more lines.)
    while widths.iter().sum::<usize>() > available {
        let mut widest = 0;
        for column in 0..widths.len() {
            if widths[column] >= widths[widest] {
                widest = column;
            }
        }
        widths[widest] -= 1;
    }
    widths
}

/// Make each column at least as wide as this row's cell in that column.
fn widen_for_row(widths: &mut [usize], row: &[Vec<Inline>]) {
    for (column, cell) in row.iter().enumerate() {
        let cell_width = plain_text(cell).trim().width();
        widths[column] = widths[column].max(cell_width);
    }
}

/// A horizontal border such as ┌───┬────┐.
fn border_line(widths: &[usize], left: &str, middle: &str, right: &str, theme: &Theme) -> RLine {
    let mut text = String::from(left);
    for (column, column_width) in widths.iter().enumerate() {
        text.push_str(&"─".repeat(column_width + 2));
        let is_last = column + 1 == widths.len();
        if is_last {
            text.push_str(right);
        } else {
            text.push_str(middle);
        }
    }
    RLine::styled(&text, theme.table_border)
}

/// One table row; it becomes several screen lines if a cell wraps.
fn row_lines(row: &[Vec<Inline>], widths: &[usize], aligns: &[Align], style: Style, theme: &Theme) -> Vec<RLine> {
    // Wrap every cell to its column width.
    let mut wrapped_cells: Vec<Vec<RLine>> = Vec::new();
    let mut row_height = 1;
    for (column, column_width) in widths.iter().enumerate() {
        let cell_lines = match row.get(column) {
            Some(cell) => wrap(cell, *column_width, style, theme),
            None => vec![RLine::new()], // row has fewer cells than the table
        };
        row_height = row_height.max(cell_lines.len());
        wrapped_cells.push(cell_lines);
    }

    let mut lines: Vec<RLine> = Vec::new();
    for line_index in 0..row_height {
        let mut line = RLine::styled("│", theme.table_border);
        for (column, column_width) in widths.iter().enumerate() {
            let cell_line = match wrapped_cells[column].get(line_index) {
                Some(l) => l.clone(),
                None => RLine::new(), // this cell has fewer lines than the tallest one
            };
            let align = match aligns.get(column) {
                Some(a) => *a,
                None => Align::None,
            };
            line.push(" ", style, None);
            push_aligned(&mut line, cell_line, *column_width, align, style);
            line.push(" ", style, None);
            line.push("│", theme.table_border, None);
        }
        lines.push(line);
    }
    lines
}

/// Add `cell` to `line`, padded with spaces to `column_width` according to `align`.
fn push_aligned(line: &mut RLine, cell: RLine, column_width: usize, align: Align, style: Style) {
    let padding = column_width.saturating_sub(cell.width());
    let (before, after) = match align {
        Align::Right => (padding, 0),
        Align::Center => (padding / 2, padding - padding / 2),
        Align::Left | Align::None => (0, padding),
    };
    line.push(&" ".repeat(before), style, None);
    line.append(cell);
    line.push(&" ".repeat(after), style, None);
}

/// Screen too narrow for a grid: one wrapped line per row, cells separated by " | ".
fn too_narrow_fallback(table: &Table, width: usize, base: Style, theme: &Theme) -> Vec<RLine> {
    let separator = Inline::Text { text: " | ".into(), style: Default::default(), link: None };
    let mut lines: Vec<RLine> = Vec::new();

    let mut all_rows: Vec<&Vec<Vec<Inline>>> = vec![&table.header];
    for row in &table.rows {
        all_rows.push(row);
    }
    for row in all_rows {
        if row.is_empty() {
            continue;
        }
        let mut runs: Vec<Inline> = Vec::new();
        for (column, cell) in row.iter().enumerate() {
            if column > 0 {
                runs.push(separator.clone());
            }
            runs.extend(cell.iter().cloned());
        }
        lines.extend(wrap(&runs, width, base, theme));
    }
    lines
}
