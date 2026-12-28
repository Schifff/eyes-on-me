//! The exercises of an eye break. She leads: she sets the pace, gives permission, and makes it longer when you
//! do not listen. You never need the mouse, because your eyes should move and not your hand. There is no camera,
//! so she checks you with the space bar, the arrow keys, and by your hands staying still.
//!
//! What helps against tired eyes from screens: looking far away for 20 seconds (American Academy of Ophthalmology),
//! and 15 times closing, squeezing and opening the eyes, three times a day (Wolffsohn and others, 2025). The moving
//! light only loosens the eyes, so that part is the game.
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
pub enum Side {
    Left,
    Right,
    Up,
    Down,
}

const SIDES: [Side; 4] = [Side::Left, Side::Right, Side::Up, Side::Down];

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Kind {
    /// Your eyes follow a light at her speed. You tap when it turns into a heart.
    Follow(Path),
    /// The light jumps. You tap only for hearts.
    Jump,
    /// You look where she points and press that arrow key. Measured in times.
    Point,
    /// Your thumb, then something far away, and back. You tap when it is sharp. Measured in changes.
    NearFar,
    /// Close, squeeze, open. You hold the space bar while your eyes are shut. Measured in times.
    Squeeze,
    /// Out of the window, with your hands off everything.
    Far,
    CloseEyes,
    StandUp,
}

impl Kind {
    /// Counted in times instead of seconds.
    pub fn is_counted(self) -> bool {
        matches!(self, Kind::Point | Kind::NearFar | Kind::Squeeze)
    }

    /// The key you need, and when.
    pub fn key(self) -> (&'static str, &'static str) {
        match self {
            Kind::Follow(_) | Kind::Jump => ("Space", "only for a heart"),
            Kind::Point => ("\u{2190} \u{2191} \u{2193} \u{2192}", "where I point"),
            Kind::NearFar => ("Space", "when it's sharp"),
            Kind::Squeeze => ("Space", "hold it while they're shut"),
            Kind::Far | Kind::CloseEyes => ("", "hands off everything"),
            Kind::StandUp => ("", "away from the desk"),
        }
    }
}

pub struct Step {
    pub kind: Kind,
    /// Seconds, or how many times.
    pub amount: f32,
}

const fn step(kind: Kind, amount: f32) -> Step {
    Step { kind, amount }
}

/// Short breaks take turns, so that they do not get boring.
pub const SHORT: [&[Step]; 6] = [
    &[step(Kind::Follow(Path::Eight), 24.0), step(Kind::NearFar, 6.0), step(Kind::Far, 20.0)],
    &[step(Kind::Squeeze, 15.0), step(Kind::Far, 20.0)],
    &[step(Kind::Point, 10.0), step(Kind::Follow(Path::Circle), 18.0), step(Kind::Far, 20.0)],
    &[step(Kind::Jump, 24.0), step(Kind::Squeeze, 8.0), step(Kind::CloseEyes, 12.0)],
    &[step(Kind::NearFar, 8.0), step(Kind::Point, 8.0), step(Kind::Far, 20.0)],
    &[step(Kind::Squeeze, 15.0), step(Kind::Follow(Path::Cross), 20.0)],
];
pub const LONG: &[Step] = &[step(Kind::StandUp, 300.0)];

