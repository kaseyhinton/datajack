---
id: STORY-9
title: "Remember the learner's chosen level"
depends_on: []
labels: ["back-end"]
size: S
data: [ENT-3]
---
**Why:** Learners should only have to set their level once.

**Acceptance criteria**
- [ ] The chosen level is still set after the app is closed and opened again
- [ ] If nothing is saved, or the saved level cannot be read, level 1 is used
- [ ] Using "Go deeper" on one topic does not change the saved level

**Notes:** Best guess: the level is saved on the learner's own computer, with one learner per computer and no accounts.
