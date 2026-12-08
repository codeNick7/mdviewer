# md-viewer — Terminal Markdown Viewer (Plan)

Status: DRAFT — awaiting user confirmation of open questions (see bottom)
Created: 2026-12-08

## 1. Goal

A full-screen, keyboard + mouse driven Markdown viewer for the terminal, targeting
**iTerm2 on macOS only** (v1). Viewer only in Phase 1; editing is Phase 2.

## 2. Decisions so far

| Topic | Decision |
|---|---|
| Platform | macOS + iTerm2 only (use iTerm2-specific escape codes freely) |
| Language | **Rust** (proposed — pending confirmation) |
| Philosophy | Own the core: our own Markdown → screen renderer, layout, ToC, search, history. Borrow only low-level plumbing. |
| Editing | Phase 2. Phase 1 has `e` → open in `$EDITOR`, reload on return |
| Extras (v1) | Search, vim keys + help overlay, live reload, link following + back/forward history, themes, code highlighting |
| Custom font | iTerm2 profile switch on launch, restore on quit (see §6) |

## 3. Dependencies (plumbing only)

| Crate | Why | Could we write it ourselves? |
|---|---|---|
| `crossterm` | raw mode, alternate screen, key + mouse events | No — OS/tty level, not worth it |
| `ratatui` | double-buffered screen drawing + layout rects (widgets are thin; we write our own) | Possible, but large; use it |
| `pulldown-cmark` | Markdown → event stream (parser only, **no rendering**) | Possible, but CommonMark spec is huge |
| `syntect` | code block syntax highlighting | No — grammar engine |
| `notify` | file-change watching (live reload) | Could poll mtime instead |
| `image` | decode/crop images that are partially scrolled off screen | Needed for cropping |
| `base64`, `unicode-width` | iTerm2 image payloads, correct CJK/emoji column widths | trivial helpers |

Everything else — rendering, wrapping, tables, ToC, paging, search, link map, history,
status bar, themes — is our code.

## 4. Architecture

```
src/
  main.rs          args, startup/teardown, panic hook (always restore terminal + profile)
  app.rs           App state + main event loop
  doc/
    model.rs       Document = Vec<Block> (Heading, Para, List, Quote, Code, Table, Image, Rule)
    parse.rs       pulldown-cmark events → Document (+ heading slugs/anchors)
  render/
    layout.rs      Document + width → Vec<RenderedLine> (styled spans, wrapping)
    table.rs       table column sizing / box drawing
    code.rs        syntect highlighting → spans
    image.rs       image placeholders (reserve N rows), iTerm2 OSC 1337 output, cropping
  nav/
    toc.rs         heading tree, current-section tracking
    links.rs       link hit-map (screen cell → target), anchors, relative .md files
    history.rs     back/forward stack (file + scroll position)
    search.rs      matches over rendered lines, n/N
  ui/
    content.rs     main page view
    sidebar.rs     ToC panel (left/right, toggle, focus, click)
    statusbar.rs   lines, pages, path, size, version, copyright
    prompt.rs      `/` search + `:` command line
    help.rs        `?` overlay
    theme.rs       dark / light themes
  term/
    iterm.rs       profile switch, inline images, OSC 8 hyperlinks
    watch.rs       file watcher
```

Key idea: **render once per (document, width)** into a flat list of lines. Scrolling,
paging, search, ToC jumps and link clicks all become simple index math on that list.
Re-render only on resize, theme change or file reload.

## 5. Behaviour spec

### Screen
```
┌ ToC ─────────┬──────────────── content ───────────────────────┐
│ ▸ Intro      │ # Intro                                        │
│   Install    │ text text text ...                             │
│   Usage      │                                                │
│     Keys     │   [image]                                      │
└──────────────┴────────────────────────────────────────────────┘
 ~/docs/README.md │ 12.4 KB │ Ln 120/842 │ Pg 3/21 │ mdviewer v0.1.0 │ © 2026 codeNick7
```
- Full screen via alternate screen buffer — original terminal content restored on quit.
- Sidebar: ToC built from document headings; default left, `t` toggles visibility,
  `T` moves left/right. Hidden automatically if no headings. Current section highlighted.
- Status bar: path (shortened with `~`), size (`< 1 MB` → KB, else MB), current line /
  total lines, page / total pages, app version, copyright.

### Paging vs free scroll
- "Page" = content height in rows. Default opens at page 1.
- `Space`/`PgDn`/`f` → next page, `b`/`PgUp` → previous page (snap to page boundaries).
- Arrows / `j` `k` / mouse wheel → free scroll by line(s).

