//! Tests for the app: they press keys on a sample file and check the result.

use std::path::Path;

use ratatui::crossterm::event::{KeyCode, KeyEvent, KeyModifiers};

use super::*;
use crate::fonts::FontChoice;

/// A sample file, laid out 60 columns wide with a 10-line screen.
fn sample_app(file: &str) -> App {
    // Config::default() has no file, so tests never write the user's settings.
    let mut app = App::open(Path::new(file), Config::default()).unwrap();
    app.view_height = 10;
    app.ensure_layout(60);
    app
}

fn press(app: &mut App, code: KeyCode) {
    app.on_key(KeyEvent::new(code, KeyModifiers::NONE));
}

fn type_text(app: &mut App, text: &str) {
    for c in text.chars() {
        press(app, KeyCode::Char(c));
    }
}

#[test]
fn heading_jumps() {
    let mut app = sample_app("samples/basic.md");
    let second_heading = app.rendered.headings[1].line;
    press(&mut app, KeyCode::Char(']'));
    assert_eq!(app.scroll, second_heading);
    press(&mut app, KeyCode::Char('['));
    assert_eq!(app.scroll, 0);
}

#[test]
fn pages_snap_to_boundaries() {
    let mut app = sample_app("samples/basic.md");
    press(&mut app, KeyCode::Char('j')); // scroll 1 line, then page down
    press(&mut app, KeyCode::Char(' '));
    assert_eq!(app.scroll, 10);
    press(&mut app, KeyCode::Char(' '));
    assert_eq!(app.scroll, 20);
    press(&mut app, KeyCode::Char('b'));
    assert_eq!(app.scroll, 10);
}

#[test]
fn help_popup_takes_keys_until_closed() {
    let mut app = sample_app("samples/basic.md");
    press(&mut app, KeyCode::Char('h'));
    assert!(app.show_help);
    press(&mut app, KeyCode::Char('j')); // ignored while the popup is open
    assert_eq!(app.scroll, 0);
    press(&mut app, KeyCode::Char('q')); // closes the popup, does not quit
    assert!(!app.show_help);
    assert!(!app.quit);
    press(&mut app, KeyCode::Char('?'));
    press(&mut app, KeyCode::Esc);
    assert!(!app.show_help);
}

#[test]
fn search_and_step_through_matches() {
    let mut app = sample_app("samples/basic.md");
    press(&mut app, KeyCode::Char('/'));
    type_text(&mut app, "section");
    press(&mut app, KeyCode::Enter);
    assert!(app.prompt.is_none());
    let count = app.search.matches.len();
    assert!(count >= 4, "found {count}");
    assert_eq!(app.search.current, Some(0));

    press(&mut app, KeyCode::Char('n'));
    assert_eq!(app.search.current, Some(1));
    // The current match is on screen.
    let line = app.search.matches[1].line;
    assert!(line >= app.scroll && line < app.scroll + app.view_height);

    press(&mut app, KeyCode::Char('N'));
    press(&mut app, KeyCode::Char('N')); // wraps to the last
    assert_eq!(app.search.current, Some(count - 1));

    press(&mut app, KeyCode::Esc);
    assert!(app.search.matches.is_empty());
}

#[test]
fn search_not_found_and_prompt_cancel() {
    let mut app = sample_app("samples/basic.md");
    press(&mut app, KeyCode::Char('/'));
    type_text(&mut app, "zzzz");
    press(&mut app, KeyCode::Enter);
    assert_eq!(app.message.as_deref(), Some("Not found: zzzz"));

    press(&mut app, KeyCode::Char('/'));
    type_text(&mut app, "ab");
    press(&mut app, KeyCode::Esc);
    assert!(app.prompt.is_none());
    assert_eq!(app.search.query, "zzzz"); // unchanged
}

#[test]
fn goto_line_command() {
    let mut app = sample_app("samples/basic.md");
    press(&mut app, KeyCode::Char(':'));
    type_text(&mut app, "15");
    press(&mut app, KeyCode::Enter);
    assert_eq!(app.scroll, 14);
}

#[test]
fn anchor_link_jumps_and_back_returns() {
    let mut app = sample_app("samples/basic.md");
    app.follow("#lists");
    let lists_line = app.find_anchor_line("lists").unwrap();
    assert_eq!(app.scroll, lists_line.min(app.max_scroll()));
    press(&mut app, KeyCode::Backspace);
    assert_eq!(app.scroll, 0);
    press(&mut app, KeyCode::Char('L'));
    assert_eq!(app.scroll, lists_line.min(app.max_scroll()));
}

#[test]
fn link_to_other_file_and_back() {
    let mut app = sample_app("samples/basic.md");
    app.scroll = 5;
    app.follow("./second.md#part-two");
    assert!(app.path.ends_with("samples/second.md"));
    app.ensure_layout(60);
    app.apply_pending_jump();
    let part_two = app.find_anchor_line("part-two").unwrap();
    assert_eq!(app.scroll, part_two.min(app.max_scroll()));

    press(&mut app, KeyCode::Char('H'));
    assert!(app.path.ends_with("samples/basic.md"));
    app.ensure_layout(60);
    app.apply_pending_jump();
    assert_eq!(app.scroll, 5);
}

