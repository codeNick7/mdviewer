//! app/ — the app's state and the main loop.
//!
//! The main loop, in `run`:
//!   1. draw the screen from the current state      (ui/mod.rs)
//!   2. wait for one event: key, mouse or resize
//!   3. change the state (scroll, jump, toggle...)  (keys.rs / mouse.rs)
//!   4. repeat until `quit` is set
//!
//! Nothing here draws; it only changes numbers like `scroll`. The next draw
//! shows the result.
//!
//! Files in this folder (each adds its own `impl App { ... }` functions):
//!   mod.rs        — this file: the App struct, opening files, the main loop, layout
//!   navigation.rs — scrolling, paging, heading jumps, the ToC sidebar
//!   keys.rs       — keyboard handling (including the `/` and `:` prompt)
//!   mouse.rs      — mouse handling
//!   find.rs       — search (`/`, `n`, `N`)
//!   links.rs      — following links, back/forward history
//!   editor.rs     — live reload, and `e` to edit in $EDITOR
//!   font_keys.rs  — `F` font, `+` / `-` size, saving settings

mod editor;
mod find;
mod font_keys;
mod keys;
mod links;
mod mouse;
mod navigation;

use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant, SystemTime};

use anyhow::{Context, Result};
use ratatui::DefaultTerminal;
use ratatui::crossterm::event::{self, Event, KeyEventKind};
use ratatui::layout::Rect;

use crate::config::Config;
use crate::doc::{self, Document};
use crate::images::{self, CellSize, ImageDrawer};
use crate::render::{self, ImageFile, ImageOptions, Rendered};
use crate::search::Match;
use crate::theme::{Theme, ThemeName};
use crate::toc::{self, Toc};
use crate::{ui, util};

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

impl Sidebar {
    fn new(own_toc: Option<Toc>, side: Side) -> Sidebar {
        let has_own_toc = own_toc.is_some();
        Sidebar {
            toc: own_toc,
            lines: Vec::new(),
            decided: has_own_toc, // with no own ToC, ui decides on the first draw
            visible: has_own_toc,
            side,
            focused: false,
            selected: 0,
            offset: 0,
            rect: Rect::default(),
            list_rect: Rect::default(),
        }
    }
}

/// The one-line input at the bottom: `/` for search, `:` for commands.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PromptKind {
    Search,
    Command,
}

#[derive(Debug)]
pub struct Prompt {
    pub kind: PromptKind,
    pub text: String,
}

#[derive(Debug, Default)]
pub struct SearchState {
    pub query: String,
    pub matches: Vec<Match>,
    /// Index into `matches` of the match `n`/`N` last moved to.
    pub current: Option<usize>,
}

/// A link picked with `.` / `,`: link number `index` on rendered line `line`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LinkRef {
    pub line: usize,
    pub index: usize,
}

/// Where to go once the (new) document has been laid out.
#[derive(Debug, Clone, PartialEq)]
pub enum Jump {
    Line(usize),
    Anchor(String),
}

/// A place in a file, for back/forward.
#[derive(Debug, Clone)]
struct Location {
    path: PathBuf,
    scroll: usize,
}

#[derive(Debug, Default)]
struct History {
    back: Vec<Location>,
    forward: Vec<Location>,
}

pub struct App {
    // ---- the file ----
    pub path: PathBuf,
    pub display_path: String,
    pub size_text: String,
    pub doc: Document,

    // ---- layout ----
    pub theme: Theme,
    /// The document laid out for `rendered_width` columns.
    pub rendered: Rendered,
    pub rendered_width: usize,
    /// Index of the first line on screen.
    pub scroll: usize,
    /// How many lines fit on screen (set on every draw).
    pub view_height: usize,
    /// Where the page text was last drawn (for mouse clicks on links).
    pub page_rect: Rect,

    // ---- what's shown on top ----
    pub sidebar: Sidebar,
    /// The hotkeys popup is open.
    pub show_help: bool,
    /// The `/` or `:` input line, when open.
    pub prompt: Option<Prompt>,
    /// A short note in the status bar ("Not found: …"); cleared by the next key.
    pub message: Option<String>,

    // ---- search and links ----
    pub search: SearchState,
    pub selected_link: Option<LinkRef>,
    history: History,

    // ---- pictures (iTerm2 only) ----
    pub images_enabled: bool,
    /// Image URL in the file → the image file and its pixel size.
    image_files: HashMap<String, ImageFile>,
    image_drawer: ImageDrawer,

    /// Applied after the next layout (e.g. "go to #section" in a newly opened file).
    pending_jump: Option<Jump>,

    // ---- settings and fonts ----
    pub config: Config,
    /// We switched iTerm2 to the viewer's font (and must switch back).
    pub fonts_active: bool,
    /// After a font size change: re-apply the profile once iTerm2 has reloaded it.
    profile_refresh_at: Option<Instant>,

    pub copyright: String,
    /// The file's last-modified time when we read it (for live reload).
    modified: Option<SystemTime>,
    /// `e` was pressed: open the editor after this event.
    edit_requested: bool,
    quit: bool,
}

