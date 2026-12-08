//! util.rs — small helpers that don't belong anywhere else.

use std::path::Path;
use std::time::{SystemTime, UNIX_EPOCH};

/// File size for the status bar: below 1 MB in KB ("12.4 KB"), otherwise MB ("3.21 MB").
pub fn format_size(bytes: u64) -> String {
    let kilobyte = 1024.0;
    let megabyte = 1024.0 * 1024.0;
    let size = bytes as f64; // `as` converts between number types
    if size < megabyte {
        format!("{:.1} KB", size / kilobyte) // {:.1} = one decimal place
    } else {
        format!("{:.2} MB", size / megabyte)
    }
}

/// Full path of the file, with the home folder shortened to `~`.
pub fn display_path(path: &Path) -> String {
    // `canonicalize` turns "samples/x.md" into "/Users/.../samples/x.md".
    let full_path = match path.canonicalize() {
        Ok(p) => p,
        Err(_) => path.to_path_buf(), // file vanished? show what we were given
    };
    let text = full_path.to_string_lossy().to_string();

    if let Some(home) = std::env::var_os("HOME") {
        let home = home.to_string_lossy().to_string();
        if !home.is_empty() && text.starts_with(&home) {
            let rest = &text[home.len()..];
            return format!("~{rest}");
        }
    }
    text
}

/// The current year, for the copyright notice.
pub fn current_year() -> i64 {
    let seconds_since_1970 = match SystemTime::now().duration_since(UNIX_EPOCH) {
        Ok(duration) => duration.as_secs() as i64,
        Err(_) => 0, // clock set before 1970; can't really happen
    };
    let seconds_per_day = 86_400;
    year_from_days(seconds_since_1970 / seconds_per_day)
}

/// Which year is it, `days` days after 1 January 1970?
/// (Counts whole years forward or backward; fast enough for a few thousand years.)
fn year_from_days(days: i64) -> i64 {
    let mut year = 1970;
    let mut days_left = days;
    while days_left < 0 {
        year -= 1;
        days_left += days_in_year(year);
    }
    while days_left >= days_in_year(year) {
        days_left -= days_in_year(year);
        year += 1;
    }
    year
}

fn days_in_year(year: i64) -> i64 {
    let is_leap = (year % 4 == 0 && year % 100 != 0) || year % 400 == 0;
    if is_leap { 366 } else { 365 }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sizes() {
        assert_eq!(format_size(0), "0.0 KB");
        assert_eq!(format_size(1536), "1.5 KB");
        assert_eq!(format_size(1024 * 1024 - 1), "1024.0 KB");
        assert_eq!(format_size(3 * 1024 * 1024), "3.00 MB");
    }

    #[test]
    fn years() {
        assert_eq!(year_from_days(0), 1970);
        assert_eq!(year_from_days(-1), 1969);
        // 2026-12-08 = 20795 days since epoch
        assert_eq!(year_from_days(20_795), 2026);
        // 2024-02-29
        assert_eq!(year_from_days(19_782), 2024);
        // 2025-01-01
        assert_eq!(year_from_days(20_089), 2025);
    }
}
