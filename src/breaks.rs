//! When your eyes need a rest. No Windows calls here, so it is easy to test.

/// Seconds of screen time before a break.
const SCREEN_TIME: u32 = 20 * 60;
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

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Exercise {
    LookFar,
    Blink,
    CloseEyes,
    StandUp,
}

/// The exercises of a break and how many seconds each takes.
pub const SHORT: &[(Exercise, u32)] = &[(Exercise::LookFar, 20), (Exercise::Blink, 15), (Exercise::CloseEyes, 15)];
pub const LONG: &[(Exercise, u32)] = &[(Exercise::StandUp, 5 * 60)];

/// In the order of `Exercise`.
pub const INSTRUCTIONS: [&str; 4] = [
    "Look at something far away, out of the window if you can.",
    "Blink slowly, together with me.",
    "Close your eyes and relax, until I tell you to open them.",
    "Stand up, walk around, drink some water. That's an order.",
];

pub fn instruction(exercise: Exercise) -> &'static str {
    INSTRUCTIONS[exercise as usize]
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
    pub fn tick(&mut self, idle_secs: u32, hold: bool) -> Option<&'static [(Exercise, u32)]> {
        if idle_secs >= AWAY && !hold {
            self.away(idle_secs);
            return None;
        }
        // Watching a full-screen video is screen time, even without touching anything.
        if idle_secs < 60 || hold {
            self.screen += 1;
        }
        if self.screen < SCREEN_TIME {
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
            Some(LONG)
        } else {
            self.short += 1;
            Some(SHORT)
        }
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

    pub fn postpone(&mut self) {
        self.screen = SCREEN_TIME - POSTPONED;
    }

    /// For trying a break without waiting 20 minutes.
    #[cfg(debug_assertions)]
    pub fn due(short: u32) -> Self {
        Breaks { screen: SCREEN_TIME, waited: MAX_HOLD, short }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Runs until a break starts and says after how many seconds.
    fn run(b: &mut Breaks, idle: u32, hold: bool) -> (u32, &'static [(Exercise, u32)]) {
        (1..).find_map(|s| b.tick(idle, hold).map(|kind| (s, kind))).unwrap()
    }

    #[test]
    fn every_third_break_is_long() {
        let mut b = Breaks::default();
        let kinds: Vec<_> = (0..4).map(|_| run(&mut b, 5, false)).collect();
        assert_eq!(kinds, [(1200, SHORT), (1200, SHORT), (1200, LONG), (1200, SHORT)]);
    }

    #[test]
    fn waits_for_a_good_moment_but_not_forever() {
        assert_eq!(run(&mut Breaks::default(), 0, false).0, 1200 + 119, "typing");
        assert_eq!(run(&mut Breaks::default(), 0, true).0, 1200 + 899, "game");
        // The break comes right after the game ends, even in the middle of clicking.
        let mut b = Breaks::default();
        for _ in 0..1500 {
            assert_eq!(b.tick(0, true), None);
        }
        assert!(b.tick(0, false).is_some());
    }

    #[test]
    fn stepping_away_counts_as_a_break() {
        let mut b = Breaks::default();
        for _ in 0..1100 {
            b.tick(0, false);
        }
        b.tick(180, false);
        assert_eq!(run(&mut b, 5, false).0, 1200);
        run(&mut b, 5, false);
        b.tick(300, false); // long enough to replace the long break
        assert_eq!(run(&mut b, 5, false).1, SHORT);
        // Reading for a minute without input pauses the clock.
        let mut b = Breaks::default();
        for _ in 0..5000 {
            assert_eq!(b.tick(100, false), None);
        }
        // A video still counts.
        assert_eq!(run(&mut Breaks::default(), 4000, true).0, 1200 + 899);
        b.postpone();
        assert_eq!(run(&mut b, 5, false).0, 300);
    }
}
