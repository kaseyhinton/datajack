---
id: STORY-2
title: "Connect the app to Claude on the learner's computer"
depends_on: []
labels: ["back-end"]
size: M
data: [ENT-1]
---
**Why:** Claude does the research and writing, so nothing else works without this link.

**Acceptance criteria**
- [ ] The app can send a request to Claude and get the answer back
- [ ] It uses the learner's own Claude sign-in and never asks for a password
- [ ] It can tell when Claude is not installed
- [ ] It can tell when Claude is not signed in
- [ ] A lost connection or a reached usage limit gives a clear reason, not a crash

**Notes:** Uses Claude Code, the version of Claude that runs on a person's own computer. The answer to question #2 says it must be installed and signed in. No code is linked to this plan yet, so this starts from scratch.
