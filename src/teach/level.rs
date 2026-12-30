//! The five levels of depth.

use serde::{Deserialize, Serialize};

#[derive(
    Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default, Serialize, Deserialize,
)]
pub enum Level {
    // The other names are those that older sessions were saved under.
    #[serde(alias = "One")]
    Elementary = 1,
    #[default]
    #[serde(alias = "Two")]
    Moderate,
    #[serde(alias = "Three", alias = "Four")]
    Advanced,
    Professional,
    #[serde(alias = "Five")]
    Elite,
}

impl Level {
    pub const ALL: [Level; 5] = [
        Level::Elementary,
        Level::Moderate,
        Level::Advanced,
        Level::Professional,
        Level::Elite,
    ];

    pub fn number(self) -> u8 {
        self as u8
    }

    pub fn from_number(n: u8) -> Option<Level> {
        Level::ALL.into_iter().find(|l| l.number() == n)
    }

    pub fn deeper(self) -> Option<Level> {
        Level::from_number(self.number() + 1)
    }

    pub fn simpler(self) -> Option<Level> {
        Level::from_number(self.number() - 1)
    }

    pub fn from_name(name: &str) -> Option<Level> {
        let same = |l: &Level| l.name().eq_ignore_ascii_case(name);
        Level::ALL.into_iter().find(same)
    }

    pub fn name(self) -> &'static str {
        match self {
            Level::Elementary => "Elementary",
            Level::Moderate => "Moderate",
            Level::Advanced => "Advanced",
            Level::Professional => "Professional",
            Level::Elite => "Elite",
        }
    }

    /// Who the level is for.
    pub fn who(self) -> &'static str {
        match self {
            Level::Elementary => "For children.",
            Level::Moderate => "For high school students, and anyone new to a topic.",
            Level::Advanced => "For college, from an associate to a bachelor's degree.",
            Level::Professional => "For graduate school, from a master's degree to a PhD.",
            Level::Elite => "For people who work in the field.",
        }
    }

    /// Who the level is for, as Claude is told.
    pub fn reader(self) -> String {
        match self {
            Level::Elementary => format!("For a child of about 8 to 11 years old. {CARE}"),
            _ => self.who().to_string(),
        }
    }

    /// The most words an explanation may have.
    pub fn max_words(self) -> usize {
        match self {
            Level::Elementary => 150,
            Level::Moderate => 300,
            Level::Advanced => 450,
            Level::Professional => 600,
            Level::Elite => 700,
        }
    }

    /// How many small steps an explanation is split into.
    pub fn steps(self) -> &'static str {
        match self {
            Level::Elementary => "3",
            Level::Moderate => "4 or 5",
            _ => "5 or 6",
        }
    }

    /// How to write for this level.
    pub fn style(self) -> &'static str {
        match self {
            Level::Elementary => "\
- Write for a child of about 8 to 11, as a kind teacher would talk. Never use baby talk, and never talk down.
- Use short sentences, of about 12 words at most, and words that a child of that age reads with ease.
- Say what it is and why it is interesting. Compare it with something a child knows from home, school or play.
- Use a special word only if the topic needs it, and say what it means in the same sentence.
- No formulas and no percentages. Only numbers a child can picture, such as \"as long as three buses\".
- Keep it true. Simpler is fine, wrong is not.",
            Level::Moderate => "\
- Write for a high school student who has not met the topic yet. Start from what school teaches everyone.
- Say what it is and why it matters, then how it works: the main parts, and what causes what.
- Use short, clear sentences. Use the terms a school textbook uses, and say what each one means the first time it appears.
- Include a number, a date or a named example where it helps. Simple formulas are fine.",
            Level::Advanced => "\
- Write for a college student in the subject, somewhere between a first course and a bachelor's degree. Assume school-level knowledge.
- Go into the mechanism: the principles behind it, how the parts interact, and under what conditions it holds.
- Use the subject's standard vocabulary. Define only the terms that a college course would introduce.
- Give a worked figure, formula or specific case, one common misunderstanding, and the main competing accounts if there are any.",
            Level::Professional => "\
- Write for a graduate student in the subject, between a master's degree and a PhD. Assume a full bachelor's degree in it.
- Cover the formal model or the leading theories, their assumptions, and where they break down.
- Compare the main approaches or schools, with the names of the people or papers behind them, and how the evidence for each was gathered.
- Say which questions research has not settled. Use precise technical language, and define only terms from a narrow specialty.",
            Level::Elite => "\
- Write for a professional who works in the field every day. Assume a full education and years of experience. Define nothing that such a reader knows.
- Focus on what practitioners care about: edge cases, trade-offs, quantitative limits, what goes wrong in practice, and current methods and standards.
- Say what is still debated among them, and what they would need to know to decide.
- Use the field's own terms and shorthand freely, and keep the prose dense.",
        }
    }

    /// How to sum up a book for this level.
    pub fn book_style(self) -> String {
        match self {
            Level::Elementary => format!(
                "Write for a child of about 8 to 11. Use short sentences and words that a child of that age reads with ease. Say what a hard word means the first time. {CARE}"
            ),
            Level::Moderate => "Use plain, everyday words and short sentences. If you must use a special word, or a term the book invents, say what it means the first time.".into(),
            Level::Advanced => "Write for a college student. Use the standard terms of the subject, say what a term the book invents means, and show how its parts or arguments build on each other.".into(),
            Level::Professional => "Write for a graduate student. Say how the argument or the story is built, what it assumes, and where it stands among other works and ideas, as far as the material shows it.".into(),
            Level::Elite => "Write for someone who works in the book's field, or with books like it. Leave out what such a reader knows. Focus on what is distinctive, what it rests on, and what follows from it in practice.".into(),
        }
    }

    /// The most words in the overview of a book. Five minutes of reading at a calm 200 words a minute
    /// is 1,000 words, and this leaves time for the main ideas too.
    pub fn max_overview(self) -> usize {
        match self {
            Level::Elementary => 250,
            _ => 500,
        }
    }
}

/// What to mind whenever a child is reading.
const CARE: &str = "On hard subjects, such as war, death, suicide, crime, drugs or sex, say calmly and truthfully what a child needs to know, without frightening or graphic details. When summing up a story or a life, never write that someone ends, or wants to end, their own life: write only that they die, or go away for good. Never explain how to do something dangerous. If something needs heat, blades, electricity, medicine or chemicals, say to do it with a grown-up.";

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn steps_up_and_down_without_falling_off() {
        assert_eq!(Level::default(), Level::Moderate);
        assert_eq!(Level::Elementary.simpler(), None);
        assert_eq!(Level::Elite.deeper(), None);
        assert_eq!(Level::Moderate.deeper(), Some(Level::Advanced));
        assert_eq!(Level::from_number(0), None);
        assert_eq!(Level::from_number(6), None);
    }

    #[test]
    fn older_levels_become_the_nearest_new_one() {
        let old = ["One", "Two", "Three", "Four", "Five"];
        let new = old.map(|name| serde_json::from_value::<Level>(name.into()).unwrap());
        let numbers = new.map(Level::number);
        assert_eq!(numbers, [1, 2, 3, 3, 5]);
        for level in Level::ALL {
            assert_eq!(Level::from_name(&level.name().to_lowercase()), Some(level));
            let saved = serde_json::to_value(level).unwrap();
            assert_eq!(serde_json::from_value::<Level>(saved).unwrap(), level);
        }
    }

    #[test]
    fn only_children_need_care() {
        for level in Level::ALL {
            let careful = level.reader().contains("grown-up") && level.book_style().contains(CARE);
            assert_eq!(careful, level == Level::Elementary);
        }
    }
}