const FOLLOW: &str = "Eyes on my light. When it turns into a heart, tap space.";
const JUMP: &str = "Now it jumps. Tap only for a heart, and only when I allow it.";
const POINT: &str = "Look where I point, and press that arrow. Quickly, please.";
const THUMB: &str = "Look at your thumb. Tap space when it's perfectly sharp.";
const SQUEEZE: &str = "Hold the space bar while your eyes are shut. I'll count.";
const LOOK_FAR: &str = "Hands off. Look out of the window until I want you back.";
const CLOSE: &str = "Close your eyes. I'm right here, and I'm watching you.";
const STAND: &str = "Up you get. Walk around, drink some water. That's an order.";
/// What she says while you do it. She changes the speed whenever she likes.
const SLOWER: &str = "Slower. I decide how fast this goes.";
const FASTER: &str = "Faster. Keep up with me.";
const STOP: &str = "Stop. Stay there.";
const GO: &str = "Good. Now go on.";
const FAR: &str = "Far away.";
const NEAR: &str = "And your thumb.";
const SHUT: [&str; 3] = ["Close. And squeeze.", "Again. Squeeze.", "Once more. Squeeze."];
const OPEN: [&str; 3] = ["Open.", "And open.", "Good. Open."];
const LISTENS: &str = "Good. Look how well you listen to me.";
/// When you do not listen.
const TOO_SLOW: &str = "Too slow, darling. That costs you extra time.";
const NOT_ALLOWED: &str = "Did I allow that? Only when there's a heart.";
const OTHER_WAY: &str = "The other way. Look at me when I show you something.";
const WAITING: &str = "I'm waiting. Tap when it's sharp.";
const TOO_QUICK: &str = "That was far too quick. Look properly.";
const HOLD: &str = "Hold it down while they're shut. Don't cheat.";
const HANDS_OFF: &str = "Hands off the mouse. Your hands are mine for a minute.";
const SAW_THAT: &str = "I saw that. No peeking, cheater.";
const KEEP_WALKING: &str = "Did I say sit down? Keep walking. I'm enjoying this.";
/// How she ends it.
const PERFECT: [&str; 2] = ["Perfect. You do everything I say, and you like it. Good boy.", "Not one mistake. I could get used to this. Back to work."];
const DONE: [&str; 2] = ["All done. Yes, I'm still this pretty. Back to work.", "That will do. Next time I want it without mistakes."];
const SLOPPY: &str = "That was sloppy. Next time you do it properly. For me.";

/// Everything she can say here, and whether she is annoyed.
#[cfg(test)]
pub fn lines() -> Vec<(&'static str, bool)> {
    let kind = [FOLLOW, JUMP, POINT, THUMB, SQUEEZE, LOOK_FAR, CLOSE, STAND, SLOWER, FASTER, STOP, GO, FAR, NEAR, LISTENS];
    let annoyed = [TOO_SLOW, NOT_ALLOWED, OTHER_WAY, WAITING, TOO_QUICK, HOLD, HANDS_OFF, SAW_THAT, KEEP_WALKING, SLOPPY];
    kind.into_iter().chain(SHUT).chain(OPEN).chain(PERFECT).chain(DONE).map(|l| (l, false)).chain(annoyed.map(|l| (l, true))).collect()
}

/// Her last words, after this many mistakes.
pub fn verdict(mistakes: u32, turn: usize) -> &'static str {
    match mistakes {
        0 => PERFECT[turn % PERFECT.len()],
        1..=4 => DONE[turn % DONE.len()],
        _ => SLOPPY,
    }
}

/// How long a heart stays.
const HEART_SECS: f32 = 1.7;
/// How long the light stays in one place while it jumps.
const JUMP_SECS: f32 = 1.9;
/// How long you have to press the arrow, and the pause after it.
const POINT_SECS: f32 = 2.8;
const POINT_PAUSE: f32 = 0.9;
/// Nobody sees sharply sooner than this, and she does not wait longer than that.
const SHARP_SECS: f32 = 1.3;
const SHARP_LATEST: f32 = 7.0;
/// Close, squeeze and open. The eyes are shut from the first to the second.
const SQUEEZE_SECS: f32 = 4.2;
const EYES_SHUT: (f32, f32) = (0.6, 2.8);
/// How long you must hold the space bar of that.
const HELD: f32 = 0.9;
/// She reminds you after this long, and not more often than this.
const PATIENCE: f32 = 4.0;
const BETWEEN_REMINDERS: f32 = 7.0;
/// Touching anything this recently means your hands are not still.
const STILL: f32 = 0.5;
const REALLY_AWAY: f32 = 3.0;
/// A mistake costs this many seconds, but one exercise never gets longer than by this.
const EXTRA: f32 = 3.0;
const MOST_EXTRA: f32 = 9.0;
/// Nobody is trapped: an exercise ends after this many times its length, done or not.
const ENOUGH: f32 = 2.0;

