# mdviewer — Code Guide

A map of the code: what each file does, and how a key press or a mouse click
travels through it until something changes on screen.

New to Rust? Read [RUST-CHEATSHEET.md](RUST-CHEATSHEET.md) first (one page).

---

## 1. The big picture

```
 file.md ──▶ doc.rs ──▶ Document ──▶ render/ ──▶ Rendered ──▶ ui/ ──▶ screen
   (text)    parse()    (a tree of    layout()   (flat list    draw()
                         blocks)                  of lines)
                                                     ▲
                       app.rs: keys/mouse change ────┘
                       `scroll`, sidebar state…
```

Three ideas carry the whole design:

1. **Parse once.** The file is read and turned into a `Document` (a tree of
   headings, paragraphs, lists, tables…) when it opens.
2. **Lay out once per width.** `render::layout()` turns the Document into a flat
   list of screen lines (`Rendered::lines`) for the current width. It runs again
   only when the width changes (window resized, sidebar shown/hidden).
3. **Everything else is line numbers.** Scrolling, paging, ToC jumps (and later
   search and links) only change `app.scroll` = "which line is at the top".
   Then the screen is redrawn.

---

## 2. Files

| File | What it does |
|---|---|
| `src/main.rs` | Start: command line (`--install`, `--font`, `--no-font`), loads settings, takes over the terminal, switches font, runs the app, puts everything back. |
| `src/app/mod.rs` | **The app's state** (`App`) and **the main loop**: open/load a file, layout, pictures after each frame. |
| `src/app/navigation.rs` | Scrolling, paging, heading jumps, the ToC sidebar's state. |
| `src/app/keys.rs` | **Every key**, plus the `/` and `:` prompt and `:` commands. |
| `src/app/mouse.rs` | Mouse wheel and clicks (sidebar entries, links). |
| `src/app/find.rs` | Search: `/`, `n`, `N`. |
| `src/app/links.rs` | Following links (sections, other files, web) and back/forward history. |
| `src/app/editor.rs` | Live reload, and `e` to edit in `$EDITOR`. |
| `src/app/font_keys.rs` | `F`, `+`, `-` and saving settings. |
| `src/app/tests.rs` | Tests that press keys on the sample files. |
| `src/doc.rs` | **Parser.** Markdown text → `Document` (our own tree of `Block`s and `Inline`s). |
| `src/render/mod.rs` | **Renderer.** `Document` → `Rendered` (lines, headings, image places). One function per block type. |
| `src/render/wrap.rs` | Word wrapping of paragraph text to a width. |
| `src/render/table.rs` | Tables: column widths, cell wrapping, box drawing. |
| `src/render/highlight.rs` | Colours for code blocks (syntect). |
| `src/render/line.rs` | `RLine`: one screen line (styled pieces + link positions). |
| `src/toc.rs` | Table of contents: find the file's own ToC, or build one from headings. |
| `src/search.rs` | Finding text in the rendered lines (smart case). |
| `src/images.rs` | Pictures via iTerm2's inline image protocol: sizes, cropping, drawing. |
| `src/fonts.rs` | The viewer's own font: bundled fonts, `--install`, iTerm2 profiles, switching. |
| `src/config.rs` | The settings file `~/.config/mdviewer/config.toml`. |
| `src/ui/mod.rs` | Draws one frame: background, sidebar / page / status bar, highlights. |
| `src/ui/sidebar.rs` | Draws the ToC sidebar. |
| `src/ui/statusbar.rs` | Draws the status bar (or the `/` `:` prompt, or a message). |
| `src/ui/help.rs` | The hotkeys popup (`h` / `?`). Its key lists are here. |
| `src/theme.rs` | All colours: dark and light theme. |
| `src/screenshots.rs` | Test-only: draws the README screenshots to `docs/screenshots/*.png` (SVG → PNG with macOS `sips`). |
| `src/util.rs` | Small helpers: file size text, `~` paths, current year. |
| `assets/fonts/` | The bundled fonts and their licences (built into the program). |

Libraries we use (listed in `Cargo.toml`):
- **ratatui**: draws to the terminal, including the `crossterm` part that reads keys and mouse.
- **pulldown-cmark**: reads Markdown and gives us a stream of events. It renders nothing; the rendering is ours.
- **unicode-width**: how many columns a character takes (日 = 2, a = 1).
- **anyhow**: simple error handling (`Result`, `?`, `bail!`).
- **syntect**: syntax highlighting grammars for code blocks.
- **image**: reads, crops and writes pictures.

---

## 3. Following a key press: `j` (scroll down one line)

1. **`app/mod.rs` → `run()`**: the main loop is waiting in `event::poll()`
   (it wakes every half second to check whether the file changed).
   You press `j`; `event::read()` returns `Event::Key(...)`.