#[test]
fn missing_file_link_shows_message() {
    let mut app = sample_app("samples/basic.md");
    app.follow("nope.md");
    assert!(app.message.as_deref().unwrap_or("").starts_with("Not found"));
    assert!(app.path.ends_with("samples/basic.md"));
}

#[test]
fn keyboard_link_selection() {
    let mut app = sample_app("samples/basic.md");
    // Scroll to the Links section so links are on screen.
    app.follow("#links");
    press(&mut app, KeyCode::Char('.'));
    let first = app.selected_link.expect("a link is selected");
    press(&mut app, KeyCode::Char('.'));
    let second = app.selected_link.unwrap();
    assert_ne!(first, second);
    press(&mut app, KeyCode::Char(','));
    assert_eq!(app.selected_link, Some(first));
}

#[test]
fn reload_when_file_changes_keeps_position() {
    // Work on a copy in the system temp folder, so the sample stays untouched.
    let folder = std::env::temp_dir().join(format!("mdviewer-test-{}", std::process::id()));
    std::fs::create_dir_all(&folder).unwrap();
    let file = folder.join("live.md");
    std::fs::copy("samples/basic.md", &file).unwrap();

    let mut app = sample_app(file.to_str().unwrap());
    app.scroll = 12;
    app.reload_if_changed(); // nothing changed yet
    assert!(app.message.is_none());

    // Change the file and make sure its modified time differs.
    std::thread::sleep(std::time::Duration::from_millis(20));
    let mut text = std::fs::read_to_string(&file).unwrap();
    text.push_str("\n\nA new paragraph at the end.\n");
    std::fs::write(&file, text).unwrap();
    let later = std::time::SystemTime::now() + std::time::Duration::from_secs(2);
    std::fs::File::options().write(true).open(&file).unwrap().set_modified(later).unwrap();

    app.reload_if_changed();
    assert_eq!(app.message.as_deref(), Some("File changed on disk — reloaded"));
    app.ensure_layout(60);
    app.apply_pending_jump();
    assert_eq!(app.scroll, 12);
    let last_line = app.rendered.lines[app.total_lines() - 1].plain();
    assert_eq!(last_line, "A new paragraph at the end.");

    std::fs::remove_file(&file).unwrap();
    std::fs::remove_dir(&folder).unwrap();
}

#[test]
fn theme_command_switches_and_relayouts() {
    let mut app = sample_app("samples/basic.md");
    press(&mut app, KeyCode::Char(':'));
    type_text(&mut app, "theme light");
    press(&mut app, KeyCode::Enter);
    assert_eq!(app.theme.name, crate::theme::ThemeName::Light);
    assert_eq!(app.rendered_width, 0); // will be laid out again
    press(&mut app, KeyCode::Char(':'));
    type_text(&mut app, "theme blue");
    press(&mut app, KeyCode::Enter);
    assert_eq!(app.message.as_deref(), Some("Use :theme dark or :theme light"));
}

#[test]
fn font_keys_change_settings_without_iterm() {
    let mut app = sample_app("samples/basic.md");
    assert_eq!(app.config.font, FontChoice::JetBrains);
    app.on_key(KeyEvent::new(KeyCode::Char('F'), KeyModifiers::SHIFT));
    assert_eq!(app.config.font, FontChoice::Plex);
    assert!(app.message.as_deref().unwrap_or("").starts_with("Font: IBM Plex Mono 14pt"));
    press(&mut app, KeyCode::Char('+'));
    press(&mut app, KeyCode::Char('='));
    press(&mut app, KeyCode::Char('-'));
    assert_eq!(app.config.font_size, 15);
    for _ in 0..50 {
        press(&mut app, KeyCode::Char('-'));
    }
    assert_eq!(app.config.font_size, crate::config::MIN_FONT_SIZE);
}

#[test]
fn sidebar_side_and_theme_are_remembered_in_config() {
    let mut app = sample_app("samples/features.md");
    app.sidebar.visible = true;
    press(&mut app, KeyCode::Char('T'));
    assert_eq!(app.config.sidebar, Side::Right);
    press(&mut app, KeyCode::Char(':'));
    type_text(&mut app, "theme light");
    press(&mut app, KeyCode::Enter);
    assert_eq!(app.config.theme, crate::theme::ThemeName::Light);
}

#[test]
fn readme_screenshots_are_found_as_pictures() {
    let mut app = App::open(Path::new("README.md"), Config::default()).unwrap();
    app.images_enabled = true; // as in iTerm2
    app.find_image_files();
    assert_eq!(app.image_files.len(), 5, "found: {:?}", app.image_files.keys());
}
