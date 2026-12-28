//! What she remembers about you: what tempts you, when you are weak, and how your days usually are.
//! All of it comes from her own files on this PC. No Windows calls here, so it is easy to test.

use crate::{day::Day, mood::Activity};

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Temptation {
    Instagram,
    Discord,
    X,
    Chess,
    Video,
    Game,
    Other,
}

const ALL: [Temptation; 7] = [Temptation::Instagram, Temptation::Discord, Temptation::X, Temptation::Chess, Temptation::Video, Temptation::Game, Temptation::Other];

impl Temptation {
    /// `what` is the address of a page or the name of a program.
    pub fn of(activity: Activity, what: &str, browser: bool) -> Temptation {
        let what = what.to_lowercase();
        let has = |w: &str| what.contains(w);
        match activity {
            _ if ["chess", "lucasr", "listudy"].iter().any(|w| has(w)) => Temptation::Chess,
            _ if has("instagram") => Temptation::Instagram,
            _ if has("discord") => Temptation::Discord,
            Activity::Social | Activity::Later(_) if ["x.com", "twitter"].iter().any(|w| has(w)) || activity == Activity::Social => Temptation::X,
            Activity::Fun if browser && ["youtube", "youtu.be", "twitch", "netflix", "tiktok"].iter().any(|w| has(w)) => Temptation::Video,
            Activity::Fun if !browser => Temptation::Game,
            _ => Temptation::Other,
        }
    }

    /// What she says the first time on a day.
    fn first(self) -> &'static [&'static str] {
        match self {
            Temptation::Instagram => &["Instagram? The only pretty girl you look at is me.", "No Instagram. Everything worth seeing stands right here."],
            Temptation::Discord => &["Discord can wait. I can't. Back to work.", "Your friends will survive without you. Will you survive me?"],
            Temptation::X => &["That page only makes you angry. That's my job.", "Strangers shouting at each other? No. Closed."],
            Temptation::Chess => &["Chess later, darling. Right now it's my move.", "Your king is safe. You are not. Back to work."],
            Temptation::Video => &["That video teaches you nothing. I could, though. Sit.", "Watch something clever. I like my men smart."],
            Temptation::Game => &["Games? You haven't even finished playing with my patience.", "You can play when I say so. I haven't said so."],
            Temptation::Other => &crate::mood::CLOSED,
        }
    }
}

/// The second time, and then more often.
const AGAIN: [&str; 3] = ["The same one again? You just like it when I'm strict.", "I closed that already. My memory is excellent, darling.", "Twice? Now you have my full attention."];
const OFTEN: [&str; 3] = ["You keep coming back to this. Put your phone away as well.", "Enough. Hands on the desk. Breathe. Now work.", "We both know you want to stop. So stop. For me."];
pub const WEAK_HOUR: [&str; 2] = ["This is the hour when you usually get weak. Not today.", "I know what you do around this time. Don't even try."];
pub const DRIFTING: [&str; 3] = ["Ten minutes, and nothing done. Whatever that is, wrap it up.", "You're drifting, darling. Come back to me. Back to work.", "Nice little detour. It ends now."];

/// Just before the moment when you usually give in.
pub const SOON: [&str; 3] = ["About now you usually slip. Prove me wrong.", "You get restless about now. Stay with me.", "I know that look. Five more minutes, then five more."];
/// You have held out clearly longer than usual.
pub const LONGER: [&str; 2] = ["Longer than usual, and still working. I'm impressed.", "Look at you, still going. I could get used to this."];
/// You were away from the desk for a while.
pub const BACK: [&str; 3] = ["There you are. I was about to come and get you. Sit.", "Finally. I don't like waiting for you, darling.", "Back at my desk? Good. Hands on the keyboard."];

/// Everything she can say here, and whether she is annoyed.
#[cfg(test)]
pub fn lines() -> Vec<(&'static str, bool)> {
    let first = ALL.into_iter().filter(|t| *t != Temptation::Other).flat_map(|t| t.first()).copied();
    first.chain(AGAIN).chain(OFTEN).map(|l| (l, true)).chain(WEAK_HOUR.into_iter().chain(DRIFTING).chain(SOON).chain(BACK).map(|l| (l, false))).collect()
}

/// How often you tried what today.
#[derive(Default)]
pub struct Temptations {
    date: u32,
    times: [usize; ALL.len()],
}

