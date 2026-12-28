//! Her diary of your day, and the report she gives you at eight in the evening.
//! No Windows calls here, so it is easy to test.

/// This much work in a day is worth full marks. Nobody works twelve hours with full attention.
const FULL_DAY: f32 = 6.0 * 3600.0;

#[derive(Clone, Default, PartialEq, Debug)]
pub struct Day {
    /// Year, month and day as one number, like 20261228.
    pub date: u32,
    /// Seconds.
    pub worked: u32,
    pub caught: u32,
    pub breaks: u32,
    /// Breaks in which you followed every step, and breaks ended by holding Esc.
    pub perfect: u32,
    pub skipped: u32,
    pub sprints: u32,
    pub reported: bool,
}

#[derive(Clone, Copy, PartialEq, PartialOrd, Debug)]
pub enum Grade {
    Nothing,
    D,
    C,
    B,
    A,
    Star,
}

/// The parts of her speech. What she writes keeps pace with them.
#[derive(Clone, Copy, PartialEq, PartialOrd, Debug)]
pub enum Part {
    Opening,
    Remark,
    Verdict,
    Closing,
}

// Of two versions she takes turns, day by day.
const OPENING: [&str; 2] = ["Eight o'clock, darling. Come here, I wrote you something.", "There's my boy. Come closer. I wrote you a little letter."];
const CLEAN: &str = "Not one distraction. You can behave, when I watch you.";
const CAUGHT: &str = "And who were you looking at all day? Eyes on me, darling.";
const EYES_GOOD: &str = "You did your eye exercises so nicely. Clever boy.";
const EYES_BAD: &str = "You skipped my eye breaks. I need those pretty eyes, you know.";
const CAME_BACK: &str = "You slipped, and you got right back up. I love that in you.";
const EVENING_OFF: [&str; 2] = ["Now the evening is yours. Go on, before I change my mind.", "Now come here and cuddle. That wasn't a question, my love."];
const TOMORROW: [&str; 2] = ["I'm not angry. Come here, you can make it up to me tomorrow.", "Rest now, my love. I'll be here tomorrow. I'm not letting go."];

/// Everything she can say in a report, and in which mood.
#[cfg(test)]
pub fn lines() -> Vec<(&'static str, crate::mood::Tone)> {
    use crate::mood::Tone;
    let mut all = Vec::new();
    for (grade, tone) in [(Grade::Star, Tone::Happy), (Grade::A, Tone::Proud), (Grade::B, Tone::Happy), (Grade::C, Tone::Calm), (Grade::D, Tone::Calm), (Grade::Nothing, Tone::Calm)] {
        all.extend(grade.verdict().map(|l| (l, tone)));
    }
    all.extend(OPENING.map(|l| (l, Tone::Happy)));
    all.extend(EVENING_OFF.map(|l| (l, Tone::Happy)));
    all.extend(TOMORROW.map(|l| (l, Tone::Calm)));
    all.extend([(CLEAN, Tone::Proud), (CAUGHT, Tone::Calm), (EYES_GOOD, Tone::Proud), (EYES_BAD, Tone::Calm), (CAME_BACK, Tone::Proud)]);
    all
}

impl Grade {
    fn verdict(self) -> [&'static str; 2] {
        match self {
            Grade::Star => ["Oh, look at that. My perfect boy. I could just eat you up.", "I'm so proud, I drew you a crown. Don't get cocky."],
            Grade::A => ["Good boy. Come here, you've earned my very best smile.", "Mm, good boy. I knew there was a reason I picked you."],
            Grade::B => ["Mm, cute. You tried for me today. I like it when you try.", "Not bad, handsome. I saw you trying, and I liked it."],
            Grade::C => ["Hmm. You're lucky you're so cute. And lucky you're mine.", "My sweet troublemaker. What am I going to do with you?"],
            Grade::D => ["Oh, darling. Is that all? Good thing I love you anyway.", "You were a handful today. Still mine, though. Always mine."],
            Grade::Nothing => ["You didn't work today? Then I hope you missed me, at least.", "No work at all? I hope you rested. And thought about me."],
        }
    }

    /// For the diary.
    pub fn letter(self) -> &'static str {
        match self {
            Grade::Star => "A+",
            Grade::A => "A",
            Grade::B => "B",
            Grade::C => "C",
            Grade::D => "D",
            Grade::Nothing => "-",
        }
    }

    pub fn stamp(self) -> &'static str {
        match self {
            Grade::Star => "MY PERFECT BOY",
            Grade::A => "MY GOOD BOY",
            Grade::B => "CUTE. ALL MINE.",
            Grade::C => "MY TROUBLEMAKER",
            Grade::D => "STILL MINE",
            Grade::Nothing => "I MISSED YOU",
        }
    }

    /// How her letter ends.
    pub fn wish(self) -> &'static str {
        match self {
            Grade::Star => "Now come here. I'll play with your hair and you'll let me. You've earned it.",
            Grade::A => "Come and put your head on my shoulder. No, you don't get to say no.",
            Grade::B => "I'm keeping you. Come here, and tell me about your day while I hold you.",
            Grade::C => "I should be cross with you. Come here anyway. Nobody else gets to have you.",
            Grade::D => "Bad days don't scare me, you're mine on those too. Come here. Now.",
            Grade::Nothing => "Next time tell me when you're resting. I want to hold your hand meanwhile.",
        }
    }
}

