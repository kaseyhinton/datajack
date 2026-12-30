# Progress

How each story stands. "Live" means seen working with the real Claude or the real web site.
"Test" means covered by `cargo test`, which uses recordings and a stand-in for Claude.

**Next:** nothing. Every story is built

## Could not check

- **Story #2, a reached usage limit.** It cannot be triggered on purpose without using up the
  plan. It is covered by a test with a made-up reply in the same form as the real events.

- **Animations on a slow or remote connection.** Only tried on this computer. Settings turns them down or off.
- **Other systems.** Only built and run on Windows 11. The Mac and Linux parts are untested.
- **Copying over a remote connection, or on Mac and Linux.** Only tried on Windows 11.
- **A rare failed answer.** In one of about 40 live explanations Claude Code reported a failure
  without giving a reason. Ten more tries could not repeat it. The learner sees "Try again", and
  the app now keeps the reason if it happens again.
- **Story #13, unofficial copies.** The list of blocked sites cannot be complete, because such
  sites move often. For any other site the app relies on Claude following its instructions.

## Done

### Story #2: Connect the app to Claude on the learner's computer

- [x] Sends a request and gets the answer back (live, test)
- [x] Uses the learner's own sign-in, never asks for a password (live: works even with a bad
  `ANTHROPIC_API_KEY` set, because that key is removed)
- [x] Tells when Claude is not installed (live, test)
- [x] Tells when Claude is not signed in (live with an empty Claude settings folder, test)
- [x] A lost connection or a usage limit gives a clear reason (connection: live, 2.5 seconds;
  usage limit: test only, see above)

### Story #3: Write a short, plain explanation of any topic

- [x] Any topic or question gets an explanation (live)
- [x] 200 words or fewer (live: 154 to 197 words; test: longer answers are rewritten, then cut)
- [x] Special words are explained the first time (live, by reading the trial)
- [x] Says which meaning it covers (live: "Mercury")
- [x] A trial of ten topics meets all of these: [trials/ten-topics.md](trials/ten-topics.md)

### Story #4: Enter a topic and read the explanation

- [x] A learner can type a topic or a question and send it (live, test)
- [x] The screen shows that the app is working (live, test)
- [x] The explanation appears on the same screen, under the topic name (live, test)
- [x] The learner can stop waiting and enter a different topic (live, test)
- [x] If something goes wrong, a plain message says what to do next (live with no connection, test)

### Story #5: Help the learner set up Claude when it is not ready

- [x] Not installed: steps to install it (live with Claude hidden, test)
- [x] Not signed in: steps to sign in (live with an empty Claude settings folder, test)
- [x] "Check again" looks for Claude without restarting (live, test)
- [x] Once Claude is ready, the learner goes to the main screen (live: Claude "installed" while
  the app was open; test: signed in while the app was open)

### Story #6: Write explanations at five levels of depth

- [x] Five levels, from plain words (1) to professional (5). Since then renamed, see the end
- [x] Each level has a one-line description of who it is for
- [x] Each level adds detail the level below does not have (live, by reading the trial)
- [x] Each level uses more advanced words than the level below (live, by reading the trial)
- [x] A trial of three topics at all five levels shows a clear step up:
  [trials/five-levels.md](trials/five-levels.md)

### Story #7: Go deeper on the topic being read

- [x] "Go deeper" shows the same topic one level up (live, test)
- [x] The screen always shows the current level (live, test: also while scrolling)
- [x] The learner can go back to the simpler version (live, test: at once, without asking Claude)
- [x] At the top level, "Go deeper" is not offered (test)

### Story #8: Choose the level to be taught at

- [x] All the levels are shown, each with its one-line description (live, test)
- [x] The chosen level is used for the next topic (live, test)
- [x] A learner who has not chosen starts at a level for anyone new (test)
- [x] The level can be changed at any time (test: also while an explanation is being written)

### Story #9: Remember the learner's chosen level

- [x] Still set after the app is closed and opened again (live, test)
- [x] The usual level is used if nothing is saved or it cannot be read (test: twelve kinds of bad file)
- [x] "Go deeper" does not change the saved level (live, test)

### Story #10: Research a topic on the web before explaining it

Trial: [trials/research.md](trials/research.md)

- [x] Searches the web and uses what it finds (live: facts from 2026)
- [x] Comes with the name and address of every page used (live, test)
- [x] Every page listed was really opened (test: the app drops any page it did not see open; live:
  pages that refused to open were left out)
