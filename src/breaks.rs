//! When your eyes need a rest. No Windows calls here, so it is easy to test.

/// Away this long, your eyes have already rested.
const AWAY: u32 = 3 * 60;
/// Away this long also counts as the long break.
const LONG_AWAY: u32 = 5 * 60;
/// Without input for this long you are not in the middle of a sentence.
const PAUSE: u32 = 3;
/// The longest she waits for a pause, and for a game or video to end.
const MAX_WAIT: u32 = 2 * 60;
const MAX_HOLD: u32 = 15 * 60;
/// After an emergency exit she comes back in five minutes.
const POSTPONED: u32 = 5 * 60;

/// What you have chosen in the settings.
#[derive(Clone, Copy)]
pub struct Plan {
    pub eyes: bool,
    pub long: bool,
    /// Seconds of screen time before a break
    pub every: u32,
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Due {
    /// Exercises for the eyes.
    Short,
    /// Standing up.
    Long,
}

#[derive(Default)]
pub struct Breaks {
    screen: u32,
    waited: u32,
    /// Short breaks since the last long one.
    short: u32,
}

impl Breaks {
    /// Call once per second. `hold` means something should not be interrupted, like a game.
    /// Returns the break to start now.
    pub fn tick(&mut self, idle_secs: u32, hold: bool, plan: Plan) -> Option<Due> {
        if idle_secs >= AWAY && !hold {
            self.away(idle_secs);
            return None;
        }
        // Watching a full-screen video is screen time, even without touching anything.
        if idle_secs < 60 || hold {
            self.screen += 1;
        }
        if self.screen < plan.every {
            return None;
        }
        self.waited += 1;
        let busy = hold || idle_secs < PAUSE;
        if busy && self.waited < if hold { MAX_HOLD } else { MAX_WAIT } {
            return None;
        }
        self.screen = 0;
        self.waited = 0;
        if self.short >= 2 {
            self.short = 0;
            return if plan.long { Some(Due::Long) } else { plan.eyes.then_some(Due::Short) };
        }
        self.short += 1;
        plan.eyes.then_some(Due::Short)
    }

    pub fn away(&mut self, secs: u32) {
        if secs >= AWAY {
            self.screen = 0;
            self.waited = 0;
        }
        if secs >= LONG_AWAY {
            self.short = 0;
        }
    }

    pub fn postpone(&mut self, plan: Plan) {
        self.screen = plan.every.saturating_sub(POSTPONED);
    }

    /// For trying a break without waiting 20 minutes.
    #[cfg(debug_assertions)]
    pub fn due(short: u32) -> Self {
        Breaks { screen: 24 * 3_600, waited: MAX_HOLD, short }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const PLAN: Plan = Plan { eyes: true, long: true, every: 20 * 60 };

    /// Runs until a break starts and says after how many seconds.
    fn run(b: &mut Breaks, idle: u32, hold: bool) -> (u32, Due) {
        (1..).find_map(|s| b.tick(idle, hold, PLAN).map(|kind| (s, kind))).unwrap()
    }

    #[test]
    fn every_third_break_is_long() {
        let mut b = Breaks::default();
        let kinds: Vec<_> = (0..4).map(|_| run(&mut b, 5, false)).collect();
        assert_eq!(kinds, [(1200, Due::Short), (1200, Due::Short), (1200, Due::Long), (1200, Due::Short)]);
    }

    #[test]
    fn only_the_breaks_that_you_want() {
        let list = |plan: Plan| {
            let mut b = Breaks::default();
            (1..=6 * 1200).filter_map(|s| Some((s, b.tick(5, false, plan)?))).collect::<Vec<_>>()
        };
        assert_eq!(list(Plan { long: false, ..PLAN }), [1, 2, 3, 4, 5, 6].map(|n| (n * 1200, Due::Short)));
        assert_eq!(list(Plan { eyes: false, ..PLAN }), [(3600, Due::Long), (7200, Due::Long)]);
        assert_eq!(list(Plan { eyes: false, long: false, ..PLAN }), []);
        assert_eq!(list(Plan { every: 3000, ..PLAN }), [(3000, Due::Short), (6000, Due::Short)]);
    }

    #[test]
    fn waits_for_a_good_moment_but_not_forever() {
        assert_eq!(run(&mut Breaks::default(), 0, false).0, 1200 + 119, "typing");
        assert_eq!(run(&mut Breaks::default(), 0, true).0, 1200 + 899, "game");
        // The break comes right after the game ends, even in the middle of clicking.
        let mut b = Breaks::default();
        for _ in 0..1500 {
            assert_eq!(b.tick(0, true, PLAN), None);
        }
        assert!(b.tick(0, false, PLAN).is_some());
    }

    #[test]
    fn stepping_away_counts_as_a_break() {
        let mut b = Breaks::default();
        for _ in 0..1100 {
            b.tick(0, false, PLAN);
        }
        b.tick(180, false, PLAN);
        assert_eq!(run(&mut b, 5, false).0, 1200);
        run(&mut b, 5, false);
        b.tick(300, false, PLAN); // long enough to replace the long break
        assert_eq!(run(&mut b, 5, false).1, Due::Short);
        // Reading for a minute without input pauses the clock.
        let mut b = Breaks::default();
        for _ in 0..5000 {
            assert_eq!(b.tick(100, false, PLAN), None);
        }
        // A video still counts.
        assert_eq!(run(&mut Breaks::default(), 4000, true).0, 1200 + 899);
        b.postpone(PLAN);
        assert_eq!(run(&mut b, 5, false).0, 300);
    }
}
