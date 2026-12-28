# learning-center: data and flows

A high-level picture for understanding, not a schema to copy. The stories are the contract; build what they need.

## The system

```mermaid
flowchart LR
  person(["Person"])
  app["App"]
  Claude["Claude"]
  Project_Gutenberg["Project Gutenberg"]
  app --- person
  app --- Claude
  Claude --- person
  app --- Project_Gutenberg
  Project_Gutenberg --- person
  Project_Gutenberg --- Claude
```

## Data

```mermaid
flowchart LR
  ENT_1["<b>Claude status</b><br/>whether Claude is installed, whether the learner is signed in, the reason for the last problem"]
  ENT_2["<b>Level</b><br/>number from 1 to 5, name, one line on who it is for"]
  ENT_3["<b>Learner's chosen level</b><br/>the level the learner chose"]
  ENT_4["<b>Web page used</b><br/>page name, web address"]
  ENT_5["<b>Quick question</b><br/>the question, the learner's answer, what was right, what was missed and why"]
  ENT_6["<b>Explanation</b><br/>topic, the explanation, the small steps it is split into, whether it was researched on the web"]
  ENT_7["<b>Book</b><br/>title, author, full text, when there is one, where the text came from"]
  ENT_8["<b>Book summary</b><br/>short overview, main ideas, whether it came from the full text or web pages"]
  ENT_9["<b>Worked example</b><br/>the problem, the solved steps, each with a reason, a similar problem to try, the answer to the similar problem"]
  ENT_3 -- "is one" --> ENT_2
  ENT_6 -- "is written at one" --> ENT_2
  ENT_6 -- "lists many" --> ENT_4
  ENT_6 -- "has three to five" --> ENT_5
  ENT_7 -- "may be described by many" --> ENT_4
  ENT_8 -- "sums up one" --> ENT_7
  ENT_8 -- "may draw on many" --> ENT_4
  ENT_9 -- "belongs to one" --> ENT_6
```

- **Claude status** (ENT-1, new): holds whether Claude is installed, whether the learner is signed in, the reason for the last problem
  - Used by STORY-2
- **Level** (ENT-2, new): holds number from 1 to 5, name, one line on who it is for
  - Used by STORY-6, STORY-19, STORY-21, STORY-23
- **Learner's chosen level** (ENT-3, new): holds the level the learner chose
  - Learner's chosen level is one Level
  - Used by STORY-9
- **Web page used** (ENT-4, new): holds page name, web address
  - Used by STORY-10, STORY-13, STORY-15
- **Quick question** (ENT-5, new): holds the question, the learner's answer, what was right, what was missed and why
  - Used by STORY-21
- **Explanation** (ENT-6, new): holds topic, the explanation, the small steps it is split into, whether it was researched on the web
  - Explanation is written at one Level
  - Explanation lists many Web page used
  - Explanation has three to five Quick question
  - Used by STORY-3, STORY-6, STORY-10, STORY-19, STORY-21, STORY-23
- **Book** (ENT-7, new): holds title, author, full text, when there is one, where the text came from
  - Book may be described by many Web page used
  - Used by STORY-12, STORY-13, STORY-14, STORY-15
- **Book summary** (ENT-8, new): holds short overview, main ideas, whether it came from the full text or web pages
  - Book summary sums up one Book
  - Book summary may draw on many Web page used
  - Used by STORY-15
- **Worked example** (ENT-9, new): holds the problem, the solved steps, each with a reason, a similar problem to try, the answer to the similar problem
  - Worked example belongs to one Explanation
  - Used by STORY-23

## Flow: From a topic to a plain explanation (REQ-1)

```mermaid
sequenceDiagram
  participant app as App
  participant person as Person
  participant Claude as Claude
  Note over app: Checks that Claude is installed and signed in.
  app->>person: Types a topic or a question.
  person->>app: Sends the topic to Claude.
  app->>Claude: Writes a short explanation in plain words.
  Claude->>app: Shows the explanation under the topic name.
```

1. App: Checks that Claude is installed and signed in. (ENT-1)
2. Person: Types a topic or a question.
3. App: Sends the topic to Claude.
4. Claude: Writes a short explanation in plain words. (ENT-6)
5. App: Shows the explanation under the topic name. (ENT-6)

## Flow: Setting a level and going deeper (REQ-2)