/// What you are doing right now.
#[derive(Clone, Copy)]
pub struct You {
    /// Width of the screen divided by its height.
    pub aspect: f32,
    /// Seconds since you touched the mouse or a key.
    pub still: f32,
    /// You have just pressed the space bar or clicked, and you are holding it.
    pub tapped: bool,
    pub held: bool,
    /// The arrow key you have just pressed.
    pub arrow: Option<Side>,
    /// She is still explaining, so nothing counts yet.
    pub listening: bool,
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Glow {
    Calm,
    /// Tap now.
    Heart,
    /// You did, or you did not.
    Caught,
    Missed,
}

/// What she shows.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Show {
    Light { at: (f32, f32), glow: Glow },
    Thumb,
    Distance,
    /// Whether her eyes are shut at this moment.
    Eyes { shut: bool },
    Standing,
}

pub struct Moment {
    pub show: Show,
    /// Something to say now.
    pub say: Option<&'static str>,
    /// How much of this exercise is done, 0 to 1.
    pub done: f32,
    /// What is left: seconds, or times.
    pub left: f32,
}

pub enum Next {
    Go(Moment),
    /// The break is over, after this many mistakes.
    Over(u32),
}

pub struct Session {
    steps: &'static [Step],
    current: usize,
    mistakes: u32,
    /// For everything that should not always be the same.
    dice: u32,
    begun: bool,
    /// She has finished explaining.
    ready: bool,
    done: f32,
    /// The largest part she has shown, because a bar that goes back looks broken.
    shown: f32,
    /// Seconds in this exercise, without the time she explains it.
    spent: f32,
    extra: f32,
    /// Seconds in which your hands were not still.
    off: f32,
    said: f32,
    /// How far the light has come, how fast it is, and how fast she wants it.
    way: f32,
    tempo: f32,
    wanted: f32,
    change: f32,
    at: (f32, f32),
    /// When the heart came, and when the next one may come.
    heart: Option<f32>,
    next_heart: f32,
    /// How the last heart ended, and when.
    ended: (Glow, f32),
    streak: u32,
    side: Option<Side>,
    answered: bool,
    /// When this turn began: a place, a side or a distance.
    since: f32,
    near: bool,
    held: f32,
    cue: Option<u32>,
}

impl Session {
    pub fn new(steps: &'static [Step], seed: u32) -> Session {
        Session {
            steps,
            current: 0,
            mistakes: 0,
            dice: seed.wrapping_mul(0x9e37_79b9) | 1,
            begun: false,
            ready: false,
            done: 0.0,
            shown: 0.0,
            spent: 0.0,
            extra: 0.0,
            off: 0.0,
            said: -BETWEEN_REMINDERS,
            way: 0.0,
            tempo: 1.0,
            wanted: 1.0,
            change: 5.0,
            at: (0.5, 0.5),
            heart: None,
            next_heart: 2.5,
            ended: (Glow::Calm, -9.0),
            streak: 0,
            side: None,
            answered: true,
            since: 0.0,
            near: true,
            held: 0.0,
            cue: None,
        }
    }

    pub fn kind(&self) -> Option<Kind> {
        self.steps.get(self.current).map(|s| s.kind)
    }

    /// She is still explaining this exercise.
    pub fn is_explaining(&self) -> bool {
        !self.ready
    }

    /// Anything from 0 to 1.
    fn chance(&mut self) -> f32 {
        self.dice ^= self.dice << 13;
        self.dice ^= self.dice >> 17;
        self.dice ^= self.dice << 5;
        (self.dice >> 8) as f32 / (1 << 24) as f32
    }

