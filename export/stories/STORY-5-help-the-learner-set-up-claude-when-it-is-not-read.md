---
id: STORY-5
title: "Help the learner set up Claude when it is not ready"
depends_on: []
labels: ["front-end"]
size: S
screens: [SCR-1]
---
**Why:** The app cannot work without Claude. A new learner needs to know what to do, not just see an error.

**Acceptance criteria**
- [ ] If Claude is not installed, the learner sees steps to install it
- [ ] If Claude is not signed in, the learner sees steps to sign in
- [ ] A "Check again" choice looks for Claude without restarting the app
- [ ] Once Claude is ready, the learner goes to the main screen
