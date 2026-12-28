# Progress

How each story stands. "Live" means seen working with the real Claude or the real web site.
"Test" means covered by `cargo test`, which uses recordings and a stand-in for Claude.

**Next:** Story #3

## Could not check

- **Story #2, a reached usage limit.** It cannot be triggered on purpose without using up the
  plan. It is covered by a test with a made-up reply in the same form as the real events.

## Done

### Story #2: Connect the app to Claude on the learner's computer

- [x] Sends a request and gets the answer back (live, test)
- [x] Uses the learner's own sign-in, never asks for a password (live: works even with a bad
  `ANTHROPIC_API_KEY` set, because that key is removed)
- [x] Tells when Claude is not installed (live, test)
- [x] Tells when Claude is not signed in (live with an empty Claude settings folder, test)
- [x] A lost connection or a usage limit gives a clear reason (connection: live, 2.5 seconds;
  usage limit: test only, see above)