impl App {
    /// Create the app and load the first file. `?` passes a read error up to
    /// main, which prints it.
    pub fn open(path: &Path, config: Config) -> Result<App> {
        let theme = Theme::named(config.theme);
        let sidebar_side = config.sidebar;
        let mut app = App {
            path: PathBuf::new(),
            display_path: String::new(),
            size_text: String::new(),
            doc: Document::default(),
            theme,
            rendered: Rendered::default(),
            rendered_width: 0,
            scroll: 0,
            view_height: 1,
            page_rect: Rect::default(),
            sidebar: Sidebar::new(None, sidebar_side),
            show_help: false,
            prompt: None,
            message: None,
            search: SearchState::default(),
            selected_link: None,
            history: History::default(),
            images_enabled: images::terminal_supports_images(),
            image_files: HashMap::new(),
            image_drawer: ImageDrawer::default(),
            pending_jump: None,
            config,
            fonts_active: false,
            profile_refresh_at: None,
            copyright: format!("© {} {}", util::current_year(), crate::COPYRIGHT_HOLDER),
            modified: None,
            edit_requested: false,
            quit: false,
        };
        app.load(path)?;
        Ok(app)
    }

    /// Read and parse a file, replacing the current one (used at start and when
    /// following a link to another Markdown file).
    pub fn load(&mut self, path: &Path) -> Result<()> {
        // `with_context(|| ...)` adds "cannot read <file>" to the error message if reading fails.
        let bytes = fs::read(path).with_context(|| format!("cannot read {}", path.display()))?;
        // `from_utf8_lossy`: invalid characters become '�' instead of failing.
        let text = String::from_utf8_lossy(&bytes);
        let mut doc = doc::parse(&text);

        // A ToC written in the file goes to the sidebar and is hidden from the page.
        let own_toc = toc::extract_own_toc(&mut doc);

        // Full path, so "back" and links work no matter where we started.
        self.path = match path.canonicalize() {
            Ok(full) => full,
            Err(_) => path.to_path_buf(),
        };
        self.display_path = util::display_path(path);
        self.size_text = util::format_size(bytes.len() as u64);
        self.modified = modified_time(path);
        self.doc = doc;
        self.rendered = Rendered::default();
        self.rendered_width = 0; // forces a new layout on the next draw
        self.scroll = 0;
        self.sidebar = Sidebar::new(own_toc, self.sidebar.side); // keep left/right choice
        self.search.matches.clear(); // the query stays; matches are found again after layout
        self.search.current = None;
        self.selected_link = None;
        self.find_image_files();
        Ok(())
    }

    /// Look up every local image of the document: where it is and its pixel size.
    fn find_image_files(&mut self) {
        self.image_files.clear();
        if !self.images_enabled {
            return;
        }
        for url in doc::image_urls(&self.doc) {
            let lower = url.to_lowercase();
            if lower.starts_with("http://") || lower.starts_with("https://") {
                continue; // remote images are not downloaded
            }
            let path = self.resolve_path(&url);
            if let Some((width, height)) = images::pixel_size(&path) {
                self.image_files.insert(url, ImageFile { path, width, height });
            }
        }
    }

    /// The main loop (see the top of this file).
    pub fn run(&mut self, terminal: &mut DefaultTerminal) -> Result<()> {
        while !self.quit {
            // ratatui calls our draw function with a fresh frame to draw into.
            let frame = terminal.draw(|frame| ui::draw(frame, self))?;
            if self.images_enabled {
                self.draw_images(frame.buffer)?;
            }

            // Wait up to half a second for something to happen. If nothing does,
            // check whether the file was changed on disk (live reload).
            let something_happened = event::poll(Duration::from_millis(500))?;
            self.refresh_profile_if_due();
            if !something_happened {
                self.reload_if_changed();
                continue;
            }
            let event = event::read()?;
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
            if self.edit_requested {
                self.edit_requested = false;
                self.open_in_editor(terminal)?;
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

        self.rendered = if self.images_enabled {
            let options = ImageOptions {
                files: &self.image_files,
                cell: CellSize::detect(),
                max_rows: (self.view_height * 2 / 3).max(4), // at most 2/3 of the screen
            };
            render::layout(&self.doc, width, &self.theme, Some(&options))
        } else {
            render::layout(&self.doc, width, &self.theme, None)
        };
        self.rendered_width = width;

        self.scroll = (position * self.total_lines() as f64).round() as usize;
        self.clamp_scroll();
        self.find_toc_lines();
        self.refresh_search(); // line numbers of matches changed
        self.selected_link = None;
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

    /// Switch between the dark and light theme. Colours are baked into the
    /// rendered lines, so the document is laid out again.
    pub fn set_theme(&mut self, name: ThemeName) {
        self.theme = Theme::named(name);
        self.rendered_width = 0; // forces a new layout on the next draw
    }

    /// After a frame is drawn: send iTerm2 the pictures that are on screen.
    /// While the hotkeys popup is open, pictures are hidden (they would cover it).
    fn draw_images(&mut self, buffer: &ratatui::buffer::Buffer) -> Result<()> {
        let on_screen = if self.show_help {
            Vec::new()
        } else {
            images::visible_parts(&self.rendered.images, self.scroll, self.page_rect)
        };
        let screen_layout = format!("{:?}|{}", self.page_rect, self.show_help);
        self.image_drawer.update(on_screen, screen_layout, buffer)?;
        Ok(())
    }

    /// Called by ui after layout: carry out a jump that had to wait for it.
    pub fn apply_pending_jump(&mut self) {
        let jump = match self.pending_jump.take() {
            Some(jump) => jump,
            None => return,
        };
        match jump {
            Jump::Line(line) => self.jump_to_line(line),
            Jump::Anchor(anchor) => match self.find_anchor_line(&anchor) {
                Some(line) => self.jump_to_line(line),
                None => self.message = Some(format!("Section not found: #{anchor}")),
            },
        }
    }
}

/// When the file was last changed (None if the system can't tell).
fn modified_time(path: &Path) -> Option<SystemTime> {
    match fs::metadata(path) {
        Ok(metadata) => metadata.modified().ok(),
        Err(_) => None,
    }
}

#[cfg(test)]
mod tests;
