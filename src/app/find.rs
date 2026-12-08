//! app/find.rs — search: `/` to search, `n` / `N` for next / previous match,
//! `Esc` to clear. The matching itself is in src/search.rs.

use super::App;
use crate::search;

impl App {
    /// Search for `query` (the `/` prompt was confirmed with Enter).
    pub(super) fn start_search(&mut self, query: String) {
        if query.is_empty() {
            return;
        }
        self.search.query = query;
        self.search.matches = search::find_all(&self.rendered.lines, &self.search.query);
        self.search.current = None;

        if self.search.matches.is_empty() {
            self.message = Some(format!("Not found: {}", self.search.query));
            return;
        }
        // Start at the first match on or below the top of the screen.
        let mut first = 0;
        for (index, found) in self.search.matches.iter().enumerate() {
            if found.line >= self.scroll {
                first = index;
                break;
            }
        }
        self.show_match(first);
    }

    /// After a re-layout the matches are on different lines: find them again.
    pub(super) fn refresh_search(&mut self) {
        if self.search.query.is_empty() {
            return;
        }
        self.search.matches = search::find_all(&self.rendered.lines, &self.search.query);
        self.search.current = None;
    }

    pub(super) fn next_match(&mut self) {
        let count = self.search.matches.len();
        if count == 0 {
            self.message = Some("No search results — press / to search".to_string());
            return;
        }
        let next = match self.search.current {
            Some(index) => (index + 1) % count, // after the last, wrap to the first
            None => self.first_match_from_screen(),
        };
        self.show_match(next);
    }

    pub(super) fn previous_match(&mut self) {
        let count = self.search.matches.len();
        if count == 0 {
            self.message = Some("No search results — press / to search".to_string());
            return;
        }
        let previous = match self.search.current {
            Some(0) => count - 1, // before the first, wrap to the last
            Some(index) => index - 1,
            None => self.first_match_from_screen(),
        };
        self.show_match(previous);
    }

    /// Remove the highlights.
    pub(super) fn clear_search(&mut self) {
        self.search.query.clear();
        self.search.matches.clear();
        self.search.current = None;
    }

    fn first_match_from_screen(&self) -> usize {
        for (index, found) in self.search.matches.iter().enumerate() {
            if found.line >= self.scroll {
                return index;
            }
        }
        0
    }

    fn show_match(&mut self, index: usize) {
        self.search.current = Some(index);
        let line = self.search.matches[index].line;
        self.bring_into_view(line);
    }
}
