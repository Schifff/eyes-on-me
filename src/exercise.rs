//! The exercises of an eye break. She shows them, you repeat, and she notices whether you do:
//! by your mouse, the space bar, and by your hands staying still. There is no camera.
//! No Windows calls here, so whole breaks can be tested with imaginary users.

use std::f32::consts::TAU;

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Path {
    /// From side to side, then up and down.
    Cross,
    Circle,
    /// A lying eight.
    Eight,
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Kind {
    /// A light moves over the screen. Your eyes and mouse go with it.
    Follow(Path),
    /// Your finger, then something far away, and back.
    NearFar,
    /// Slow blinks. You tap the space bar each time. Measured in blinks, not in seconds.
    Blink,
    CloseEyes,
    StandUp,
}

pub struct Step {
    pub kind: Kind,
    /// Seconds of doing it properly. For `Blink` the number of blinks.
    pub amount: f32,
}

const fn step(kind: Kind, amount: f32) -> Step {
    Step { kind, amount }
}

/// Short breaks take turns, so that they do not get boring.
pub const SHORT: [&[Step]; 3] = [
    &[step(Kind::Follow(Path::Cross), 24.0), step(Kind::Blink, 8.0), step(Kind::CloseEyes, 15.0)],
    &[step(Kind::NearFar, 24.0), step(Kind::Follow(Path::Circle), 20.0), step(Kind::CloseEyes, 15.0)],
    &[step(Kind::Follow(Path::Eight), 24.0), step(Kind::NearFar, 16.0), step(Kind::Blink, 8.0)],
];
pub const LONG: &[Step] = &[step(Kind::StandUp, 300.0)];

const FOLLOW: &str = "Follow the light with your eyes and mouse. Keep your head still.";
const FINGER: &str = "Hold a finger in front of your nose, and look at it.";
const FAR: &str = "Now look far away, out of the window.";
const NEAR: &str = "And back to your finger.";
const BLINK: &str = "Blink slowly with me, and tap the space bar each time.";
const CLOSE: &str = "Close your eyes and relax, until I tell you to open them.";
const STAND: &str = "Up you get. Walk around, drink some water. That's an order.";
const CATCH_UP: &str = "Too slow, darling. The light is over there. Catch up.";
const HANDS_OFF: &str = "Hands off the mouse. Your hands are mine for a minute.";
const TAP: &str = "Tap the space bar every time you blink.";
const SAW_THAT: &str = "I saw that. No peeking, cheater.";
const KEEP_WALKING: &str = "Did I say sit down? Keep walking. I'm enjoying this.";
pub const PERFECT: &str = "Perfect. You do everything I say, and you like it. Good boy.";
pub const DONE: &str = "All done. Open your eyes. Yes, I'm still this pretty.";

/// Everything she can say here, and whether she is annoyed.
#[cfg(test)]
pub const LINES: [(&str, bool); 14] = [
    (FOLLOW, false),
    (FINGER, false),
    (FAR, false),
    (NEAR, false),
    (BLINK, false),
    (CLOSE, false),
    (STAND, false),
    (CATCH_UP, true),
    (HANDS_OFF, true),
    (TAP, true),
    (SAW_THAT, true),
    (KEEP_WALKING, true),
    (PERFECT, false),
    (DONE, false),
];

/// How close your mouse must be to the light, in screen heights.
const CLOSE_ENOUGH: f32 = 0.12;
/// One slow blink, and when in it her eyes are closed.
const BLINK_SECS: f32 = 2.6;
const EYES_SHUT: std::ops::Range<f32> = 1.2..2.0;
/// Looking at one distance.
const LOOK_SECS: f32 = 4.0;
/// She reminds you after this long, and not more often than this.
const PATIENCE: f32 = 4.0;
const BETWEEN_REMINDERS: f32 = 9.0;
/// Touching the mouse this recently means your hands are not still.
const STILL: f32 = 0.5;
const REALLY_AWAY: f32 = 3.0;
/// Nobody is trapped: a step ends after this many times its length, done or not.
const ENOUGH: f32 = 2.0;

/// What you are doing right now.
#[derive(Clone, Copy)]
pub struct You {
    /// Your mouse, as a part of the screen from its top left corner.
    pub mouse: (f32, f32),
    /// Width of the screen divided by its height.
    pub aspect: f32,
    /// Seconds since you touched the mouse or a key.
    pub still: f32,
    /// You have just tapped the space bar or clicked.
    pub tapped: bool,
    /// She is still speaking, so nothing counts yet.
    pub listening: bool,
}

/// What she shows.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Show {
    /// The light, and whether you are with it.
    Light { at: (f32, f32), with_you: bool },
    Finger,
    Distance,
    /// Whether her eyes are shut at this moment.
    Eyes { shut: bool },
    Standing,
}

