//! Reading step by step, quick questions, and the worked example.

use super::app::{Act, App, Done, Goal, Screen, Section};
use super::input::TextInput;
use super::motion::Kind;
use crate::claude::{Claude, Problem};
use crate::teach::{Check, Example, ExampleWriter, Explanation, Question, Quizzer, Verdict};

/// Quick questions under way.
pub struct Quiz {
    pub questions: Vec<Question>,
    /// One for each question answered so far.
    pub checks: Vec<Check>,
    /// The question on show. Past the last one, the quiz is over.
    pub at: usize,
    pub input: TextInput,
}

impl Quiz {
    fn new(questions: Vec<Question>) -> Self {
        Quiz {
            questions,
            checks: Vec::new(),
            at: 0,
            input: TextInput::default(),
        }
    }

    pub fn question(&self) -> Option<&Question> {
        self.questions.get(self.at)
    }

    /// The check of the question on show, once it is answered.
    pub fn check(&self) -> Option<&Check> {
        self.checks.get(self.at)
    }

    /// The steps behind every question that was not fully right.
    pub fn read_again(&self) -> Vec<usize> {
        let mut steps: Vec<usize> = self
            .questions
            .iter()
            .zip(&self.checks)
            .filter(|(_, c)| c.verdict != Verdict::Right)
            .map(|(q, _)| q.step)
            .collect();
        steps.sort_unstable();
        steps.dedup();
        steps
    }

    pub fn right(&self) -> usize {
        let right = |c: &&Check| c.verdict == Verdict::Right;
        self.checks.iter().filter(right).count()
    }
}

/// A worked example being followed.
pub struct Lesson {
    pub example: Example,
    /// The newest solved step on show, counted from 0.
    pub at: usize,
    /// Whether the learner is on the similar problem.
    pub trying: bool,
    pub input: TextInput,
    /// Whether the correct answer is on show.
    pub compared: bool,
}

/// Everything the learner does with one explanation.
pub struct Practice {
    /// The step on show, counted from 0.
    pub step: usize,
    /// Whether the learner prefers the whole explanation at once.
    pub whole: bool,
    pub quiz: Option<Quiz>,
    pub quiz_problem: Option<Problem>,
    pub lesson: Option<Lesson>,
    pub lesson_problem: Option<Problem>,
    quizzer: Quizzer,
    writer: ExampleWriter,
}

impl Practice {
    pub fn new(claude: Claude) -> Self {
        Practice {
            step: 0,
            whole: false,
            quiz: None,
            quiz_problem: None,
            lesson: None,
            lesson_problem: None,
            quizzer: Quizzer::new(claude.clone()),
            writer: ExampleWriter::new(claude),
        }
    }

    /// Whether this explanation is shown all at once.
    pub fn shows_all(&self, e: &Explanation) -> bool {
        self.whole || e.steps.len() < 2
    }

    /// Whether the learner has reached the end of the explanation.
    pub fn at_end(&self, e: &Explanation) -> bool {
        self.shows_all(e) || self.step + 1 >= e.steps.len()
    }
}

impl App {
    /// Moving through the explanation, and what comes after it.
    pub(super) fn reading_actions(&self, e: &Explanation, acts: &mut Vec<Act>) {
        let p = &self.practice;
        if e.steps.len() > 1 {
            if !p.whole {
                if p.step > 0 {
                    acts.push(Act::Back);
                }
                if !p.at_end(e) {
                    acts.push(Act::Next);
                }
            }
            acts.push(Act::ReadMode);
        }
        if p.at_end(e) {
            if e.has_example {
                acts.push(Act::Example);
            }
            acts.push(Act::Questions);
        }
    }

    pub(super) fn quiz_actions(&self, acts: &mut Vec<Act>) {
        let p = &self.practice;
        if self.waiting_on(Screen::Quiz).is_some() {
            acts.push(Act::Stop);
            return;
        }
        if let Some(quiz) = &p.quiz {
            if quiz.question().is_none() {
                acts.extend(quiz.read_again().into_iter().map(Act::ReadAgain));
                acts.extend([Act::Leave, Act::Again]);
                return;
            }
            if quiz.check().is_some() {
                acts.push(Act::NextQuestion);
            } else {
                acts.extend([Act::Answer, Act::CheckAnswer, Act::DontKnow]);
            }
        }
        if p.quiz_problem.is_some() {
            acts.push(Act::Retry);
        }
        acts.push(Act::Leave);
    }

    pub(super) fn lesson_actions(&self, acts: &mut Vec<Act>) {
        let p = &self.practice;
        if self.waiting_on(Screen::Example).is_some() {
            acts.push(Act::Stop);
            return;
        }
        match &p.lesson {
            Some(l) if l.trying => acts.extend([Act::Answer, Act::Compare, Act::LookBack]),
            Some(l) => {
                if l.at > 0 {
                    acts.push(Act::Back);
                }
                acts.push(Act::Next);
            }
            None if p.lesson_problem.is_some() => acts.push(Act::Retry),
            None => {}
        }
        acts.push(Act::Leave);
    }

