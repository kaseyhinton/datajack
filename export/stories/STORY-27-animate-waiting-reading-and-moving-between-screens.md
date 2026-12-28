---
id: STORY-27
title: "Animate waiting, reading and moving between screens"
depends_on: [STORY-4, STORY-25]
labels: ["front-end"]
size: L
screens: [SCR-2]
---
**Why:** Movement keeps the learner interested, most of all while Claude is working.

**Acceptance criteria**
- [ ] Waiting for Claude shows a moving picture, such as brain cells lighting up
- [ ] New text appears with a decoding effect, and any key shows it all at once
- [ ] "Go deeper" looks like diving down a level, and "Simpler version" like rising up
- [ ] Changing screens and getting an answer right each have their own animation
- [ ] Typing and key presses never lag while something is moving
- [ ] Animation can be turned down or off

**Notes:** tachyonfx, an add-on that brings visual effects to ratatui, is a likely fit. Check that it works with the ratatui version used. Turning animation off helps on slow connections and for anyone bothered by movement.
