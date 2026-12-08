# mdviewer

[![Version 0.1.0](https://img.shields.io/badge/version-0.1.0-blue)](Cargo.toml)
[![License: MIT](https://img.shields.io/badge/license-MIT-green)](LICENSE)
[![Rust 2024](https://img.shields.io/badge/rust-2024_edition-orange?logo=rust)](https://www.rust-lang.org)
[![Platform: macOS](https://img.shields.io/badge/platform-macOS-lightgrey?logo=apple)](#install)
[![Terminal: iTerm2](https://img.shields.io/badge/terminal-iTerm2-black?logo=iterm2)](https://iterm2.com)

A full-screen Markdown viewer for the terminal, made for **iTerm2 on macOS**.

- Formatted text: headings, lists, tasks, quotes and GitHub alerts, tables, footnotes
- Code blocks with syntax highlighting
- Pictures shown inline (iTerm2 image protocol)
- Table-of-contents sidebar (the file's own ToC, or built from headings)
- Page view with free scrolling by keyboard or mouse
- Search, clickable links between files, back/forward history
- Live reload when the file changes; `e` opens it in your editor
- Its own font (JetBrains Mono, IBM Plex Mono or Monaco) while it runs; your
  terminal font comes back when you quit
- Dark and light themes

## Screenshots

**A long document** — the table of contents is built from the headings and follows
along as you read (`▌` marks the current section):

![Overview: sidebar, alerts and inline styles](docs/screenshots/overview.png)

**Lists, code and tables** — code is syntax-highlighted, tables fit the window and
wrap long cells:

![Lists, highlighted code and a table](docs/screenshots/lists-code-tables.png)

**Search** — every match is highlighted, `n` / `N` step through them, the status
bar counts them:

![Search with highlighted matches](docs/screenshots/search.png)

**Hotkeys** — press `h` or `?` (two columns when the window is short):

![Hotkeys popup](docs/screenshots/hotkeys.png)

**Light theme** — `:theme light`, with the sidebar moved right with `T`:

![Light theme](docs/screenshots/light-theme.png)

<sub>These screenshots are drawn by the app's own renderer
(`cargo test write_screenshots -- --ignored`), so they always match the code. In
iTerm2 you also get your chosen font and pictures shown inline; here pictures
appear as their placeholder line.</sub>

## Install

Needs Rust ([rustup.rs](https://rustup.rs)).

```fish
cargo install --path .        # builds and copies `mdviewer` to ~/.cargo/bin
mdviewer --install            # once: installs the fonts and iTerm2 profiles
```

`--install` copies the bundled fonts to `~/Library/Fonts` (only those missing) and
writes `~/Library/Application Support/iTerm2/DynamicProfiles/mdviewer.json` with three
profiles (`mdviewer-jetbrains`, `mdviewer-plex`, `mdviewer-monaco`). They inherit
everything from your current profile and only change the font.

**Pictures and iTerm2's confirmation:** the first time a document shows a picture,
iTerm2 asks *"Allow Terminal-Initiated Display?"*. This is iTerm2's own security
check for any program that displays files. Tick **Remember my choice** and click
**Yes**, and it won't ask again. You can change this later in iTerm2 → Settings →
Advanced → *Suppress confirmation of terminal-initiated downloads*.

## Use

```fish
mdviewer README.md
mdviewer --font plex notes.md     # use and remember IBM Plex Mono
mdviewer --no-font notes.md       # keep the terminal's font this time
```

Press **h** (or **?**) inside for the hotkeys.

| Keys | Action |
|---|---|
| `↑ ↓` `j k`, mouse wheel | scroll |
| `Space` `PgDn` `f` / `b` `PgUp` | next / previous page |
| `Ctrl-d` / `Ctrl-u` | half page down / up |
| `g` `Home` / `G` `End` | top / bottom |
| `]` / `[` | next / previous heading |
| `/` then `n` / `N` | search, next / previous match (`Esc` clears) |
| click, or `.` `,` + `Enter` | follow a link |
| `Backspace` `H` / `L` | back / forward |
| `t` / `T` / `Tab` | show-hide sidebar / move it left-right / focus it |
| `F` / `+` `-` | next font / font size |
| `:42`, `:theme light` | go to line 42, switch theme |
| `e` | edit in `$EDITOR`, reload after |
| `q` | quit |

Settings (font, size, theme, sidebar side) are saved in
`~/.config/mdviewer/config.toml`.

## Develop

```fish
cargo run -- samples/features.md
cargo test
cargo clippy --all-targets
```

- [docs/CODE-GUIDE.md](docs/CODE-GUIDE.md): how the code is organised and how a key
  press travels through it
- [docs/RUST-CHEATSHEET.md](docs/RUST-CHEATSHEET.md): the Rust you need to read it
- [docs/plan/](docs/plan/): plan, decisions and progress

## Licence

MIT — © 2026 codeNick7. See [LICENSE](LICENSE).

Bundled fonts (not covered by the MIT licence): JetBrains Mono (© The JetBrains Mono Project Authors) and IBM Plex
Mono (© IBM Corp.), both under the SIL Open Font License 1.1. See
`assets/fonts/*/OFL.txt`.