```mermaid
sequenceDiagram
  participant person as Person
  participant app as App
  participant Claude as Claude
  Note over person: Picks a level.
  person->>app: Saves the choice on the learner's computer.
  app->>person: Enters a topic.
  person->>app: Asks Claude to explain it at the saved level.
  app->>Claude: Writes the explanation at that level.
  Claude->>person: Chooses Go deeper .
  person->>Claude: Explains the same topic one level up.
  Claude->>app: Shows the deeper version and leaves the saved level as it was.
```

1. Person: Picks a level. (ENT-2)
2. App: Saves the choice on the learner's computer. (ENT-3)
3. Person: Enters a topic.
4. App: Asks Claude to explain it at the saved level. (ENT-3)
5. Claude: Writes the explanation at that level. (ENT-2, ENT-6)
6. Person: Chooses "Go deeper".
7. Claude: Explains the same topic one level up. (ENT-2, ENT-6)
8. App: Shows the deeper version and leaves the saved level as it was. (ENT-6)

## Flow: Researching a topic on the web (REQ-3)

```mermaid
sequenceDiagram
  participant person as Person
  participant app as App
  participant Claude as Claude
  Note over person: Asks about something.
  person->>app: Asks Claude to research it and says a web search is under way.
  app->>Claude: Searches the web and opens useful pages.
  Note over Claude: Writes the explanation and says where pages disagree.
  Claude->>app: Shows the explanation with the pages used, or says it was not researched.
  app->>person: Opens a page to check a fact.
```

1. Person: Asks about something.
2. App: Asks Claude to research it and says a web search is under way.
3. Claude: Searches the web and opens useful pages. (ENT-4)
4. Claude: Writes the explanation and says where pages disagree. (ENT-6, ENT-4)
5. App: Shows the explanation with the pages used, or says it was not researched. (ENT-6, ENT-4)
6. Person: Opens a page to check a fact. (ENT-4)

## Flow: From a book to a short summary (REQ-4)

```mermaid
sequenceDiagram
  participant person as Person
  participant app as App
  participant Project_Gutenberg as Project Gutenberg
  participant Claude as Claude
  Note over person: Names a book or adds their own file.
  person->>app: Reads the text of the learner's file, if they added one.
  app->>Project_Gutenberg: If there is no file, this free online library looks for matching books.
  Project_Gutenberg->>person: Picks the right book if several match.
  person->>Project_Gutenberg: Sends the full text of the book.
  Project_Gutenberg->>Claude: If there is no full text, gathers free information from the web.
  Note over Claude: Writes a short overview and the main ideas.
  Claude->>app: Shows the summary and says what it was made from.
```

1. Person: Names a book or adds their own file. (ENT-7)
2. App: Reads the text of the learner's file, if they added one. (ENT-7)
3. Project Gutenberg: If there is no file, this free online library looks for matching books. (ENT-7)
4. Person: Picks the right book if several match. (ENT-7)
5. Project Gutenberg: Sends the full text of the book. (ENT-7)
6. Claude: If there is no full text, gathers free information from the web. (ENT-7, ENT-4)
7. Claude: Writes a short overview and the main ideas. (ENT-7, ENT-4, ENT-8)
8. App: Shows the summary and says what it was made from. (ENT-8)

## Flow: Learning with small steps, a worked example and quick questions (REQ-5)

```mermaid
sequenceDiagram
  participant Claude as Claude
  participant app as App
  participant person as Person
  Note over Claude: Splits the explanation into small steps that suit the learner's level.
  Claude->>app: Shows one step at a time.
  app->>Claude: Writes a worked example and a similar problem, if the topic suits one.
  Claude->>person: Follows the solved steps, then tries the similar problem.
  person->>Claude: Writes three to five questions about what was read.
  Claude->>app: Hides the explanation and shows a question.
  app->>person: Answers in their own words.
  person->>Claude: Checks the meaning of the answer against the explanation.
  Claude->>app: Shows what was right, what was missed and what to read again.
```

1. Claude: Splits the explanation into small steps that suit the learner's level. (ENT-6, ENT-2)
2. App: Shows one step at a time. (ENT-6)
3. Claude: Writes a worked example and a similar problem, if the topic suits one. (ENT-6, ENT-9)
4. Person: Follows the solved steps, then tries the similar problem. (ENT-9)
5. Claude: Writes three to five questions about what was read. (ENT-6, ENT-5)
6. App: Hides the explanation and shows a question. (ENT-5)
7. Person: Answers in their own words. (ENT-5)
8. Claude: Checks the meaning of the answer against the explanation. (ENT-5, ENT-6)
9. App: Shows what was right, what was missed and what to read again. (ENT-5)