    pub fn tick(&mut self, dt: f32, you: &You) -> Next {
        let Some(&Step { kind, amount }) = self.steps.get(self.current) else { return Next::Over(self.mistakes) };
        let mut say = None;
        if !self.begun {
            self.begun = true;
            say = Some(match kind {
                Kind::Follow(_) => FOLLOW,
                Kind::Jump => JUMP,
                Kind::Point => POINT,
                Kind::NearFar => THUMB,
                Kind::Squeeze => SQUEEZE,
                Kind::Far => LOOK_FAR,
                Kind::CloseEyes => CLOSE,
                Kind::StandUp => STAND,
            });
        }
        self.ready |= say.is_none() && !you.listening;
        // While she explains nothing happens. Afterwards she talks and you go on.
        let (dt, tapped, arrow) = if self.ready { (dt, you.tapped, you.arrow) } else { (0.0, false, None) };
        self.spent += dt;

        let show = match kind {
            Kind::Follow(path) => {
                if self.ready && self.spent >= self.change && self.done < amount - 4.0 {
                    self.change_tempo(&mut say);
                }
                self.tempo += (self.wanted - self.tempo) * (1.0 - (-4.0 * dt).exp());
                self.way += self.tempo * dt;
                self.done += dt;
                self.at = place(path, self.way, you.aspect);
                if self.heart.is_none() && self.spent >= self.next_heart && self.done < amount + self.extra - HEART_SECS {
                    self.heart = Some(self.spent);
                    self.next_heart = self.spent + 3.2 + self.chance() * 2.6;
                }
                self.judge_heart(tapped, &mut say);
                Show::Light { at: self.at, glow: self.glow() }
            }
            Kind::Jump => {
                self.done += dt;
                if self.ready && self.spent - self.since >= JUMP_SECS && self.heart.is_none() {
                    self.since = self.spent;
                    let from = self.at;
                    // Far enough that your eyes have to move, and not onto the card with her orders
                    while (self.at.0 - from.0).hypot(self.at.1 - from.1) < 0.33 || on_card(self.at) {
                        self.at = (0.08 + 0.84 * self.chance(), 0.12 + 0.72 * self.chance());
                    }
                    let left = amount + self.extra - self.done;
                    // Not always, but never more than two empty ones
                    if left > HEART_SECS && (self.chance() < 0.45 || self.spent - self.next_heart > 2.0 * JUMP_SECS) {
                        self.heart = Some(self.spent);
                        self.next_heart = self.spent;
                    }
                }
                self.judge_heart(tapped, &mut say);
                Show::Light { at: self.at, glow: self.glow() }
            }
            Kind::Point => {
                if self.ready && self.answered && (self.side.is_none() || self.spent - self.since >= POINT_PAUSE) {
                    let next = loop {
                        let side = SIDES[(self.chance() * 4.0) as usize % 4];
                        if Some(side) != self.side {
                            break side;
                        }
                    };
                    (self.side, self.answered, self.since) = (Some(next), false, self.spent);
                    self.ended = (Glow::Calm, self.ended.1);
                }
                if let Some(side) = self.side.filter(|_| !self.answered) {
                    self.at = match side {
                        Side::Left => (0.05, 0.5),
                        Side::Right => (0.95, 0.5),
                        Side::Up => (0.5, 0.08),
                        Side::Down => (0.5, 0.9),
                    };
                    if arrow == Some(side) {
                        self.done += 1.0;
                        (self.answered, self.since, self.ended) = (true, self.spent, (Glow::Caught, self.spent));
                        self.praise(&mut say);
                    } else if arrow.is_some() {
                        self.fail(OTHER_WAY, &mut say);
                    } else if self.spent - self.since >= POINT_SECS {
                        self.since = self.spent;
                        self.fail(TOO_SLOW, &mut say);
                    }
                }
                let glow = if self.ended.0 != Glow::Calm && self.spent - self.ended.1 < 0.7 { self.ended.0 } else if self.answered { Glow::Calm } else { Glow::Heart };
                Show::Light { at: self.at, glow }
            }
            Kind::NearFar => {
                let looked = self.spent - self.since;
                if tapped && looked >= SHARP_SECS {
                    self.done += 1.0;
                    (self.near, self.since) = (!self.near, self.spent);
                    if self.done < amount {
                        say = Some(if self.near { NEAR } else { FAR });
                    }
                } else if tapped {
                    self.since = self.spent; // look again, and longer
                    self.fail(TOO_QUICK, &mut say);
                } else if looked >= SHARP_LATEST {
                    self.since = self.spent;
                    self.fail(WAITING, &mut say);
                }
                if self.near { Show::Thumb } else { Show::Distance }
            }
            Kind::Squeeze => {
                let (turn, part) = ((self.spent / SQUEEZE_SECS) as u32, self.spent % SQUEEZE_SECS);
                let shut = (EYES_SHUT.0..EYES_SHUT.1).contains(&part);
                // With your eyes shut you only have her voice.
                let cue = turn * 2 + (part >= EYES_SHUT.1) as u32;
                if self.ready && self.cue != Some(cue) {
                    if cue % 2 == 0 && turn > 0 {
                        // Held while shut, and open again now
                        if self.held >= HELD && !you.held {
                            self.done += 1.0;
                            self.streak = 0;
                        } else {
                            self.streak += 1;
                            if self.streak % 2 == 0 {
                                self.fail(HOLD, &mut say);
                            }
                        }
                        self.held = 0.0;
                    }
                    self.cue = Some(cue);
                    if self.done < amount && say.is_none() {
                        say = Some(if cue % 2 == 0 { SHUT[turn as usize % SHUT.len()] } else { OPEN[turn as usize % OPEN.len()] });
                    }
                }
                if shut && you.held {
                    self.held += dt;
                }
                Show::Eyes { shut: self.ready && shut }
            }
            Kind::Far => {
                self.stay_still(you.still >= STILL || self.spent < 1.5, dt, 0.5, HANDS_OFF, &mut say);
                Show::Distance
            }
            Kind::CloseEyes => {
                // The first moment is for letting go of the mouse.
                self.stay_still(you.still >= STILL || self.spent < 1.5, dt, 0.25, SAW_THAT, &mut say);
                Show::Eyes { shut: true }
            }
            Kind::StandUp => {
                self.stay_still(you.still >= REALLY_AWAY, dt, 3.0, KEEP_WALKING, &mut say);
                Show::Standing
            }
        };

        let amount = if matches!(kind, Kind::Follow(_) | Kind::Jump) { amount + self.extra } else { amount };
        let whole = match kind {
            Kind::Point => amount * (POINT_SECS + POINT_PAUSE),
            Kind::NearFar => amount * SHARP_LATEST * 0.6,
            Kind::Squeeze => amount * SQUEEZE_SECS * 0.8,
            _ => amount,
        };
        self.shown = self.shown.max((self.done / amount).min(1.0));
        let moment = Moment { show, say, done: self.shown, left: (amount - self.done).max(0.0) };
        if self.done >= amount || self.spent >= whole * ENOUGH {
            if self.done < amount {
                self.mistakes += 1;
            }
            let dice = self.dice;
            *self = Session { current: self.current + 1, mistakes: self.mistakes, dice, ..Session::new(self.steps, 0) };
            if self.current == self.steps.len() {
                return Next::Over(self.mistakes);
            }
        }
        Next::Go(moment)
    }

