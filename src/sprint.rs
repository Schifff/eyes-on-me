//! What happens when you break the rules again and again. Locking the screen would only stop you from
//! working, so instead she gets you started: ten minutes of work, with her beside you.
//! No Windows calls here, so it is easy to test.

/// So many times as you have chosen, within this many seconds, start a sprint.
const STRIKE_SECS: u64 = 10 * 60;
/// Work needed to finish a sprint, how much another strike adds, and the most it can become.
const LENGTH: u32 = 10 * 60;
const EXTRA: u32 = 60;
const LONGEST: u32 = 15 * 60;
/// A sprint never outlives this, for example when you have gone to lunch.
const EXPIRES: u64 = 60 * 60;

pub const START: &str = "Again and again? You're testing me. 10 minutes of work, with me.";
pub const HALFWAY: &str = "Halfway. See? You're so much cuter when you obey.";
/// Five minutes that you asked for yourself. Beginning is the hardest part, and most people go on afterwards.
const FIVE: u32 = 5 * 60;
pub const FIVE_START: &str = "Five minutes. That's all I want. You can do that for me.";
pub const FIVE_DONE: &str = "Five minutes, done. You may stop now. Or stay. I'd like that.";
pub const FINISHED: &str = "There he is. Good boy. I knew who's in charge here.";

#[derive(PartialEq, Debug)]
pub enum News {
    Halfway,
    Finished,
    /// The five minutes you wanted yourself
    FiveDone,
}

struct Sprint {
    since: u64,
    worked: u32,
    length: u32,
    /// You asked for it, she did not make you.
    wanted: bool,
}

/// Times are in seconds.
#[derive(Default)]
pub struct Coach {
    strikes: Vec<u64>,
    sprint: Option<Sprint>,
}

impl Coach {
    /// She had to close something. True if this starts a sprint.
    pub fn strike(&mut self, now: u64, enough: usize) -> bool {
        if let Some(s) = &mut self.sprint {
            s.length = (s.length + EXTRA).min(LONGEST);
            return false;
        }
        self.strikes.retain(|&t| now - t < STRIKE_SECS);
        self.strikes.push(now);
        if enough == 0 || self.strikes.len() < enough {
            return false;
        }
        self.strikes.clear();
        self.sprint = Some(Sprint { since: now, worked: 0, length: LENGTH, wanted: false });
        true
    }

    /// Only five minutes, because you want to.
    pub fn five(&mut self, now: u64) {
        self.sprint = Some(Sprint { since: now, worked: 0, length: FIVE, wanted: true });
    }

    /// You were not there, so this work does not count.
    pub fn take_back(&mut self, secs: u32) {
        if let Some(s) = &mut self.sprint {
            s.worked = s.worked.saturating_sub(secs);
        }
    }

    /// You told her that she was wrong, so that strike does not count.
    pub fn forgive(&mut self) {
        self.strikes.pop();
    }

    /// Call once per second.
    pub fn tick(&mut self, now: u64, working: bool) -> Option<News> {
        let s = self.sprint.as_mut()?;
        if now - s.since >= EXPIRES {
            self.sprint = None;
            return None;
        }
        s.worked += working as u32;
        if s.worked >= s.length {
            let wanted = s.wanted;
            self.sprint = None;
            return Some(if wanted { News::FiveDone } else { News::Finished });
        }
        (working && !s.wanted && s.worked == s.length / 2).then_some(News::Halfway)
    }

    /// How much of the sprint is done, 0 to 1. None without a sprint.
    pub fn progress(&self) -> Option<f32> {
        self.sprint.as_ref().map(|s| s.worked as f32 / s.length as f32)
    }

    pub fn stop(&mut self) {
        self.sprint = None;
    }
}

/// Recognises the same offence again. Discord starts in several steps, and some programs ask whether to
/// save: closing them takes a few tries, but it is still only one offence.
#[derive(Default)]
pub struct Offences {
    last: Option<(String, u64)>,
}

const SAME_MS: u64 = 8_000;

impl Offences {
    /// True if this is a new one. Times are in milliseconds.
    pub fn is_new(&mut self, what: &str, now: u64) -> bool {
        let same = self.last.as_ref().is_some_and(|(last, at)| last == what && now - at < SAME_MS);
        self.last = Some((what.to_string(), now));
        !same
    }
}

