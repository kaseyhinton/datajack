//! The five levels of depth.

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default)]
pub enum Level {
    #[default]
    One = 1,
    Two,
    Three,
    Four,
    Five,
}

impl Level {
    pub const ALL: [Level; 5] = [
        Level::One,
        Level::Two,
        Level::Three,
        Level::Four,
        Level::Five,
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

    pub fn name(self) -> &'static str {
        match self {
            Level::One => "Plain words",
            Level::Two => "High school",
            Level::Three => "Early college",
            Level::Four => "Late college",
            Level::Five => "Professional",
        }
    }

    /// Who the level is for.
    pub fn who(self) -> &'static str {
        match self {
            Level::One => "For anyone meeting the topic for the first time.",
            Level::Two => "For someone who knows the basics from school.",
            Level::Three => "For someone taking a first college course in the subject.",
            Level::Four => "For someone close to finishing a degree in the subject.",
            Level::Five => "For someone who works in the field.",
        }
    }

    /// The most words an explanation may have.
    pub fn max_words(self) -> usize {
        match self {
            Level::One => 200,
            Level::Two => 300,
            Level::Three => 420,
            Level::Four => 560,
            Level::Five => 700,
        }
    }

    /// How many small steps an explanation is split into.
    pub fn steps(self) -> &'static str {
        match self {
            Level::One => "3 or 4",
            Level::Two => "4 or 5",
            _ => "5 or 6",
        }
    }

    /// How to write for this level.
    pub fn style(self) -> &'static str {
        match self {
            Level::One => "\
- Write for someone who has never met the topic, as if talking to a bright 12-year-old. Do not talk down.
- Use short sentences and everyday words.
- Say what it is, why it matters, and give one concrete example or comparison from daily life.
- If you must use a special word, say what it means in the same sentence, the first time it appears. This includes words that experts think are common.",
            Level::Two => "\
- Write for a high school student who already has the plain-words idea. Do not spend words on that again.
- Explain how it works: the main parts, and what causes what.
- Use the terms a school textbook uses, and say what each one means the first time it appears.
- Include a number, a date or a named example where it helps. Simple formulas are fine.",
            Level::Three => "\
- Write for a student in a first college course on the subject. Assume school-level knowledge.
- Go into the mechanism: the principles behind it, how the parts interact, and under what conditions it holds.
- Use the subject's standard vocabulary. Define only the terms that a first course would introduce.
- Give a worked figure, formula or specific case, and one common misunderstanding.",
            Level::Four => "\
- Write for a student near the end of a degree in the subject. Assume the standard vocabulary and the introductory theory.
- Cover the formal model or the leading accounts, their assumptions, and where they break down.
- Compare the main competing approaches or interpretations, with names.
- Use precise technical language, and define only terms from specialised courses.",
            Level::Five => "\
- Write for a professional or researcher in the field. Assume a full degree and working experience. Define nothing that such a reader knows.
- Focus on what practitioners care about: edge cases, trade-offs, quantitative limits, methods and current practice.
- Say what is still unsettled or debated, and what the evidence looks like.
- Use the field's own terms and shorthand freely, and keep the prose dense.",
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn steps_up_and_down_without_falling_off() {
        assert_eq!(Level::default().number(), 1);
        assert_eq!(Level::One.simpler(), None);
        assert_eq!(Level::Five.deeper(), None);
        assert_eq!(Level::Two.deeper(), Some(Level::Three));
        assert_eq!(Level::from_number(0), None);
        assert_eq!(Level::from_number(6), None);
    }
}