impl Temptations {
    /// You did it again. Gives what she says about it.
    pub fn caught(&mut self, what: Temptation, date: u32, turn: usize) -> &'static str {
        if self.date != date {
            *self = Temptations { date, ..Temptations::default() };
        }
        let times = &mut self.times[what as usize];
        *times += 1;
        let lines: &[&str] = match *times {
            _ if what == Temptation::Other => what.first(),
            1 => what.first(),
            2 | 3 => &AGAIN,
            _ => &OFTEN,
        };
        lines[turn % lines.len()]
    }
}

/// The hours in which you slip more often than usual, from her diary. An hour only counts if it happened on several
/// days, because one bad morning says nothing about you.
pub fn weak_hours(diary: &str, today: &str) -> Vec<u16> {
    const DAYS: usize = 3;
    let mut slips: Vec<(&str, u16)> = diary
        .lines()
        .filter(|l| l.get(19..).is_some_and(|rest| rest.trim_start().starts_with("closed ") && !rest.contains("closed in the background")))
        .filter_map(|l| Some((l.get(..10)?, l.get(11..13)?.parse().ok()?)))
        .filter(|(day, _)| *day != today)
        .collect();
    slips.dedup();
    let days = |hour: u16| slips.iter().filter(|s| s.1 == hour).count();
    let mut hours: Vec<u16> = (0..24).filter(|&h| days(h) >= DAYS).collect();
    // The worst ones first, and not more than two: a warning every hour would be noise.
    hours.sort_by_key(|&h| std::cmp::Reverse(days(h)));
    hours.truncate(2);
    hours
}

/// How today compares with the days before.
#[derive(Clone, Copy, Default, PartialEq, Debug)]
pub enum Trend {
    /// Too few days to say anything, or a day like the others.
    #[default]
    Usual,
    Better,
    Worse,
}

/// `history` has one finished day in each line.
pub fn trend(history: &str, today: &Day) -> Trend {
    let days: Vec<u32> = history.lines().filter_map(Day::read).filter(|d| d.date != today.date && d.worked >= 60).map(|d| d.worked).collect();
    let last = &days[days.len().saturating_sub(7)..];
    if last.len() < 2 {
        return Trend::Usual;
    }
    let usual = last.iter().sum::<u32>() as f32 / last.len() as f32;
    match today.worked as f32 / usual {
        r if r >= 1.15 => Trend::Better,
        r if r <= 0.7 => Trend::Worse,
        _ => Trend::Usual,
    }
}

/// Neither the mouse nor a key for this long means that you are not there.
pub const AWAY_SECS: u32 = 2 * 60;

/// Work is counted right away, but it is only certain that you were there once you touch something again.
#[derive(Default)]
pub struct Presence {
    /// Counted since you last touched something.
    unsure: u32,
}

impl Presence {
    /// Call once per second. Gives the seconds to take back, because you were away all along.
    pub fn tick(&mut self, idle: u32, counted: bool) -> u32 {
        if idle >= AWAY_SECS {
            return std::mem::take(&mut self.unsure);
        }
        // The clocks do not tick together, so one second may still be the last touch.
        self.unsure = if idle <= 1 { 0 } else { self.unsure + counted as u32 };
        0
    }
}

#[derive(PartialEq, Debug)]
pub enum Endurance {
    /// You usually give in soon after this.
    Soon,
    Longer,
}

/// How long you work before something tempts you. She learns it, and steps in shortly before.
#[derive(Default)]
pub struct Stamina {
    /// The last ones, in seconds of work.
    spans: Vec<u32>,
    worked: u32,
}

impl Stamina {
    const KEPT: usize = 15;
    /// With fewer she knows nothing about you yet.
    const ENOUGH: usize = 5;
    /// Trying the same thing again at once says nothing about how long you can work.
    const SHORTEST: u32 = 3 * 60;
    /// Below this she would talk all the time.
    const WORTH_SAYING: u32 = 10 * 60;

    pub fn read(text: &str) -> Stamina {
        let spans: Vec<u32> = text.split_whitespace().filter_map(|n| n.parse().ok()).filter(|n| (Self::SHORTEST..24 * 3_600).contains(n)).collect();
        Stamina { spans: spans[spans.len().saturating_sub(Self::KEPT)..].to_vec(), worked: 0 }
    }

    pub fn write(&self) -> String {
        self.spans.iter().map(|s| s.to_string()).collect::<Vec<_>>().join(" ")
    }

    /// The middle one, so that a single very good or very bad stretch does not count much.
    pub fn usual(&self) -> Option<u32> {
        let mut spans = self.spans.clone();
        spans.sort_unstable();
        (spans.len() >= Self::ENOUGH).then(|| spans[spans.len() / 2])
    }

