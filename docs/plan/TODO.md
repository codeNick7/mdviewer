# md-viewer — TODO / Progress

Legend: [ ] todo · [~] in progress · [x] done
Each phase ends with validation: `cargo build`, `cargo clippy`, `cargo test`, then manual test by user in iTerm2.

## Phase 0 — Setup
- [x] Confirm open questions in PLAN.md §9–11
- [x] User installs Rust toolchain (rustup) — 1.100.1
- [x] `cargo init`, add deps, git init, .gitignore
- [~] Sample markdown fixtures in `samples/` (basic.md done; images later) (headings, lists, tables, code, images, links)

## Phase 1 — Skeleton  (DONE — user tested OK 2026-12-08, committed)
- [x] Open file from CLI arg, errors for missing/unreadable file
- [x] Alternate screen, raw mode, mouse capture; restore on quit + panic hook
- [x] Plain text scrolling (arrows, wheel) + basic paging keys
- [x] Status bar (path, size KB/MB, line x/y, page x/y, version, copyright)

## Phase 2 — Markdown rendering (own renderer)  (DONE — user tested OK 2026-12-08, committed; inline code recoloured pink)
- [x] Extras: GitHub alerts, footnotes, front matter skipped, HTML blocks (dim), image placeholders, CJK/emoji widths
- [x] Document model + parser (pulldown-cmark events → blocks)
- [x] Inline styles: bold, italic, strike, inline code, links
- [x] Headings (styled per level), paragraphs, word wrap (unicode width)
- [x] Lists (nested, ordered, task lists), block quotes, horizontal rules
- [x] Code blocks (boxed) — highlighting comes in Phase 8
- [x] Tables (column sizing, wrapping, box drawing)
- [x] Unit tests for layout/wrapping

## Phase 3 — ToC sidebar  (DONE — user tested OK 2026-12-08, committed)
- [x] Build heading tree + anchors/slugs
- [x] Sidebar render, current section highlight
- [x] Click → jump; Tab focus + keyboard nav
- [x] Toggle (t) / move left↔right (T); auto-hide when no headings

## Readability rewrite — DONE 2026-12-08 (see READABILITY.md)

## Phase 4 — Paging & navigation  (DONE — user tested OK 2026-12-08, committed)
- [x] Page view: Space/PgDn/b/PgUp snapping, page counter
- [x] Vim keys, half page, g/G, ]/[ headings
- [x] Hotkeys popup (h / ?), Esc closes

## Phase 5 — Search  (built 2026-12-08, tests OK; committed)
- [x] `/` prompt, case-smart search, highlight all matches
- [x] n / N, match count in status bar
- [x] `:` command line (`:42` go to line)

## Phase 6 — Links & history  (built 2026-12-08, tests OK; committed)
- [x] Link hit-map, click; `.`/`,` select + Enter to follow
- [x] Anchors, relative .md files, back/forward history (Backspace/H, L, Alt-←/→)
- [x] External links → `open`; OSC 8 dropped (mouse capture makes it unusable, see PLAN §12)
- [x] app.rs split into app/ (mod, navigation, keys, mouse, find, links, tests)

## Phase 7 — Images (iTerm2)  (built 2026-12-08, tests OK; needs real iTerm2 check, committed)
- [x] Read image size, reserve rows (real cell pixel size, max 2/3 screen)
- [x] OSC 1337 inline output after frame draw (original file when fully visible)
- [x] Crop partially visible images; erase old image cells instead of full clear (no flicker)
- [x] Remote images → placeholder; images hidden while hotkeys popup is open

## Phase 8 — Themes & code highlighting  (built 2026-12-08, tests OK, committed)
- [x] syntect highlighting for code blocks (language aliases: sh, js, ts, py, rs, yml…)
- [x] Dark / light themes, `:theme dark|light`, saved in config

## Phase 9 — Live reload & editor  (built 2026-12-08, tests OK, committed)
- [x] Poll file modified time every 500 ms, reload keeping position (no extra library)
- [x] `e` → $VISUAL/$EDITOR/vi, original font while editing, reload after

## Phase 10 — Custom font (iTerm2 profile) + config  (built 2026-12-08, tests OK; needs real iTerm2 check, committed)
- [x] Fonts bundled (OFL): JetBrains Mono, IBM Plex Mono (4 styles each) + licences in assets/fonts
- [x] `mdviewer --install`: copy missing fonts to ~/Library/Fonts, write dynamic profiles
      (parent = user's current profile, only the font changes)
- [x] Switch on launch, restore on quit / crash / while editing; `--no-font`, `--font <name>`
- [x] Config file ~/.config/mdviewer/config.toml (font, size, theme, sidebar side), own reader/writer
- [x] `F` cycle font, `+`/`-` size (rewrite profiles, re-select after 600 ms); saved to config
- [x] Terminal size re-measured automatically (iTerm2 sends a resize after a font change)
- [x] VERIFIED by user in iTerm2 (2026-12-08): font switch and size change work with hotkeys

## Phase 11 — Polish  (done 2026-12-08, committed)
- [x] Hotkeys popup: two columns when the screen is too short
- [x] Whole-screen draw tests at 6 sizes × 3 samples × popup/light theme (ratatui TestBackend)
- [x] Large-file check: 2.1 MB / 118k lines → parse 31 ms, layout 117 ms, search 53 ms (release)
- [x] README with install + keys
- [x] `cargo build --release` (7.2 MB binary incl. fonts), `cargo install --path .`
- [x] CODE-GUIDE updated for all new files and flows

## Release prep (2026-12-08)
- [x] User tested: fonts, font size, search
- [x] MIT licence (LICENSE; fonts stay OFL), Cargo.toml metadata
- [x] Remote: git@github.com:codeNick7/mdviewer.git, branch renamed to `main`
- [x] README screenshots generated by the app's own renderer (src/screenshots.rs → docs/screenshots/*.svg)
- [x] Fixed: hotkeys popup two-column mode cut off the right column (each column sized separately)
- [x] Phases 4–11 committed as one commit (user's choice)

## Fix: README screenshots not shown in mdviewer (2026-12-08, not committed)
- [x] Cause (verified by test): screenshots were SVG; the `image` library can't read SVG → placeholder
- [x] Screenshots now PNG at 2× (SVG drawn to a temp file, converted with macOS `sips`)
- [x] Tests: SVG unreadable (documents the limit), README's 5 PNG screenshots found as pictures
- [x] User checks README.md in mdviewer, then commit
- [x] iTerm2 3.7 asks "Allow Terminal-Initiated Display?" for every picture sent (its security
      check; can't be bypassed). Fix: send the file name (`name=`) so the dialog names the picture;
      README tells users to tick "Remember my choice". User confirmed that stops the prompt.

## Still to test by the user
- [ ] Images in iTerm2 (scrolling, cropping, no ghost images)
- [ ] Light theme in a real iTerm2 window
- [ ] Links to other files + back/forward, `e` editor, live reload

## Phase 2 (future) — Editing
- [ ] Design TBD