impl Day {
    pub fn score(&self) -> f32 {
        let work = (self.worked as f32 / FULL_DAY).min(1.0) * 70.0;
        let discipline = (20.0 - self.caught as f32 * 3.0).max(-10.0);
        let all = self.breaks + self.skipped;
        let eyes = if all == 0 { 5.0 } else { 10.0 * (self.perfect as f32 + 0.6 * (self.breaks - self.perfect.min(self.breaks)) as f32) / all as f32 };
        let effort = (self.sprints as f32 * 3.0).min(6.0);
        (work + discipline + eyes + effort).clamp(0.0, 100.0)
    }

    pub fn grade(&self) -> Grade {
        // Being good for five minutes is no working day.
        match (self.worked, self.score()) {
            (0..60, _) => Grade::Nothing,
            (60..3600, _) => Grade::D,
            (_, s) if s >= 88.0 => Grade::Star,
            (_, s) if s >= 70.0 => Grade::A,
            (_, s) if s >= 50.0 => Grade::B,
            (_, s) if s >= 32.0 => Grade::C,
            _ => Grade::D,
        }
    }

    /// How full the heart on her letter is, in percent.
    pub fn level(&self) -> f32 {
        if self.grade() == Grade::Nothing { 0.0 } else { self.score() }
    }

    /// What she says, sentence by sentence: at most two remarks, because nobody likes long speeches.
    pub fn speech(&self) -> Vec<(Part, &'static str)> {
        let (grade, version) = (self.grade(), self.date as usize % 2);
        let mut say = vec![(Part::Opening, OPENING[version])];
        if grade > Grade::Nothing {
            let mut remarks = Vec::new();
            if self.caught >= 5 {
                remarks.push(CAUGHT);
            } else if self.caught == 0 && self.worked >= 3600 {
                remarks.push(CLEAN);
            }
            if self.sprints > 0 {
                remarks.push(CAME_BACK);
            }
            if self.skipped > self.breaks {
                remarks.push(EYES_BAD);
            } else if self.perfect >= 2 && self.perfect * 2 >= self.breaks {
                remarks.push(EYES_GOOD);
            }
            say.extend(remarks.into_iter().take(2).map(|r| (Part::Remark, r)));
        }
        say.push((Part::Verdict, grade.verdict()[version]));
        say.push((Part::Closing, if grade >= Grade::B { EVENING_OFF } else { TOMORROW }[version]));
        say
    }

    /// The rows of her letter: what you did, what she thinks of it, and whether it earns a full heart.
    pub fn rows(&self) -> Vec<(String, &'static str, bool)> {
        let (hours, minutes) = (self.worked / 3600, self.worked / 60 % 60);
        let times = |n: u32| match n {
            1 => "once".to_string(),
            2 => "twice".to_string(),
            n => format!("{n} times"),
        };
        let worked = if hours == 0 { format!("{minutes} min") } else { format!("{hours} h {minutes:02} min") };
        let mut rows = vec![
            match hours {
                0 if self.worked < 60 => ("You didn't work today".to_string(), "Were you hiding from me, darling?", false),
                0 => (format!("You worked {worked} for me"), "Playing hard to get, are we?", false),
                1..=2 => (format!("You worked {worked} for me"), "I could watch you for longer, you know.", false),
                3..=4 => (format!("You worked {worked} for me"), "You're handsome when you concentrate.", true),
                _ => (format!("You worked {worked} for me"), "Mmm. That's my man.", true),
            },
            match self.caught {
                0 => ("You looked at nobody but me".to_string(), "Exactly how I like it.", true),
                1..=4 => (format!("I caught you {}", times(self.caught)), "I see everything. It's because I care.", self.caught < 3),
                _ => (format!("I caught you {}", times(self.caught)), "If you want my attention, just ask.", false),
            },
            match (self.breaks, self.breaks + self.skipped) {
                (_, 0) => ("No eye breaks today".to_string(), "Then look at me instead. Longer.", true),
                (0, _) => ("You skipped all my eye breaks".to_string(), "Those pretty eyes are mine. Be nice to them.", false),
                (done, all) => (format!("You rested your eyes {}", times(done)), if done * 2 >= all { "Good. Those pretty eyes are mine." } else { "Not enough. Those pretty eyes are mine." }, done * 2 >= all),
            },
        ];
        if self.sprints > 0 {
            rows.push((format!("You made it up to me {}", times(self.sprints)), "I melt a little when you do that.", true));
        }
        rows
    }

