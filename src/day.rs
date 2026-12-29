//! Her diary of your day, and the report she gives you at eight in the evening.
//! No Windows calls here, so it is easy to test.

use crate::memory::Trend;
use crate::settings::Call;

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
    /// How often you took free time
    pub free: u32,
    /// The one thing you wanted to do today, and whether it is done. It has a file of its own.
    pub promise: Option<(String, bool)>,
    /// Compared with the days before. Only known when she gives her report, and not saved.
    pub trend: Trend,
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
    /// She reads this row.
    Row(usize),
    Verdict,
    Closing,
}

// Of two versions she takes turns, day by day.
const OPENING: [&str; 2] = ["Eight o'clock. Stand up straight. Time for your report.", "Come here. Eyes on me. Let's see if you deserve your evening."];
/// Everything she can say in a report, and in which mood.
#[cfg(test)]
pub fn lines() -> Vec<(&'static str, crate::mood::Tone)> {
    use crate::mood::Tone;
    let mut all = Vec::new();
    let grades = [(Grade::Star, Tone::Proud), (Grade::A, Tone::Proud), (Grade::B, Tone::Calm), (Grade::C, Tone::Annoyed), (Grade::D, Tone::Disappointed), (Grade::Nothing, Tone::Sad)];
    for (grade, tone) in grades {
        all.extend(grade.verdict().map(|l| (l, tone)));
        all.push((grade.wish(), if grade >= Grade::A { Tone::Proud } else { Tone::Calm }));
    }
    all.extend(OPENING.map(|l| (l, Tone::Calm)));
    // Every remark that some day can get
    for worked in [0, 600, 4_000, 12_000, 20_000] {
        for (caught, breaks, skipped) in [(0, 0, 0), (2, 0, 1), (9, 2, 1), (0, 1, 3)] {
            let trend = if worked > 5_000 { Trend::Better } else { Trend::Worse };
            let rows = Day { worked, caught, breaks, skipped, sprints: 1, trend, ..Day::default() }.rows();
            all.extend(rows.into_iter().map(|(_, remark, good)| (remark, if good { Tone::Proud } else { Tone::Annoyed })));
        }
    }
    let promised = |kept| Day { promise: Some((String::new(), kept)), ..Day::default() }.rows().into_iter().map(|r| r.1).find(|l| l.contains("promise"));
    all.extend(promised(true).map(|l| (l, Tone::Proud)).into_iter().chain(promised(false).map(|l| (l, Tone::Annoyed))));
    all
}