    pub(super) fn answer_box(&mut self) -> Option<&mut TextInput> {
        match self.screen {
            Screen::Quiz => self.practice.quiz.as_mut().map(|q| &mut q.input),
            Screen::Example => self.practice.lesson.as_mut().map(|l| &mut l.input),
            Screen::Game => self.play.as_mut().map(|p| &mut p.input),
            _ => None,
        }
    }

    /// Starts afresh with a newly opened explanation.
    pub(super) fn reset_practice(&mut self) {
        self.stop_job(Screen::Quiz);
        self.stop_job(Screen::Example);
        let p = &mut self.practice;
        (p.step, p.quiz, p.lesson) = (0, None, None);
        (p.quiz_problem, p.lesson_problem) = (None, None);
    }

    pub(super) fn run_practice(&mut self, act: Act) {
        match act {
            Act::Next | Act::Back if self.screen == Screen::Example => self.move_lesson(act),
            Act::Next => {
                self.open_step(self.practice.step + 1);
                self.animate(Screen::Learn, Kind::Decode);
            }
            Act::Back => {
                self.open_step(self.practice.step.saturating_sub(1));
                self.focus = Act::Back;
            }
            Act::ReadMode => {
                self.practice.whole = !self.practice.whole;
                (self.focus, self.goal) = (Act::ReadMode, Goal::Anchor);
            }
            Act::Questions => {
                if let Some(quiz) = &mut self.practice.quiz {
                    // Finished before: the same questions from the start.
                    if quiz.question().is_none() {
                        *quiz = Quiz::new(std::mem::take(&mut quiz.questions));
                    }
                } else if self.waiting_on(Screen::Quiz).is_none() {
                    self.write_questions();
                }
                self.go(Screen::Quiz);
            }
            Act::Example => {
                if self.practice.lesson.is_none() && self.waiting_on(Screen::Example).is_none() {
                    self.write_example();
                }
                self.go(Screen::Example);
            }
            Act::Leave => self.go(Screen::Learn),
            Act::ReadAgain(step) => {
                self.go(Screen::Learn);
                self.practice.whole = false;
                self.open_step(step);
            }
            Act::Again => {
                if let Some(quiz) = &mut self.practice.quiz {
                    *quiz = Quiz::new(std::mem::take(&mut quiz.questions));
                    self.point(Screen::Quiz, Act::Answer, Goal::Anchor);
                }
            }
            Act::Answer if self.screen == Screen::Example => self.compare(),
            Act::Compare => self.compare(),
            Act::Answer | Act::CheckAnswer => self.check_answer(),
            Act::DontKnow => {
                if let Some(quiz) = &mut self.practice.quiz
                    && let Some(question) = quiz.questions.get(quiz.at)
                {
                    let check = Check::told(question);
                    quiz.input.clear();
                    self.practice.quiz_problem = None;
                    self.answer_checked(Ok(check));
                }
            }
            Act::NextQuestion => {
                if let Some(quiz) = &mut self.practice.quiz {
                    quiz.at += 1;
                    quiz.input.clear();
                    let next = match quiz.question() {
                        Some(_) => Act::Answer,
                        None => quiz
                            .read_again()
                            .first()
                            .map_or(Act::Leave, |s| Act::ReadAgain(*s)),
                    };
                    self.point(Screen::Quiz, next, Goal::Anchor);
                    self.animate(Screen::Quiz, Kind::Decode);
                }
            }
            Act::LookBack => {
                if let Some(lesson) = &mut self.practice.lesson {
                    lesson.trying = false;
                    self.point(Screen::Example, Act::Next, Goal::Anchor);
                }
            }
            _ => {}
        }
    }

    pub(super) fn retry_practice(&mut self) {
        match self.screen {
            Screen::Example => self.write_example(),
            _ if self.practice.quiz.is_some() => self.check_answer(),
            _ => self.write_questions(),
        }
    }

    pub(super) fn practice_stopped(&mut self) {
        // Stopped while an answer was being checked: the answer is still in the box.
        if self.screen == Screen::Quiz && self.practice.quiz.is_some() {
            self.point(Screen::Quiz, Act::Answer, Goal::Anchor);
        } else {
            self.go(Screen::Learn);
        }
    }

    fn open_step(&mut self, step: usize) {
        self.practice.step = step;
        self.unfold(Screen::Learn, Section::Main);
        self.touch(Screen::Learn);
        let acts = self.actions_on(Screen::Learn);
        // After the last step, Enter goes on to what comes next.
        let next = [Act::Next, Act::Example, Act::Questions];
        let focus = next.into_iter().find(|a| acts.contains(a));
        self.point(Screen::Learn, focus.unwrap_or(Act::ReadMode), Goal::Anchor);
    }