2. `run()` calls **`self.on_key(key)`** (`app/keys.rs`).
3. **`on_key()`**: no popup, prompt or focused sidebar, so `on_page_key()`:
   `KeyCode::Char('j') => self.scroll_by(1)`.
4. **`scroll_by(1)`**: `scroll` goes from, say, 40 to 41 (never past `max_scroll()`).
5. Back in `run()`, the loop starts again: **`terminal.draw(... ui::draw ...)`**.
6. **`ui/mod.rs` → `draw()`** → `draw_page()` copies lines 41..(41+height) from
   `app.rendered.lines` to the screen. The status bar shows `Ln 42/…`.

Every key works like this: change a number in `App`, and the next draw shows it.

## 4. Following a mouse click on a sidebar entry

1. `run()` gets `Event::Mouse(...)` → **`on_mouse()`** (`app/mouse.rs`).
2. The click position is inside `sidebar.rect` (remembered from the last draw)
   → **`click_sidebar()`**.
3. Row on screen → entry index: `offset + (click row − list top)`.
4. **`jump_to_entry(index)`**: looks up `sidebar.lines[index]` (the heading's line,
   worked out by `toc::resolve` after layout) → `jump_to_line()` → sets `scroll`.
5. The next draw shows the section at the top, and the sidebar marks it with `▌`.

## 5. Following a window resize

1. `run()` gets `Event::Resize` and does nothing special.
2. On the next **`ui::draw()`**, the page area has a new width →
   **`app.ensure_layout(width)`** sees the width changed →
   `render::layout()` runs again, keeping the reading position at the same
   fraction of the document → `find_toc_lines()` updates the ToC's line numbers.

## 6. Opening a file (and the sidebar decision)

1. `main()` → **`App::open()`** reads the file → `doc::parse()` → Document.
2. **`toc::extract_own_toc()`**: if the file has its own ToC, take it out of the
   Document (so the page doesn't show it twice) and keep it for the sidebar.
3. On the first draw, if there was no own ToC, **`app.decide_sidebar()`** lays the
   document out at full width; if it is longer than 2 pages, it builds a ToC from
   the headings and shows the sidebar. This happens once per file.

---

## 7. Following a link click to another file

1. `on_mouse()` → the click is inside `page_rect` → **`click_page()`** turns the
   screen position into (line, column).
2. **`follow_link_at()`** (`app/links.rs`) finds the link region on that line.
3. **`follow("other.md#setup")`**: it's a local Markdown file → remember where we
   are (history) → **`load()`** the new file → `pending_jump = Anchor("setup")`.
4. Next draw: new layout, then **`apply_pending_jump()`** scrolls to `#setup`.
5. `Backspace` → **`go_back()`** loads the old file and returns to the old line.

## 8. Pictures

1. `load()` → **`find_image_files()`** reads each local image's pixel size.
2. Layout (**`render::image()`**) reserves blank rows for it and records a `Placement`.
3. After each frame, **`draw_images()`** → `images::visible_parts()` → the
   **`ImageDrawer`** sends iTerm2 the picture (cropped if partly off screen) and
   blanks cells where pictures used to be.

## 9. Where to change common things

| I want to… | Look at |
|---|---|
| Change a colour | `src/theme.rs` → `dark()` |
| Add or change a key | `src/app.rs` → `on_key()` (or `on_sidebar_key()`), then list it in `src/ui/help.rs` |
| Change how a block looks (headings, quotes, code…) | `src/render/mod.rs`, the function with that block's name |
| Change word wrapping | `src/render/wrap.rs` → `wrap()` |
| Change the status bar | `src/ui/statusbar.rs` |
| Change the sidebar width or look | `src/ui/sidebar.rs` |
| Change how a file's own ToC is detected | `src/toc.rs` → `TOC_TITLES`, `find_titled_toc`, `find_anchor_list` |
| Add a `:` command | `src/app/keys.rs` → `run_command()` |
| Change what a link does | `src/app/links.rs` → `follow()` |
| Change fonts or the profiles | `src/fonts.rs` |
| Add a setting | `src/config.rs` (read in `apply_text`, written in `to_text`) |

## 10. Checking your changes

```fish
cargo build                 # compile
cargo test                  # run all tests
cargo clippy --all-targets  # lint
cargo fmt                   # format (rules in rustfmt.toml)
cargo run -- samples/features.md

# See the renderer's output as plain text (no colours):
cargo test dump_sample -- --ignored --nocapture

# Make the README screenshots again (after UI changes):
cargo test write_screenshots -- --ignored

# Speed on a big document:
cargo test --release timing_large_document -- --ignored --nocapture
```

The code follows the readability rules in [plan/READABILITY.md](plan/READABILITY.md).
