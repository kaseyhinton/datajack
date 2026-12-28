# learning-center

## Goal
- **Goal #1** Learn any topic, at the depth I choose: DataJack is a personal research assistant for one person, the owner of this plan. It explains any topic in short, plain words first, then goes deeper when asked.

## Requirements
- **Requirement #1** Learn about any topic, starting in plain words: A learner can enter any topic and get a short explanation in plain English. This is level 1.
- **Requirement #2** Choose how deep to go: A learner can go deeper when they want to know more, or set the level they want to be taught at. Each level adds more detail and more advanced words.
- **Requirement #3** Get answers researched on the web: A learner can ask about something and the app searches the web for information to use in its explanation.
- **Requirement #4** Get a short summary of a book: A learner can name a book and get its main ideas in a short, easy-to-read form.
- **Requirement #5** Learn in ways that science shows work: A learner gets information broken down using teaching methods backed by research, such as small steps and quick questions to check what they remember.
- **Requirement #6** Enjoy an app that looks and feels alive: The app has a bold hacker and brain archive look, with movement on every screen. It should make the learner want to come back.

## Limits
- **Limit #1** Must work closely with Claude on the user's own computer: The request asks for heavy use of a "local Claude integration". Claude is the AI assistant that would research and write the explanations.

## Decisions
- **Decision #1** Build a terminal app: The app will be text-only and run in a terminal, the window where you type commands. It is for one person who is happy to work that way, so a normal window app is not needed.
- **Decision #2** Call the app DataJack: In cyber stories, a data jack is a socket that plugs information straight into your head. The name fits an app that helps you learn anything.
- **Decision #3** Teach with small steps, quick questions and worked examples: These three methods go in the first version. A worked example is a problem solved step by step, before the learner tries a similar one.

## Stories, in dependency order
- **Story #2** Connect the app to Claude on the learner's computer (M)
- **Story #3** Write a short, plain explanation of any topic (S) · after Story #2
- **Story #4** Enter a topic and read the explanation (M)
- **Story #5** Help the learner set up Claude when it is not ready (S)
- **Story #6** Write explanations at five levels of depth (M) · after Story #3
- **Story #7** Go deeper on the topic being read (S) · after Story #4
- **Story #8** Choose the level to be taught at (S)
- **Story #9** Remember the learner's chosen level (S)
- **Story #10** Research a topic on the web before explaining it (M) · after Story #2
- **Story #11** Show where each explanation came from (S) · after Story #4
- **Story #12** Get the text of free classic books (M)
- **Story #13** Gather free web information about other books (S) · after Story #10
- **Story #14** Read a book file the learner adds (M)
- **Story #15** Write a short summary of a book (M) · after Story #2
- **Story #16** Name a book and read its summary (M)
- **Story #17** Add your own book file (S) · after Story #16
- **Story #18** Check the research behind the three teaching methods (S)
- **Story #19** Break each explanation into small steps (M) · after Story #3, Story #18
- **Story #20** Move through a topic one step at a time (S) · after Story #4
- **Story #21** Write quick questions and check the answers (M) · after Story #2
- **Story #22** Answer quick questions about a topic (M) · after Story #4
- **Story #23** Write a worked example for a topic (M) · after Story #2, Story #18
- **Story #24** Follow a worked example, then try a similar one (M) · after Story #4
- **Story #25** Design one bold look for every screen (M)
- **Story #26** Show an animated opening screen (S) · after Story #25
- **Story #27** Animate waiting, reading and moving between screens (L) · after Story #4, Story #25

## Screens (wireframes, as guidance)
- **Screen #1** Set up Claude: `screens/SCR-1-set-up-claude.html`
- **Screen #2** Learn a topic: `screens/SCR-2-learn-a-topic.html`
- **Screen #3** Choose your level: `screens/SCR-3-choose-your-level.html`
- **Screen #4** Quick questions: `screens/SCR-4-quick-questions.html`
- **Screen #5** Book summary: `screens/SCR-5-book-summary.html`
- **Screen #6** Add your own book file: `screens/SCR-6-add-your-own-book-file.html`
- **Screen #7** Opening screen: `screens/SCR-7-opening-screen.html`
- **Screen #8** Worked example: `screens/SCR-8-worked-example.html`

## Data (pictured in `data.md`)
- **Claude status**: whether Claude is installed, whether the learner is signed in, the reason for the last problem
- **Level**: number from 1 to 5, name, one line on who it is for
- **Learner's chosen level**: the level the learner chose
- **Web page used**: page name, web address
- **Quick question**: the question, the learner's answer, what was right, what was missed and why
- **Explanation**: topic, the explanation, the small steps it is split into, whether it was researched on the web
- **Book**: title, author, full text, when there is one, where the text came from
- **Book summary**: short overview, main ideas, whether it came from the full text or web pages
- **Worked example**: the problem, the solved steps, each with a reason, a similar problem to try, the answer to the similar problem
