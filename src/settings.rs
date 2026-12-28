//! What you can choose yourself: working days and hours, breaks, the evening report and bedtime.
//! No windows here, so it is easy to test. The window that shows it is in settings_window.rs.

use crate::{journal, mood::Activity};
use std::{fmt::Write, fs, sync::RwLock};

/// An hour on a day of the week. 0 is Monday.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct When {
    pub hour: u16,
    pub day: usize,
}

/// Only for tests: some Monday.
#[cfg(test)]
impl From<u16> for When {
    fn from(hour: u16) -> When {
        When { hour, day: 0 }
    }
}

pub const DAYS: [&str; 7] = ["Mon", "Tue", "Wed", "Thu", "Fri", "Sat", "Sun"];

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Settings {
    pub days: [bool; 7],
    /// Working hours, as full hours: from the first one up to the second one
    pub work: (u16, u16),
    /// From this hour on chess is allowed.
    pub chess_from: u16,
    pub eye_breaks: bool,
    pub long_breaks: bool,
    /// Minutes at the screen before a break
    pub break_every: u16,
    pub report: bool,
    pub report_at: u16,
    pub remind: bool,
    /// Minutes since midnight
    pub remind_at: u16,
    pub power_off: bool,
    pub power_off_at: u16,
}

impl Default for Settings {
    /// As agreed on in December 2026. Turning the PC off stays switched off until you want it.
    fn default() -> Settings {
        Settings { days: [true; 7], work: (8, 20), chess_from: 18, eye_breaks: true, long_breaks: true, break_every: 20, report: true, report_at: 20, remind: true, remind_at: 23 * 60 + 30, power_off: false, power_off_at: 90 }
    }
}

static CURRENT: RwLock<Option<Settings>> = RwLock::new(None);

/// What counts at the moment.
pub fn get() -> Settings {
    CURRENT.read().ok().and_then(|s| *s).unwrap_or_default()
}

fn path() -> std::path::PathBuf {
    journal::file("-settings")
}

pub fn load() {
    let found = Settings::read(&fs::read_to_string(path()).unwrap_or_default());
    if let Ok(mut current) = CURRENT.write() {
        *current = Some(found);
    }
}

/// Counts at once. If the file cannot be written, it still counts until she quits.
pub fn set(new: Settings) {
    if let Ok(mut current) = CURRENT.write() {
        *current = Some(new);
    }
    if let Err(e) = fs::write(path(), new.write()) {
        journal::note(&format!("the settings could not be saved: {e}"));
    }
}

/// Everything in the window that can be changed.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Item {
    Day(usize),
    WorkFrom,
    WorkTo,
    ChessFrom,
    EyeBreaks,
    LongBreaks,
    BreakEvery,
    Report,
    ReportAt,
    Remind,
    RemindAt,
    PowerOff,
    PowerOffAt,
}

/// Nights are counted from noon, so that 1:30 comes after 23:30.
const NOON: u16 = 12 * 60;
const DAY: u16 = 24 * 60;

impl Settings {
    pub fn is_working(&self, when: When) -> bool {
        self.days.get(when.day).copied().unwrap_or(true) && (self.work.0..self.work.1).contains(&when.hour)
    }

    pub fn forbids(&self, activity: Activity, when: When) -> bool {
        match activity {
            Activity::Social | Activity::Fun => self.is_working(when),
            Activity::Chess => self.is_working(when) && when.hour < self.chess_from,
            _ => false,
        }
    }

    /// For switches: whether it is on. None for numbers.
    pub fn is_on(&self, item: Item) -> Option<bool> {
        match item {
            Item::Day(day) => self.days.get(day).copied(),
            Item::EyeBreaks => Some(self.eye_breaks),
            Item::LongBreaks => Some(self.long_breaks),
            Item::Report => Some(self.report),
            Item::Remind => Some(self.remind),
            Item::PowerOff => Some(self.power_off),
            _ => None,
        }
    }

    /// For numbers: as you read it. Empty for switches.
    pub fn shown(&self, item: Item) -> String {
        let clock = |minutes: u16| format!("{}:{:02}", minutes / 60, minutes % 60);
        match item {
            Item::WorkFrom => clock(self.work.0 * 60),
            Item::WorkTo => clock(self.work.1 * 60),
            Item::ChessFrom => clock(self.chess_from * 60),
            Item::BreakEvery => format!("{} min", self.break_every),
            Item::ReportAt => clock(self.report_at * 60),
            Item::RemindAt => clock(self.remind_at),
            Item::PowerOffAt => clock(self.power_off_at),
            _ => String::new(),
        }
    }

