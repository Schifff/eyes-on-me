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

const OPENING: &str = "It's eight o'clock. Come here. Time for your report.";
const CLEAN: &str = "Not one distraction. I love it when you behave.";
const CAUGHT: &str = "I had to close things far too often. You know which ones.";
const EYES_GOOD: &str = "And you did your eye exercises properly. Clever boy.";
const EYES_BAD: &str = "You skipped my eye breaks. Those pretty eyes are mine. Rest them.";
const CAME_BACK: &str = "You slipped, and you got back up. That's what I like in you.";
const EVENING_OFF: &str = "Now the evening is yours. You've earned it.";
const TOMORROW: &str = "Tomorrow at eight you make it up to me. Understood?";

/// Everything she can say in a report, and in which mood.
#[cfg(test)]
pub fn lines() -> Vec<(&'static str, Grade)> {
    let grades = [Grade::Nothing, Grade::D, Grade::C, Grade::B, Grade::A, Grade::Star];
    let mut all: Vec<_> = grades.into_iter().map(|g| (g.verdict(), g)).collect();
    all.extend([(OPENING, Grade::B), (CLEAN, Grade::A), (CAUGHT, Grade::C), (EYES_GOOD, Grade::A), (EYES_BAD, Grade::C), (CAME_BACK, Grade::A), (EVENING_OFF, Grade::A), (TOMORROW, Grade::C)]);
    all
}

impl Grade {
    fn verdict(self) -> &'static str {
        match self {
            Grade::Star => "Look at me. Excellent. You made me so proud today.",
            Grade::A => "Good boy. You worked hard, and I noticed.",
            Grade::B => "Not bad. But I know what you can do, and this wasn't all of it.",
            Grade::C => "Hmm. I expected more from my man. We'll work on that.",
            Grade::D => "Is that all? I'm not angry. I'm disappointed.",
            Grade::Nothing => "You didn't work for me at all today. I hope you rested, at least.",
        }
    }

    pub fn letter(self) -> &'static str {
        match self {
            Grade::Star => "A+",
            Grade::A => "A",
            Grade::B => "B",
            Grade::C => "C",
            Grade::D => "D",
            Grade::Nothing => "–",
        }
    }

    /// What she writes under it by hand.
    pub fn note(self) -> &'static str {
        match self {
            Grade::Star => "My good boy. ♥",
            Grade::A => "I'm pleased with you. ♥",
            Grade::B => "More of this, please.",
            Grade::C => "Sit straighter tomorrow.",
            Grade::D => "See me tomorrow at 8:00.",
            Grade::Nothing => "I missed you.",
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

    /// What she says, sentence by sentence: at most two remarks, because nobody likes long speeches.
    pub fn speech(&self) -> Vec<&'static str> {
        let grade = self.grade();
        let mut say = vec![OPENING, grade.verdict()];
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
            say.extend(remarks.into_iter().take(2));
        }
        say.push(if grade >= Grade::B { EVENING_OFF } else { TOMORROW });
        say
    }

    /// The rows of the report card.
    pub fn rows(&self) -> [(&'static str, String); 4] {
        let minutes = self.worked / 60;
        let times = |n: u32| if n == 1 { "once".to_string() } else if n == 0 { "never".to_string() } else { format!("{n} times") };
        [
            ("Work", format!("{} h {:02} min", minutes / 60, minutes % 60)),
            ("Caught", times(self.caught)),
            ("Eye breaks", if self.breaks + self.skipped == 0 { "none".to_string() } else { format!("{} of {}", self.breaks, self.breaks + self.skipped) }),
            ("Sprints", if self.sprints == 0 { "none".to_string() } else { format!("{} finished", self.sprints) }),
        ]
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
                assert!((3..=5).contains(&say.len()) && say[0] == OPENING, "{say:?}");
                assert!(!(say.contains(&CLEAN) && d.caught > 0) && !(say.contains(&EYES_GOOD) && say.contains(&EYES_BAD)));
                assert!(say.iter().all(|l| lines().iter().any(|(known, _)| known == l)), "every line must be recorded");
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
