//! app/links.rs — following links, and back/forward history.
//!
//! What a link does depends on where it points:
//!   "#section"              → jump to that heading in this file
//!   "other.md", "x.md#sec"  → open that file in the viewer (and jump to #sec)
//!   "https://…", "mailto:…" → open in the default browser / mail app (macOS `open`)
//!   any other local file    → open with its default app
//!
//! Every jump that leaves the current position is recorded, so Backspace / H
//! goes back and L goes forward, like a browser.

use std::path::{Path, PathBuf};
use std::process::Command;

use super::{App, Jump, LinkRef, Location};
use crate::doc::slugify;

impl App {
    // =======================================================================
    // Choosing a link with the keyboard: `.` next, `,` previous, Enter follows
    // =======================================================================

    /// All links on screen, top to bottom, left to right.
    fn links_on_screen(&self) -> Vec<LinkRef> {
        let mut found = Vec::new();
        let last = (self.scroll + self.view_height).min(self.total_lines());
        for line in self.scroll..last {
            let link_count = self.rendered.lines[line].links.len();
            for index in 0..link_count {
                found.push(LinkRef { line, index });
            }
        }
        found
    }

    pub(super) fn select_next_link(&mut self) {
        self.select_link_step(true);
    }

    pub(super) fn select_previous_link(&mut self) {
        self.select_link_step(false);
    }

    fn select_link_step(&mut self, forward: bool) {
        let links = self.links_on_screen();
        if links.is_empty() {
            self.selected_link = None;
            self.message = Some("No links on screen".to_string());
            return;
        }
        // Where is the current selection in the list (if it's still on screen)?
        let mut position: Option<usize> = None;
        for (index, link) in links.iter().enumerate() {
            if Some(*link) == self.selected_link {
                position = Some(index);
            }
        }
        let next = match (position, forward) {
            (None, true) => 0,
            (None, false) => links.len() - 1,
            (Some(p), true) => (p + 1) % links.len(),
            (Some(p), false) => (p + links.len() - 1) % links.len(),
        };
        self.selected_link = Some(links[next]);
        let target = self.link_target(links[next]);
        self.message = Some(format!("Link: {target}  (Enter to follow)"));
    }

    fn link_target(&self, link: LinkRef) -> String {
        self.rendered.lines[link.line].links[link.index].target.clone()
    }

    pub(super) fn follow_selected_link(&mut self) {
        if let Some(link) = self.selected_link {
            let target = self.link_target(link);
            self.follow(&target);
        }
    }

    /// A mouse click at `column` of rendered line `line`: follow the link there, if any.
    pub(super) fn follow_link_at(&mut self, line: usize, column: usize) {
        let rendered_line = match self.rendered.lines.get(line) {
            Some(l) => l,
            None => return,
        };
        let mut target: Option<String> = None;
        for link in &rendered_line.links {
            if column >= link.start && column < link.end {
                target = Some(link.target.clone());
            }
        }
        if let Some(target) = target {
            self.follow(&target);
        }
    }

    // =======================================================================
    // Following a link
    // =======================================================================

    pub(super) fn follow(&mut self, target: &str) {
        self.selected_link = None;

        if let Some(anchor) = target.strip_prefix('#') {
            self.follow_anchor(anchor);
            return;
        }
        if is_web_link(target) {
            open_with_default_app(target, &mut self.message);
            return;
        }

        // A local file, maybe with "#section" after it.
        let (file_part, section) = match target.split_once('#') {
            Some((file, section)) => (file, Some(section.to_string())),
            None => (target, None),
        };
        let path = self.resolve_path(&percent_decode(file_part));
        if !path.exists() {
            self.message = Some(format!("Not found: {}", path.display()));
            return;
        }
        if !is_markdown(&path) {
            open_with_default_app(&path.to_string_lossy(), &mut self.message);
            return;
        }

        self.remember_position();
        match self.load(&path) {
            Ok(()) => {
                if let Some(section) = section {
                    self.pending_jump = Some(Jump::Anchor(section));
                }
            }
            Err(error) => {
                self.history.back.pop(); // we didn't move after all
                self.message = Some(format!("{error}"));
            }
        }
    }

    fn follow_anchor(&mut self, anchor: &str) {
        match self.find_anchor_line(anchor) {
            Some(line) => {
                self.remember_position();
                self.jump_to_line(line);
            }
            None => self.message = Some(format!("Section not found: #{anchor}")),
        }
    }