    /// Flips a switch, or moves a number one step up or down. The result always makes sense: work cannot end before it
    /// begins, and so on.
    pub fn change(mut self, item: Item, up: bool) -> Settings {
        let step = |value: u16, by: u16| if up { value.saturating_add(by) } else { value.saturating_sub(by) };
        // From eight in the evening until five in the morning
        let night = |minutes: u16| {
            let from_noon = (minutes + DAY - NOON) % DAY;
            (step(from_noon, 30).clamp(8 * 60, 17 * 60) + NOON) % DAY
        };
        match item {
            Item::Day(day) => {
                if let Some(d) = self.days.get_mut(day) {
                    *d = !*d;
                }
            }
            Item::EyeBreaks => self.eye_breaks = !self.eye_breaks,
            Item::LongBreaks => self.long_breaks = !self.long_breaks,
            Item::Report => self.report = !self.report,
            Item::Remind => self.remind = !self.remind,
            Item::PowerOff => self.power_off = !self.power_off,
            Item::WorkFrom => self.work.0 = step(self.work.0, 1),
            Item::WorkTo => self.work.1 = step(self.work.1, 1).max(self.work.0 + 1),
            Item::ChessFrom => self.chess_from = step(self.chess_from, 1),
            Item::BreakEvery => self.break_every = step(self.break_every, 5),
            Item::ReportAt => self.report_at = step(self.report_at, 1),
            Item::RemindAt => self.remind_at = night(self.remind_at),
            Item::PowerOffAt => self.power_off_at = night(self.power_off_at),
        }
        self.sensible()
    }

    fn sensible(mut self) -> Settings {
        self.work.1 = self.work.1.clamp(1, 24);
        self.work.0 = self.work.0.min(self.work.1 - 1);
        self.chess_from = self.chess_from.clamp(self.work.0, self.work.1);
        self.break_every = self.break_every.clamp(10, 90);
        self.report_at = self.report_at.clamp(12, 23);
        self.remind_at %= DAY;
        self.power_off_at %= DAY;
        // Never in the middle of the day, whatever the file says
        let at_night = |m: u16| (8 * 60..=17 * 60).contains(&((m + DAY - NOON) % DAY));
        if !at_night(self.remind_at) {
            self.remind_at = Settings::default().remind_at;
        }
        if !at_night(self.power_off_at) {
            self.power_off_at = Settings::default().power_off_at;
        }
        self
    }

    pub fn write(&self) -> String {
        let mut out = String::new();
        let days: Vec<&str> = DAYS.iter().zip(self.days).filter(|d| d.1).map(|d| *d.0).collect();
        let _ = writeln!(out, "days = {}", days.join(" "));
        let numbers = [("work from", self.work.0), ("work to", self.work.1), ("chess from", self.chess_from), ("break every", self.break_every), ("report at", self.report_at), ("remind at", self.remind_at), ("power off at", self.power_off_at)];
        let switches = [("eye breaks", self.eye_breaks), ("long breaks", self.long_breaks), ("report", self.report), ("remind", self.remind), ("power off", self.power_off)];
        numbers.iter().for_each(|(name, n)| { let _ = writeln!(out, "{name} = {n}"); });
        switches.iter().for_each(|(name, on)| { let _ = writeln!(out, "{name} = {}", if *on { "on" } else { "off" }); });
        out
    }

