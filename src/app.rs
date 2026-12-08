//! app.rs — the app's state and the main loop.
//!
//! The main loop, in `run`:
//!   1. draw the screen from the current state      (ui/mod.rs)
//!   2. wait for one event: key, mouse or resize
//!   3. change the state (scroll, jump, toggle...)  (on_key / on_mouse below)
//!   4. repeat until `quit` is set
//!
//! Nothing here draws; it only changes numbers like `scroll`. The next draw
//! shows the result.

use std::fs;
use std::path::{Path, PathBuf};

use anyhow::{Context, Result};
use ratatui::DefaultTerminal;
use ratatui::crossterm::event::{
    self, Event, KeyCode, KeyEvent, KeyEventKind, KeyModifiers, MouseButton, MouseEvent, MouseEventKind,
};
use ratatui::layout::{Position, Rect};

use crate::doc::{self, Document};
use crate::render::{self, Rendered};
use crate::theme::Theme;
use crate::toc::{self, Toc};
use crate::{ui, util};

/// Lines moved per mouse-wheel step.
const WHEEL_LINES: usize = 3;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Side {
    Left,
    Right,
}

/// Everything about the ToC sidebar.
#[derive(Debug)]
pub struct Sidebar {
    /// None = this file has no sidebar.
    pub toc: Option<Toc>,
    /// For each ToC entry, the rendered line of its heading (None = not found).
    pub lines: Vec<Option<usize>>,
    /// Whether we already decided to show a sidebar (done once per file).
    pub decided: bool,
    pub visible: bool,
    pub side: Side,
    /// The sidebar has keyboard focus (after Tab).
    pub focused: bool,
    /// Entry under the keyboard cursor when focused.
    pub selected: usize,
    /// First entry shown (the sidebar's own scroll position).
    pub offset: usize,
    /// Where the sidebar and its entry list were last drawn (for mouse clicks).
    pub rect: Rect,
    pub list_rect: Rect,
}

pub struct App {
    #[allow(dead_code)] // used by link following / reload in later phases
    pub path: PathBuf,
    pub display_path: String,
    pub size_text: String,
    pub doc: Document,
    pub theme: Theme,
    /// The document laid out for `rendered_width` columns.
    pub rendered: Rendered,
    pub rendered_width: usize,
    /// Index of the first line on screen.
    pub scroll: usize,
    /// How many lines fit on screen (set on every draw).
    pub view_height: usize,
    pub sidebar: Sidebar,
    pub copyright: String,
    quit: bool,
}

impl App {
    /// Read and parse the file. `?` passes a read error up to main, which prints it.
    pub fn open(path: &Path) -> Result<App> {
        // `with_context(|| ...)` adds "cannot read <file>" to the error message if reading fails.
        let bytes = fs::read(path).with_context(|| format!("cannot read {}", path.display()))?;
        // `from_utf8_lossy`: invalid characters become '�' instead of failing.
        let text = String::from_utf8_lossy(&bytes);
        let mut doc = doc::parse(&text);

        // A ToC written in the file goes to the sidebar and is hidden from the page.
        let own_toc = toc::extract_own_toc(&mut doc);
        let has_own_toc = own_toc.is_some();

        let sidebar = Sidebar {
            toc: own_toc,
            lines: Vec::new(),
            decided: has_own_toc, // with no own ToC, ui decides on the first draw
            visible: has_own_toc,
            side: Side::Left,
            focused: false,
            selected: 0,
            offset: 0,
            rect: Rect::default(),
            list_rect: Rect::default(),
        };

        Ok(App {
            path: path.to_path_buf(),
            display_path: util::display_path(path),
            size_text: util::format_size(bytes.len() as u64),
            doc,
            theme: Theme::dark(),
            rendered: Rendered::default(),
            rendered_width: 0,
            scroll: 0,
            view_height: 1,
            sidebar,
            copyright: format!("© {} {}", util::current_year(), crate::COPYRIGHT_HOLDER),
            quit: false,
        })
    }

