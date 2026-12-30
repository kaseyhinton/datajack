# DataJack

A personal research assistant that runs in the terminal. Type any topic and it searches the web,
then explains it at your level, from a child's to an expert's. Go deeper, test what you remember,
play review games, follow a worked example, or get the main ideas of a book. Ask follow-up questions, write notes, and
pick any topic or book up again later.

## Start it

```
git clone https://github.com/kaseyhinton/datajack
cd datajack
cargo install --path .
```

This takes a few minutes. Then `datajack`, or just `dj`, starts it from any folder. To update it,
run `git pull` and the last command again. To try it without installing, use `cargo run --release`.

## What you need

- [Rust](https://rustup.rs) 1.89 or newer, to build it.
- [Claude Code](https://claude.com/product/claude-code), signed in with your own Claude plan. If it
  is missing or signed out, DataJack shows the steps.
- An internet connection.
- A modern terminal, such as Windows Terminal, about 100 columns by 36 rows. Smaller works too.

Everything DataJack asks Claude counts towards your Claude plan's limits. A whole book uses much
more than a topic does. For a classic you can choose a quick summary instead. It is written from what
Claude remembers, so it is fast, but it is not checked against the book.

## Who is learning?

| Level | For |
| --- | --- |
| 1 Elementary | Children, about 8 to 11 years old |
| 2 Moderate | High school students, and anyone new to a topic |
| 3 Advanced | College, from an associate to a bachelor's degree |
| 4 Professional | Graduate school, from a master's degree to a PhD |
| 5 Elite | People who work in the field |

Choose one on the first screen or in Settings. It counts for topics, follow-up questions, books and games.
"Go deeper" and "Simpler version" move the open topic one level.

Elementary asks Claude for words and details that suit a child. It is not a filter or a lock: a child can
still type any topic, change the level, or open the web pages an answer came from.

## Keys

| Key | Does |
| --- | --- |
| Esc, or Up at the top of a page | Go to the menu: Learn, Books, Saved, Settings |
| Left, Right in the menu | Switch screens. Enter, Down or Esc goes into the page |
| Click | Opens a screen from the menu, presses a button, or folds a section |
| c | Fold the section you are in, or open it. If you scrolled away from it, the one in sight |
| m | Make a short summary of what is open, for a quick review later. Press it again for everything |
| 1 to 5 | On an empty first screen and in Settings: choose a level. On a short summary: play a review game |
| l | On a short summary: switch the games between the short summary and the full lesson |
| Delete, twice | On Saved: removes a topic or book |
| k | Ask a follow-up question about what is open |
| o | Write notes on it. Esc leaves the box |
| Tab, Enter | Move to the next thing, and choose it |
| The letter in `[brackets]` | Presses that button, when you are not typing |
| Left, Right | The step before, and the next one |
| Page Up, Page Down, mouse wheel | Scroll |
| Drag with the mouse | Marks text and copies it. Only the words, never the edges or the background |
| Esc | Stop, go back, or go to the menu. From a saved topic or book, back to the saved list |
| Ctrl+Q | Quit |

## Review games

Learn something, make a short summary of it, and come back another day. Saved shows what is due for review. The main
points start hidden then, so you can try to remember them before you read them.

- **Dead Sector Recovery:** NULL damaged key words in your file. Type them back in. Each file you
  restore comes back more damaged: first only the middle of words, then all but the first letter, then
  whole words, with joining words such as "because".
- **Blackout:** the power is out. Write down everything you remember. It is compared with every main
  point.
- **Firewall:** state a claim and defend it against three attacks. NULL gives in when you are right, and
  what is left of your claim goes into your notes.
- **Uplink:** explain it to Pip, who is new. Pip asks three questions about whatever is not clear yet, and
  what Pip learnt from you goes into your notes.
- **Trojan:** NULL planted lies in your file. Say which lines are false, and put them right.

Dead Sector Recovery and Trojan are prepared along with the short summary. They start at once, and need no Claude and
no internet. Claude plays the other three with you.

Hank, who runs the Archive, sends your orders before each game. The story moves on with every game you
finish, whatever the topic. Enter shows a message at once.

The games ask about the short summary only. Press `l` to play on the full lesson instead, for more depth.

A score of 60% or more makes the wait longer: 1 day, then 3, 7, 21 and 60. A lower one starts again.

## Colours and models

- DataJack uses your terminal's own background and colours. `DATAJACK_COLORS=full` brings its own
  instead. `256`, `16` and `none` also work.
- Sonnet writes unless you choose another model in Settings. Fable may need usage credits on top of
  your plan. `DATAJACK_MODEL` goes before the choice on the screen.
- "More settings" also has a box for the most words in an answer. Leave it empty to let the level decide.
- While DataJack runs, it handles the mouse itself. To mark text the terminal's own way, hold Shift
  while you drag.

## What it keeps, and what it sends

- It keeps your choices, a copy of the Project Gutenberg catalog, and your sessions on this
  computer: in `%LOCALAPPDATA%\DataJack` on Windows, or your usual data folder elsewhere. A session
  is a topic or a book summary with your notes, follow-up questions and game scores, one file each in
  `sessions`. Answers to quick questions, worked examples and the text of books are not saved.
- Topics, your questions and answers, what you type in Blackout, Firewall and Uplink,
  and the text of books you ask about go to Claude. Your notes never do. Book searches happen on your computer. Only the chosen book is fetched from Project Gutenberg.

## Working on it

- `cargo test` runs every test. They use a stand-in for Claude, so they cost nothing.
- `cargo run --example trial` lists live trials that use the real Claude.
- `cargo run --example look` runs the app in a hidden terminal and takes pictures of it.
- [docs/progress.md](docs/progress.md) says what is done and what could not be checked,
  [docs/decisions.md](docs/decisions.md) says why things are the way they are,
  [docs/style-guide.md](docs/style-guide.md) covers the look, and
  [docs/teaching-methods.md](docs/teaching-methods.md) the research behind the teaching.
