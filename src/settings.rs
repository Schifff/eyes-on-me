//! What you can choose yourself: working days and hours, breaks, the evening report and bedtime.
//! No windows here, so it is easy to test. The window that shows it is in settings_window.rs.

use crate::{journal, mood::Activity};
use std::{fmt::Write, fs, sync::{Arc, RwLock}};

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

/// What you want for a site or a program.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Wish {
    /// In all working hours
    Banned,
    /// In working hours, but only until this one
    Until(u16),
    /// It may stay, but it is not work.
    Allowed,
    ForWork,
}

/// What she knows by herself
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Group {
    Instagram,
    Discord,
    X,
    Chess,
    YouTube,
    Shows,
    Games,
    Other,
    Music,
}

/// What she calls you
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Call {
    Boy,
    Girl,
    Darling,
}

impl Call {
    const ALL: [Call; 3] = [Call::Boy, Call::Girl, Call::Darling];

    pub fn word(self) -> &'static str {
        match self {
            Call::Boy => "boy",
            Call::Girl => "girl",
            Call::Darling => "darling",
        }
    }
}

/// Its name in the file, and in the window
pub const GROUPS: [(&str, &str); 9] = [
    ("instagram", "Instagram"),
    ("discord", "Discord"),
    ("x", "X / Twitter"),
    ("chess", "Chess"),
    ("youtube", "YouTube just for fun"),
    ("shows", "Streaming and TikTok"),
    ("games", "Games"),
    ("other", "Other entertainment"),
    ("music", "Music"),
];

/// A site or a program that you have added yourself
#[derive(Clone, PartialEq, Debug)]
pub struct Own {
    /// Like reddit.com or steam.exe, in small letters
    pub name: String,
    pub app: bool,
    pub wish: Wish,
}

/// The steps of what has no number that means anything to you
const TALKS: [(&str, u16); 4] = [("never", 0), ("rarely", 120), ("sometimes", 60), ("often", 20)];
const VOICES: [(&str, u16); 3] = [("deep", 93), ("warm", 100), ("light", 106)];

fn step_of(steps: &[(&str, u16)], now: u16) -> usize {
    steps.iter().position(|s| s.1 == now).unwrap_or(0)
}

/// More would be a hobby of its own.
const MOST_OWN: usize = 60;

impl Wish {
    fn next(self, up: bool) -> Wish {
        const USUAL: u16 = 18;
        match (self, up) {
            (Wish::Banned, true) | (Wish::Allowed, false) => Wish::Until(USUAL),
            (Wish::Until(_), true) | (Wish::ForWork, false) => Wish::Allowed,
            (Wish::Allowed, true) | (Wish::Banned, false) => Wish::ForWork,
            (Wish::ForWork, true) | (Wish::Until(_), false) => Wish::Banned,
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Wish::Banned => "Banned",
            Wish::Until(_) => "Until",
            Wish::Allowed => "Allowed",
            Wish::ForWork => "For work",
        }
    }

    fn write(self) -> String {
        match self {
            Wish::Banned => "banned".into(),
            Wish::Until(hour) => format!("until {hour}"),
            Wish::Allowed => "allowed".into(),
            Wish::ForWork => "for work".into(),
        }
    }

    fn read(text: &str) -> Option<Wish> {
        Some(match text {
            "banned" => Wish::Banned,
            "allowed" => Wish::Allowed,
            "for work" => Wish::ForWork,
            _ => Wish::Until(text.strip_prefix("until ")?.parse::<u16>().ok()?.clamp(1, 23)),
        })
    }

    /// What it counts as. `usual` is what it is as long as it is banned.
    pub fn activity(self, usual: Activity) -> Activity {
        match self {
            Wish::Banned => usual,
            Wish::Until(hour) => Activity::Later(hour),
            Wish::Allowed => Activity::Unknown,
            Wish::ForWork => Activity::Work,
        }
    }
}

/// Why something cannot be added
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Refused {
    /// Neither a site nor a program
    Nonsense,
    /// A browser, or a part of Windows: without them you could not work.
    Needed,
    Known,
    TooMany,
}

impl Refused {
    pub fn why(self) -> &'static str {
        match self {
            Refused::Nonsense => "Type a site like reddit.com, or a program like steam.exe",
            Refused::Needed => "You need that one. Its sites can be banned instead.",
            Refused::Known => "That is in the list already.",
            Refused::TooMany => "The list is full.",
        }
    }
}

