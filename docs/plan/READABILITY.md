# Readability rewrite (decided 2026-12-08)

User finds compact Rust hard to read ("mix of declarative and TypeScript-like syntax").
Decision: **Option A** — stay with Rust, rewrite all code in a plain style, add guides.
Behaviour must not change: all existing tests must still pass (they are the safety net).

## Style rules (apply to all current and future code)

1. Plain `for` loops and `if` instead of iterator chains (`.iter().map().filter().collect()`).
   Allowed: trivial one-step calls like `.len()`, `.is_empty()`, `.push()`, `.join()`.
2. Use `match` / `if let` instead of `let ... else` and `if let ... && let ...` chains.
3. Named helper functions instead of closures (`|x| ...`) wherever possible.
4. One job per function; short functions with descriptive names.
5. Every file starts with a comment: what this file is for, and how it fits in.
6. Comments explain *why*, not just *what*. Rust-specific tricks get a one-line note.
7. Explicit types on `let` when the type is not obvious from the right-hand side.
8. Clippy lints that push back toward the compact style (e.g. `needless_range_loop`)
   are allowed crate-wide, with a comment explaining why.

## Guides
- `docs/CODE-GUIDE.md`: map of the files; how a key press / mouse click / resize flows
  through the code to the screen; where to change common things.
- `docs/RUST-CHEATSHEET.md`: one page — `let`/`mut`, `&`/`&mut`, `Option`, `Result`
  and `?`, `match`, `if let`, `struct`/`impl`/`enum`, `Vec`, `String` vs `&str`, modules.

## Progress
- [x] util.rs, main.rs, theme.rs
- [x] doc.rs (parser)
- [x] render/line.rs, render/wrap.rs, render/table.rs, render/mod.rs
- [x] toc.rs
- [x] app.rs
- [x] ui/mod.rs, ui/statusbar.rs, ui/sidebar.rs
- [x] All tests pass (23), clippy clean; rendered output of samples/features.md byte-identical to the Phase 2 commit
- [x] CODE-GUIDE.md, RUST-CHEATSHEET.md
- [x] User review → then user tests Phase 3 sidebar → commit

Also added: `rustfmt.toml` (max_width 120, fewer forced line breaks).
