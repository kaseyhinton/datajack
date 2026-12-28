---
id: STORY-12
title: "Get the text of free classic books"
depends_on: []
labels: ["back-end"]
size: M
data: [ENT-7]
---
**Why:** Many older books are free for anyone to use. Working from the full text gives a better summary than working from web pages.

**Acceptance criteria**
- [ ] Given a title, the app looks for the book on Project Gutenberg
- [ ] An author's name can be added to narrow the search
- [ ] If several books match, all matches are returned with title and author
- [ ] If one book is chosen, its full text is fetched
- [ ] If there is no match, or the site cannot be reached, the app reports which one happened

**Notes:** Project Gutenberg is a free online library of books that are out of copyright. The answer to question #3 asks for it. Check its rules for automated access before building. Its books are cleared for use in the United States, and other countries may differ.