- [x] Says when pages disagree on a main point (live: Nile or Amazon, first people in the Americas)
- [x] Says so if nothing useful is found, with no invented source (live: a made-up topic, test)
- [x] Says so if the web cannot be reached (test here; seen live in Story #11)

### Story #11: Show where each explanation came from

- [x] The pages used are listed under the explanation, by name (live, test)
- [x] Choosing a page opens it in the learner's web browser (live, test)
- [x] An answer that was not researched is clearly marked (live with web pages blocked, test)
- [x] While research is under way, the screen says it is searching the web (live, test)

### Story #12: Get the text of free classic books

- [x] Given a title, looks for the book on Project Gutenberg (live, test)
- [x] An author's name narrows the search (live, test)
- [x] All matches are returned with title and author (live, test)
- [x] The full text of the chosen book is fetched (live: War and Peace, 3.3 million letters, in
  17 seconds; test: a download that is cut short is refused)
- [x] Reports whether there was no match or the site could not be reached (live, test)

### Story #13: Gather free web information about other books

- [x] Gathers free information for a book not on Project Gutenberg (live: Atomic Habits)
- [x] Keeps the name and address of every page used (live, test)
- [x] Does not fetch unofficial full copies: 27 known sites are blocked (live: tried on two of them), and Claude is
  told not to open whole copies anywhere else
- [x] Says so if too little is found (live: a made-up book, test)

### Story #14: Read a book file the learner adds

- [x] Reads the text of EPUB, PDF and plain text files (live: a Project Gutenberg e-book, a
  typeset paper, a page printed from a browser; test)
- [x] The learner's file is never changed (test: also with a read-only file)
- [x] A locked, damaged or empty file gives a clear reason (test, for each type)
- [x] A PDF of scanned pictures is reported as not readable (test)

### Story #15: Write a short summary of a book

Trial: [trials/books.md](trials/books.md)

- [x] Main ideas as a short list (live, test)
- [x] An overview that takes under five minutes to read (live: about 300 words; test: never over 500)
- [x] Plain words, with special ones explained (live, by reading the trial)
- [x] A full-length book is covered from start to end (live: Pride and Prejudice in nine parts, up
  to its ending; test: every part is read, and no letter is lost between parts)
- [x] Says whether it came from the full text or web pages (live, test)

### Story #16: Get a book summary from the Books screen

- [x] A place to type a title and author (live)
- [x] Several matches are listed to pick from (live: Frankenstein, test). Editions that would look
  the same are one row
- [x] Overview and main ideas on one screen (live)
- [x] Says full text or web pages (live: The Time Machine and Project Hail Mary, test)
- [x] Invites the learner's own file if there is no fair summary (test)

Added later, at the learner's request (not in the plan): a quick summary of a classic.

Trial: [trials/memory.md](trials/memory.md)

- [x] For a classic, the learner picks a quick summary or a full read, and nothing is sent to Claude
  before that (live, test)
- [x] A quick summary says it is from Claude's memory and not checked (live: The Time Machine in
  under 9 seconds, test)
- [x] The whole book can still be read from there (live, test)
- [x] A book Claude does not know well gets no summary (live: 8 of 8 little-known novels and a
  made-up book were turned down, test)
- Checked only in part: for two less famous novels, every name in the quick summary is in the real
  book. The events were not checked line by line

### Story #17: Add your own book file

- [x] Choose a file from the computer: from a list, or by typing, pasting or dragging (live, test;
  dragging was only tested as the pasted text a terminal sends)
- [x] Shows which file types work (live)
- [x] Says the text is sent to Claude before the file is used (live, test)
- [x] The summary has the same layout as other books (live: the EPUB of Alice)
- [x] A bad file gives the reason and another can be chosen (live, test)

### Story #18: Check the research behind the three teaching methods

Written up in [teaching-methods.md](teaching-methods.md).

- [x] Each method has at least one published study or review
- [x] Each has a short rule
- [x] Each has an example
- [x] Weak support is raised first: none of the three is weak, and each one's limits are listed.
  Two older papers (Mayer and Chandler 2001, Sweller and Cooper 1985) were not read in full

### Story #19: Break each explanation into small steps

Trial: [trials/ten-topics.md](trials/ten-topics.md) and [trials/practice.md](trials/practice.md)

- [x] An explanation is a short series of steps, 3 to 6 (live)
- [x] Each step covers one main idea (live, by reading the trials)
- [x] Each step builds only on the ones before (live, by reading the trials)
- [x] Follows the agreed methods: the rule in teaching-methods.md
- [x] Matches the level: 3 or 4 steps at level 1, up to 6 at level 5 (live)

### Story #21: Write quick questions and check the answers

Trial: [trials/practice.md](trials/practice.md)

- [x] Three to five questions for each topic (live, test)
- [x] Every question can be answered from the explanation (live, by reading five topics)
- [x] The learner's own words are accepted (live: three loosely worded right answers passed, three
  wrong ones that sound right did not)
- [x] Says what was right, what was missed and why (live, test)
- [x] Matches the level (live, by reading levels 1 to 4)

### Story #23: Write a worked example for a topic

Trial: [trials/practice.md](trials/practice.md)

- [x] A topic with something to solve gets one example (live: four topics)
- [x] Each step says what was done and why (live, test)
- [x] Comes with a similar problem and its answer (live, test)
- [x] Matches the level (live, levels 1 to 4)
- [x] A topic that does not suit one says so (live: the French Revolution, test)