    fn change_tempo(&mut self, say: &mut Option<&'static str>) {
        let (tempo, line, lasts) = match self.wanted {
            0.0 => (1.0, GO, 5.0),
            now => match (self.chance() * 3.0) as u32 {
                0 if now != 0.55 => (0.55, SLOWER, 5.0),
                1 => (0.0, STOP, 2.6),
                _ if now != 1.45 => (1.45, FASTER, 5.0),
                _ => (0.55, SLOWER, 5.0),
            },
        };
        self.wanted = tempo;
        self.change = self.spent + lasts + self.chance() * 1.5;
        *say = Some(line);
    }

    fn judge_heart(&mut self, tapped: bool, say: &mut Option<&'static str>) {
        match self.heart {
            Some(_) if tapped => {
                (self.heart, self.ended) = (None, (Glow::Caught, self.spent));
                self.praise(say);
            }
            Some(since) if self.spent - since >= HEART_SECS => {
                (self.heart, self.ended) = (None, (Glow::Missed, self.spent));
                self.fail(TOO_SLOW, say);
            }
            // A tap that comes a moment too late is not another mistake.
            None if tapped && self.spent - self.ended.1 > 0.5 => {
                self.ended = (Glow::Missed, self.spent);
                self.fail(NOT_ALLOWED, say);
            }
            _ => {}
        }
    }