    /// A new day begins with an empty page.
    pub fn turn_page(&mut self, today: u32) {
        if self.date != today {
            *self = Day { date: today, ..Day::default() };
        }
    }

    /// From eight to eleven in the evening, once a day.
    pub fn is_due(&self, hour: u16) -> bool {
        !self.reported && (20..23).contains(&hour)
    }

    pub fn write(&self) -> String {
        format!("{} {} {} {} {} {} {} {}", self.date, self.worked, self.caught, self.breaks, self.perfect, self.skipped, self.sprints, self.reported as u32)
    }

    pub fn read(text: &str) -> Option<Day> {
        let n: Vec<u32> = text.split_whitespace().map(|p| p.parse().ok()).collect::<Option<_>>()?;
        let &[date, worked, caught, breaks, perfect, skipped, sprints, reported] = n.as_slice() else { return None };
        // No day has more than 86400 seconds, and nobody takes thousands of breaks.
        (worked <= 86_400 && [caught, breaks, perfect, skipped, sprints].iter().all(|&n| n <= 10_000)).then_some(Day { date, worked, caught, breaks, perfect, skipped, sprints, reported: reported != 0 })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn day(hours: f32, caught: u32, breaks: u32, perfect: u32, skipped: u32, sprints: u32) -> Day {
        Day { date: 20261228, worked: (hours * 3600.0) as u32, caught, breaks, perfect, skipped, sprints, reported: false }
    }

    #[test]
    fn grades_are_fair() {
        assert_eq!(day(6.5, 0, 8, 7, 0, 0).grade(), Grade::Star);
        assert_eq!(day(5.0, 2, 6, 4, 1, 0).grade(), Grade::A);
        assert_eq!(day(3.5, 3, 4, 1, 2, 0).grade(), Grade::B);
        assert_eq!(day(2.0, 5, 2, 0, 3, 1).grade(), Grade::C);
        assert_eq!(day(1.2, 9, 0, 0, 3, 0).grade(), Grade::D);
        assert_eq!(day(0.3, 0, 1, 1, 0, 0).grade(), Grade::D, "twenty good minutes are no day");
        assert_eq!(day(0.0, 0, 0, 0, 0, 0).grade(), Grade::Nothing);
        // More work never makes it worse, more distractions never better.
        for h in 1..12 {
            assert!(day(h as f32 + 1.0, 3, 2, 1, 1, 0).score() >= day(h as f32, 3, 2, 1, 1, 0).score());
            assert!(day(4.0, h + 1, 2, 1, 1, 0).score() <= day(4.0, h, 2, 1, 1, 0).score());
        }
    }

    #[test]
    fn every_report_is_short_and_fits_the_day() {
        for worked in [0.0, 0.5, 2.0, 7.0] {
            for n in 0..256u32 {
                let d = day(worked, n & 7, (n >> 3) & 3, ((n >> 3) & 3).min(n >> 5 & 1), (n >> 5) & 3, n >> 7);
                let say = d.speech();
                let has = |line| say.iter().any(|(_, l)| *l == line);
                assert!((3..=5).contains(&say.len()) && say.is_sorted_by(|a, b| a.0 <= b.0) && say[0].0 == Part::Opening && say[say.len() - 2].0 == Part::Verdict, "{say:?}");
                assert!(!(has(CLEAN) && d.caught > 0) && !(has(EYES_GOOD) && has(EYES_BAD)));
                assert!(say.iter().all(|(_, l)| lines().iter().any(|(known, _)| known == l)), "every line must be recorded");
                assert_eq!(Day::read(&d.write()), Some(d));
            }
        }
    }

    #[test]
    fn comes_once_in_the_evening() {
        let mut d = day(5.0, 0, 0, 0, 0, 0);
        assert!(!d.is_due(19) && d.is_due(20) && d.is_due(22) && !d.is_due(23) && !d.is_due(3));
        d.reported = true;
        assert!(!d.is_due(20));
        d.turn_page(20261228);
        assert!(d.reported && d.worked > 0);
        d.turn_page(20261229);
        assert_eq!(d, Day { date: 20261229, ..Day::default() });
        for broken in ["", "1 2 3", "x 1 1 1 1 1 1 1", "1 99999999 1 1 1 1 1 0", "1 1 1 1 1 1 1 1 1", "-1 1 1 1 1 1 1 1"] {
            assert_eq!(Day::read(broken), None, "{broken}");
        }
    }
}
