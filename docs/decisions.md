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
- **Models:** the learner picks who writes: `haiku`, `sonnet` (at first), `opus` or `fable`. These
  short names always mean the newest version. `haiku` always takes the notes on long books, because
  that is most of the reading. `DATAJACK_MODEL` and `DATAJACK_READER_MODEL` go before both.
- **A model outside the plan has its own message.** Claude Code reports it like a used-up limit,
  with a time to wait. Waiting would not help, so the app says to choose another model.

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

- **The levels are Elementary, Moderate, Advanced, Professional and Elite** (asked for by the learner, in
  place of the first five). Advanced took in both of the old college levels. Topics saved before keep
  their text under the nearest new name.
- **Anyone who had the old level 1 now starts at Moderate,** and so does anyone new. The old one was plain
  words for adults, and the new one is for children.
- **Elementary asks for care with hard subjects** in every request to Claude: calm, true, without graphic
  details, and nothing dangerous to try. It is a way of writing, not a filter, and the README says so.
- **Books and games follow the level too.** Book summaries used to be in plain words for everyone.
- **Word limits grow with depth:** 150, 300, 450, 600 and 700 words. More depth needs more room, but every level still reads as one sitting.
- **"Go deeper" sends Claude the version the learner just read**, so the next one adds to it
  instead of repeating it.

## Calmer screens (asked for by the learner, not in the plan)

- **An empty first screen asks who is learning.** Before, the levels could only be found in Settings.
- **What few people need starts closed:** the web pages, empty notes, and the settings for the model, movement
  and length. The number of pages and the settings in use still show.
- **The buttons for a simpler or deeper version come after the text,** because that is when a reader knows.
- **Each game has one line,** in plain words. The story waits inside the game.
- **The line of keys only shows what helps now.** Keys that stand on the screen anyway are left out.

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
- **"Less" has no effects, and a still opening. "Off" has no opening either.** The loading bar fills up in
  every setting, because that is news, not decoration.
- **The loading bar is a guess, so it shows no percentage.** Claude does not say how much is left. The
  bar slows down as it fills and never looks finished. Reading a whole book is different: the app
  knows how many parts are done, so there the bar and its percentage are real.
- **The bar has one colour and no glitches.** Stripes and flashes were tried, and the learner found them
  distracting.

## The menu and folding (asked for by the learner, not in the plan)

- **The menu is a row of names, reached with Esc or Up and moved along with the arrow keys.** The
  learner found F keys hard to use. F1 to F4 still work but are not shown.
- **Clicks work everywhere,** since the app handles the mouse already.
- **Asking a follow-up question folds the explanation and the earlier answers away,** so the newest
  answer has the room. Notes and sources stay as the learner left them.
- **The opening never waits for Claude.** The three-second limit comes first.

## Sessions, notes and follow-up questions (asked for by the learner, not in the plan)

- **One file for each session**, in `sessions` beside the settings. A damaged file loses one session,
  not all of them.
- **Everything is saved without asking:** an explanation, summary or answer at once, notes after a
  second's pause and on closing. Reopening never asks Claude again.
- **Quick questions and worked examples are not kept.** They are for practice, and new ones are
  better practice.
- **A full read after a quick summary stays the same session**, so the notes stay too.
- **Each follow-up is a request of its own**, with the text on the screen and the last eight
  questions. Claude opens web pages only if it needs to, so most answers take seconds. The answer
  says when no page was opened.
- **An answer never moves the page or the cursor** for a learner who has gone on to something else.

## Short summaries and shorter answers (asked for by the learner, not in the plan)

- **Compacting hides, and never deletes.** The full text, the questions and the notes stay in the
  session's file, one key away. Only the learner starts it.
- **A short summary keeps the reasons,** in 4 to 8 points and at most 180 words. At 120 words it kept only
  facts, which left the games nothing to ask about how the ideas hang together.
- **A saved session that was compacted opens as its short summary.** A new follow-up answer, level or
  full read makes that out of date, so it is dropped until the learner compacts again.
- **A summary keeps its warning** when what it was made from was not checked.
- **The learner's word limit only shortens.** Each level still has its own most. Claude is told the
  limit, and what still goes past it is cut at the end of a sentence.
