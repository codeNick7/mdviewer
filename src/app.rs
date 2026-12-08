//! Application state and the main event loop.

use std::fs;
use std::path::{Path, PathBuf};

use anyhow::{Context, Result};
use ratatui::DefaultTerminal;
use ratatui::crossterm::event::{
    self, Event, KeyCode, KeyEvent, KeyEventKind, KeyModifiers, MouseEvent, MouseEventKind,
};

use crate::doc::{self, Document};
use crate::render::{self, Rendered};
use crate::theme::Theme;
use crate::{ui, util};

const WHEEL_LINES: usize = 3;

pub struct App {
    #[allow(dead_code)] // used by link following / reload in later phases
    pub path: PathBuf,
    pub display_path: String,
    pub size_text: String,
    pub doc: Document,
    pub theme: Theme,
    /// Layout for `rendered_width`; rebuilt when the content width changes.
    pub rendered: Rendered,
    pub rendered_width: usize,
    /// Index of the first visible line.
    pub scroll: usize,
    /// Content rows available, updated on every draw.
    pub view_height: usize,
    pub copyright: String,
    quit: bool,
}

impl App {
    pub fn open(path: &Path) -> Result<Self> {
        let bytes = fs::read(path).with_context(|| format!("cannot read {}", path.display()))?;
        let text = String::from_utf8_lossy(&bytes);
        let doc = doc::parse(&text);
        Ok(Self {
            path: path.to_path_buf(),
            display_path: util::display_path(path),
            size_text: util::format_size(bytes.len() as u64),
            doc,
            theme: Theme::dark(),
            rendered: Rendered::default(),
            rendered_width: 0,
            scroll: 0,
            view_height: 1,
            copyright: format!("© {} {}", util::current_year(), crate::COPYRIGHT_HOLDER),
            quit: false,
        })
    }

    pub fn run(&mut self, terminal: &mut DefaultTerminal) -> Result<()> {
        while !self.quit {
            terminal.draw(|f| ui::draw(f, self))?;
            match event::read()? {
                Event::Key(k) if k.kind != KeyEventKind::Release => self.on_key(k),
                Event::Mouse(m) => self.on_mouse(m),
                _ => {} // Resize: the next draw picks up the new size.
            }
            self.clamp_scroll();
        }
        Ok(())
    }

    // ---- paging helpers -------------------------------------------------

    /// Re-layout the document if the content width changed.
    pub fn ensure_layout(&mut self, width: usize) {
        if width != self.rendered_width {
            self.rendered = render::layout(&self.doc, width, &self.theme);
            self.rendered_width = width;
        }
    }

    pub fn total_lines(&self) -> usize {
        self.rendered.lines.len()
    }

    fn max_scroll(&self) -> usize {
        self.total_lines().saturating_sub(self.view_height)
    }

    fn clamp_scroll(&mut self) {
        self.scroll = self.scroll.min(self.max_scroll());
    }

    pub fn total_pages(&self) -> usize {
        self.total_lines().div_ceil(self.view_height.max(1)).max(1)
    }

    pub fn current_page(&self) -> usize {
        if self.scroll >= self.max_scroll() && self.scroll > 0 {
            return self.total_pages(); // at the bottom → last page
        }
        self.scroll / self.view_height.max(1) + 1
    }

    fn scroll_by(&mut self, delta: isize) {
        self.scroll = self
            .scroll
            .saturating_add_signed(delta)
            .min(self.max_scroll());
    }

    fn page_down(&mut self) {
        let h = self.view_height.max(1);
        self.scroll = ((self.scroll / h + 1) * h).min(self.max_scroll());
    }

    fn page_up(&mut self) {
        let h = self.view_height.max(1);
        let page = self.scroll.div_ceil(h);
        self.scroll = page.saturating_sub(1) * h;
    }

    // ---- input -----------------------------------------------------------

    fn on_key(&mut self, k: KeyEvent) {
        let ctrl = k.modifiers.contains(KeyModifiers::CONTROL);
        let half = (self.view_height / 2).max(1) as isize;
        match k.code {
            KeyCode::Char('q') => self.quit = true,
            KeyCode::Char('c') if ctrl => self.quit = true,
            KeyCode::Char('d') if ctrl => self.scroll_by(half),
            KeyCode::Char('u') if ctrl => self.scroll_by(-half),
            KeyCode::Down | KeyCode::Char('j') => self.scroll_by(1),
            KeyCode::Up | KeyCode::Char('k') => self.scroll_by(-1),
            KeyCode::PageDown | KeyCode::Char(' ') | KeyCode::Char('f') => self.page_down(),
            KeyCode::PageUp | KeyCode::Char('b') => self.page_up(),
            KeyCode::Home | KeyCode::Char('g') => self.scroll = 0,
            KeyCode::End | KeyCode::Char('G') => self.scroll = self.max_scroll(),
            _ => {}
        }
    }

    fn on_mouse(&mut self, m: MouseEvent) {
        match m.kind {
            MouseEventKind::ScrollDown => self.scroll_by(WHEEL_LINES as isize),
            MouseEventKind::ScrollUp => self.scroll_by(-(WHEEL_LINES as isize)),
            _ => {}
        }
    }
}
