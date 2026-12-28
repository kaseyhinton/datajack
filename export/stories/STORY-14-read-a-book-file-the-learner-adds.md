---
id: STORY-14
title: "Read a book file the learner adds"
depends_on: []
labels: ["back-end"]
size: M
data: [ENT-7]
---
**Why:** A learner may own a book that is not free on the web.

**Acceptance criteria**
- [ ] The app can read the text of EPUB, PDF and plain text files
- [ ] The learner's file is never changed
- [ ] A locked, damaged or empty file gives a clear reason why it cannot be read
- [ ] A PDF made only of scanned pictures is reported as not readable

**Notes:** The three file types are a guess. EPUB is a common e-book file type. The text is sent to Claude to write the summary, so it does leave the learner's computer.