- **Quick questions and worked examples have no word limit.** They are short, and half an example is no
  use.
- **A topic opened from Saved belongs to Saved** in the menu, until the learner chooses Learn or asks
  for something new.

## Review games (asked for by the learner, not in the plan)

- **They are played on what was compacted, on another day.** Right after reading, they would only test
  what is still fresh.
- **The games ask about the short summary, unless the learner picks the full lesson.** Being asked about
  something the summary leaves out felt unfair, because that is what the learner reviews from. Claude
  still sees the lesson, so that something true but not in the summary is never called wrong.
- **A short text gets fewer wiped words,** about one in eighteen, so the rest is enough to go by.
- **In Blackout the main idea earns the full point.** With the reasons in the summary, marking became so
  strict that a good answer nearly failed.
- **The main points start folded when a review is due.** Reading the answers first would spoil it. One
  key opens them.
- **Dead Sector Recovery is prepared in the background, right after compacting.** Claude picks about
  15 words, once for the short summary and once for the full lesson. The app deals out some of them for
  each game, others every time, and judges the answers. So the game starts at once, works without
  Claude, and replays cost nothing. The price is that compacting uses more of the plan, also for a topic
  that is never reviewed.
- **Topics compacted before this are prepared when they are opened.** If that fails, nothing is said until
  the learner plays, and it is tried again then.
- **The wiping starts gently and grows.** Light damage takes the middle of a word, heavy all but the first
  letter, severe the whole word. A wrong try gives some letters back. Practice with fewer letters each
  time helped even where plain recall did not (see teaching-methods.md). Numbers always go whole, because
  a digit left standing gives them away.
- **Trojan is prepared the same way.** Claude writes true statements, and which words to change in each.
  The app makes the false version itself, so the two always match but for those words. It picks which
  ones are false, 2 to 4 out of 6, so each game differs and counting does not help.
- **In Trojan the true line and its reason are the last thing on screen,** whatever the learner answered,
  so that a lie is never what stays with them. Its lines use other words than the summary, so that
  recognising a sentence is not enough.
- **Blackout, Firewall and Uplink need Claude,** because it has to judge the learner's own words.
- **In Uplink the judging and Pip's voice are kept apart.** Pip only asks. What was missing or wrong is
  said plainly beside it, straight after each answer.
- **The explanation counts as much as each of the three answers.** The questions go for what was left out,
  so a better explanation gets harder questions.
- **Later words are wiped too, wherever they stand,** so no answer can be read further on.
- **Joining words are chosen from a list and get one try.** In the study behind this, students left
  alone with them did no better overall. Their gaps all have one length, which gives nothing away.
- **The attacker in Firewall must give in to a good defence** and must not invent facts. It turns down questions and
  plain facts, because there is nothing to argue about.
- **It says that its facts are not checked.** In a trial, Haiku once mixed up the Sun's mass and its
  pull. Searching the web for each attack would make every round slow.
- **Its verdict goes into the notes by itself.** The notes themselves still never go to Claude.
- **Playing early is allowed but does not move the next date.** The learner still gets the practice.
- **The story comes before and after a game, never during one.** A review of 58 studies found that fun
  details beside the point make people learn less
  ([Sundararajan and Adesope, 2020](https://doi.org/10.1007/s10648-020-09522-4), read about in a
  [summary](https://news.wsu.edu/2020/03/19/seductive-details-inhibit-learning/)). It did not say what
  a story before the task does. Here it also fills the wait for Claude.
- **The story is written into the app.** It costs nothing, never varies in quality, and says nothing
  about the topic, so it cannot teach anything wrong.
- **Its twist is the reason to review:** NULL deletes only what nobody remembers.
- **The games had other names at first** (Corrupted File, Core Dump, Black ICE). Scores saved under those
  names still count.
- **The memory palace was left out.** It helps with lists, and nothing was found for ideas.

## Marking text with the mouse

- **The app does this itself.** The terminal cannot tell words from edges and background. The price
  is that the terminal's own marking needs Shift.
- **Copying uses the computer's clipboard.** If there is none, as over a remote connection, the
  terminal is asked to do it (OSC 52).
