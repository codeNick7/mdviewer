# Rust cheat sheet (for reading this project)

Only what you need to read mdviewer's code, with examples taken from it.
If you know TypeScript, the **TS** notes show the nearest equivalent.

---

## Variables

```rust
let width = 40;            // can't be changed later
let mut scroll = 0;        // `mut` = can be changed
scroll += 1;
let size: f64 = 1024.0;    // with an explicit type (TS: `const size: number`)
```

Number types you'll see: `usize` (counts and indexes, never negative),
`isize` (may be negative), `u16` (screen columns/rows), `u8`, `u64`, `f64` (decimals).
`x as usize` converts between them.

## Functions

```rust
fn format_size(bytes: u64) -> String {   // takes a u64, returns a String
    ...
    format!("{:.1} KB", size / kilobyte)   // last line without `;` is the return value
}
```

## Structs (data) and `impl` (its functions)

```rust
pub struct RLine {            // TS: class/interface with fields
    pub spans: Vec<Span>,     // `pub` = visible to other files
    width: usize,             // private to this file
}

impl RLine {
    pub fn new() -> Self { ... }             // like a static method:  RLine::new()
    pub fn width(&self) -> usize { ... }     // reads the line:        line.width()
    pub fn push(&mut self, text: &str) { }   // changes the line:      line.push("hi")
}
```

`Self` means "this type" (here `RLine`).

## Enums: "one of these"

Rust enums can carry data in each variant (TS: a union type with a `kind` tag):

```rust
pub enum Block {
    Paragraph(Vec<Inline>),
    Heading { level: u8, inlines: Vec<Inline>, anchor: String },
    Rule,
}
```

## `match`: look at which variant it is

`match` is like `switch`, but the compiler checks that every case is handled.

```rust
match block {
    Block::Paragraph(runs) => { ... }                 // `runs` = the data inside
    Block::Heading { level, inlines, .. } => { ... }  // `..` = ignore other fields
    Block::Rule => { ... }
    _ => {}                                           // `_` = anything else
}
```

`=>` separates a case from its code (it is not a TS arrow function).
`matches!(x, Pattern)` is a yes/no check: `matches!(block, Block::List { .. })`.

## `Option`: maybe a value (instead of null)

```rust
let toc: Option<Toc>;      // either Some(toc) or None (TS: Toc | null)

match &app.sidebar.toc {
    Some(toc) => toc.entries.len(),
    None => 0,
}

if let Some(toc) = &app.sidebar.toc {   // short form when only Some matters
    ...
}
```

`.is_some()` / `.is_none()` check it. `.unwrap()` takes the value and **crashes on
None**; we only use it where a comment explains why it can't be None.
`.unwrap_or(0)` gives 0 instead of crashing.

## `Result` and `?`: errors

```rust
fn open(path: &Path) -> Result<App> {        // either Ok(app) or Err(error)
    let bytes = fs::read(path)?;             // `?`: if this failed, return the error now
    ...
    Ok(App { ... })
}
```

`bail!("message")` returns an error with that message.

## References: `&` and `&mut`

Rust passes big values by **borrowing** them instead of copying:

| Write | Meaning |
|---|---|
| `&doc` | "look at `doc`, don't change it" (many at once allowed) |
| `&mut app` | "you may change `app`" (only one at a time, and no `&` at the same time) |
| `doc` | "take `doc`; it's yours now", and the caller can't use it any more |

That "one `&mut` **or** many `&`" rule is the *borrow checker*. It's why
`ui/sidebar.rs` first updates the sidebar's scroll position and only then draws it.

## Strings

- `String`: owned, growable text (`String::new()`, `.push_str("…")`, `format!(…)`).
- `&str`: a borrowed view of text, e.g. a function parameter `fn slugify(title: &str)`.
- `.to_string()` turns a `&str` into a `String`.
- `.width()` (from unicode-width) gives **screen columns**; `.len()` gives **bytes**.

## Collections

```rust
let mut lines: Vec<RLine> = Vec::new();   // growable list (TS: RLine[])
lines.push(line);
lines.len();
lines[0];                                 // crashes if out of range
lines.get(5)                              // Option: Some(&line) or None
for line in &lines { ... }                // loop without taking the list
for (index, line) in lines.iter().enumerate() { ... }   // with index
for i in 0..10 { ... }                    // 0, 1, …, 9
```

`HashMap<K, V>` is a dictionary (TS: `Map<K, V>`).

## Closures (inline functions)

`|x| x + 1` is a small inline function (TS: `(x) => x + 1`). We avoid them except
where a library needs one, for example:

```rust
terminal.draw(|frame| ui::draw(frame, self))?;   // "here's how to draw a frame"
```

## Modules and `use`

- Every file is a module; `main.rs` lists them: `mod app; mod doc; …`
- A folder with `mod.rs` is a module made of several files (`render/`, `ui/`).
- `use crate::doc::Block;` imports a name. `crate` = this project.
- `super::` = the parent module (used in tests: `use super::*;`).

## Attributes: `#[...]`

| Attribute | Meaning |
|---|---|
| `#[derive(Debug, Clone, PartialEq)]` | Have the compiler write printing, copying, and `==` for this type |
| `#[test]` | This function is a test (`cargo test` runs it) |
| `#[cfg(test)]` | Only compile this when testing |
| `#[allow(dead_code)]` | Don't warn that this isn't used yet |

## Handy methods you'll see

| Method | Does |
|---|---|
| `a.min(b)` / `a.max(b)` | smaller / larger of two |
| `x.clamp(lo, hi)` | keep x between lo and hi |
| `a.saturating_sub(b)` | a − b, but stops at 0 instead of going negative |
| `a.div_ceil(b)` | divide and round up |
| `std::mem::take(&mut x)` | move x out, leave an empty value behind |
| `opt.take()` | move the value out of an Option, leave None |