### Keys (v1)
| Key | Action |
|---|---|
| `↑ ↓` `j k` / wheel | scroll line |
| `Space PgDn` / `b PgUp` | page down / up |
| `Ctrl-d` / `Ctrl-u` | half page |
| `g` `Home` / `G` `End` | top / bottom |
| `]` / `[` | next / previous heading |
| `t` / `T` | toggle sidebar / move sidebar left↔right |
| `Tab` | focus sidebar ↔ content (sidebar: ↑↓ + Enter jumps) |
| `/` `n` `N` | search, next, previous (highlighted) |
| `Enter` on link / click | follow link |
| `Alt-←` / `Alt-→` (also `H` / `L`) | history back / forward |
| `o` | open external link in browser (`open`) |
| `e` | open file in `$EDITOR`, reload after |
| `:` | command line (`:theme light`, `:42` goto line) |
| `h` / `?` | hotkeys popup (`Esc` closes) |
| `F` | cycle font (JetBrains Mono → IBM Plex Mono → Monaco) |
| `+` / `-` | font size up / down |
| `q` / `Ctrl-c` | quit |

### Links
- `#anchor` → jump in same file. `other.md` / `other.md#sec` → open file, push history.
- `http(s)://` → open in browser (macOS `open`) after a click/Enter; also emitted as OSC 8
  hyperlinks so iTerm2's Cmd-click works.

### Images
- iTerm2 inline image protocol (`OSC 1337;File=...`). Rows reserved in layout from image
  aspect ratio. Partially visible images are cropped with `image` crate before sending.
- Local paths relative to the markdown file. Remote URLs: placeholder `[image: alt]` in v1.

## 6. Custom font (iTerm2)

- Fonts bundled with the app (OFL-licensed JetBrains Mono, IBM Plex Mono; Monaco is
  system). `mdviewer --install` checks for each font and copies missing ones to
  `~/Library/Fonts`, and writes one iTerm2 Dynamic Profile per font
  (`mdviewer-jetbrains`, `mdviewer-plex`, `mdviewer-monaco`) to
  `~/Library/Application Support/iTerm2/DynamicProfiles/`.
- Font chosen via `--font jetbrains|plex|monaco`, saved in the config file. Default
  JetBrains Mono, 14pt, size configurable.
- On launch: remember `$ITERM_PROFILE`, send `ESC ] 1337 ; SetProfile=mdviewer-<font> BEL`.
- On quit (and in panic hook / SIGTERM): send `SetProfile=<original>`.
- If not iTerm2 or profile missing → skip silently.
- Flag `--no-font` to disable.

## 7. Phase 2 (later)
Editing mode (in-app), maybe split edit/preview.

## 8. Risks / notes
- Images + scrolling: inline images must be redrawn after every frame; may flicker — will
  measure and optimise (only re-send when position changes).
- Profile switch changes the cell size → we must re-read terminal size after switching.

## 9. Answered (2026-12-08)
1. Language: **Rust** (rustc/cargo 1.100.1 installed).
2. Command name: **`mdviewer`** (replaces `mdv` everywhere in this plan).
3. Copyright: **`© <year> codeNick7`** (year = current year).
4. Fonts — user can choose one of three; default **JetBrains Mono**, alternatives
   **IBM Plex Mono** and **Monaco**. One iTerm2 dynamic profile per font.
   Machine check: Monaco installed; JetBrains Mono + IBM Plex Mono NOT installed.
5. ToC / sidebar rule:
   - File has its own ToC → sidebar shows **that** ToC.
   - No own ToC and document > 2 pages → sidebar shows ToC generated from headings.
   - Otherwise → no sidebar.

## 10. Answered round 2 (2026-12-08)
1. Fonts: **bundled in the app**; install step checks for them and installs missing ones.
2. Config file in `~/.config/mdviewer/` stores app settings (font, size, theme, sidebar
   side, ...). `--font` CLI flag too. Settings changed in-app are saved back.
3. Font size: **14** default, configurable, remembered.
4. Own-ToC detection heuristic accepted (ToC/Contents heading + link list, or a list near
   the top whose items mostly link to `#anchors`).
5. When sidebar shows the file's own ToC, that ToC is **hidden from the page view**.
   The generated ToC only ever lives in the sidebar. The viewer never modifies the file.
6. The sidebar decision (">2 pages") is made **once when the file opens**.
7. Small files: sidebar stays hidden (`t` does nothing).

## 11. Answered round 3 (2026-12-08)
- Config format: **TOML** at `~/.config/mdviewer/config.toml` (user is fine with any format).
- Hotkeys (saved to config):
  - `F` → cycle font JetBrains Mono → IBM Plex Mono → Monaco
  - `+` / `=` → font size up, `-` → font size down
  - `h` (and `?`) → small modal popup listing all hotkeys; `Esc` dismisses it
- Font size change implementation: iTerm2 has no escape code to set the size directly.
  Plan: rewrite our iTerm2 Dynamic Profile JSON with the new size (iTerm2 watches that
  folder and reloads), then re-apply `SetProfile`. Needs verification in Phase 10.