    fn write_questions(&mut self) {
        let Some(e) = self.explanation().cloned() else {
            return;
        };
        self.practice.quiz_problem = None;
        let quizzer = self.practice.quizzer.clone();
        self.start(Screen::Quiz, move |cancel, _| {
            Done::Questions(quizzer.questions(&e, cancel, &mut |_| {}))
        });
        self.doing(Screen::Quiz, "Writing your questions");
        self.point(Screen::Quiz, Act::Stop, Goal::Anchor);
    }

    pub(super) fn questions_ready(&mut self, result: Result<Vec<Question>, Problem>) {
        match result {
            Ok(questions) => {
                self.practice.quiz = Some(Quiz::new(questions));
                self.point(Screen::Quiz, Act::Answer, Goal::Anchor);
                self.animate(Screen::Quiz, Kind::Decode);
            }
            Err(problem) => {
                if !self.needs_setup(&problem) {
                    self.practice.quiz_problem = Some(problem);
                    self.point(Screen::Quiz, Act::Retry, Goal::Focus);
                }
            }
        }
    }

    fn check_answer(&mut self) {
        let (Some(e), Some(quiz)) = (self.explanation().cloned(), &self.practice.quiz) else {
            return;
        };
        let Some(question) = quiz.question().cloned() else {
            return;
        };
        if quiz.input.is_blank() {
            self.set_focus(Act::Answer);
            return;
        }
        let answer = quiz.input.text().trim().to_string();
        let quizzer = self.practice.quizzer.clone();
        self.practice.quiz_problem = None;
        self.start(Screen::Quiz, move |cancel, _| {
            Done::Answer(quizzer.check(&e, &question, &answer, cancel, &mut |_| {}))
        });
        self.doing(Screen::Quiz, "Checking your answer");
        self.point(Screen::Quiz, Act::Stop, Goal::Focus);
    }

    pub(super) fn answer_checked(&mut self, result: Result<Check, Problem>) {
        match result {
            Ok(check) => {
                let effect = match check.verdict {
                    Verdict::Right => Kind::Win,
                    _ => Kind::Decode,
                };
                if let Some(quiz) = &mut self.practice.quiz {
                    quiz.checks.push(check);
                }
                self.point(Screen::Quiz, Act::NextQuestion, Goal::Focus);
                self.animate(Screen::Quiz, effect);
            }
            Err(problem) => {
                if !self.needs_setup(&problem) {
                    self.practice.quiz_problem = Some(problem);
                    self.point(Screen::Quiz, Act::Retry, Goal::Focus);
                }
            }
        }
    }

    fn write_example(&mut self) {
        let Some(e) = self.explanation().cloned() else {
            return;
        };
        self.practice.lesson_problem = None;
        let writer = self.practice.writer.clone();
        self.start(Screen::Example, move |cancel, _| {
            Done::Example(writer.write(&e, cancel, &mut |_| {}))
        });
        self.doing(Screen::Example, "Working out an example");
        self.point(Screen::Example, Act::Stop, Goal::Anchor);
    }

    pub(super) fn example_ready(&mut self, result: Result<Option<Example>, Problem>) {
        match result {
            Ok(Some(example)) => {
                self.practice.lesson = Some(Lesson {
                    example,
                    at: 0,
                    trying: false,
                    input: TextInput::default(),
                    compared: false,
                });
                self.point(Screen::Example, Act::Next, Goal::Anchor);
                self.animate(Screen::Example, Kind::Decode);
            }
            Ok(None) => {
                // On a closer look there is nothing to solve, so it is no longer offered.
                self.no_example();
                if self.screen == Screen::Example {
                    self.go(Screen::Learn);
                }
                self.point(Screen::Learn, Act::Questions, Goal::Focus);
                self.notice = Some("This topic does not suit a worked example.".into());
            }
            Err(problem) => {
                if !self.needs_setup(&problem) {
                    self.practice.lesson_problem = Some(problem);
                    self.point(Screen::Example, Act::Retry, Goal::Focus);
                }
            }
        }
    }

    fn move_lesson(&mut self, act: Act) {
        let Some(lesson) = &mut self.practice.lesson else {
            return;
        };
        let mut focus = act;
        if act == Act::Back {
            lesson.at = lesson.at.saturating_sub(1);
        } else if lesson.at + 1 < lesson.example.steps.len() {
            lesson.at += 1;
        } else {
            lesson.trying = true;
            focus = Act::Answer;
        }
        let goal = if lesson.trying {
            Goal::Anchor
        } else {
            Goal::Focus
        };
        self.point(Screen::Example, focus, goal);
        if act == Act::Next {
            self.animate(Screen::Example, Kind::Decode);
        }
    }

    fn compare(&mut self) {
        if let Some(lesson) = &mut self.practice.lesson {
            lesson.compared = true;
            self.point(Screen::Example, Act::Leave, Goal::Focus);
        }
    }
}
