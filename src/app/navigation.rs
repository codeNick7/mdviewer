//! app/navigation.rs — scrolling, paging, heading jumps and the ToC sidebar.

use super::{App, Side};

impl App {
    pub fn total_lines(&self) -> usize {
        self.rendered.lines.len()
    }

    /// The largest useful scroll value: the last line sits at the bottom of the screen.
    pub(super) fn max_scroll(&self) -> usize {
        self.total_lines().saturating_sub(self.view_height) // saturating: stops at 0
    }

    pub(super) fn clamp_scroll(&mut self) {
        self.scroll = self.scroll.min(self.max_scroll());
    }

    fn is_at_bottom(&self) -> bool {
        self.scroll > 0 && self.scroll >= self.max_scroll()
    }

    pub fn total_pages(&self) -> usize {
        let pages = self.total_lines().div_ceil(self.view_height.max(1)); // div_ceil rounds up
        pages.max(1)
    }

    pub fn current_page(&self) -> usize {
        if self.is_at_bottom() {
            return self.total_pages();
        }
        self.scroll / self.view_height.max(1) + 1
    }

    /// Scroll by `lines` (negative = up). `isize` is a whole number that may be negative.
    pub(super) fn scroll_by(&mut self, lines: isize) {
        let new_scroll = self.scroll.saturating_add_signed(lines);
        self.scroll = new_scroll.min(self.max_scroll());
    }

    /// Next page, snapped to page boundaries (page 2 always starts at the same line).
    pub(super) fn page_down(&mut self) {
        let page_height = self.view_height.max(1);
        let next_page = self.scroll / page_height + 1;
        self.scroll = (next_page * page_height).min(self.max_scroll());
    }

    pub(super) fn page_up(&mut self) {
        let page_height = self.view_height.max(1);
        let page = self.scroll.div_ceil(page_height);
        self.scroll = page.saturating_sub(1) * page_height;
    }

    pub(super) fn jump_to_line(&mut self, line: usize) {
        self.scroll = line.min(self.max_scroll());
    }

    /// Scroll only if `line` is off screen; then put it a third of the way down,
    /// so there is some context above it.
    pub(super) fn bring_into_view(&mut self, line: usize) {
        let on_screen = line >= self.scroll && line < self.scroll + self.view_height;
        if !on_screen {
            self.jump_to_line(line.saturating_sub(self.view_height / 3));
        }
    }

    /// `]`: the first heading below the top of the screen moves to the top.
    pub(super) fn next_heading(&mut self) {
        for heading in &self.rendered.headings {
            if heading.line > self.scroll {
                let line = heading.line;
                self.jump_to_line(line);
                return;
            }
        }
    }

    /// `[`: the last heading above the top of the screen moves to the top.
    pub(super) fn previous_heading(&mut self) {
        let mut target: Option<usize> = None;
        for heading in &self.rendered.headings {
            if heading.line < self.scroll {
                target = Some(heading.line);
            }
        }
        if let Some(line) = target {
            self.jump_to_line(line);
        }
    }

    // =======================================================================
    // Table of contents sidebar
    // =======================================================================

    /// Index of the ToC entry for the section being read: the last entry whose
    /// heading is at or above the top of the screen.
    pub fn current_entry(&self) -> Option<usize> {
        // At the very bottom the top line can't move further, so sections that
        // start in the upper half of the last page count as reached too.
        let mut reading_line = self.scroll;
        if self.is_at_bottom() {
            reading_line = self.scroll + self.view_height / 2;
        }

        let mut best: Option<usize> = None;
        let mut best_line = 0;
        for (index, line) in self.sidebar.lines.iter().enumerate() {
            if let Some(line) = *line {
                if line <= reading_line && (best.is_none() || line >= best_line) {
                    best = Some(index);
                    best_line = line;
                }
            }
        }
        best
    }

    pub(super) fn jump_to_entry(&mut self, index: usize) {
        if let Some(Some(line)) = self.sidebar.lines.get(index) {
            let line = *line;
            self.jump_to_line(line);
        }
    }

    pub(super) fn toc_entry_count(&self) -> usize {
        match &self.sidebar.toc {
            Some(toc) => toc.entries.len(),
            None => 0,
        }
    }

    pub(super) fn toggle_sidebar(&mut self) {
        self.sidebar.visible = !self.sidebar.visible;
        self.sidebar.focused = false;
    }

    pub(super) fn switch_sidebar_side(&mut self) {
        self.sidebar.side = match self.sidebar.side {
            Side::Left => Side::Right,
            Side::Right => Side::Left,
        };
    }

    pub(super) fn focus_sidebar(&mut self) {
        self.sidebar.focused = true;
        // Start the keyboard cursor at the section being read.
        self.sidebar.selected = self.current_entry().unwrap_or(0);
    }
}
