//! Where your day went: how long you used which program and which site, in working hours. It stays on this PC, and only
//! today is kept. No Windows calls here, so it is easy to test.

use std::collections::BTreeMap;

#[derive(Default)]
pub struct Hours {
    date: u32,
    seconds: BTreeMap<String, u32>,
}

impl Hours {
    /// What `write` has written, if that was on this day.
    pub fn read(text: &str, date: u32) -> Hours {
        let mut lines = text.lines();
        let same = lines.next().and_then(|l| l.split_whitespace().last()?.parse().ok()) == Some(date);
        let line = |l: &str| {
            let (minutes, name) = l.trim().split_once(" min  ")?;
            Some((name.to_string(), minutes.parse::<u32>().ok()?.min(24 * 60) * 60))
        };
        Hours { date, seconds: if same { lines.filter_map(line).collect() } else { BTreeMap::new() } }
    }

    /// Call once per second. Gives the text for the file once in a minute.
    pub fn tick(&mut self, name: &str, date: u32) -> Option<String> {
        if self.date != date {
            *self = Hours { date, ..Hours::default() };
        }
        *self.seconds.entry(name.to_string()).or_default() += 1;
        (self.seconds.values().sum::<u32>() % 60 == 0).then(|| self.write())
    }

    /// The longest first. Less than a minute is not worth a line.
    pub fn write(&self) -> String {
        let mut all: Vec<_> = self.seconds.iter().filter(|(_, s)| **s >= 60).collect();
        all.sort_by_key(|(_, s)| std::cmp::Reverse(**s));
        let lines: String = all.iter().map(|(name, s)| format!("{:>4} min  {name}\r\n", *s / 60)).collect();
        format!("Where your working hours went on {}\r\n{lines}", self.date)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn adds_up_and_survives_a_restart() {
        let mut h = Hours::default();
        let texts = (0..300).filter_map(|i| h.tick(if i % 3 == 0 { "github.com" } else { "Code" }, 20261229)).count();
        assert_eq!(texts, 5);
        h.tick("a moment", 20261229);
        let text = h.write();
        assert_eq!(text, "Where your working hours went on 20261229\r\n   3 min  Code\r\n   1 min  github.com\r\n");
        assert_eq!(Hours::read(&text, 20261229).write(), text);
        assert_eq!(Hours::read(&text, 20261230).seconds.len(), 0, "yesterday is over");
        h.tick("Code", 20261230);
        assert_eq!(h.seconds.len(), 1);
        for broken in ["", "x", "Where 20261229\nx min  a\n-3 min  b\n\n99999999999 min  c"] {
            assert!(Hours::read(broken, 20261229).seconds.is_empty());
        }
    }
}
