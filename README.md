# DataJack

A personal research assistant that runs in the terminal. Type any topic and it searches the web,
then explains it in short, plain words. Go deeper through five levels, test what you remember,
follow a worked example, or get the main ideas of a book.

## Start it

```
cargo run --release
```

The first start takes a few minutes while it builds. After that you can also run
`target/release/datajack` directly.

## What you need

- [Rust](https://rustup.rs) 1.89 or newer, to build it.
- [Claude Code](https://claude.com/product/claude-code), signed in with your own Claude plan. If it
  is missing or signed out, DataJack shows the steps.
- An internet connection.
- A modern terminal, such as Windows Terminal, about 100 columns by 36 rows. Smaller works too.

Everything DataJack asks Claude counts towards your Claude plan's limits. A whole book uses much
more than a topic does. For a classic you can choose a quick summary instead. It is written from what
Claude remembers, so it is fast, but it is not checked against the book.

## Keys

| Key | Does |
| --- | --- |
| F1, F2, F3 | Learn, Books, My level |
| F4 | Animation: full, less or off |
| Tab, Enter | Move to the next thing, and choose it |
| The letter in `[brackets]` | Presses that button, when you are not typing |
| Left, Right | The step before, and the next one |
| Page Up, Page Down | Scroll |
| Esc | Stop, or go back |
| Ctrl+Q | Quit |

## What it keeps, and what it sends

- It keeps your level, your animation choice and a copy of the Project Gutenberg catalog on this
  computer: in `%LOCALAPPDATA%\DataJack` on Windows, or your usual data folder elsewhere. Topics,
  answers and summaries are not saved.
- Topics, your answers to questions, and the text of books you ask about go to Claude. Book
  searches happen on your computer. Only the chosen book is fetched from Project Gutenberg.

## Working on it

- `cargo test` runs every test. They use a stand-in for Claude, so they cost nothing.
- `cargo run --example trial` lists live trials that use the real Claude.
- `cargo run --example look` runs the app in a hidden terminal and takes pictures of it.
- [docs/progress.md](docs/progress.md) says what is done and what could not be checked,
  [docs/decisions.md](docs/decisions.md) says why things are the way they are,
  [docs/style-guide.md](docs/style-guide.md) covers the look, and
  [docs/teaching-methods.md](docs/teaching-methods.md) the research behind the teaching.
