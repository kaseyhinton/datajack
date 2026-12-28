---
id: STORY-10
title: "Research a topic on the web before explaining it"
depends_on: [STORY-2]
labels: ["back-end"]
size: M
data: [ENT-4, ENT-6]
---
**Why:** Looking things up keeps answers current and gives the learner something to check them against.

**Acceptance criteria**
- [ ] The app searches the web and uses what it finds in the explanation
- [ ] Each explanation comes with the name and web address of every page used
- [ ] Every page listed was really opened during the research
- [ ] If pages disagree on a main point, the explanation says so
- [ ] If nothing useful is found, the app says so and does not invent a source
- [ ] If the web cannot be reached, the learner is told the answer was not researched

**Notes:** Best guess: Claude does the searching through the link to the learner's computer, so no separate search service is needed.
