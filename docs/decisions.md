# Decisions made while building

The plan leaves room in places. These are the choices that matter, and why.

## The link to Claude (Story #2)

- **DataJack runs the `claude` program for each request** (`claude -p`, with a stream of JSON
  events). It is the supported way to use Claude Code from another program, and it uses the
  learner's own sign-in.
- **`ANTHROPIC_API_KEY` is hidden from Claude.** If one is set, Claude Code would bill that key
  instead of using the learner's plan.
- **Claude gets no access to files or commands.** Only web search and opening web pages are
  allowed, and only when a request needs research. It also runs in "safe mode", so the learner's
  own Claude Code settings, plugins and hooks do not change the answers.
- **DataJack gives up after three failed connections**, a few seconds. Claude Code alone would
  retry for minutes.
- **Models:** `sonnet` writes, `haiku` takes notes on long books. `DATAJACK_MODEL` and
  `DATAJACK_READER_MODEL` change them.

## Explanations (Story #3)

- **The app checks the word limit itself.** Claude aims for 120 to 160 words. If an answer is
  over 200, it is asked once for a shorter one. If that is still too long, it is cut at the end
  of a sentence.

## Screens (Story #4)

- **Every screen is one page of lines that wraps and scrolls**, so it fits any window. Each
  screen also lists the actions it offers right now. Tab, Enter and the letter shortcuts all
  use that list, so nothing can be pressed that is not on the screen.
- **Slow work never runs on the screen's thread**, so typing stays quick.
- **After "Stop", the old topic stays in the box as selected text.** Typing replaces it.
- `cargo run --example look` runs the real app in a hidden terminal, presses keys and takes
  pictures. It is how the screens were checked.

## Levels (Story #6)

- **Word limits grow with depth:** 200, 300, 420, 560 and 700 words. The plan only sets the
  first one. More depth needs more room, but every level still reads as one sitting.
- **"Go deeper" sends Claude the version the learner just read**, so the next one adds to it
  instead of repeating it.

## The saved level (Story #9)

- **Settings are one small file**, `settings.json`, in the computer's usual place for app data
  (`%LOCALAPPDATA%\DataJack` on Windows). `DATAJACK_HOME` moves it.

## Research (Story #10)

- **Every explanation is researched first**, at every level. It takes about 20 seconds.
- **The app decides which pages count, not Claude.** It watches which pages opened and drops any
  other page from the list. The page's own title is used as its name where there is one.

## Project Gutenberg (Story #12)

Its rules for automated access were checked first
(<https://www.gutenberg.org/policy/robot_access.html>). The web site is for people only, and
programs that use it get blocked. So:

- **The search runs on this computer**, in Project Gutenberg's own catalog file. They offer
  that file for programs and renew it weekly. DataJack keeps a copy (6 MB) for seven days.
- **Books come from one of its mirror sites**, one at a time, only when the learner picks one.
- Its books are cleared for the United States. Other countries may differ.

## Book files (Story #14)

- **PDFs are read in a separate process**, page by page. The PDF library can crash on odd files,
  and this way it cannot take the app down.
- **A PDF with pictures and almost no letters counts as scanned**, even if it has page numbers.
- E-books are read with a small reader of our own, because the ready-made one has a licence (GPL)
  that would bind the whole app.

## Book summaries (Stories #13 and #15)

- **Long books are read in parts of about 17,000 words**, four at a time, by the faster `haiku`
  model. `sonnet` then writes the summary from all the notes. If any part fails, there is no
  summary, rather than one with a hidden gap.
- **A whole book uses a fair amount of the Claude plan.** Pride and Prejudice is nine parts.
  War and Peace is about 37.
- **Classics can also be summed up from memory**, which the plan does not have. The learner asked
  for it, because Claude already knows famous books and a full read is slow and uses more of the
  plan. The app always asks which one, even for a single exact match, so a costly read is a choice.
- **A summary from memory is always marked as not checked.** Claude is told to refuse a book it does
  not know well, and to leave out what it is not sure of. It is offered only for books found in
  Project Gutenberg, because there the full text is one step away.
- **Summaries always use plain words**, whatever level the learner chose, as Story #15 asks.
- **Summaries tell the ending**, because they cover the book from start to end.

## Small steps, questions and examples (Stories #19, #21 and #23)

- **The steps are the explanation.** Claude writes it as named steps in one go. "Show it all at
  once" puts the same steps under each other, so the two never disagree.
- **Questions and examples are written when the learner asks**, not ahead of time. That costs a
  short wait and saves the learner's Claude plan when they skip them.
- **Claude says with each explanation whether there is something to solve.** That decides whether a
  worked example is offered.
- **"I don't know" shows the full answer at once**, without asking Claude.

## Movement (Stories #26 and #27)

- **The effects are our own, not tachyonfx.** It was tried in a scratch project and works with this
  version of ratatui. But it has no letter-by-letter decoding with noise and no dive between two
  screens, so the main effects would have been our own code either way.
- **Effects are drawn over a finished screen.** The app never waits for one, and any key ends it.
- **Enter and the space bar only finish the decoding.** Otherwise a learner hurrying the text along
  would press "Next step" without having read it. Every other key also does its usual job.
- **"Less" leaves only the waiting picture, slowed down,** and a still opening. "Off" leaves nothing
  moving and skips the opening.
- **The opening never waits for Claude.** The three-second limit comes first.