#[derive(Clone, PartialEq, Debug)]
pub struct Settings {
    pub days: [bool; 7],
    /// Working hours, as full hours: from the first one up to the second one
    pub work: (u16, u16),
    pub groups: [Wish; GROUPS.len()],
    pub own: Vec<Own>,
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
    pub call: Call,
    /// How loud she is, in percent of the recording
    pub volume: u16,
    /// Her size, in percent of what fits on the screen
    pub size: u16,
    /// Her words are always written beside her, not only when you cannot hear them.
    pub written: bool,
    /// So many minutes she is silent at least, before she speaks without a need: teasing, praise, noticing that you
    /// drift. 0 is never.
    pub talk: u16,
    /// How fast her recordings are played, in percent. That makes her voice higher or deeper.
    pub voice: u16,
    /// After so many slips within ten minutes she makes you work with her. 0 is never.
    pub strikes: u16,
    /// Minutes of work until she is proud of you
    pub session: u16,
    /// Minutes she makes you wait before you may quit in working hours
    pub think: u16,
    /// Banned tabs in the background are closed too.
    pub hidden: bool,
}

impl Default for Settings {
    /// Strict from the start, but she never turns the PC off before you want that.
    fn default() -> Settings {
        Settings { days: [true; 7], work: (8, 20), groups: std::array::from_fn(|i| match i { i if i == Group::Chess as usize => Wish::Until(18), i if i == Group::Music as usize => Wish::Allowed, _ => Wish::Banned }), own: Vec::new(), eye_breaks: true, long_breaks: true, break_every: 20, report: true, report_at: 20, remind: true, remind_at: 23 * 60 + 30, power_off: false, power_off_at: 90, call: Call::Boy, volume: 100, size: 100, written: false, talk: 60, voice: 100, strikes: 3, session: 25, think: 5, hidden: true }
    }
}

static CURRENT: RwLock<Option<Arc<Settings>>> = RwLock::new(None);

/// What counts at the moment.
pub fn get() -> Arc<Settings> {
    CURRENT.read().ok().and_then(|s| s.clone()).unwrap_or_default()
}

fn path() -> std::path::PathBuf {
    journal::file("settings")
}

/// Whether you have ever chosen anything. If not, she asks first.
pub fn exist() -> bool {
    path().exists()
}

pub fn load() {
    let found = Settings::read(&fs::read_to_string(path()).unwrap_or_default());
    if let Ok(mut current) = CURRENT.write() {
        *current = Some(Arc::new(found));
    }
}

/// Counts at once, but is not saved.
pub fn try_out(new: Settings) {
    if let Ok(mut current) = CURRENT.write() {
        *current = Some(Arc::new(new));
    }
}

/// Counts at once. If the file cannot be written, it still counts until she quits.
pub fn set(new: Settings) {
    try_out(new.clone());
    if let Err(e) = fs::create_dir_all(journal::folder()).and_then(|_| fs::write(path(), new.write())) {
        journal::note(&format!("the settings could not be saved: {e}"));
    }
}

/// Everything in the window that can be changed.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Item {
    Day(usize),
    WorkFrom,
    WorkTo,
    EyeBreaks,
    LongBreaks,
    BreakEvery,
    Report,
    ReportAt,
    Remind,
    RemindAt,
    PowerOff,
    PowerOffAt,
    Call,
    Volume,
    Size,
    Written,
    Talk,
    Voice,
    Strikes,
    Session,
    Think,
    Hidden,
    /// What you want for a site or a program: first the groups, then your own
    Wish(usize),
    /// The hour until which it is banned
    WishUntil(usize),
    Remove(usize),
}

/// Nights are counted from noon, so that 1:30 comes after 23:30.
const NOON: u16 = 12 * 60;
const DAY: u16 = 24 * 60;

impl Settings {
    pub fn is_working(&self, when: When) -> bool {
        self.days.get(when.day).copied().unwrap_or(true) && (self.work.0..self.work.1).contains(&when.hour)
    }