    /// The rendered line of a heading or footnote anchor in the current file.
    pub(super) fn find_anchor_line(&self, anchor: &str) -> Option<usize> {
        let anchor = percent_decode(anchor);
        let slug = slugify(&anchor);
        for heading in &self.rendered.headings {
            if heading.anchor == anchor || heading.anchor == slug {
                return Some(heading.line);
            }
        }
        for (name, line) in &self.rendered.anchors {
            if *name == anchor {
                return Some(*line);
            }
        }
        None
    }

    /// Links are relative to the folder of the file that contains them.
    pub(super) fn resolve_path(&self, file: &str) -> PathBuf {
        let path = Path::new(file);
        if path.is_absolute() {
            return path.to_path_buf();
        }
        match self.path.parent() {
            Some(folder) => folder.join(path),
            None => path.to_path_buf(),
        }
    }

    // =======================================================================
    // History
    // =======================================================================

    /// Record where we are before jumping away. A new jump clears "forward".
    fn remember_position(&mut self) {
        self.history.back.push(Location { path: self.path.clone(), scroll: self.scroll });
        self.history.forward.clear();
    }

    pub(super) fn go_back(&mut self) {
        match self.history.back.pop() {
            Some(location) => {
                let here = Location { path: self.path.clone(), scroll: self.scroll };
                self.history.forward.push(here);
                self.go_to(location);
            }
            None => self.message = Some("Nothing to go back to".to_string()),
        }
    }

    pub(super) fn go_forward(&mut self) {
        match self.history.forward.pop() {
            Some(location) => {
                let here = Location { path: self.path.clone(), scroll: self.scroll };
                self.history.back.push(here);
                self.go_to(location);
            }
            None => self.message = Some("Nothing to go forward to".to_string()),
        }
    }

    fn go_to(&mut self, location: Location) {
        if location.path == self.path {
            self.jump_to_line(location.scroll);
            return;
        }
        match self.load(&location.path) {
            // The new file isn't laid out yet; jump after the next layout.
            Ok(()) => self.pending_jump = Some(Jump::Line(location.scroll)),
            Err(error) => self.message = Some(format!("{error}")),
        }
    }
}

fn is_web_link(target: &str) -> bool {
    let lower = target.to_lowercase();
    lower.starts_with("http://") || lower.starts_with("https://") || lower.starts_with("mailto:")
}

fn is_markdown(path: &Path) -> bool {
    let extension = match path.extension() {
        Some(ext) => ext.to_string_lossy().to_lowercase(),
        None => return false,
    };
    extension == "md" || extension == "markdown" || extension == "mdown" || extension == "mkd"
}

/// macOS `open` hands the link to the default app (browser, mail, preview…).
/// We don't wait for it to finish.
fn open_with_default_app(target: &str, message: &mut Option<String>) {
    match Command::new("open").arg(target).spawn() {
        Ok(_) => *message = Some(format!("Opened: {target}")),
        Err(error) => *message = Some(format!("Could not open {target}: {error}")),
    }
}

/// Links may write spaces as "%20": turn "%xx" codes back into characters.
fn percent_decode(text: &str) -> String {
    let bytes = text.as_bytes();
    let mut decoded: Vec<u8> = Vec::new();
    let mut i = 0;
    while i < bytes.len() {
        // "%" followed by two hex digits?
        if bytes[i] == b'%' && i + 2 < bytes.len() {
            let high = hex_digit(bytes[i + 1]);
            let low = hex_digit(bytes[i + 2]);
            if let (Some(high), Some(low)) = (high, low) {
                decoded.push(high * 16 + low);
                i += 3;
                continue;
            }
        }
        decoded.push(bytes[i]);
        i += 1;
    }
    String::from_utf8_lossy(&decoded).to_string()
}

/// The value of one hex digit: b'7' → 7, b'c' → 12. None if it isn't one.
fn hex_digit(byte: u8) -> Option<u8> {
    match byte {
        b'0'..=b'9' => Some(byte - b'0'),
        b'a'..=b'f' => Some(byte - b'a' + 10),
        b'A'..=b'F' => Some(byte - b'A' + 10),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn decoding() {
        assert_eq!(percent_decode("my%20file.md"), "my file.md");
        assert_eq!(percent_decode("100%"), "100%");
        assert_eq!(percent_decode("a%2"), "a%2");
        assert_eq!(percent_decode("caf%C3%A9"), "café");
    }

    #[test]
    fn kinds_of_links() {
        assert!(is_web_link("https://example.com"));
        assert!(is_web_link("MAILTO:x@y.z"));
        assert!(!is_web_link("docs/x.md"));
        assert!(is_markdown(Path::new("a/b.MD")));
        assert!(!is_markdown(Path::new("a/b.png")));
    }
}