    fn glow(&self) -> Glow {
        match self.heart {
            Some(_) => Glow::Heart,
            None if self.spent - self.ended.1 < 0.7 => self.ended.0,
            None => Glow::Calm,
        }
    }

    /// One kind word per exercise, after four times without a mistake.
    fn praise(&mut self, say: &mut Option<&'static str>) {
        self.streak += 1;
        if self.streak == 4 && say.is_none() {
            *say = Some(LISTENS);
        }
    }

    fn fail(&mut self, text: &'static str, say: &mut Option<&'static str>) {
        self.mistakes += 1;
        self.streak = if self.kind() == Some(Kind::Squeeze) { self.streak } else { 9 }; // no more praise here
        self.extra = (self.extra + EXTRA).min(MOST_EXTRA);
        if self.spent - self.said >= BETWEEN_REMINDERS {
            self.said = self.spent;
            *say = Some(text);
        }
    }

    /// Time counts only while your hands are still. `patience` is a part of her usual patience.
    fn stay_still(&mut self, still: bool, dt: f32, patience: f32, reminder: &'static str, say: &mut Option<&'static str>) {
        if still {
            self.done += dt;
            self.off = 0.0;
        } else {
            self.off += dt;
            if self.off >= PATIENCE * patience {
                self.off = 0.0;
                self.fail(reminder, say);
            }
        }
    }
}

/// The card with her orders hangs on the left. The light needs some room around it.
fn on_card((x, y): (f32, f32)) -> bool {
    x < 0.36 && (0.2..0.72).contains(&y)
}