    /// You worked for another second.
    pub fn work(&mut self) -> Option<Endurance> {
        self.worked += 1;
        let usual = self.usual().filter(|&u| u >= Self::WORTH_SAYING)?;
        match self.worked {
            w if w == usual / 10 * 9 => Some(Endurance::Soon),
            w if w == usual / 10 * 15 => Some(Endurance::Longer),
            _ => None,
        }
    }

    /// Something tempted you. Gives how long you had worked, if that says anything.
    pub fn slipped(&mut self) -> Option<u32> {
        let worked = std::mem::take(&mut self.worked);
        if worked < Self::SHORTEST {
            return None;
        }
        self.spans.push(worked);
        if self.spans.len() > Self::KEPT {
            self.spans.remove(0);
        }
        Some(worked)
    }

    pub fn take_back(&mut self, secs: u32) {
        self.worked = self.worked.saturating_sub(secs);
    }

    /// After a real pause you start fresh.
    pub fn rested(&mut self) {
        self.worked = 0;
    }
}

/// Notices that you come back after a longer time away.
#[derive(Default)]
pub struct Absence {
    gone: bool,
}

impl Absence {
    const LONG: u32 = 10 * 60;

    /// Call once per second. True in the moment you are back.
    pub fn tick(&mut self, idle: u32) -> bool {
        self.gone |= idle >= Self::LONG;
        idle < 5 && std::mem::take(&mut self.gone)
    }
}

/// Seconds you were busy with things that are neither banned nor work.
#[derive(Default)]
pub struct Drift {
    lost: u32,
    worked: u32,
}

impl Drift {
    const PATIENCE: u32 = 10 * 60;
    /// So much work in one go makes up for it.
    const BACK: u32 = 2 * 60;

