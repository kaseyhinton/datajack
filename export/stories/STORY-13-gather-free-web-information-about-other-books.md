---
id: STORY-13
title: "Gather free web information about other books"
depends_on: [STORY-10]
labels: ["back-end"]
size: S
data: [ENT-4, ENT-7]
---
**Why:** Most newer books are under copyright, so the app must work from what is freely available about them.

**Acceptance criteria**
- [ ] For a book not on Project Gutenberg, the app gathers free information from the web
- [ ] The name and web address of every page used are kept with the result
- [ ] The app does not fetch unofficial full copies of books under copyright
- [ ] If too little is found for a fair summary, the app says so
