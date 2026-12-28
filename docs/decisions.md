# Decisions made while building

The plan leaves room in places. These are the choices that matter, and why.

## The link to Claude (Story #2)

- **DataJack runs the `claude` program for each request** (`claude -p`, with a stream of JSON
  events). It is the supported way to use Claude Code from another program, and it uses the
  learner's own sign-in.
- **`ANTHROPIC_API_KEY` is hidden from Claude.** If one is set, Claude Code would bill that key
  instead of using the learner's plan.
- **Claude gets no access to files or commands.** Only web search and opening web pages are
  allowed, and only when a request needs research. It also runs in "safe mode", so the learner's
  own Claude Code settings, plugins and hooks do not change the answers.
- **DataJack gives up after three failed connections**, a few seconds. Claude Code alone would
  retry for minutes.
- **Models:** `sonnet` writes, `haiku` takes notes on long books. `DATAJACK_MODEL` and
  `DATAJACK_READER_MODEL` change them.

## Explanations (Story #3)

- **The app checks the word limit itself.** Claude aims for 120 to 160 words. If an answer is
  over 200, it is asked once for a shorter one. If that is still too long, it is cut at the end
  of a sentence.