    /// The main loop (see the top of this file).
    pub fn run(&mut self, terminal: &mut DefaultTerminal) -> Result<()> {
        while !self.quit {
            // ratatui calls our draw function with a fresh frame to draw into.
            terminal.draw(|frame| ui::draw(frame, self))?;

            let event = event::read()?; // waits until something happens
            match event {
                Event::Key(key) => {
                    // Some terminals report key releases too; we only act on presses.
                    if key.kind != KeyEventKind::Release {
                        self.on_key(key);
                    }
                }
                Event::Mouse(mouse) => self.on_mouse(mouse),
                _ => {} // Resize: the next draw picks up the new size by itself.
            }
            self.clamp_scroll();
        }
        Ok(())
    }

    // =======================================================================
    // Layout
    // =======================================================================

    /// Lay the document out again if the page width changed. The reading position
    /// is kept at the same fraction of the document (lines re-wrap, so the line
    /// number itself changes).
    pub fn ensure_layout(&mut self, width: usize) {
        if width == self.rendered_width {
            return;
        }
        let mut position = 0.0;
        if self.total_lines() > 0 {
            position = self.scroll as f64 / self.total_lines() as f64;
        }

        self.rendered = render::layout(&self.doc, width, &self.theme);
        self.rendered_width = width;

        self.scroll = (position * self.total_lines() as f64).round() as usize;
        self.clamp_scroll();
        self.find_toc_lines();
    }

    /// Work out which line each ToC entry jumps to (after every re-layout).
    fn find_toc_lines(&mut self) {
        self.sidebar.lines = match &self.sidebar.toc {
            Some(toc) => toc::resolve(&toc.entries, &self.rendered.headings),
            None => Vec::new(),
        };
    }

    /// Called once on the first draw when the file has no ToC of its own:
    /// show a ToC built from headings if the document is longer than 2 pages.
    pub fn decide_sidebar(&mut self, full_width: usize, view_height: usize) {
        self.sidebar.decided = true;
        self.view_height = view_height.max(1);
        self.ensure_layout(full_width);

        let is_long = self.total_lines() > 2 * self.view_height;
        if !is_long {
            return;
        }
        if let Some(generated) = toc::generated(&self.rendered.headings) {
            self.sidebar.toc = Some(generated);
            self.sidebar.visible = true;
            self.find_toc_lines();
        }
    }

    // =======================================================================
    // Scrolling and paging
    // =======================================================================

    pub fn total_lines(&self) -> usize {
        self.rendered.lines.len()
    }

    /// The largest useful scroll value: the last line sits at the bottom of the screen.
    fn max_scroll(&self) -> usize {
        self.total_lines().saturating_sub(self.view_height) // saturating: stops at 0
    }

