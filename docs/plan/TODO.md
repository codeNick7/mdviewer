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

## Phase 4 — Paging & navigation
- [ ] Page view: Space/PgDn/b/PgUp snapping, page counter
- [ ] Vim keys, half page, g/G, ]/[ headings
- [ ] Hotkeys popup (h / ?), Esc closes

## Phase 5 — Search
- [ ] `/` prompt, case-smart search, highlight all matches
- [ ] n / N, match count in status bar

## Phase 6 — Links & history
- [ ] Link hit-map, click + Enter to follow
- [ ] Anchors, relative .md files, back/forward history (Alt-←/→, H/L)
- [ ] External links → `open`; OSC 8 hyperlinks

## Phase 7 — Images (iTerm2)
- [ ] Read image size, reserve rows
- [ ] OSC 1337 inline output after frame draw
- [ ] Crop partially visible images; avoid flicker

## Phase 8 — Themes & code highlighting
- [ ] syntect highlighting for code blocks
- [ ] Dark / light themes, `:theme` command

## Phase 9 — Live reload & editor
- [ ] File watcher, reload keeping scroll position
- [ ] `e` → $EDITOR, restore screen, reload

## Phase 10 — Custom font (iTerm2 profile)
- [ ] Dynamic profile JSON + `--install-profile`
- [ ] Switch on launch, restore on quit/panic/signal; `--no-font`
- [ ] Config file ~/.config/mdviewer/config.toml (font, size, theme, sidebar side)
- [ ] `F` cycle font, `+`/`-` size via dynamic profile rewrite; persist to config
- [ ] Re-measure terminal size after switch

## Phase 11 — Polish
- [ ] Large-file performance check
- [ ] README with keys
- [ ] `cargo build --release`, install instructions

## Phase 2 (future) — Editing
- [ ] Design TBD