/// Time for endless feeds, like the YouTube start page. Looking for a lecture is fine, scrolling is not.
/// It fills up while you are there, and empties slowly while you do something else.
#[derive(Default)]
pub struct Feed {
    tenths: u32,
}

const FEED_LIMIT: u32 = 3 * 60 * 10;

impl Feed {
    /// Call once per second. True if you have had enough.
    pub fn tick(&mut self, there: bool) -> bool {
        self.tenths = if there { (self.tenths + 10).min(FEED_LIMIT) } else { self.tenths.saturating_sub(1) };
        self.is_full()
    }

    pub fn is_full(&self) -> bool {
        self.tenths >= FEED_LIMIT
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn three_strikes_in_ten_minutes_start_a_sprint() {
        let mut c = Coach::default();
        assert!(!c.strike(0, 3) && !c.strike(300, 3) && c.progress().is_none());
        assert!(!c.strike(700, 3), "the first one is forgotten by now");
        assert!(c.strike(800, 3));
        assert_eq!(c.progress(), Some(0.0));
        // Spread out over the day nothing happens.
        let mut c = Coach::default();
        assert!((0..50).all(|i| !c.strike(i * 301, 3)));
    }

    #[test]
    fn five_minutes_are_five_minutes_of_work() {
        let mut c = Coach::default();
        c.five(0);
        assert!((1..200).all(|t| c.tick(t, false).is_none()));
        assert_eq!((200..).find_map(|t| Some((t, c.tick(t, true)?))), Some((499, News::FiveDone)));
        assert!(c.progress().is_none());
    }

    #[test]
    fn a_correction_takes_a_strike_back() {
        let mut c = Coach::default();
        assert!(!c.strike(0, 3) && !c.strike(1, 3));
        c.forgive();
        assert!(!c.strike(2, 3) && c.strike(3, 3));
        Coach::default().forgive(); // nothing to forgive
    }

    #[test]
    fn only_work_finishes_a_sprint() {
        let mut c = Coach::default();
        (0..3).for_each(|t| { c.strike(t, 3); });
        for t in 10..500 {
            assert_eq!(c.tick(t, false), None);
        }
        assert_eq!(c.progress(), Some(0.0));
        let news: Vec<_> = (500..1100).filter_map(|t| c.tick(t, true)).collect();
        assert_eq!(news, [News::Halfway, News::Finished]);
        assert!(c.progress().is_none() && !c.strike(1101, 3), "a clean start afterwards");
    }

    #[test]
    fn a_sprint_grows_but_ends_some_day() {
        let mut c = Coach::default();
        (0..3).for_each(|t| { c.strike(t, 3); });
        (3..100).for_each(|t| { assert!(!c.strike(t, 3)); });
        let end = (100..).find(|&t| c.tick(t, true) == Some(News::Finished)).unwrap();
        assert_eq!(end - 99, LONGEST as u64);
        let mut c = Coach::default();
        (0..3).for_each(|t| { c.strike(t, 3); });
        assert_eq!(c.tick(EXPIRES + 3, false), None);
        assert!(c.progress().is_none());
    }

    #[test]
    fn one_stubborn_program_is_one_offence() {
        let mut o = Offences::default();
        // It stays open for a minute and is told to close every 1.5 seconds.
        assert_eq!((0..40).filter(|i| o.is_new("editor.exe", i * 1500)).count(), 1);
        assert!(o.is_new("discord.exe", 60_000), "something else");
        assert!(o.is_new("editor.exe", 61_000));
        assert!(o.is_new("editor.exe", 61_000 + SAME_MS), "opened again later");
    }

    #[test]
    fn feeds_have_a_limit_that_recovers() {
        let mut f = Feed::default();
        assert_eq!((1..).find(|_| f.tick(true)), Some(180));
        assert!(!f.tick(false));
        // Ten minutes of work give back one minute.
        (0..599).for_each(|_| { f.tick(false); });
        assert_eq!((1..).find(|_| f.tick(true)), Some(60));
        // Short searches all day long are fine.
        let mut f = Feed::default();
        assert!((0..20_000).all(|s| !f.tick(s % 300 < 20)));
    }
}
