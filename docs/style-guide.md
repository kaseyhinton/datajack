# DataJack style guide

The look is a **brain archive**: a dark room where the learner jacks in, and thoughts glow. Every
screen follows this page. The code for it lives in `src/ui/theme.rs` (colours) and `src/ui/doc.rs`
(shapes), so a screen never picks its own colour or draws its own box.

## Colours

| Name | Shade | Used for |
| --- | --- | --- |
| Background | `#0A0E16` | The page |
| Panel | `#101826` | Behind cards, and the bars at the top and bottom |
| Chip | `#1D223C` | Behind buttons |
| Text | `#DCE6EE` | Anything to read |
| Dim | `#8A9BAD` | Labels, hints and side notes |
| Line | `#566A84` | Quiet edges. Never for words |
| Faint | `#263347` | Sleeping cells in the margins. Decoration only |
| Cyan | `#22E6FF` | Titles, headings, and the one thing Enter will press |
| Violet | `#B794FF` | Things to press, and keys |
| Green | `#4BF59B` | Right, done, and progress |
| Amber | `#FFC24B` | Take care: missed ideas, answers not researched |
| Red | `#FF7A85` | Something went wrong |

### The five levels

| Level | Colour | Edge of the text |
| --- | --- | --- |
| 1 Plain words | Green | `▏` |
| 2 High school | Cyan | `▎` |
| 3 Early college | Blue `#6CA8FF` | `▍` |
| 4 Late college | Violet | `▌` |
| 5 Professional | Pink `#FF7AD9` | `▊` |

The level's colour is on the topic's name, the bar of squares, the edge of the text, and the lines
at the top and bottom of the window. The edge also grows heavier, so depth shows without colour.

## Shapes

- **Titles** start with `▓▒░`. The names of topics and books are in capitals. Everything else is
  in ordinary sentence case.
- **Cards** have a heavy edge and carry their title in it: `┏━┫ The problem ┣━━┓`. The edge's
  colour says what kind it is: violet to act on, green for good news, amber for care, red for
  trouble, Line for side information.
- **Boxes to type in** have a thin edge, and a heavy cyan one while in use.
- **Buttons** look like `[q] Try quick questions`. The letter in brackets presses it.
- **The focused thing** has a `►` and is filled with cyan. Only one thing has it at a time.
- **Progress** is a row of squares, with words: `■■□□  Question 2 of 4`.

## Reading

- Text is at most 92 columns wide, however wide the window is.
- Text, dim text and every colour used for words have a contrast of at least 5 to 1 on every
  background. Text to read has at least 12 to 1. A test checks this.
- Nothing moves behind text. Movement is over in under a second, or stays at the edges.
- Colour is never the only sign of anything. There is always a word, a mark or a shape too.

## Few colours and small windows

- With 256 colours, each shade becomes the nearest one there is.
- With 16, the terminal's own background is used, and each colour becomes its nearest basic one.
- With none, bold, reversed text, marks and words carry everything. The margins stay empty.
- Under 14 rows, the lines at the top and bottom make way for text.
- In narrow windows the app's name goes first, then the long menu names, then all but the open
  screen's name. The level always stays.
- Under 24 columns or 6 rows, the app asks for a bigger window.

`DATAJACK_COLORS` set to `full`, `256`, `16` or `none` overrides what the app works out for itself.

## Movement

| When | What | Lasts |
| --- | --- | --- |
| Starting | A cable plugs in, and signs fly together into the name | 2.6 s |
| Waiting | Cells light up in a brain, in the level's colour | As long as it takes |
| New text | Letters decode out of noise, top to bottom | 0.7 s |
| Going deeper, or simpler | The page sinks past the level's name, or rises | 0.65 s |
| Another screen | It sweeps in behind a bright, ragged edge | 0.28 s |
| A right answer | A green ring of sparks | 0.9 s |
| Always | A spark runs along the frame, and cells in the margins wake now and then | |

Any key ends a movement at once.