    /// Whatever is missing or makes no sense stays as it was agreed on.
    pub fn read(text: &str) -> Settings {
        let mut s = Settings::default();
        for (name, value) in text.lines().filter_map(|l| l.split_once('=')) {
            let value = value.trim();
            let number = |to: &mut u16| if let Ok(n) = value.parse() { *to = n };
            let switch = |to: &mut bool| if let Some(on) = [("on", true), ("off", false)].iter().find(|w| w.0 == value) { *to = on.1 };
            match name.trim() {
                "days" => s.days = DAYS.map(|d| value.split_whitespace().any(|v| v == d)),
                "work from" => number(&mut s.work.0),
                "work to" => number(&mut s.work.1),
                "chess from" => number(&mut s.chess_from),
                "break every" => number(&mut s.break_every),
                "report at" => number(&mut s.report_at),
                "remind at" => number(&mut s.remind_at),
                "power off at" => number(&mut s.power_off_at),
                "eye breaks" => switch(&mut s.eye_breaks),
                "long breaks" => switch(&mut s.long_breaks),
                "report" => switch(&mut s.report),
                "remind" => switch(&mut s.remind),
                "power off" => switch(&mut s.power_off),
                _ => {}
            }
        }
        s.sensible()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const ALL: [Item; 13] = [Item::Day(6), Item::WorkFrom, Item::WorkTo, Item::ChessFrom, Item::EyeBreaks, Item::LongBreaks, Item::BreakEvery, Item::Report, Item::ReportAt, Item::Remind, Item::RemindAt, Item::PowerOff, Item::PowerOffAt];

    #[test]
    fn without_a_file_everything_is_as_agreed() {
        let s = Settings::read("");
        assert_eq!(s, Settings::default());
        for day in 0..7 {
            for hour in 0..24 {
                let when = When { hour, day };
                assert_eq!(s.is_working(when), (8..20).contains(&hour));
                assert_eq!(s.forbids(Activity::Social, when), (8..20).contains(&hour));
                assert_eq!(s.forbids(Activity::Chess, when), (8..18).contains(&hour));
                assert!(!s.forbids(Activity::Work, when));
            }
        }
        assert!(!s.power_off, "only when you want it");
    }

    #[test]
    fn a_free_day_is_free() {
        let s = Settings::default().change(Item::Day(6), true);
        for hour in 0..24 {
            for activity in [Activity::Social, Activity::Fun, Activity::Chess] {
                assert!(!s.forbids(activity, When { hour, day: 6 }));
            }
            assert_eq!(s.is_working(When { hour, day: 5 }), (8..20).contains(&hour));
        }
    }

    #[test]
    fn other_hours_count_exactly() {
        let mut s = Settings::default();
        (0..2).for_each(|_| s = s.change(Item::WorkFrom, true));
        (0..5).for_each(|_| s = s.change(Item::WorkTo, false));
        assert_eq!((s.work, s.shown(Item::WorkFrom), s.shown(Item::WorkTo)), ((10, 15), "10:00".into(), "15:00".into()));
        assert_eq!(s.chess_from, 15, "chess cannot be banned longer than you work");
        let on: Vec<u16> = (0..24).filter(|&hour| s.is_working(When { hour, day: 2 })).collect();
        assert_eq!(on, [10, 11, 12, 13, 14]);
    }

    /// Pressing anything any number of times never leads to nonsense, and everything survives a restart.
    #[test]
    fn a_hundred_thousand_presses() {
        let (mut s, mut random) = (Settings::default(), 12345u32);
        for _ in 0..100_000 {
            random = random.wrapping_mul(1_103_515_245).wrapping_add(12_345);
            s = s.change(ALL[(random >> 16) as usize % ALL.len()], random >> 8 & 1 == 0);
            assert!(s.work.0 < s.work.1 && s.work.1 <= 24 && (s.work.0..=s.work.1).contains(&s.chess_from), "{s:?}");
            assert!((10..=90).contains(&s.break_every) && (12..=23).contains(&s.report_at), "{s:?}");
            assert!([s.remind_at, s.power_off_at].iter().all(|m| !(5 * 60 + 1..20 * 60).contains(m) && m % 30 == 0), "{s:?}");
            assert_eq!(Settings::read(&s.write()), s);
        }
    }

    #[test]
    fn bedtime_goes_over_midnight() {
        let mut s = Settings { remind_at: 23 * 60 + 30, ..Settings::default() };
        s = s.change(Item::RemindAt, true);
        assert_eq!(s.shown(Item::RemindAt), "0:00");
        s = s.change(Item::RemindAt, false).change(Item::RemindAt, false);
        assert_eq!(s.shown(Item::RemindAt), "23:00");
    }

    #[test]
    fn a_broken_file_does_no_harm() {
        for text in ["nonsense", "work from = 30\nwork to = 2", "work to = 0", "work from = -5\nbreak every = 0", "power off = on\npower off at = 720", "days", "report at = 99999999999", "remind at = 65000", "=\n==\n= on"] {
            let s = Settings::read(text);
            assert!(s.work.0 < s.work.1 && s.work.1 <= 24 && s.break_every >= 10, "{text:?} {s:?}");
            assert!(!(5 * 60 + 1..20 * 60).contains(&s.power_off_at), "the PC must never go off at noon: {s:?}");
        }
        assert_eq!(Settings::read("days = \n").days, [false; 7], "no working day at all is fine too");
    }

    #[test]
    fn every_item_shows_something() {
        for item in ALL {
            assert_ne!(Settings::default().is_on(item).is_some(), !Settings::default().shown(item).is_empty(), "{item:?}");
        }
    }
}