pub struct Moment {
    pub show: Show,
    /// Something to say now.
    pub say: Option<&'static str>,
    /// How much of this step is done, 0 to 1.
    pub done: f32,
    /// What is left: seconds, or blinks.
    pub left: f32,
}

pub enum Next {
    Go(Moment),
    /// The break is over. True if you did everything without a reminder.
    Over(bool),
}

pub struct Session {
    steps: &'static [Step],
    current: usize,
    begun: bool,
    done: f32,
    /// Seconds in this step, without the time she speaks.
    spent: f32,
    /// Seconds in which you did not follow.
    off: f32,
    since_reminder: f32,
    reminders: u32,
    /// In `Blink`, whether this blink has been counted.
    counted: bool,
    missed: u32,
}

impl Session {
    pub fn new(steps: &'static [Step]) -> Session {
        Session { steps, current: 0, begun: false, done: 0.0, spent: 0.0, off: 0.0, since_reminder: BETWEEN_REMINDERS, reminders: 0, counted: false, missed: 0 }
    }

    pub fn kind(&self) -> Option<Kind> {
        self.steps.get(self.current).map(|s| s.kind)
    }

    pub fn tick(&mut self, dt: f32, you: &You) -> Next {
        let Some(&Step { kind, amount }) = self.steps.get(self.current) else { return Next::Over(self.reminders == 0) };
        let mut say = None;
        if !self.begun {
            self.begun = true;
            say = Some(match kind {
                Kind::Follow(_) => FOLLOW,
                Kind::NearFar => FINGER,
                Kind::Blink => BLINK,
                Kind::CloseEyes => CLOSE,
                Kind::StandUp => STAND,
            });
        }
        let dt = if you.listening || say.is_some() { 0.0 } else { dt };
        self.spent += dt;
        self.since_reminder += dt;
        let before = self.done;

        let show = match kind {
            Kind::Follow(path) => {
                let at = place(path, self.done / amount, you.aspect);
                let distance = ((at.0 - you.mouse.0) * you.aspect).hypot(at.1 - you.mouse.1);
                let with_you = distance <= CLOSE_ENOUGH;
                // The light waits when you are not with it, so the only way through is to follow.
                self.follow(with_you, dt, 1.0, CATCH_UP, &mut say);
                Show::Light { at: place(path, self.done / amount, you.aspect), with_you }
            }
            Kind::NearFar => {
                self.follow(you.still >= STILL, dt, 1.0, HANDS_OFF, &mut say);
                let turn = |done: f32| (done / LOOK_SECS) as u32;
                let near = turn(self.done) % 2 == 0;
                if turn(self.done) != turn(before) && self.done < amount {
                    say = Some(if near { NEAR } else { FAR });
                }
                if near { Show::Finger } else { Show::Distance }
            }
            Kind::Blink => {
                let (old, new) = ((self.spent - dt) / BLINK_SECS, self.spent / BLINK_SECS);
                // A tap may come a little early or late, but only one counts per blink.
                if you.tapped && !self.counted && dt > 0.0 && new.fract() * BLINK_SECS > 0.7 {
                    self.counted = true;
                    self.missed = 0;
                    self.done += 1.0;
                }
                if new as u32 != old as u32 {
                    if !self.counted {
                        self.missed += 1;
                    }
                    self.counted = false;
                    if self.missed >= 3 {
                        self.missed = 0;
                        self.remind(TAP, &mut say);
                    }
                }
                Show::Eyes { shut: dt > 0.0 && EYES_SHUT.contains(&(new.fract() * BLINK_SECS)) }
            }
            Kind::CloseEyes => {
                // The first moment is for letting go of the mouse.
                self.follow(you.still >= STILL || self.spent < 1.5, dt, 0.25, SAW_THAT, &mut say);
                Show::Eyes { shut: true }
            }
            Kind::StandUp => {
                self.follow(you.still >= REALLY_AWAY, dt, 3.0, KEEP_WALKING, &mut say);
                Show::Standing
            }
        };

        let whole = if kind == Kind::Blink { amount * BLINK_SECS } else { amount };
        if self.done >= amount || self.spent >= whole * ENOUGH {
            if self.done < amount {
                self.reminders += 1; // not perfect
            }
            *self = Session { current: self.current + 1, reminders: self.reminders, ..Session::new(self.steps) };
            if self.current == self.steps.len() {
                return Next::Over(self.reminders == 0);
            }
        }
        Next::Go(Moment { show, say, done: (self.done / amount).min(1.0), left: (amount - self.done).max(0.0) })
    }