impl Grade {
    fn verdict(self) -> [&'static str; 2] {
        match self {
            Grade::Star => ["Perfect. Exactly as I told you to. That's my good boy.", "Look at me. You obeyed, and it shows. I'm proud of you."],
            Grade::A => ["Good boy. You did as you were told. Keep it that way.", "Good. I expect this every day now, not just today."],
            Grade::B => ["Acceptable. I didn't pick you to be acceptable. Do better.", "Not bad. But don't smile yet. I wanted more than that."],
            Grade::C => ["I'm not impressed. You know exactly what I expect of you.", "Look at me when I'm talking. That was lazy, and you know it."],
            Grade::D => ["Is that all? Tomorrow you'll meet my really strict side.", "Disappointing. You're lucky that you're mine."],
            Grade::Nothing => ["Nothing? Not one minute? You'd better have a good excuse.", "You didn't work at all. We'll talk about that tomorrow."],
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

    pub fn stamp(self, call: Call) -> &'static str {
        match self {
            Grade::Star => ["MY GOOD BOY", "MY GOOD GIRL", "ALL MINE"][call as usize],
            Grade::A => ["GOOD BOY", "GOOD GIRL", "VERY GOOD"][call as usize],
            Grade::B => "DO BETTER",
            Grade::C => "BEHAVE",
            Grade::D => "NOT IMPRESSED",
            Grade::Nothing => "EXPLAIN YOURSELF",
        }
    }

    /// Her last words.
    pub fn wish(self) -> &'static str {
        match self {
            Grade::Star => "The evening is yours. I decided that. You may thank me.",
            Grade::A => "You're dismissed. But come here first. That wasn't a question.",
            Grade::B => "Tomorrow you give me one hour more. Say yes.",
            Grade::C => "Tomorrow you behave from the first minute. Understood?",
            Grade::D => "Tomorrow you start again, and I watch every single minute.",
            Grade::Nothing => "Go and rest. Tomorrow you work, and I won't discuss it.",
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

    /// What she tells you: something about every row of her letter, and then what she thinks of you.
    pub fn speech(&self) -> Vec<(Part, &'static str)> {
        let mut say = vec![(Part::Opening, OPENING[self.date as usize % 2])];
        say.extend(self.rows().into_iter().enumerate().map(|(i, (_, note, _))| (Part::Row(i), note)));
        say.extend([(Part::Verdict, self.grade().verdict()[self.date as usize % 2]), (Part::Closing, self.grade().wish())]);
        say
    }

    /// The rows of her letter: what you did, what she says about it, and whether it earns a full heart.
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
                0 => (format!("You worked {worked} for me"), "That was a warm-up, darling, not a day.", false),
                1..=2 => (format!("You worked {worked} for me"), "Too short. I decide when you're done.", false),
                3..=4 => (format!("You worked {worked} for me"), "Good. See what happens when you listen to me?", true),
                _ => (format!("You worked {worked} for me"), "That's my man.", true),
            },
            match self.caught {
                0 => ("You looked at nobody but me".to_string(), "Exactly how I like it.", true),
                1..=4 => (format!("I caught you {}", times(self.caught)), "I see everything. Don't test me.", self.caught < 3),
                _ => (format!("I caught you {}", times(self.caught)), "Did you think I wouldn't notice? Cute.", false),
            },
            match (self.breaks, self.breaks + self.skipped) {
                (_, 0) => ("No eye breaks today".to_string(), "Tomorrow you take them. I insist.", true),
                (0, _) => ("You skipped all my eye breaks".to_string(), "Those eyes are mine. You don't get to ruin them.", false),
                (done, all) => (format!("You rested your eyes {}", times(done)), if done * 2 >= all { "Good. Those pretty eyes are mine." } else { "Not enough. Those pretty eyes are mine." }, done * 2 >= all),
            },
        ];
        if self.sprints > 0 {
            rows.push((format!("You made it up to me {}", times(self.sprints)), "Good. You know how to say sorry.", true));
        }
        if let Some((what, kept)) = &self.promise {
            let short: String = if what.chars().count() > 30 { what.chars().take(29).chain(['\u{2026}']).collect() } else { what.clone() };
            rows.push((format!("\u{201c}{short}\u{201d}"), if *kept { "And you kept your promise. Good. I like that." } else { "You promised me this one. Tomorrow you start with it." }, *kept));
        }
        match self.trend {
            Trend::Better => rows.push(("More than on your usual day".to_string(), "Better than usual. I noticed. I always notice.", true)),
            Trend::Worse => rows.push(("Less than on your usual day".to_string(), "You've done much better for me before. I remember it.", false)),
            Trend::Usual => {}
        }
        rows
    }

    /// A new day begins with an empty page.
    pub fn turn_page(&mut self, today: u32) {
        if self.date != today {
            *self = Day { date: today, ..Day::default() };
        }
    }

    /// Once a day, in the three hours from the one you have chosen.
    pub fn is_due(&self, hour: u16, from: u16) -> bool {
        !self.reported && (from..(from + 3).min(24)).contains(&hour)
    }

    pub fn write(&self) -> String {
        format!("{} {} {} {} {} {} {} {} {}", self.date, self.worked, self.caught, self.breaks, self.perfect, self.skipped, self.sprints, self.reported as u32, self.free)
    }

    pub fn read(text: &str) -> Option<Day> {
        let n: Vec<u32> = text.split_whitespace().map(|p| p.parse().ok()).collect::<Option<_>>()?;
        let (&[date, worked, caught, breaks, perfect, skipped, sprints, reported], rest) = n.split_first_chunk::<8>()?;
        // Days from before there was free time have one number less.
        let free = match rest {
            [] => 0,
            [free] => *free,
            _ => return None,
        };
        // No day has more than 86400 seconds, and nobody takes thousands of breaks.
        (worked <= 86_400 && [caught, breaks, perfect, skipped, sprints, free].iter().all(|&n| n <= 10_000)).then_some(Day { date, worked, caught, breaks, perfect, skipped, sprints, reported: reported != 0, free, promise: None, trend: Trend::Usual })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn day(hours: f32, caught: u32, breaks: u32, perfect: u32, skipped: u32, sprints: u32) -> Day {
        Day { date: 20261228, worked: (hours * 3600.0) as u32, caught, breaks, perfect, skipped, sprints, ..Day::default() }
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
    fn a_day_without_eye_breaks_is_neither_praised_nor_punished_for_it() {
        let score = |breaks, perfect, skipped| day(3.0, 1, breaks, perfect, skipped, 0).score();
        assert!(score(0, 0, 0).is_finite());
        assert!(score(0, 0, 3) < score(0, 0, 0) && score(0, 0, 0) < score(3, 3, 0));
        assert!(score(3, 0, 0) < score(3, 3, 0), "doing it properly is worth more");
    }

    #[test]
    fn every_report_is_short_and_fits_the_day() {
        for worked in [0.0, 0.5, 2.0, 7.0] {
            for n in 0..256u32 {
                let d = day(worked, n & 7, (n >> 3) & 3, ((n >> 3) & 3).min(n >> 5 & 1), (n >> 5) & 3, n >> 7);
                let say = d.speech();
                assert!((6..=7).contains(&say.len()) && say.is_sorted_by(|a, b| a.0 <= b.0) && say[0].0 == Part::Opening && say[say.len() - 2].0 == Part::Verdict, "{say:?}");
                assert!(say.iter().all(|(_, l)| lines().iter().any(|(known, _)| known == l)), "every line must be recorded");
                assert_eq!(Day::read(&d.write()), Some(d));
            }
        }
    }

    #[test]
    fn a_promise_is_in_the_letter() {
        assert_eq!(day(3.0, 0, 0, 0, 0, 0).rows().len(), 3);
        for kept in [true, false] {
            let d = Day { promise: Some(("Finish the third chapter of the long book".into(), kept)), ..day(3.0, 0, 0, 0, 0, 0) };
            let rows = d.rows();
            assert!(rows.len() == 4 && rows[3].2 == kept && rows[3].0.chars().count() <= 32, "{rows:?}");
            assert!(d.speech().iter().all(|(_, l)| lines().iter().any(|(known, _)| known == l)));
        }
        assert_eq!(Day::read("20261228 60 1 1 1 1 1 0").map(|d| (d.worked, d.free)), Some((60, 0)), "from before");
        assert_eq!(Day::read("20261228 60 1 1 1 1 1 0 2").map(|d| d.free), Some(2));
    }

    #[test]
    fn comes_once_in_the_evening() {
        let mut d = day(5.0, 0, 0, 0, 0, 0);
        assert!(!d.is_due(19, 20) && d.is_due(20, 20) && d.is_due(22, 20) && !d.is_due(23, 20) && !d.is_due(3, 20));
        assert!(d.is_due(23, 23) && !d.is_due(0, 23) && d.is_due(17, 16));
        d.reported = true;
        assert!(!d.is_due(20, 20));
        d.turn_page(20261228);
        assert!(d.reported && d.worked > 0);
        d.turn_page(20261229);
        assert_eq!(d, Day { date: 20261229, ..Day::default() });
        for broken in ["", "1 2 3", "x 1 1 1 1 1 1 1", "1 99999999 1 1 1 1 1 0", "1 1 1 1 1 1 1 1 1 1", "-1 1 1 1 1 1 1 1"] {
            assert_eq!(Day::read(broken), None, "{broken}");
        }
    }
}
