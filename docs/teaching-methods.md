# The research behind the three teaching methods

Story #18. Checked on 2026-12-28 against the papers' published abstracts, or a review where noted.

**In short:** all three methods have good support, so none was held back. Each one has a limit that
shapes how DataJack uses it.

| Method | Support | Main limit |
| --- | --- | --- |
| Small steps | Good: a review of 56 studies, small to medium gains | Takes a little longer. Mostly tested on videos and animations, not plain text |
| Quick questions | Strong: a large review, and experiments with ordinary reading passages | Works best with feedback, and shows after days rather than minutes |
| Worked examples | Good for beginners: a review of maths studies, medium gains (g = 0.48) | Mostly tested in maths. Can hold back people who already know the subject |

## 1. Small steps

**Studies**

- Rey and others (2019), [A Meta-analysis of the Segmenting Effect](https://doi.org/10.1007/s10648-018-9456-4).
  Over 56 studies, material in parts was remembered and used better than the same material in one
  go. It felt less heavy, and took longer. It also worked when the learner did not control the pace.
- Mayer and Chandler (2001), [When learning is just a click away](https://doi.org/10.1037/0022-0663.93.2.390).
  An early study of letting learners move on with a click. Only its listing was checked, not its text.

**Rule:** split an explanation into three to six steps. Each has one main idea and leans only on the
steps before it. The learner chooses when to move on, and can always see the whole thing.

**In the app:** "Step 2 of 4: Water rises as vapour", a short paragraph, then `Back` and `Next`.

## 2. Quick questions

**Studies**

- Roediger and Karpicke (2006), [Test-Enhanced Learning](https://doi.org/10.1111/j.1467-9280.2006.01693.x).
  Students read passages, then either read them again or wrote down what they remembered. After five
  minutes, reading again was ahead. After two days and after a week, the students who had recalled
  it remembered much more, although the re-readers felt more sure of themselves.
- Rowland (2014), [The effect of testing versus restudy on retention](https://doi.org/10.1037/a0037559).
  This review found that recalling an answer helps more than picking it out from choices.
- A 2023 [review of testing in medical training](https://pmc.ncbi.nlm.nih.gov/articles/PMC10409703/)
  gives Rowland's average gain as g = 0.50, and reports that feedback makes the gain larger and
  keeps wrong answers from sticking.

**Rule:** after reading, ask three to five questions that need an answer in the learner's own words,
never a choice of answers. Hide the explanation. After each answer, say straight away what was
right, what was missed and why. Say at the end what to read again.

**In the app:** "In your own words, why does it rain more on one side of a mountain?" Then "You got
right: air cools as it rises" and "You missed: the far side stays dry, because...".

## 3. Worked examples

**Studies**

- Sweller and Cooper (1985), "The Use of Worked Examples as a Substitute for Problem Solving in
  Learning Algebra", *Cognition and Instruction* 2(1), 59-89. Students who studied solved problems
  then solved similar ones faster and with fewer mistakes. The gain did not clearly reach problems
  of a different kind. (Read about in secondary sources, not in the paper.)
- Barbieri and others (2023), [A Meta-analysis of the Worked Examples Effect on Mathematics Performance](https://doi.org/10.1007/s10648-023-09745-1).
  A medium gain on average, g = 0.48. Correct examples did better than ones with mistakes in them.
- Kalyuga and others (2003), [The Expertise Reversal Effect](https://doi.org/10.1207/S15326985EP3801_4).
  Guidance that beginners need can get in the way of people who already know the subject.

**Rule:** show one correct, fully solved problem, one step at a time, with what was done and why.
Follow it at once with a similar problem, not a different kind. Offer it, never force it, and leave
it out when a topic has nothing to solve or do. At the higher levels, use fewer and larger steps.

**In the app:** "Problem: what is 15% of 80? Step 1: find 10%, which is 8, because..." Then "Now
you try: what is 15% of 60?"

## 4. Review games

Added on 2026-12-29. Checked against abstracts and summaries, not the full papers.

**Studies**

- Blackout is what the students did in Roediger and Karpicke (2006), above: write down all they
  remembered of a passage.
- Dead Sector Recovery rests on Rowland (2014), above. Nothing was found that pools studies of filling gaps.
- Fiechter and Benjamin (2018), [on recall with fewer and fewer letters](https://doi.org/10.3758/s13423-017-1366-9).
  Where plain recall helped, this helped as well. Where plain recall did not, because the first learning was
  poor, this still helped a lot. Tested on short items, not on words in a text.
- Abel and Hänze (2019), [on choosing the joining words in a science text](https://doi.org/10.3389/fpsyg.2019.00199).
  199 students. No gain overall on questions about ideas, and worse on questions about the text right
  after. But they forgot less over two weeks, and those who filled the gaps well did better.
- Asterhan and Schwarz (2007), [The effects of monological and dialogical argumentation](https://scholars.huji.ac.il/sites/default/files/christaasterhan/files/asterhan_schwarz_jep2007_preprint.pdf).
  Arguing with another person helped more on a later test than arguing alone. **Nothing was found on
  arguing with a computer**, so Firewall is less certain than the games above.
- Kobayashi (2019), [on preparing to teach and teaching](https://doi.org/10.1111/jpr.12221). Over 28 studies,
  teaching after preparing for it helped (g = 0.56), also with deeper understanding and after a delay, and more
  when the listener could respond. A later one by the same author, over 39 studies, found less for teaching
  overall ([g = 0.27, 2024](https://doi.org/10.1007/s10648-024-09871-4)). This is what Uplink rests on. Nothing
  was looked up on teaching a computer.
- Trojan has the least behind it. Only parts of the papers could be read. One found
  [limited effects of examples with errors in them](https://dfki.de/fileadmin/user_upload/import/4361_MelisKriesell-AIED-2009.pdf)
  in school maths, and that learners struggle to find errors without help. So Trojan shows which words are wrong
  as soon as a lie is found, and always ends on the true line.
- Latimier and others (2021), [on spacing out recall](https://doi.org/10.1007/s10648-020-09572-8).
  Over 29 studies, recall spread over time beat recall in one go by a lot (g = 0.74). Waits that grow
  were no better than equal ones (g = 0.03).

**Rule:** play days after learning, before reading again. Start with few gaps, give a hint and an answer
straight away, and add damage only after success.

**The waits of 1, 3, 7, 21 and 60 days are our own choice.** They grow because that means fewer reviews,
not because growing waits teach more.

## What to keep in mind

- Outside maths, science and coding there is little proof for worked examples. DataJack offers one
  only where there is something to solve or do.
- None of these studies tested an app like this one. They support the methods, not DataJack itself.