    /// Outside your working hours she leaves you alone. She only comes for her evening letter, and shortly before you
    /// should sleep. Then she stays until the morning.
    pub fn is_off_duty(&self, when: When, minute: u16, reported: bool) -> bool {
        const EARLIER: u16 = 5;
        /// Of the warnings before the PC goes off, this is the first one.
        const WARNING: u16 = 30;
        const MORNING: u16 = 18 * 60;
        let from_noon = |minute: u16| (minute + DAY - NOON) % DAY;
        let letter = self.report && !reported && self.days.get(when.day).copied().unwrap_or(true) && (self.report_at..(self.report_at + 3).min(24)).contains(&when.hour);
        let bedtimes = [self.remind.then(|| from_noon(self.remind_at)), self.power_off.then(|| from_noon(self.power_off_at).saturating_sub(WARNING))];
        let now = from_noon(when.hour * 60 + minute);
        let night = bedtimes.into_iter().flatten().min().is_some_and(|bed| now + EARLIER >= bed && now < MORNING);
        !self.is_working(when) && !letter && !night
    }

    pub fn forbids(&self, activity: Activity, when: When) -> bool {
        match activity {
            Activity::Social | Activity::Fun => self.is_working(when),
            Activity::Later(hour) => self.is_working(when) && when.hour < hour,
            _ => false,
        }
    }

    /// What something of a group counts as. `usual` is what it is as long as it is banned.
    pub fn group(&self, group: Group, usual: Activity) -> Activity {
        self.groups[group as usize].activity(usual)
    }

    /// What you have said about this site yourself. The longest name counts, so docs.example.org can be allowed when
    /// example.org is not.
    pub fn own_site(&self, host: &str) -> Option<Wish> {
        let fits = |o: &&Own| !o.app && (host == o.name || host.strip_suffix(o.name.as_str()).is_some_and(|rest| rest.ends_with('.')));
        self.own.iter().filter(fits).max_by_key(|o| o.name.len()).map(|o| o.wish)
    }

    pub fn own_app(&self, exe: &str) -> Option<Wish> {
        self.own.iter().find(|o| o.app && o.name.eq_ignore_ascii_case(exe)).map(|o| o.wish)
    }

    /// Adds what you have typed: an address, a site, or the name of a program. It is banned at first.
    pub fn add(mut self, typed: &str) -> Result<Settings, Refused> {
        let typed = typed.trim().trim_matches('"').to_lowercase();
        let file = typed.rsplit(['\\', '/']).next().unwrap_or_default();
        let (name, app) = if file.ends_with(".exe") {
            (file.to_string(), true)
        } else if let crate::video::Place::Site(host) = crate::video::place(&typed) {
            (host.to_string(), false)
        } else if !typed.is_empty() && typed.len() <= 40 && typed.chars().all(|c| c.is_alphanumeric() || " -_+".contains(c)) {
            (format!("{typed}.exe"), true) // just the name of a program
        } else {
            return Err(Refused::Nonsense);
        };
        if name.len() > 80 || name == ".exe" || name.contains('=') {
            return Err(Refused::Nonsense);
        }
        let needed = ["explorer.exe", "eyes-on-me.exe", "applicationframehost.exe", "taskmgr.exe", "searchhost.exe", "startmenuexperiencehost.exe", "shellexperiencehost.exe", "lockapp.exe", "dwm.exe"];
        if app && (crate::mood::is_browser(&name) || needed.contains(&name.as_str())) {
            return Err(Refused::Needed);
        }
        if self.own.iter().any(|o| o.name == name) {
            return Err(Refused::Known);
        }
        if self.own.len() >= MOST_OWN {
            return Err(Refused::TooMany);
        }
        self.own.push(Own { name, app, wish: Wish::Banned });
        Ok(self)
    }

    pub fn wish(&self, which: usize) -> Option<Wish> {
        self.groups.get(which).copied().or_else(|| self.own.get(which.checked_sub(GROUPS.len())?).map(|o| o.wish))
    }

    fn wish_mut(&mut self, which: usize) -> Option<&mut Wish> {
        if which < GROUPS.len() { self.groups.get_mut(which) } else { self.own.get_mut(which - GROUPS.len()).map(|o| &mut o.wish) }
    }