/// Where the light is after so many seconds at normal speed, as a part of the screen.
fn place(path: Path, way: f32, aspect: f32) -> (f32, f32) {
    match path {
        // It passes the middle of the screen when it changes direction, so there is no jump.
        Path::Cross => {
            const ONE: f32 = 6.0;
            let swing = (way / ONE * TAU).sin();
            if (way / ONE) as u32 % 2 == 0 { (0.5 + 0.42 * swing, 0.5) } else { (0.5, 0.5 + 0.38 * swing) }
        }
        // Two rounds one way, then back. It starts in the middle.
        Path::Circle => {
            let wide = (way / 1.5).min(1.0);
            let wide = wide * wide * (3.0 - 2.0 * wide);
            let turns = way / 5.0 % 4.0;
            let angle = (2.0 - (turns - 2.0).abs()) * TAU;
            (0.5 + 0.38 / aspect * angle.sin() * wide, 0.5 - 0.38 * angle.cos() * wide)
        }
        Path::Eight => {
            let angle = way / 8.0 * TAU;
            (0.5 + 0.4 * angle.sin(), 0.5 + 0.32 * (2.0 * angle).sin())
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const DT: f32 = 0.03;
    const YOU: You = You { aspect: 1.6, still: 60.0, tapped: false, held: false, arrow: None, listening: false };

    struct Played {
        time: f32,
        mistakes: u32,
        said: Vec<&'static str>,
    }

    /// Plays a whole break. `act` decides from what she shows and says what the imaginary user does.
    fn play(steps: &'static [Step], seed: u32, mut act: impl FnMut(Show, Option<Kind>, f32, bool) -> You) -> Played {
        let (mut s, mut time, mut said, mut speaking) = (Session::new(steps, seed), 0.0, Vec::new(), 0.0f32);
        let mut show = Show::Standing;
        loop {
            speaking = (speaking - DT).max(0.0);
            let you = You { listening: speaking > 0.0, ..act(show, s.kind(), time, speaking > 0.0) };
            match s.tick(DT, &you) {
                Next::Over(mistakes) => return Played { time, mistakes, said },
                Next::Go(m) => {
                    show = m.show;
                    assert!((0.0..=1.0).contains(&m.done) && m.left >= 0.0);
                    if let Some(line) = m.say {
                        said.push(line);
                        speaking = line.len() as f32 * 0.085;
                    }
                }
            }
            time += DT;
            assert!(time < 1000.0, "never ends");
        }
    }

    /// Does what she wants, half a second after she shows it.
    fn obedient() -> impl FnMut(Show, Option<Kind>, f32, bool) -> You {
        let (mut since, mut last, mut was_down) = (0.0, Show::Standing, false);
        move |show, kind, time, speaking| {
            let same = match (show, last) {
                (Show::Light { glow: a, at: p }, Show::Light { glow: b, at: q }) => a == b && (kind != Some(Kind::Point) || p == q),
                (a, b) => a == b,
            };
            // He listens first, and only then looks for his thumb.
            if !same || speaking && kind == Some(Kind::NearFar) {
                (since, last) = (time, show);
            }
            let waited = time - since;
            let mut you = YOU;
            let down = match (kind, show) {
                (Some(Kind::Squeeze), Show::Eyes { shut }) => shut && waited > 0.3,
                (Some(Kind::Follow(_) | Kind::Jump), Show::Light { glow: Glow::Heart, .. }) => waited > 0.5,
                (Some(Kind::NearFar), _) => waited > 2.0,
                _ => false,
            };
            if let (Some(Kind::Point), Show::Light { at, glow: Glow::Heart }) = (kind, show) {
                if (0.5..0.5 + DT).contains(&waited) {
                    you.arrow = Some(match at {
                        (x, _) if x < 0.3 => Side::Left,
                        (x, _) if x > 0.7 => Side::Right,
                        (_, y) if y < 0.3 => Side::Up,
                        _ => Side::Down,
                    });
                }
            }
            (you.tapped, you.held) = (down && !was_down, down);
            was_down = down;
            you
        }
    }

    #[test]
    fn an_obedient_user_makes_no_mistakes_and_is_done_in_time() {
        for (i, steps) in SHORT.into_iter().enumerate() {
            for seed in 0..40 {
                let p = play(steps, seed, obedient());
                assert_eq!(p.mistakes, 0, "break {i}, seed {seed}: {:?}", p.said);
                assert!((55.0..115.0).contains(&p.time), "break {i} takes {} s", p.time);
            }
        }
        let p = play(LONG, 1, obedient());
        assert!(p.mistakes == 0 && (300.0..310.0).contains(&p.time), "{}", p.time);
    }

    #[test]
    fn a_lazy_user_is_reminded_but_not_trapped() {
        for steps in SHORT.into_iter().chain([LONG]) {
            // Plays with the mouse all the time and presses nothing
            let p = play(steps, 3, |_, _, _, _| You { still: 0.0, ..YOU });
            assert!(p.mistakes >= 2, "{:?}", p.said);
            assert!(p.said.iter().any(|l| lines().contains(&(l, true))));
            assert!(p.time < if steps.len() == 1 { 610.0 } else { 260.0 }, "{} s", p.time);
        }
    }

    #[test]
    fn cheating_does_not_help() {
        for steps in SHORT {
            // Hammers all keys as fast as possible, or never lets go
            let mut n = 0;
            let hammer = play(steps, 5, |_, _, _, _| {
                n += 1;
                You { tapped: n % 2 == 0, held: n % 2 == 0, arrow: Some(SIDES[n / 7 % 4]), still: 0.0, ..YOU }
            });
            let sitter = play(steps, 5, |_, _, _, _| You { held: true, still: 0.0, ..YOU });
            assert!(hammer.mistakes >= 3 && sitter.mistakes >= 2, "{} and {}", hammer.mistakes, sitter.mistakes);
            assert!(hammer.time > 25.0, "{}", hammer.time);
        }
    }

    #[test]
    fn she_changes_the_pace_and_mistakes_cost_time() {
        const FOLLOW_ONLY: &[Step] = &[step(Kind::Follow(Path::Eight), 24.0)];
        let mut heard = std::collections::HashSet::new();
        for seed in 0..30 {
            heard.extend(play(FOLLOW_ONLY, seed, obedient()).said);
            let (good, bad) = (play(FOLLOW_ONLY, seed, obedient()), play(FOLLOW_ONLY, seed, |_, _, _, _| YOU));
            assert!(bad.time > good.time + 5.0 && bad.time < good.time + MOST_EXTRA + 2.0, "{} and {}", good.time, bad.time);
        }
        assert!([SLOWER, FASTER, STOP, GO, LISTENS].iter().all(|l| heard.contains(l)), "{heard:?}");
    }

    #[test]
    fn the_light_really_jumps_and_stays_on_the_screen() {
        const JUMP_ONLY: &[Step] = &[step(Kind::Jump, 24.0)];
        for seed in 0..40 {
            let (mut s, mut before, mut jumps) = (Session::new(JUMP_ONLY, seed), None, 0);
            while let Next::Go(m) = s.tick(DT, &YOU) {
                let Show::Light { at, .. } = m.show else { panic!("no light") };
                assert!((0.07..=0.93).contains(&at.0) && (0.11..=0.85).contains(&at.1), "{at:?}");
                assert!(!on_card(at), "{at:?} covers her orders");
                if let Some(old) = before.filter(|&b| b != at) {
                    let (x, y): (f32, f32) = old;
                    assert!((x - at.0).hypot(y - at.1) >= 0.33, "from {old:?} only to {at:?}");
                    jumps += 1;
                }
                before = Some(at);
            }
            assert!((8..=20).contains(&jumps), "{jumps} jumps");
        }
    }

    #[test]
    fn a_tap_needs_permission() {
        const FOLLOW_ONLY: &[Step] = &[step(Kind::Follow(Path::Eight), 24.0)];
        // One tap before the first heart, everything else is right.
        let (mut good, mut early) = (obedient(), false);
        let p = play(FOLLOW_ONLY, 4, move |show, kind, time, speaking| {
            let you = good(show, kind, time, speaking);
            let now = !early && !speaking && time > 5.0 && matches!(show, Show::Light { glow: Glow::Calm, .. });
            early |= now;
            You { tapped: you.tapped || now, ..you }
        });
        assert_eq!((p.mistakes, p.said.contains(&NOT_ALLOWED)), (1, true), "{:?}", p.said);
        // Two quick taps for one heart are no mistake.
        let (mut good, mut again) = (obedient(), None);
        let p = play(FOLLOW_ONLY, 4, move |show, kind, time, speaking| {
            let you = good(show, kind, time, speaking);
            if you.tapped {
                again = Some(time + 0.2);
            }
            You { tapped: you.tapped || again.is_some_and(|t| (t..t + DT).contains(&time)), ..you }
        });
        assert_eq!(p.mistakes, 0, "{:?}", p.said);
    }

    #[test]
    fn the_light_moves_smoothly_inside_the_screen() {
        for path in [Path::Cross, Path::Circle, Path::Eight] {
            for aspect in [0.6, 1.6, 2.4] {
                let mut before = place(path, 0.0, aspect);
                assert!((before.0 - 0.5).abs() + (before.1 - 0.5).abs() < 0.01, "{path:?} starts in the middle");
                for i in 1..=6000 {
                    let now = place(path, i as f32 * 0.01, aspect);
                    assert!((0.05..=0.95).contains(&now.1) && now.0.is_finite(), "{path:?} {now:?}");
                    assert!(aspect < 1.0 || (0.05..=0.95).contains(&now.0), "{path:?} {now:?}");
                    let speed = ((now.0 - before.0) * aspect).hypot(now.1 - before.1) / 0.01;
                    assert!(speed < 1.2, "{path:?} jumps at {i}: {speed}");
                    before = now;
                }
            }
        }
    }

    #[test]
    fn nothing_counts_while_she_explains() {
        for steps in SHORT {
            let mut s = Session::new(steps, 1);
            for _ in 0..1000 {
                let Next::Go(m) = s.tick(DT, &You { listening: true, tapped: true, held: true, arrow: Some(Side::Up), ..YOU }) else { panic!("over") };
                assert_eq!(m.done, 0.0);
            }
        }
    }
}