    /// Time counts only while you do what she says. `patience` is a part of her usual patience.
    fn follow(&mut self, properly: bool, dt: f32, patience: f32, reminder: &'static str, say: &mut Option<&'static str>) {
        if properly {
            self.done += dt;
            self.off = 0.0;
        } else {
            self.off += dt;
            if self.off >= PATIENCE * patience {
                self.off = 0.0;
                self.remind(reminder, say);
            }
        }
    }

    fn remind(&mut self, text: &'static str, say: &mut Option<&'static str>) {
        self.reminders += 1;
        if self.since_reminder >= BETWEEN_REMINDERS {
            self.since_reminder = 0.0;
            *say = Some(text);
        }
    }
}

/// Where the light is after a part of its way, as a part of the screen.
fn place(path: Path, part: f32, aspect: f32) -> (f32, f32) {
    let t = part.clamp(0.0, 1.0);
    match path {
        // It passes the middle of the screen when it changes direction, so there is no jump.
        Path::Cross if t < 0.5 => (0.5 + 0.42 * (t * 4.0 * TAU).sin(), 0.5),
        Path::Cross => (0.5, 0.5 + 0.38 * ((t - 0.5) * 4.0 * TAU).sin()),
        // Two rounds one way, then back
        Path::Circle => {
            let angle = (1.0 - (2.0 * t - 1.0).abs()) * 2.0 * TAU;
            (0.5 + 0.38 / aspect * angle.sin(), 0.5 - 0.38 * angle.cos())
        }
        Path::Eight => {
            let angle = t * 3.0 * TAU;
            (0.5 + 0.4 * angle.sin(), 0.5 + 0.32 * (2.0 * angle).sin())
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const DT: f32 = 0.03;
    const YOU: You = You { mouse: (0.0, 0.0), aspect: 1.6, still: 60.0, tapped: false, listening: false };

    /// Plays a whole break. `act` decides from the last picture what the imaginary user does.
    fn play(steps: &'static [Step], mut act: impl FnMut(Show, f32) -> You) -> (f32, bool, Vec<&'static str>) {
        let (mut s, mut time, mut said, mut speaking) = (Session::new(steps), 0.0, Vec::new(), 0.0f32);
        let mut show = Show::Standing;
        loop {
            speaking = (speaking - DT).max(0.0);
            let you = You { listening: speaking > 0.0, ..act(show, time) };
            match s.tick(DT, &you) {
                Next::Over(perfect) => return (time, perfect, said),
                Next::Go(m) => {
                    show = m.show;
                    assert!((0.0..=1.0).contains(&m.done) && m.left >= 0.0);
                    if let Some(line) = m.say {
                        said.push(line);
                        speaking = 3.0;
                    }
                }
            }
            time += DT;
            assert!(time < 1000.0, "never ends");
        }
    }

    /// Does exactly what she shows, with a slightly slow hand.
    fn diligent() -> impl FnMut(Show, f32) -> You {
        let (mut hand, mut shut) = ((0.5f32, 0.5f32), false);
        move |show, _| {
            let mut you = YOU;
            let mut now_shut = false;
            match show {
                Show::Light { at, .. } => {
                    hand = (hand.0 + (at.0 - hand.0) * 0.2, hand.1 + (at.1 - hand.1) * 0.2);
                    you.still = 0.0;
                }
                Show::Eyes { shut } => now_shut = shut,
                _ => {}
            }
            you.mouse = hand;
            you.tapped = now_shut && !shut;
            shut = now_shut;
            you
        }
    }

    #[test]
    fn a_diligent_user_is_praised_and_is_done_in_time() {
        for (i, steps) in SHORT.into_iter().enumerate() {
            let (time, perfect, said) = play(steps, diligent());
            assert!(perfect, "break {i}: {said:?}");
            assert!((60.0..100.0).contains(&time), "break {i} takes {time} s");
        }
        let (time, perfect, _) = play(LONG, diligent());
        assert!(perfect && (300.0..310.0).contains(&time), "{time}");
    }

    #[test]
    fn a_lazy_user_is_reminded_but_not_trapped() {
        for steps in SHORT.into_iter().chain([LONG]) {
            // Plays with the mouse in a corner all the time
            let (time, perfect, said) = play(steps, |_, _| You { mouse: (0.02, 0.02), still: 0.0, ..YOU });
            assert!(!perfect && said.iter().any(|l| LINES.contains(&(l, true))), "{said:?}");
            let planned: f32 = steps.iter().map(|s| if s.kind == Kind::Blink { s.amount * BLINK_SECS } else { s.amount }).sum();
            assert!(time < planned * ENOUGH * 1.6, "{time} s instead of {planned} s");
            // Nagging has limits.
            assert!((said.len() as f32) < time / 6.0, "{} lines in {time} s", said.len());
        }
    }

    #[test]
    fn cheating_does_not_help() {
        // Hammering the space bar counts one blink at a time.
        let mut s = Session::new(&[Step { kind: Kind::Blink, amount: 8.0 }]);
        let mut time = 0.0;
        while let Next::Go(_) = s.tick(DT, &You { tapped: true, ..YOU }) {
            time += DT;
        }
        assert!(time > 7.0 * BLINK_SECS, "{time}");
        // With the mouse far away the light does not move at all.
        let mut s = Session::new(SHORT[0]);
        let mut seen = Vec::new();
        for _ in 0..500 {
            if let Next::Go(Moment { show: Show::Light { at, .. }, .. }) = s.tick(DT, &You { mouse: (0.0, 0.0), ..YOU }) {
                seen.push(at);
            }
        }
        assert!(seen.len() == 500 && seen.iter().all(|&p| p == seen[0]));
    }

    #[test]
    fn the_light_moves_smoothly_inside_the_screen() {
        for path in [Path::Cross, Path::Circle, Path::Eight] {
            let mut before = place(path, 0.0, 1.6);
            for i in 1..=2000 {
                let now = place(path, i as f32 / 2000.0, 1.6);
                assert!((0.05..=0.95).contains(&now.0) && (0.05..=0.95).contains(&now.1), "{path:?} {now:?}");
                // Slow enough for the eyes: at most one and a half screen heights per second in a 20 second step
                let speed = ((now.0 - before.0) * 1.6).hypot(now.1 - before.1) * 100.0;
                assert!(speed < 1.5, "{path:?} jumps at {i}: {speed}");
                before = now;
            }
        }
    }

    #[test]
    fn nothing_counts_while_she_speaks() {
        let mut s = Session::new(SHORT[1]);
        for _ in 0..1000 {
            let Next::Go(m) = s.tick(DT, &You { listening: true, ..YOU }) else { panic!("over") };
            assert_eq!(m.done, 0.0);
        }
    }
}