    /// How it is called in the window
    pub fn name(&self, which: usize) -> &str {
        GROUPS.get(which).map(|g| g.1).or_else(|| self.own.get(which.checked_sub(GROUPS.len())?).map(|o| o.name.as_str())).unwrap_or_default()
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
            Item::Written => Some(self.written),
            Item::Hidden => Some(self.hidden),
            _ => None,
        }
    }

    /// Which step it is on, for what has a few steps with names
    pub fn step(&self, item: Item) -> u16 {
        match item {
            Item::Talk => step_of(&TALKS, self.talk) as u16,
            Item::Voice => step_of(&VOICES, self.voice) as u16,
            _ => 0,
        }
    }

    /// For numbers: as you read it. Empty for switches.
    pub fn shown(&self, item: Item) -> String {
        let clock = |minutes: u16| format!("{}:{:02}", minutes / 60, minutes % 60);
        match item {
            Item::WorkFrom => clock(self.work.0 * 60),
            Item::WorkTo => clock(self.work.1 * 60),
            Item::BreakEvery => format!("{} min", self.break_every),
            Item::ReportAt => clock(self.report_at * 60),
            Item::RemindAt => clock(self.remind_at),
            Item::PowerOffAt => clock(self.power_off_at),
            Item::Call => format!("My {}", self.call.word()),
            Item::Volume => if self.volume == 0 { "silent".into() } else { format!("{} %", self.volume) },
            Item::Size => format!("{} %", self.size),
            Item::Talk => TALKS[step_of(&TALKS, self.talk)].0.into(),
            Item::Voice => VOICES[step_of(&VOICES, self.voice)].0.into(),
            Item::Strikes => if self.strikes == 0 { "never".into() } else { self.strikes.to_string() },
            Item::Session => format!("{} min", self.session),
            Item::Think => if self.think == 0 { "not at all".into() } else { format!("{} min", self.think) },
            Item::Wish(which) => self.wish(which).map_or("", Wish::name).into(),
            Item::WishUntil(which) => match self.wish(which) {
                Some(Wish::Until(hour)) => clock(hour * 60),
                _ => String::new(),
            },
            _ => String::new(),
        }
    }

    /// Flips a switch, or moves a number one step up or down. The result always makes sense: work cannot end before it
    /// begins, and so on.
    pub fn change(&self, item: Item, up: bool) -> Settings {
        let mut new = self.clone();
        let step = |value: u16, by: u16| if up { value.saturating_add(by) } else { value.saturating_sub(by) };
        // From eight in the evening until five in the morning
        let night = |minutes: u16| {
            let from_noon = (minutes + DAY - NOON) % DAY;
            (step(from_noon, 30).clamp(8 * 60, 17 * 60) + NOON) % DAY
        };
        match item {
            Item::Day(day) => {
                if let Some(d) = new.days.get_mut(day) {
                    *d = !*d;
                }
            }
            Item::EyeBreaks => new.eye_breaks = !new.eye_breaks,
            Item::LongBreaks => new.long_breaks = !new.long_breaks,
            Item::Report => new.report = !new.report,
            Item::Remind => new.remind = !new.remind,
            Item::PowerOff => new.power_off = !new.power_off,
            Item::WorkFrom => new.work.0 = step(new.work.0, 1),
            Item::WorkTo => new.work.1 = step(new.work.1, 1).max(new.work.0 + 1),
            Item::BreakEvery => new.break_every = step(new.break_every, 5),
            Item::ReportAt => new.report_at = step(new.report_at, 1),
            Item::RemindAt => new.remind_at = night(new.remind_at),
            Item::PowerOffAt => new.power_off_at = night(new.power_off_at),
            Item::Call => new.call = Call::ALL[(new.call as usize + if up { 1 } else { 2 }) % 3],
            Item::Volume => new.volume = step(new.volume, 10),
            Item::Size => new.size = step(new.size, 10),
            Item::Written => new.written = !new.written,
            Item::Talk => new.talk = TALKS[step(step_of(&TALKS, new.talk) as u16, 1).min(3) as usize].1,
            Item::Voice => new.voice = VOICES[step(step_of(&VOICES, new.voice) as u16, 1).min(2) as usize].1,
            // One slip alone is not a habit.
            Item::Strikes => new.strikes = if up { new.strikes.max(1) + 1 } else if new.strikes <= 2 { 0 } else { new.strikes - 1 },
            Item::Session => new.session = step(new.session, 5),
            Item::Think => new.think = step(new.think, 5),
            Item::Hidden => new.hidden = !new.hidden,
            Item::Wish(which) => {
                if let Some(wish) = new.wish_mut(which) {
                    *wish = wish.next(up);
                }
            }
            Item::WishUntil(which) => {
                if let Some(Wish::Until(hour)) = new.wish_mut(which) {
                    *hour = step(*hour, 1).clamp(1, 23);
                }
            }
            Item::Remove(which) => {
                if (GROUPS.len()..GROUPS.len() + new.own.len()).contains(&which) {
                    new.own.remove(which - GROUPS.len());
                }
            }
        }
        new.sensible()
    }

    fn sensible(mut self) -> Settings {
        self.work.1 = self.work.1.clamp(1, 24);
        self.work.0 = self.work.0.min(self.work.1 - 1);
        self.break_every = self.break_every.clamp(10, 90);
        self.report_at = self.report_at.clamp(12, 23);
        self.volume = self.volume.min(100);
        self.size = self.size.clamp(40, 100);
        let usual = Settings::default();
        if !TALKS.iter().any(|t| t.1 == self.talk) {
            self.talk = usual.talk;
        }
        if !VOICES.iter().any(|v| v.1 == self.voice) {
            self.voice = usual.voice;
        }
        self.strikes = if self.strikes == 1 { 2 } else { self.strikes.min(9) };
        self.session = self.session.clamp(10, 90);
        self.think = self.think.min(30);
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
        let numbers = [("work from", self.work.0), ("work to", self.work.1), ("break every", self.break_every), ("report at", self.report_at), ("remind at", self.remind_at), ("power off at", self.power_off_at), ("volume", self.volume), ("size", self.size), ("strikes", self.strikes), ("session", self.session), ("think", self.think), ("talk", self.talk), ("voice", self.voice)];
        let switches = [("eye breaks", self.eye_breaks), ("long breaks", self.long_breaks), ("report", self.report), ("remind", self.remind), ("power off", self.power_off), ("written", self.written), ("hidden", self.hidden)];
        let _ = writeln!(out, "call = {}", self.call.word());
        numbers.iter().for_each(|(name, n)| { let _ = writeln!(out, "{name} = {n}"); });
        GROUPS.iter().zip(self.groups).for_each(|(g, wish)| { let _ = writeln!(out, "{} = {}", g.0, wish.write()); });
        self.own.iter().for_each(|o| { let _ = writeln!(out, "{} {} = {}", if o.app { "app" } else { "site" }, o.name, o.wish.write()); });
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
                "break every" => number(&mut s.break_every),
                "report at" => number(&mut s.report_at),
                "remind at" => number(&mut s.remind_at),
                "power off at" => number(&mut s.power_off_at),
                "volume" => number(&mut s.volume),
                "size" => number(&mut s.size),
                "strikes" => number(&mut s.strikes),
                "session" => number(&mut s.session),
                "think" => number(&mut s.think),
                "written" => switch(&mut s.written),
                "talk" if value == "off" => s.talk = 0, // it was a switch before
                "talk" => number(&mut s.talk),
                "voice" => number(&mut s.voice),
                "hidden" => switch(&mut s.hidden),
                "call" => s.call = Call::ALL.into_iter().find(|c| c.word() == value).unwrap_or(s.call),
                "eye breaks" => switch(&mut s.eye_breaks),
                "long breaks" => switch(&mut s.long_breaks),
                "report" => switch(&mut s.report),
                "remind" => switch(&mut s.remind),
                "power off" => switch(&mut s.power_off),
                name => {
                    let Some(wish) = Wish::read(value) else { continue };
                    if let Some(i) = GROUPS.iter().position(|g| g.0 == name) {
                        s.groups[i] = wish;
                    } else if let Some(typed) = name.strip_prefix("site ").or(name.strip_prefix("app ")) {
                        // The same way as in the window, so that nothing gets in that could not be typed there.
                        if let Ok(mut more) = s.clone().add(typed) {
                            more.own.iter_mut().rev().take(1).for_each(|o| o.wish = wish);
                            s = more;
                        }
                    }
                }
            }
        }
        s.sensible()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const ALL: [Item; 25] = [Item::Day(6), Item::WorkFrom, Item::WorkTo, Item::EyeBreaks, Item::LongBreaks, Item::BreakEvery, Item::Report, Item::ReportAt, Item::Remind, Item::RemindAt, Item::PowerOff, Item::PowerOffAt, Item::Call, Item::Volume, Item::Size, Item::Written, Item::Talk, Item::Voice, Item::Strikes, Item::Session, Item::Think, Item::Hidden, Item::Wish(3), Item::WishUntil(3), Item::Wish(GROUPS.len())];

    #[test]
    fn without_a_file_everything_is_as_agreed() {
        let s = Settings::read("");
        assert_eq!(s, Settings::default());
        for day in 0..7 {
            for hour in 0..24 {
                let when = When { hour, day };
                assert_eq!(s.is_working(when), (8..20).contains(&hour));
                assert_eq!(s.forbids(Activity::Social, when), (8..20).contains(&hour));
                assert_eq!(s.forbids(s.group(Group::Chess, Activity::Fun), when), (8..18).contains(&hour));
                assert!(!s.forbids(Activity::Work, when));
            }
        }
        assert!(!s.power_off, "only when you want it");
    }

    #[test]
    fn a_free_day_is_free() {
        let s = Settings::default().change(Item::Day(6), true);
        for hour in 0..24 {
            for activity in [Activity::Social, Activity::Fun, Activity::Later(18)] {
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
        let on: Vec<u16> = (0..24).filter(|&hour| s.is_working(When { hour, day: 2 })).collect();
        assert_eq!(on, [10, 11, 12, 13, 14]);
    }

    /// Pressing anything any number of times never leads to nonsense, and everything survives a restart.
    #[test]
    fn fifty_thousand_presses() {
        let (mut s, mut random) = (Settings::default().add("reddit.com").unwrap(), 12345u32);
        for _ in 0..50_000 {
            random = random.wrapping_mul(1_103_515_245).wrapping_add(12_345);
            s = s.change(ALL[(random >> 16) as usize % ALL.len()], random >> 8 & 1 == 0);
            assert!(s.work.0 < s.work.1 && s.work.1 <= 24, "{s:?}");
            assert!((10..=90).contains(&s.break_every) && (12..=23).contains(&s.report_at), "{s:?}");
            assert!([s.remind_at, s.power_off_at].iter().all(|m| !(5 * 60 + 1..20 * 60).contains(m) && m % 30 == 0), "{s:?}");
            assert!(s.volume <= 100 && (40..=100).contains(&s.size) && s.strikes != 1 && (10..=90).contains(&s.session) && s.think <= 30, "{s:?}");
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
    fn leaves_after_work_and_comes_back_before_bed() {
        let off = |s: &Settings, day: usize, time: &str, reported: bool| {
            let (hour, minute) = time.split_once(':').unwrap();
            s.is_off_duty(When { hour: hour.parse().unwrap(), day }, minute.parse().unwrap(), reported)
        };
        let s = Settings { days: [true, true, true, true, true, false, false], ..Settings::default() };
        for (day, time, reported, expected) in [
            (0, "7:59", false, true), (0, "8:00", false, false), (0, "19:59", false, false),
            (0, "20:00", false, false), (0, "20:10", true, true), (0, "22:30", false, false), (0, "23:00", false, true),
            (0, "23:24", true, true), (0, "23:25", true, false), (0, "23:59", true, false), (1, "0:00", false, false), (1, "5:59", false, false), (1, "6:00", false, true),
            // At the weekend there is no work and no letter, but there is a bedtime.
            (5, "10:00", false, true), (5, "20:30", false, true), (6, "23:25", false, false),
        ] {
            assert_eq!(off(&s, day, time, reported), expected, "day {day} at {time}, reported {reported}");
        }
        let late = Settings { work: (8, 18), report_at: 21, ..s.clone() };
        assert!(off(&late, 0, "18:00", false) && !off(&late, 0, "21:00", false) && off(&late, 0, "21:05", true));
        let no_bed = Settings { remind: false, ..s.clone() };
        assert!(off(&no_bed, 0, "23:45", true) && off(&no_bed, 1, "2:00", true));
        let dark = Settings { power_off: true, ..no_bed };
        assert!(off(&dark, 1, "0:54", true) && !off(&dark, 1, "0:55", true));
    }

    #[test]
    fn talking_was_a_switch_before() {
        let talk = |file: &str| Settings::read(file).talk;
        assert_eq!((talk("talk = off"), talk("talk = on"), talk(""), talk("talk = 20"), talk("talk = 7")), (0, 60, 60, 20, 60));
        let mut s = Settings::default();
        (0..9).for_each(|_| s = s.change(Item::Talk, false).change(Item::Voice, false));
        assert_eq!((s.shown(Item::Talk), s.shown(Item::Voice)), ("never".into(), "deep".into()));
        (0..9).for_each(|_| s = s.change(Item::Talk, true).change(Item::Voice, true));
        assert_eq!((s.shown(Item::Talk), s.shown(Item::Voice)), ("often".into(), "light".into()));
    }

    #[test]
    fn every_item_shows_something() {
        for item in ALL.into_iter().filter(|i| *i != Item::Wish(GROUPS.len())) {
            assert_ne!(Settings::default().is_on(item).is_some(), !Settings::default().shown(item).is_empty(), "{item:?}");
        }
    }

    #[test]
    fn your_own_sites_and_programs() {
        let s = Settings::default();
        let add = |s: &Settings, typed: &str| s.clone().add(typed);
        for (typed, name, app) in [
            ("reddit.com", "reddit.com", false), (" https://www.Reddit.com/r/rust?x=1#y ", "reddit.com", false), ("old.reddit.com", "old.reddit.com", false),
            ("steam.exe", "steam.exe", true), ("Steam", "steam.exe", true), ("\"C:\\Program Files\\Some Game\\Game.exe\"", "game.exe", true), ("notepad++", "notepad++.exe", true),
        ] {
            let own = add(&s, typed).unwrap().own;
            assert_eq!(own, [Own { name: name.into(), app, wish: Wish::Banned }], "{typed}");
        }
        for typed in ["", "   ", ".exe", "a=b", "http://", "\n", "?", "localhost:3000", &"x".repeat(300)] {
            assert_eq!(add(&s, typed), Err(Refused::Nonsense), "{typed:?}");
        }
        for typed in ["firefox.exe", "Chrome", "explorer.exe", "C:\\Windows\\explorer.exe", "eyes-on-me.exe"] {
            assert_eq!(add(&s, typed), Err(Refused::Needed), "{typed}");
        }
        let one = add(&s, "reddit.com").unwrap();
        assert_eq!(add(&one, "https://reddit.com/"), Err(Refused::Known));
        let full = (0..MOST_OWN).fold(s, |s, i| s.add(&format!("site{i}.com")).unwrap());
        assert_eq!(add(&full, "one-more.com"), Err(Refused::TooMany));
        assert_eq!(Settings::read(&full.write()), full);
    }

    #[test]
    fn the_nearest_name_counts() {
        let mut s = Settings::default().add("example.org").unwrap().add("docs.example.org").unwrap().add("tool.exe").unwrap();
        s.own[1].wish = Wish::ForWork;
        assert_eq!((s.own_site("example.org"), s.own_site("www2.example.org"), s.own_site("docs.example.org"), s.own_site("a.docs.example.org")), (Some(Wish::Banned), Some(Wish::Banned), Some(Wish::ForWork), Some(Wish::ForWork)));
        assert_eq!((s.own_site("myexample.org"), s.own_site("example.org.evil.com"), s.own_site("tool.exe")), (None, None, None));
        assert_eq!((s.own_app("Tool.EXE"), s.own_app("tool"), s.own_app("example.org")), (Some(Wish::Banned), None, None));
        let s = s.change(Item::Remove(GROUPS.len()), true);
        assert_eq!((s.own.len(), s.own_site("example.org"), s.own_site("docs.example.org")), (2, None, Some(Wish::ForWork)));
        assert_eq!(s.change(Item::Remove(0), true), s, "what she knows herself cannot be removed");
        assert_eq!(s.change(Item::Remove(99), true).change(Item::Wish(99), true).change(Item::WishUntil(99), true), s);
    }

    #[test]
    fn a_wish_goes_round_in_both_directions() {
        let start = Settings::default();
        for up in [true, false] {
            let mut s = start.clone();
            let mut seen = Vec::new();
            for _ in 0..4 {
                s = s.change(Item::Wish(0), up);
                seen.push(s.shown(Item::Wish(0)));
                assert_eq!(Settings::read(&s.write()), s);
            }
            assert_eq!(s, start);
            seen.sort();
            assert_eq!(seen, ["Allowed", "Banned", "For work", "Until"]);
        }
        let mut s = start.change(Item::Wish(0), true);
        (0..30).for_each(|_| s = s.change(Item::WishUntil(0), true));
        assert_eq!(s.wish(0), Some(Wish::Until(23)));
        assert_eq!(start.change(Item::WishUntil(0), true), start, "there is no hour while it is banned all day");
    }
}