    fn clamp_scroll(&mut self) {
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
    fn scroll_by(&mut self, lines: isize) {
        let new_scroll = self.scroll.saturating_add_signed(lines);
        self.scroll = new_scroll.min(self.max_scroll());
    }

    /// Next page, snapped to page boundaries (page 2 always starts at the same line).
    fn page_down(&mut self) {
        let page_height = self.view_height.max(1);
        let next_page = self.scroll / page_height + 1;
        self.scroll = (next_page * page_height).min(self.max_scroll());
    }

    fn page_up(&mut self) {
        let page_height = self.view_height.max(1);
        let page = self.scroll.div_ceil(page_height);
        self.scroll = page.saturating_sub(1) * page_height;
    }

    fn jump_to_line(&mut self, line: usize) {
        self.scroll = line.min(self.max_scroll());
    }

    // =======================================================================
    // Table of contents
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

    fn jump_to_entry(&mut self, index: usize) {
        if let Some(Some(line)) = self.sidebar.lines.get(index) {
            let line = *line;
            self.jump_to_line(line);
        }
    }

    fn toc_entry_count(&self) -> usize {
        match &self.sidebar.toc {
            Some(toc) => toc.entries.len(),
            None => 0,
        }
    }

    fn toggle_sidebar(&mut self) {
        self.sidebar.visible = !self.sidebar.visible;
        self.sidebar.focused = false;
    }

    fn switch_sidebar_side(&mut self) {
        self.sidebar.side = match self.sidebar.side {
            Side::Left => Side::Right,
            Side::Right => Side::Left,
        };
    }

    fn focus_sidebar(&mut self) {
        self.sidebar.focused = true;
        // Start the keyboard cursor at the section being read.
        self.sidebar.selected = self.current_entry().unwrap_or(0);
    }

    // =======================================================================
    // Keyboard
    // =======================================================================

    fn on_key(&mut self, key: KeyEvent) {
        // While the sidebar has focus it gets the keys first.
        if self.sidebar.focused {
            let handled = self.on_sidebar_key(key);
            if handled {
                return;
            }
        }

        let ctrl = key.modifiers.contains(KeyModifiers::CONTROL);
        let half_page = (self.view_height / 2).max(1) as isize;
        let has_sidebar = self.sidebar.toc.is_some();
        let sidebar_shown = self.sidebar.visible;

        match key.code {
            KeyCode::Char('q') => self.quit = true,
            KeyCode::Char('c') if ctrl => self.quit = true,

            KeyCode::Char('d') if ctrl => self.scroll_by(half_page),
            KeyCode::Char('u') if ctrl => self.scroll_by(-half_page),
            KeyCode::Down | KeyCode::Char('j') => self.scroll_by(1),
            KeyCode::Up | KeyCode::Char('k') => self.scroll_by(-1),
            KeyCode::PageDown | KeyCode::Char(' ') | KeyCode::Char('f') => self.page_down(),
            KeyCode::PageUp | KeyCode::Char('b') => self.page_up(),
            KeyCode::Home | KeyCode::Char('g') => self.scroll = 0,
            KeyCode::End | KeyCode::Char('G') => self.scroll = self.max_scroll(),

            // Sidebar keys only do something in files that have a sidebar.
            KeyCode::Char('t') if has_sidebar => self.toggle_sidebar(),
            KeyCode::Char('T') if sidebar_shown => self.switch_sidebar_side(),
            KeyCode::Tab if sidebar_shown => self.focus_sidebar(),

            _ => {} // any other key: ignore
        }
    }

    /// Keys while the sidebar has focus. Returns false for keys it doesn't use,
    /// so those still work on the page (e.g. Space for next page).
    fn on_sidebar_key(&mut self, key: KeyEvent) -> bool {
        let last_entry = self.toc_entry_count().saturating_sub(1);
        match key.code {
            KeyCode::Tab | KeyCode::Esc => self.sidebar.focused = false,
            KeyCode::Down | KeyCode::Char('j') => {
                self.sidebar.selected = (self.sidebar.selected + 1).min(last_entry);
            }
            KeyCode::Up | KeyCode::Char('k') => {
                self.sidebar.selected = self.sidebar.selected.saturating_sub(1);
            }
            KeyCode::Home | KeyCode::Char('g') => self.sidebar.selected = 0,
            KeyCode::End | KeyCode::Char('G') => self.sidebar.selected = last_entry,
            KeyCode::Enter => self.jump_to_entry(self.sidebar.selected),
            _ => return false,
        }
        true
    }

    // =======================================================================
    // Mouse
    // =======================================================================

    fn on_mouse(&mut self, mouse: MouseEvent) {
        let position = Position { x: mouse.column, y: mouse.row };
        let over_sidebar = self.sidebar.visible && self.sidebar.rect.contains(position);

        match mouse.kind {
            MouseEventKind::ScrollDown => {
                if over_sidebar {
                    self.scroll_sidebar_down();
                } else {
                    self.scroll_by(WHEEL_LINES as isize);
                }
            }
            MouseEventKind::ScrollUp => {
                if over_sidebar {
                    self.sidebar.offset = self.sidebar.offset.saturating_sub(WHEEL_LINES);
                } else {
                    self.scroll_by(-(WHEEL_LINES as isize));
                }
            }
            MouseEventKind::Down(MouseButton::Left) => {
                if over_sidebar {
                    self.click_sidebar(position);
                }
            }
            _ => {}
        }
    }

    fn scroll_sidebar_down(&mut self) {
        let rows = self.sidebar.list_rect.height as usize;
        let max_offset = self.toc_entry_count().saturating_sub(rows);
        self.sidebar.offset = (self.sidebar.offset + WHEEL_LINES).min(max_offset);
    }

    /// A click on a sidebar entry jumps to its section.
    fn click_sidebar(&mut self, position: Position) {
        let list = self.sidebar.list_rect;
        if !list.contains(position) {
            return; // clicked the header or the border
        }
        let row = (position.y - list.y) as usize;
        let index = self.sidebar.offset + row;
        if index < self.toc_entry_count() {
            self.sidebar.selected = index;
            self.jump_to_entry(index);
        }
    }
}