### Story #20: Move through a topic one step at a time

- [x] One step at a time (live, test)
- [x] Forward and back, with the arrow keys or the buttons (live, test)
- [x] Shows how many steps there are and which one is open (live, test)
- [x] The whole explanation can be shown at once (live, test)

### Story #22: Answer quick questions about a topic

- [x] Offered at the end of a topic, and can be skipped (live, test)
- [x] The explanation is hidden while answering (live, test)
- [x] Shows what was right and what was missed after each answer (live, test)
- [x] The learner can go back to the explanation (live, test)
- [x] The end lists the ideas to read again, and each one opens its step (test)

### Story #24: Follow a worked example, then try a similar one

- [x] Solved steps appear one at a time (live, test)
- [x] A similar problem follows the last step (live, test)
- [x] The learner types an answer and compares it with the correct one (live, test)
- [x] The solved steps can be looked at again at any time (test)
- [x] Not offered when a topic has no worked example (live, test)

### Story #25: Design one bold look for every screen

- [x] One written style guide: [style-guide.md](style-guide.md)
- [x] Every screen uses it (live: walked through each one)
- [x] Each level has its own colour (live, test)
- [x] Long explanations are easy to read (live; test: contrast of at least 12 to 1)
- [x] Works in a small window or with few colours (live: 50 by 16 and 30 by 10, and 16 colours and
  none)

### Story #26: Show an animated opening screen

- [x] The name builds up from scattered signs after a cable plugs in (live)
- [x] Checking that Claude is ready is part of it (live, test)
- [x] It is over in 2.6 seconds (live, test). If Claude has not answered by then, the app opens and
  the check goes on behind it
- [x] Any key skips it (test). Letters typed early still land in the topic box

### Story #27: Animate waiting, reading and moving between screens

- [x] Waiting shows a loading bar of one colour that fills up (live, test). It replaced a
  picture of a brain, which the learner found too much
- [x] New text decodes, and any key shows it all at once (live, test)
- [x] "Go deeper" dives and "Simpler version" rises (live, test)
- [x] Changing screens and a right answer each have their own animation (live, test)
- [x] Keys never lag: 40 letters typed while the first waiting picture moved took 10 ms each to show, 26 ms at the
  slowest (live). Nothing typed is lost during an animation (test)
- [x] Animation can be turned down or off in Settings, and the choice is remembered (live, test)

### Added later, at the learner's request (not in the plan)

- [x] Nothing moves in the background while reading (test)
- [x] Matches the terminal's own colours and background (live)
- [x] A calmer background: one still circuit line on each side (live)
- [x] Past topics and books are kept and open again with everything in them (live, test)
- [x] Notes on each topic and book, of more than one line (live, test)
- [x] Follow-up questions on the open topic or book (live: a topic in under 4 seconds, test)
- [x] Marking text takes only the words, and copies them at once (live, test)
- [x] The learner picks the model (live: Haiku, Sonnet and Opus answer. Fable was refused, because
  the plan it was tried on has no usage credits, test)
- [x] A menu that works with Esc, the arrow keys and the mouse (live, test)
- [x] Sections fold, and asking a follow-up folds what came before (live, test)
- [x] Follow-up questions show the loading bar too (live, test)
- [x] c folds the section the learner is in (test)
- [x] The learner can limit the words in every answer (live, test)
- [x] A topic or book can be compacted, and opens from Saved as its short summary (live, test)
- [x] Esc from a saved topic goes back to the saved list (live, test)
- [x] Empty lines around cards, boxes and the loading bar, in windows tall enough for them (live, test)
- [x] `cargo install` gives two commands, `datajack` and `dj` (live)
- [x] Three review games on what was compacted: Dead Sector Recovery, Blackout and Firewall (live with Haiku
  and Sonnet, test)
- [x] Saved shows what is due for review, and its main points start hidden (live, test)
- [x] A story around the games, told by Hank, Patch and NULL, typed out like a terminal (live, test)
- [x] The games ask about the short summary, or the full lesson if the learner wants (live, test)
- [x] Dead Sector Recovery is prepared when compacting, and is played without Claude (live, test)
- [x] Its words lose more letters with every file restored (live, test)
- [x] Uplink: explaining what was compacted to a newcomer who asks questions (live, test)
- [x] Trojan: finding false statements and putting them right, without Claude (live, test)
- [x] Five new levels: Elementary, Moderate, Advanced, Professional and Elite (live at 1, 3 and 5 by reading; 2
  and 4 only by length; test)
- [x] Elementary is right for children on hard subjects (live with Sonnet: the Holocaust, making fireworks,
  Frankenstein. Not tried with other models, or with real children)
- [x] Levels and topics from before are carried over (test)
- [x] Books are summed up for the level in use (live at level 1, test)
- [x] Calmer screens: levels on the first screen, and what few people need starts closed (live, test)
