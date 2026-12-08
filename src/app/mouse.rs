//! app/mouse.rs — mouse wheel and clicks.
//!
//! The screen positions of the page and sidebar are remembered by the last draw
//! (`page_rect`, `sidebar.rect`), so we can tell what was clicked.

use ratatui::crossterm::event::{MouseButton, MouseEvent, MouseEventKind};
use ratatui::layout::Position;

use super::App;

/// Lines moved per mouse-wheel step.
const WHEEL_LINES: usize = 3;

impl App {
    pub(super) fn on_mouse(&mut self, mouse: MouseEvent) {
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
                self.message = None;
                if over_sidebar {
                    self.click_sidebar(position);
                } else if self.page_rect.contains(position) {
                    self.click_page(position);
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

    /// A click on the page follows the link under the mouse, if there is one.
    fn click_page(&mut self, position: Position) {
        let line = self.scroll + (position.y - self.page_rect.y) as usize;
        let column = (position.x - self.page_rect.x) as usize;
        self.follow_link_at(line, column);
    }
}
