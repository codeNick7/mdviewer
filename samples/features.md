---
title: front matter is hidden
---

# Feature tour

## Alerts

> [!NOTE]
> Useful information that users should know.

> [!WARNING]
> Urgent info that needs immediate attention.

> A normal quote with **bold** and a [link](https://example.com).
>
> > A nested quote.

## Inline mix

Text with **bold *and nested italic***, `code with spaces`, ~~old~~ new, a very-long-hyphenated-word, and a URL https://www.rust-lang.org/learn/get-started that wraps.
Line one with a hard break  
line two after the break.

Footnote reference here[^1].

## Loose list with paragraphs

1. First item paragraph.

   Second paragraph of the first item.

2. Second item with code:

   ```sh
   cargo run -- samples/features.md
   ```

10. Item ten (number alignment check)

## Wide table

| Column | Left | Center | Right | Description |
|--------|:-----|:------:|------:|-------------|
| a | left | mid | 1 | A long description that will need wrapping when the terminal is narrow |
| bb | l | m | 22 | Short |
| ccc | `code` | **bold** | 333 | [link](#alerts) |

## Image

![mdviewer logo](./images/logo.png)

A remote image stays a placeholder:

![remote](https://example.com/picture.png)

## Html

<details>
<summary>Click</summary>
Hidden content
</details>

## Unicode

日本語のテキストも正しく折り返されるべきです。日本語のテキストも正しく折り返されるべきです。Emoji 🎉 and arrows → ← ↑ ↓.

[^1]: The footnote text lives at the bottom.
