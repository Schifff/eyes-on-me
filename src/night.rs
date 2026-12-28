//! Bedtime. She reminds you, warns you, and at half past one she turns the PC off.
//! You can ask for 15 more minutes, once a night. No Windows calls here: hundreds of nights can be tested.

const HOUR: u32 = 3600;
/// What you have chosen in the settings, in seconds. Times are counted from noon, so that a night is not cut in two at
/// midnight. None if you do not want it.
#[derive(Clone, Copy, Default)]
pub struct Plan {
    pub reminder: Option<u32>,
    pub off: Option<u32>,
}

/// From minutes since midnight
pub fn from_noon(minutes: u16) -> u32 {
    (minutes as u32 * 60 + 12 * HOUR) % (24 * HOUR)
}

const MORNING: u32 = 18 * HOUR;
const EXTRA: u32 = 15 * 60;
/// If the PC is switched on again at night, you get this long.
const GRACE: u32 = 5 * 60;
/// A gap this long between two ticks means that the PC was asleep.
const ASLEEP: u32 = 90;

const EVENING: &str = "It's late, darling. Bed. Don't make me come and get you.";
const HALF_HOUR: &str = "Half an hour left. Then I turn this off, and you off to bed.";
const FIVE: &str = "5 minutes. Save your work now.";
const ONE: &str = "One minute. Good night, sweetheart.";
pub const GRANTED: &str = "Those puppy eyes. Fine, 15 minutes. Not one more.";

#[cfg(test)]
pub const LINES: [&str; 5] = [EVENING, HALF_HOUR, FIVE, ONE, GRANTED];

#[derive(PartialEq, Debug, Clone, Copy)]
pub enum Event {
    Say(&'static str),
    PowerOff,
}

#[derive(Default)]
pub struct Night {
    pub plan: Plan,
    last: Option<u32>,
    /// When the PC woke up or she was started.
    awake_since: u32,
    extended: bool,
}

impl Night {
    /// Call about once per second with the seconds since midnight. She never interrupts a call.
    pub fn tick(&mut self, second_of_day: u32, in_call: bool) -> Option<Event> {
        let t = (second_of_day + 12 * HOUR) % (24 * HOUR);
        let last = match self.last.replace(t) {
            Some(last) if t >= last && t - last < ASLEEP => last,
            last => {
                // A new day, the first tick, or the PC slept.
                if last.is_none_or(|last| t < last) {
                    self.extended = false;
                }
                self.awake_since = t;
                t
            }
        };
        let passed = |moment: u32| last < moment && moment <= t;
        if self.plan.reminder.is_some_and(passed) {
            return Some(Event::Say(EVENING));
        }
        let off = self.off()?;
        if in_call && t + GRACE >= off && t < MORNING {
            // After the call there are five minutes left, beginning with the next tick.
            self.awake_since = t + 1;
            return None;
        }
        if t >= off && t < MORNING {
            // If turning off does not work, she tries again after a while.
            self.awake_since = t;
            return Some(Event::PowerOff);
        }
        // With the extra time, "half an hour" has been said before.
        let warnings = [(1800, HALF_HOUR), (300, FIVE), (60, ONE)];
        warnings.into_iter().find(|&(before, line)| off < MORNING && passed(off - before) && !(self.extended && line == HALF_HOUR)).map(|(_, line)| Event::Say(line))
    }

    fn off(&self) -> Option<u32> {
        let planned = self.plan.off? + if self.extended { EXTRA } else { 0 };
        // Switched on at night: a little time is left, but not a whole evening.
        Some(planned.max(self.awake_since + GRACE))
    }

    /// Whether you may still ask for more time now.
    pub fn may_ask(&self) -> bool {
        !self.extended && self.plan.off.is_some_and(|off| self.last.is_some_and(|t| t + 1800 >= off && t < MORNING && self.awake_since < off))
    }