    /// Call once per second. True when she should say something.
    pub fn tick(&mut self, activity: Activity, here: bool) -> bool {
        match activity {
            Activity::Work if here => {
                self.worked += 1;
                if self.worked >= Self::BACK {
                    self.lost = 0;
                }
            }
            Activity::Unknown if here => {
                self.worked = 0;
                self.lost += 1;
            }
            _ => {}
        }
        let enough = self.lost >= Self::PATIENCE;
        if enough {
            self.lost = 0;
        }
        enough
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn learns_how_long_you_hold_out() {
        let mut s = Stamina::default();
        let work = |s: &mut Stamina, secs: u32| (1..=secs).filter_map(|i| Some((i, s.work()?))).collect::<Vec<_>>();
        for minutes in [20, 25, 2, 30, 22, 90] {
            assert_eq!(work(&mut s, minutes * 60), [], "she does not know you yet");
            assert_eq!(s.slipped().is_some(), minutes > 3);
        }
        assert_eq!(s.usual(), Some(25 * 60));
        // One warning shortly before, one praise long after, and nothing else.
        assert_eq!(work(&mut s, 60 * 60), [(1_350, Endurance::Soon), (2_250, Endurance::Longer)]);
        s.rested();
        assert_eq!(s.slipped(), None);
        assert_eq!(work(&mut s, 1_349), []);
        s.take_back(120);
        assert_eq!(work(&mut s, 121).last(), Some(&(121, Endurance::Soon)), "time away does not count");
        // It survives a restart, and nonsense in the file does no harm.
        assert_eq!(Stamina::read(&s.write()).usual(), Some(25 * 60));
        assert_eq!(Stamina::read("abc -5 0 99999999 1200").spans, [1_200]);
        // Somebody who slips every five minutes is not talked to all the time.
        let mut short = Stamina::read("300 300 300 300 300 300");
        assert_eq!(work(&mut short, 3_600), []);
        (0..40).for_each(|_| { work(&mut short, 600); short.slipped(); });
        assert_eq!(short.spans.len(), Stamina::KEPT);
    }

    #[test]
    fn greets_you_once_when_you_are_back() {
        let mut a = Absence::default();
        assert!(!(0..599).any(|i| a.tick(i)) && !a.tick(0), "a short pause");
        assert!(!(0..2_000).any(|i| a.tick(i)));
        assert!(a.tick(1) && !a.tick(0));
    }

    #[test]
    fn knows_what_tempts_you() {
        let of = Temptation::of;
        assert_eq!(of(Activity::Social, "https://www.instagram.com/", true), Temptation::Instagram);
        assert_eq!(of(Activity::Social, "Discord.exe", false), Temptation::Discord);
        assert_eq!(of(Activity::Social, "https://x.com/home", true), Temptation::X);
        assert_eq!(of(Activity::Fun, "https://www.youtube.com/watch?v=dQw4w9WgXcQ", true), Temptation::Video);
        assert_eq!((of(Activity::Fun, "Battle.net.exe", false), of(Activity::Fun, "https://www.roblox.com", true)), (Temptation::Game, Temptation::Other));
    }

    #[test]
    fn gets_stricter_with_every_try() {
        let mut t = Temptations::default();
        let mut say = |what, date| t.caught(what, date, 0);
        assert_eq!(say(Temptation::Instagram, 1), Temptation::Instagram.first()[0]);
        assert_eq!((say(Temptation::Instagram, 1), say(Temptation::Instagram, 1), say(Temptation::Instagram, 1)), (AGAIN[0], AGAIN[0], OFTEN[0]));
        assert_eq!(say(Temptation::Chess, 1), Temptation::Chess.first()[0], "each one counts for itself");
        assert_eq!(say(Temptation::Instagram, 2), Temptation::Instagram.first()[0], "a new day");
    }

    #[test]
    fn finds_your_weak_hours() {
        let line = |day: u32, hour: u32, what: &str| format!("2026-12-{day:02} {hour:02}:15:05  {what}\r\n");
        let mut diary: String = [20, 21, 22, 23].iter().map(|&d| line(d, 14, "closed Social: firefox.exe | Instagram") + &line(d, 14, "closed Fun: a.exe | b")).collect();
        diary += &[21, 22, 23].iter().map(|&d| line(d, 10, "closed Chess: lucasr.exe | c")).collect::<String>();
        // One bad morning, tidying up, and anything else do not count.
        diary += &(0..9).map(|_| line(24, 9, "closed Social: x")).collect::<String>();
        diary += &[21, 22, 23].iter().map(|&d| line(d, 8, "closed in the background: X") + &line(d, 16, "sprint finished")).collect::<String>();
        assert_eq!(weak_hours(&diary, "2026-12-28"), [14, 10]);
        assert_eq!(weak_hours(&diary, "2026-12-23"), [14], "today is not finished yet");
        for broken in ["", "x", "2026", "2026-12-20 xx:15:05  closed Social: y", "ї".repeat(30).as_str()] {
            assert!(weak_hours(broken, "").is_empty());
        }
    }

    #[test]
    fn compares_with_your_usual_day() {
        let day = |date, hours: f32| Day { date, worked: (hours * 3600.0) as u32, ..Day::default() };
        let history: String = [day(1, 4.0), day(2, 0.0), day(3, 4.0)].iter().map(|d| d.write() + "\n").collect();
        let is = |hours| trend(&history, &day(9, hours));
        assert_eq!([is(5.0), is(4.0), is(2.0)], [Trend::Better, Trend::Usual, Trend::Worse]);
        assert_eq!(trend(&day(1, 4.0).write(), &day(9, 9.0)), Trend::Usual, "one day is no habit");
        assert_eq!(trend("broken\n\n1 2 3", &day(9, 9.0)), Trend::Usual);
    }

    #[test]
    fn time_away_does_not_count() {
        let mut p = Presence::default();
        // Every second counts at first, as in the program. Returns what is left in the end.
        let mut run = |idle: &mut dyn Iterator<Item = u32>| idle.fold(0i32, |sum, idle| {
            let counted = idle < AWAY_SECS;
            sum + counted as i32 - p.tick(idle, counted) as i32
        });
        assert_eq!(run(&mut (0..600).map(|_| 0)), 600);
        assert!(run(&mut (0..600)) <= 2, "you left, so nothing of it counts");
        assert_eq!(run(&mut (0..300).map(|s| s % 100)), 300, "reading, with a touch now and then");
    }

    #[test]
    fn notices_when_you_drift() {
        let mut d = Drift::default();
        let mut run = |activity, here, secs| (0..secs).filter(|_| d.tick(activity, here)).count();
        assert_eq!(run(Activity::Unknown, true, 599), 0);
        assert_eq!(run(Activity::Work, true, 30), 0); // a short look at your work does not help
        assert_eq!(run(Activity::Unknown, true, 1), 1);
        assert_eq!(run(Activity::Unknown, true, 500) + run(Activity::Work, true, 120) + run(Activity::Unknown, true, 500), 0);
        assert_eq!(run(Activity::Unknown, false, 5_000), 0, "you are not even there");
    }
}