    /// 15 more minutes. False if you have had them already.
    pub fn extend(&mut self) -> bool {
        let granted = self.may_ask();
        self.extended |= granted;
        granted
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Reminder at 23:30, off at 1:30
    fn night() -> Night {
        Night { plan: Plan { reminder: Some(from_noon(23 * 60 + 30)), off: Some(from_noon(90)) }, ..Night::default() }
    }

    fn at(hour: u32, minute: u32) -> u32 {
        hour * HOUR + minute * 60
    }

    /// Runs from one time to another, second by second, and lists what happens and when.
    fn run(n: &mut Night, from: u32, to: u32, in_call: impl Fn(u32) -> bool) -> Vec<(u32, u32, Event)> {
        let mut out = Vec::new();
        let mut t = from;
        while t != to {
            if let Some(e) = n.tick(t, in_call(t)) {
                out.push((t / HOUR, t / 60 % 60, e));
            }
            t = (t + 1) % (24 * HOUR);
        }
        out
    }

    #[test]
    fn only_what_you_want() {
        let with = |reminder, off| Night { plan: Plan { reminder, off }, ..Night::default() };
        assert_eq!(run(&mut with(None, None), at(8, 0), at(7, 59), |_| false), [], "neither");
        assert_eq!(run(&mut with(Some(from_noon(22 * 60)), None), at(8, 0), at(7, 59), |_| false), [(22, 0, Event::Say(EVENING))]);
        let early = run(&mut with(None, Some(from_noon(23 * 60))), at(8, 0), at(23, 1), |_| false);
        assert_eq!(early, [(22, 30, Event::Say(HALF_HOUR)), (22, 55, Event::Say(FIVE)), (22, 59, Event::Say(ONE)), (23, 0, Event::PowerOff)]);
        // Switched on in the settings long after that time: five minutes are left, not zero.
        let mut late = with(None, None);
        run(&mut late, at(20, 0), at(23, 30), |_| false);
        assert!(!late.may_ask());
    }

    #[test]
    fn a_normal_night() {
        let mut n = night();
        let day = run(&mut n, at(8, 0), at(1, 31), |_| false);
        assert_eq!(day, [(23, 30, Event::Say(EVENING)), (1, 0, Event::Say(HALF_HOUR)), (1, 25, Event::Say(FIVE)), (1, 29, Event::Say(ONE)), (1, 30, Event::PowerOff)]);
    }

    #[test]
    fn a_hundred_nights_with_one_extension_each() {
        let mut n = night();
        for night in 0..100 {
            assert!(!n.may_ask());
            run(&mut n, at(7, 0), at(1, 10), |_| false);
            assert!(n.extend(), "night {night}");
            assert!(!n.extend(), "only once");
            let rest = run(&mut n, at(1, 10), at(1, 46), |_| false);
            assert_eq!(rest, [(1, 40, Event::Say(FIVE)), (1, 44, Event::Say(ONE)), (1, 45, Event::PowerOff)], "night {night}");
            // The PC is off until the next day.
        }
    }

    #[test]
    fn switching_it_on_again_gives_five_minutes() {
        let mut n = night();
        run(&mut n, at(20, 0), at(1, 31), |_| false);
        let again = run(&mut n, at(3, 0), at(3, 6), |_| false);
        assert_eq!(again, [(3, 4, Event::Say(ONE)), (3, 5, Event::PowerOff)]);
        assert!(!n.may_ask(), "that is not what the 15 minutes are for");
        // The morning is free, whatever happened at night.
        assert_eq!(run(&mut n, at(5, 58), at(23, 0), |_| false), []);
    }

    #[test]
    fn never_during_a_call() {
        let mut n = night();
        let night = run(&mut n, at(1, 20), at(2, 30), |t| t < at(2, 10));
        assert_eq!(night[..3], [(2, 10, Event::Say(FIVE)), (2, 14, Event::Say(ONE)), (2, 15, Event::PowerOff)], "five minutes after the call");
    }

    #[test]
    fn tries_again_when_turning_off_fails() {
        let mut n = night();
        let offs = run(&mut n, at(1, 0), at(1, 46), |_| false).iter().filter(|e| e.2 == Event::PowerOff).count();
        assert_eq!(offs, 4, "at 1:30, 1:35, 1:40 and 1:45");
    }

    #[test]
    fn a_slow_or_changed_clock_does_no_harm() {
        let mut n = night();
        // Ticks every 40 seconds still notice every moment.
        let mut said = 0;
        for t in (at(23, 0)..at(23, 59)).step_by(40) {
            said += n.tick(t, false).is_some() as u32;
        }
        assert_eq!(said, 1);
        // Setting the clock back at night only starts the five minutes anew.
        let mut n = night();
        run(&mut n, at(1, 0), at(1, 29), |_| false);
        assert_eq!(n.tick(at(12, 0), false), None);
        assert_eq!(n.tick(at(1, 29), false), None);
    }
}
