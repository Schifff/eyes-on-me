//! Moves her: poses, walking, dancing, hair physics and facial expressions.
//! She looks along -Z, up is +Y, and her left hand points along -X, which is the right of the screen.

use crate::{gpu::MAX_BONES, mood::Mood, vrm::{Model, Vertex}};
use crate::voice::Lips;
use glam::{EulerRot, Mat4, Quat, Vec3, Vec4};
use std::f32::consts::{PI, TAU};

/// How far one full cycle of two steps takes her, in metres.
const STRIDE: f32 = 1.0;
/// How much of her walking the hair feels.
const WIND: f32 = 0.3;

/// Small things she does now and then.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Gesture {
    /// Runs her hand through her hair.
    Hair,
    /// Hands behind her head, back straight.
    Stretch,
    /// A finger on her chin.
    Think,
    /// Blows you a kiss.
    Kiss,
    /// Come here.
    Beckon,
    /// No, no.
    Wag,
    Wink,
    /// A finger on her lips.
    Hush,
    /// Leans towards you, hands on her hips, and waits.
    Lean,
}

impl Gesture {
    pub const IDLE: [Gesture; 6] = [Gesture::Hair, Gesture::Wink, Gesture::Stretch, Gesture::Lean, Gesture::Think, Gesture::Beckon];

    pub fn seconds(self) -> f32 {
        match self {
            Gesture::Hair => 2.8,
            Gesture::Stretch => 3.4,
            Gesture::Think => 3.2,
            Gesture::Kiss => 2.4,
            Gesture::Beckon | Gesture::Wag => 2.6,
            Gesture::Wink => 1.9,
            Gesture::Hush => 2.4,
            Gesture::Lean => 3.0,
        }
    }
}

/// Everything that decides what she is doing right now.
#[derive(Clone, Copy)]
pub struct Act {
    pub mood: Mood,
    pub dance: Option<usize>,
    /// 0 open, 1 closed.
    pub eyes_closed: f32,
    pub lips: Lips,
    /// She is saying something, so her head moves a little.
    pub talking: bool,
    /// Her hand strokes this place: metres to the right of her on the screen, and above the floor.
    pub pet: Option<(f32, f32)>,
    /// Her finger points at this place, measured in the same way.
    pub point: Option<(f32, f32)>,
    /// She shows her thumb there instead of her finger.
    pub thumb: bool,
    /// She looks with her eyes only and keeps her head still, as you should.
    pub eyes_only: bool,
    /// 0 to 1.
    pub blush: f32,
    /// Where she looks, in radians: to the right of the screen, and down.
    pub look: (f32, f32),
    /// Speed towards the right of the screen in metres per second.
    pub speed: f32,
    /// What she does, and how much of it is done, 0 to 1.
    pub gesture: Option<(Gesture, f32)>,
    /// Seconds since anything, for movement that repeats.
    pub time: f32,
}

type Turns = Vec<(&'static str, Quat)>;

/// A rotation from degrees around X, Y and Z.
fn turn(x: f32, y: f32, z: f32) -> Quat {
    Quat::from_euler(EulerRot::ZYX, z.to_radians(), y.to_radians(), x.to_radians())
}

/// The same movement on her other side.
fn mirror(q: Quat) -> Quat {
    Quat::from_xyzw(q.x, -q.y, -q.z, q.w)
}

#[derive(Clone, Copy, PartialEq)]
enum Hand {
    Relaxed,
    Fist,
    Open,
    Point,
    Thumb,
}

const FINGERS: [[[&str; 3]; 5]; 2] = [
    [
        ["leftThumbProximal", "leftThumbIntermediate", "leftThumbDistal"],
        ["leftIndexProximal", "leftIndexIntermediate", "leftIndexDistal"],
        ["leftMiddleProximal", "leftMiddleIntermediate", "leftMiddleDistal"],
        ["leftRingProximal", "leftRingIntermediate", "leftRingDistal"],
        ["leftLittleProximal", "leftLittleIntermediate", "leftLittleDistal"],
    ],
    [
        ["rightThumbProximal", "rightThumbIntermediate", "rightThumbDistal"],
        ["rightIndexProximal", "rightIndexIntermediate", "rightIndexDistal"],
        ["rightMiddleProximal", "rightMiddleIntermediate", "rightMiddleDistal"],
        ["rightRingProximal", "rightRingIntermediate", "rightRingDistal"],
        ["rightLittleProximal", "rightLittleIntermediate", "rightLittleDistal"],
    ],
];
const ARMS: [[&str; 4]; 2] = [["leftShoulder", "leftUpperArm", "leftLowerArm", "leftHand"], ["rightShoulder", "rightUpperArm", "rightLowerArm", "rightHand"]];
const LEGS: [[&str; 3]; 2] = [["leftUpperLeg", "leftLowerLeg", "leftFoot"], ["rightUpperLeg", "rightLowerLeg", "rightFoot"]];

/// `side` 0 is her left. Angles are given for the left arm.
fn arm(out: &mut Turns, side: usize, upper: Quat, lower: Quat, wrist: Quat, hand: Hand) {
    let fit = |q: Quat| if side == 0 { q } else { mirror(q) };
    out.extend([(ARMS[side][1], fit(upper)), (ARMS[side][2], fit(lower)), (ARMS[side][3], fit(wrist))]);
    for (finger, joints) in FINGERS[side].iter().enumerate() {
        let bend = match (hand, finger) {
            (Hand::Point, 1) | (Hand::Open, _) => 4.0,
            (Hand::Thumb, 0) => -12.0,
            (Hand::Relaxed, 0) => 6.0,
            (Hand::Relaxed, f) => 14.0 + f as f32 * 4.0,
            (_, 0) => 32.0,
            _ => 78.0,
        };
        for joint in joints {
            // Thumbs fold across the palm instead of down.
            out.push((joint, fit(if finger == 0 { turn(0.0, bend, 0.0) } else { turn(0.0, 0.0, bend) })));
        }
    }
}

fn hand_on_hip(out: &mut Turns, side: usize) {
    arm(out, side, turn(0.0, 26.0, 48.0), turn(0.0, -22.0, 84.0), turn(0.0, 0.0, -38.0), Hand::Relaxed);
}

fn arm_down(out: &mut Turns, side: usize, swing: f32) {
    arm(out, side, turn(swing, 0.0, 74.0), turn(0.0, -14.0 - swing.max(0.0) * 0.6, 0.0), turn(0.0, 0.0, 4.0), Hand::Relaxed);
}

/// The dances you can buy. The first one is free. Saved files refer to them by position.
pub const DANCES: [(&str, u32); 5] = [("Happy bounce", 0), ("Side groove", 240), ("Cheer", 500), ("Disco", 900), ("Royal bow", 1800)];

fn dance(out: &mut Turns, which: usize, t: f32) {
    let beat = t * TAU * 1.6; // steps per second
    let (s, c) = (beat.sin(), beat.cos());
    let mut sway = |hip: f32, lean: f32| {
        out.extend([("hips", turn(0.0, 0.0, hip)), ("spine", turn(0.0, 0.0, -hip * 1.4)), ("chest", turn(0.0, lean, -hip * 0.4)), ("head", turn(0.0, 0.0, hip * 0.8))]);
        for leg in LEGS {
            out.push((leg[0], turn(0.0, 0.0, -hip)));
        }
    };
    match which {
        1 => {
            sway(s * 6.0, s * 10.0);
            for side in 0..2 {
                let way = if side == 0 { s } else { -s };
                arm(out, side, turn(0.0, -18.0, 56.0 + way * 10.0), turn(0.0, -95.0 + way * 14.0, 0.0), turn(0.0, 0.0, 0.0), Hand::Fist);
            }
        }
        2 => {
            sway(s * 3.0, 0.0);
            for side in 0..2 {
                let up = if side == 0 { s } else { -s };
                arm(out, side, turn(0.0, -10.0, -52.0 - up * 10.0), turn(0.0, -10.0, -18.0), turn(0.0, 0.0, 0.0), Hand::Fist);
            }
        }
        3 => {
            sway(s * 5.0, c * 6.0);
            // One arm points up to the side, the other rests on the hip, changing every second.
            let up = (t as usize) % 2;
            arm(out, up, turn(0.0, 0.0, -62.0 + s * 5.0), turn(0.0, 0.0, -8.0), turn(0.0, 0.0, 0.0), Hand::Point);
            hand_on_hip(out, 1 - up);
        }
        4 => {
            let bow = ((t * 0.9).sin().max(0.0) * 1.4).min(1.0);
            out.extend([("spine", turn(-6.0 * bow, 0.0, 0.0)), ("head", turn(-20.0 * bow, 0.0, 0.0))]);
            arm(out, 0, turn(0.0, -30.0, 52.0), turn(0.0, -108.0, 0.0), turn(0.0, 0.0, 0.0), Hand::Open);
            arm(out, 1, turn(0.0, 10.0, 62.0 - 12.0 * bow), turn(0.0, -8.0, 0.0), turn(0.0, 0.0, 0.0), Hand::Open);
        }
        _ => {
            sway(s * 3.5, 0.0);
            for side in 0..2 {
                let wave = if side == 0 { s } else { -s };
                arm(out, side, turn(0.0, -12.0, 38.0), turn(0.0, -128.0, -10.0 + wave * 12.0), turn(0.0, 0.0, wave * 10.0), Hand::Open);
            }
        }
    }
}

/// Thigh and knee angle at a point of the walking cycle. In the first half the foot is on the ground
/// and moves back steadily, as fast as she moves forward. In the second half it swings to the front.
fn stride(cycle: f32) -> (f32, f32) {
    const REACH: f32 = 19.4;
    if cycle < 0.5 {
        (REACH * (1.0 - cycle * 4.0), 3.0)
    } else {
        let t = (cycle - 0.5) * 2.0;
        (-REACH * (t * PI).cos(), 3.0 + 48.0 * (t * PI).sin())
    }
}

fn pose(act: &Act, step: f32, walking: f32) -> Turns {
    let mut out = Turns::new();
    let slow = (act.time * 0.9).sin();
    // She shifts her weight from one leg to the other every few seconds.
    let shift = ((act.time * 0.42).sin() * 2.2).clamp(-1.0, 1.0);
    let hip = if act.dance.is_some() && walking < 0.4 { 0.0 } else { step.sin() * walking * 2.2 + shift * 2.6 * (1.0 - walking) };
    for (side, leg) in LEGS.iter().enumerate() {
        // Standing: a little apart, toes slightly out
        let out_to_side = if side == 0 { 1.0 } else { -1.0 };
        let (swing, knee) = stride((step / TAU + side as f32 * 0.5).fract());
        let (swing, knee) = (swing * walking, knee * walking);
        // Resting on one leg, the other knee is loose.
        let loose = (shift * out_to_side).max(0.0) * 9.0 * (1.0 - walking);
        let knee = knee + loose * 1.6;
        let swing = swing + loose * 0.4;
        out.push((leg[0], turn(swing + knee * 0.35, 8.0 * out_to_side * (1.0 - walking), -2.5 * out_to_side * (1.0 - walking) - hip)));
        out.push((leg[1], turn(-knee, 0.0, 0.0)));
        out.push((leg[2], turn((knee * 0.65 - swing) * 0.6, 0.0, 2.5 * out_to_side * (1.0 - walking))));
    }
    if let Some(which) = act.dance.filter(|_| walking < 0.4) {
        dance(&mut out, which, act.time);
        return out;
    }
    let breathe = (act.time * 1.6).sin();
    out.extend([("spine", turn(0.8 * breathe, slow * 1.5, -hip * 1.3)), ("chest", turn(0.8 * breathe, step.sin() * -7.0 * walking, 0.0)), ("hips", turn(0.0, step.sin() * 5.0 * walking, hip)), ("head", turn(if act.talking { (act.time * 2.3).sin() * 1.6 } else { 0.0 }, 0.0, hip * 0.5 + slow * 1.2))]);
    if walking > 0.3 && act.mood != Mood::Angry {
        for side in 0..2 {
            arm_down(&mut out, side, (step + side as f32 * PI + PI).sin() * 22.0 * walking);
        }
        return out;
    }
    let wag = |speed: f32, size: f32| (act.time * speed).sin() * size;
    match act.mood {
        Mood::Angry => {
            hand_on_hip(&mut out, 1);
            arm(&mut out, 0, turn(0.0, -34.0, 58.0), turn(0.0, -112.0, wag(9.0, 13.0)), turn(0.0, 0.0, 0.0), Hand::Point);
        }
        Mood::Suspicious => {
            hand_on_hip(&mut out, 1);
            arm(&mut out, 0, turn(0.0, -30.0, 66.0), turn(0.0, -128.0, wag(3.0, 4.0)), turn(0.0, 0.0, 0.0), Hand::Point);
        }
        Mood::Proud => {
            hand_on_hip(&mut out, 0);
            arm_down(&mut out, 1, 0.0);
        }
        Mood::Disappointed => {
            // Waiting for an explanation
            hand_on_hip(&mut out, 0);
            hand_on_hip(&mut out, 1);
        }
        Mood::Happy | Mood::Delighted => {
            hand_on_hip(&mut out, 0);
            hand_on_hip(&mut out, 1);
        }
    }
    out
}

fn goal_of(goals: &Turns, bone: &str) -> Quat {
    goals.iter().find(|g| g.0 == bone).map_or(Quat::IDENTITY, |g| g.1)
}

/// The expression for a mood and how strong it is.
fn expression(mood: Mood) -> (&'static str, f32) {
    match mood {
        Mood::Delighted => ("joy", 1.0),
        Mood::Proud => ("fun", 0.9),
        Mood::Happy => ("fun", 0.35),
        Mood::Suspicious => ("angry", 0.45),
        Mood::Angry => ("angry", 1.0),
        Mood::Disappointed => ("sorrow", 0.8),
    }
}

/// One link of hair. It remembers where its end was, and swings from there.
struct Link {
    node: usize,
    spring: usize,
    /// Direction and length to the end of the link, in the link's own space.
    end: Vec3,
    now: Vec3,
    before: Vec3,
}

pub struct Body {
    pub model: Model,
    turns: Vec<Quat>,
    /// The turns follow these, and these follow the pose. So every movement starts and ends softly.
    towards: Vec<Quat>,
    turning: f32,
    /// How quickly they follow.
    quick: f32,
    world: Vec<Mat4>,
    links: Vec<Link>,
    /// The link of each node, if it is part of the hair.
    link_of: Vec<Option<usize>>,
    /// Current strength of every expression.
    face: Vec<(String, f32)>,
    face_changed: Vec<usize>,
    /// Shaped points of the meshes that have expressions.
    points: Vec<Vec<Vertex>>,
    pub bones: Vec<[Mat4; MAX_BONES]>,
    step: f32,
    walking: f32,
    facing: f32,
    /// Where she stands in the world, so that hair trails behind when she walks.
    pub place: f32,
    hop: f32,
    /// Height of her ankles when she stands.
    ankle: f32,
    sink: f32,
    blush: f32,
    /// Where the cheeks are in the model: x and y.
    cheek: (f32, f32),
    /// The arm that points: 0 is her left.
    pointing: usize,
}

impl Body {
    /// None if the model has more bones than the renderer can take.
    pub fn new(model: Model) -> Option<Body> {
        if model.meshes.iter().any(|m| m.joints.len() > MAX_BONES) {
            return None;
        }
        let mut link_of = vec![None; model.nodes.len()];
        let mut links = Vec::new();
        for (spring, group) in model.springs.iter().enumerate() {
            let mut todo = group.roots.clone();
            while let Some(node) = todo.pop() {
                if link_of[node].is_some() {
                    continue;
                }
                let n = &model.nodes[node];
                todo.extend(&n.children);
                // The last link has no next one, so it gets a short end of its own.
                let end = n.children.first().map_or(n.position.normalize_or_zero() * 0.07, |&c| model.nodes[c].position);
                if end.length() > 1e-4 {
                    link_of[node] = Some(links.len());
                    links.push(Link { node, spring, end, now: Vec3::ZERO, before: Vec3::ZERO });
                }
            }
        }
        let mut names: Vec<_> = model.expressions.keys().map(|n| (n.clone(), 0.0)).collect();
        names.sort_by(|a, b| a.0.cmp(&b.0));
        let mut body = Body {
            turns: vec![Quat::IDENTITY; model.nodes.len()],
            towards: vec![Quat::IDENTITY; model.nodes.len()],
            turning: 0.0,
            quick: 8.0,
            world: vec![Mat4::IDENTITY; model.nodes.len()],
            links,
            link_of,
            face: names,
            face_changed: Vec::new(),
            points: model.meshes.iter().map(|m| if m.shapes.is_empty() { Vec::new() } else { m.vertices.clone() }).collect(),
            bones: vec![[Mat4::IDENTITY; MAX_BONES]; model.meshes.len()],
            step: 0.0,
            walking: 0.0,
            facing: 0.0,
            place: 0.0,
            hop: 0.0,
            ankle: 0.0,
            sink: 0.0,
            blush: 0.0,
            cheek: (0.0, 0.0),
            pointing: 0,
            model,
        };
        body.place_bones(false, 0.0);
        body.ankle = body.lowest_ankle();
        if let Some(&eye) = body.model.bones.get("leftEye") {
            let eye = body.world[eye].w_axis;
            body.cheek = (eye.x.abs() + 0.021, eye.y - 0.033);
        }
        for link in &mut body.links {
            link.now = body.world[link.node].transform_point3(link.end);
            link.before = link.now;
        }
        Some(body)
    }

    /// Moves her on by `dt` seconds.
    pub fn update(&mut self, act: &Act, dt: f32) {
        let ease = |rate: f32| 1.0 - (-rate * dt).exp();
        // Her window does the moving. The hair only needs to feel a little of it, or it flies like in a storm.
        self.place -= act.speed * dt * WIND; // the right of the screen is -X
        self.walking += ((act.speed.abs() / 0.5).min(1.0) - self.walking) * ease(6.0);
        self.step = (self.step + act.speed.abs() * dt / STRIDE * TAU) % TAU;
        let facing = if act.speed.abs() > 0.1 { act.speed.signum() * 82f32.to_radians() } else { 0.0 };
        self.turning += (facing - self.turning) * ease(9.0);
        self.facing += (self.turning - self.facing) * ease(9.0);
        let bounce = match act.dance {
            Some(0 | 2) if self.walking < 0.4 => (act.time * PI * 1.6).sin().abs() * 0.05,
            _ => 0.0,
        };
        self.hop += (bounce - self.hop) * ease(18.0);

        let mut goal = vec![Quat::IDENTITY; self.turns.len()];
        let mut goals = pose(act, self.step, self.walking);
        if let Some((x, _)) = act.point {
            // Change arms only when the place is clearly on the other side.
            self.pointing = if x > 0.15 { 0 } else if x < -0.15 { 1 } else { self.pointing };
            arm(&mut goals, self.pointing, Quat::IDENTITY, Quat::IDENTITY, Quat::IDENTITY, if act.thumb { Hand::Thumb } else { Hand::Point });
        }
        for (bone, q) in &goals {
            if let Some(&node) = self.model.bones.get(*bone) {
                goal[node] = *q;
            }
        }
        // The neck and head share the look, and the eyes go a little further.
        let (side, down) = act.look;
        let side = side - self.facing * 0.55;
        let parts = if act.eyes_only { [0.05, 0.08, 0.4, 0.4] } else { [0.35, 0.5, 0.12, 0.12] };
        for (bone, part) in ["neck", "head", "leftEye", "rightEye"].into_iter().zip(parts) {
            if let Some(&node) = self.model.bones.get(bone) {
                goal[node] *= Quat::from_euler(EulerRot::YXZ, side * part, -down * part, 0.0);
            }
        }
        if let Some(place) = act.pet.filter(|_| self.walking < 0.4) {
            self.reach(&mut goal, 0, place, Some(act.time));
        }
        if let Some(place) = act.point.filter(|_| self.walking < 0.4) {
            self.reach(&mut goal, self.pointing, place, None);
            if let Some(&hand) = self.model.bones.get(ARMS[self.pointing][3]).filter(|_| act.thumb) {
                // Turned so that the thumb is on top
                goal[hand] = if self.pointing == 0 { turn(95.0, 0.0, 0.0) } else { mirror(turn(95.0, 0.0, 0.0)) };
            }
        }
        if let Some((gesture, part)) = act.gesture.filter(|_| self.walking < 0.4 && act.point.is_none() && act.pet.is_none()) {
            self.gesture(&mut goal, gesture, part);
        }
        self.blush += (act.blush - self.blush) * ease(2.0);
        // Dances are quick.
        let quick = if act.dance.is_some() { 26.0 } else { 8.0 };
        self.quick += (quick - self.quick) * ease(3.0);
        let rate = ease(self.quick);
        for ((now, towards), goal) in self.turns.iter_mut().zip(&mut self.towards).zip(goal) {
            *now = now.slerp(*towards, rate);
            *towards = towards.slerp(goal, rate);
        }
        // Legs must follow the steps exactly, or her feet would slide.
        for leg in LEGS.iter().flatten() {
            if let Some(&node) = self.model.bones.get(*leg) {
                self.turns[node] = self.turns[node].slerp(goal_of(&goals, leg), self.walking);
                self.towards[node] = self.towards[node].slerp(goal_of(&goals, leg), self.walking);
            }
        }
        // Keep her lower foot on the ground, whatever her legs do.
        self.sink = 0.0;
        let hop = std::mem::take(&mut self.hop);
        self.place_bones(false, 0.0);
        self.hop = hop;
        self.sink = self.ankle - self.lowest_ankle();
        self.place_bones(true, dt);
        self.move_face(act, dt);
    }

    /// Bends an arm so that the hand points at a place, or strokes it if there is a time.
    fn reach(&self, goal: &mut [Quat], side: usize, (x, y): (f32, f32), stroking: Option<f32>) {
        let bone = |name: &str| self.model.bones.get(name).copied();
        let Some(hand) = bone(ARMS[side][3]) else { return };
        // Slow strokes from side to side, over the top
        let stroke = stroking.map_or(0.0, |time| (time * 4.2).sin());
        let target = match stroking {
            Some(_) => Vec3::new(self.place - x + 0.1 + stroke * 0.05, y + 0.05 + (1.0 - stroke * stroke) * 0.025, -0.3),
            // Far places are pointed at from here, so that the hand stays inside her window.
            None => {
                const CHEST: f32 = 1.25;
                let fits = (0.33 / x.abs()).min(if y > CHEST { 0.38 / (y - CHEST) } else { 0.6 / (CHEST - y) }).min(1.0);
                Vec3::new(self.place - x * fits, CHEST + (y - CHEST) * fits, -0.3)
            }
        };
        let elbow = Vec3::new(if side == 0 { -0.5 } else { 0.5 }, -1.0, 0.1); // hangs down and out
        self.bend(goal, side, target, elbow);
        goal[hand] = if stroking.is_some() { turn(0.0, 0.0, 12.0 - stroke * 10.0) } else { Quat::IDENTITY };
    }

    /// Bends an arm so that the wrist gets to a place in the world, with the elbow towards `out`.
    fn bend(&self, goal: &mut [Quat], side: usize, target: Vec3, out: Vec3) {
        let bone = |name: &str| self.model.bones.get(name).copied();
        let (Some(upper), Some(lower), Some(hand)) = (bone(ARMS[side][1]), bone(ARMS[side][2]), bone(ARMS[side][3])) else { return };
        let Some(shoulder) = self.model.nodes[upper].parent else { return };
        let (long, short) = (self.model.nodes[lower].position.length(), self.model.nodes[hand].position.length());
        let mut way = target - self.world[upper].w_axis.truncate();
        way = way.clamp_length(0.12, (long + short) * 0.97);
        let distance = way.length();
        let ahead = way / distance;
        let along = ((long * long + distance * distance - short * short) / (2.0 * long * distance)).clamp(-1.0, 1.0);
        let rest = if side == 0 { Vec3::NEG_X } else { Vec3::X }; // how the arm lies in the model
        let aside = (out - ahead * out.dot(ahead)).try_normalize().unwrap_or(rest);
        let elbow = (ahead * along + aside * (1.0 - along * along).sqrt()) * long;
        let aim = |to: Vec3| Quat::from_rotation_arc(rest, to.normalize_or(rest));
        let (first, second) = (aim(elbow), aim(way - elbow));
        goal[upper] = self.world[shoulder].to_scale_rotation_translation().1.inverse() * first;
        goal[lower] = first.inverse() * second;
    }

    fn gesture(&self, goal: &mut [Quat], gesture: Gesture, part: f32) {
        let Some(&head) = self.model.bones.get("head") else { return };
        let at = self.world[head].w_axis.truncate();
        let mut hands = Turns::new();
        let nod;
        let (left, right) = (Vec3::new(-0.6, -1.0, 0.0), Vec3::new(0.6, -1.0, 0.0));
        let mut places = Vec::new();
        match gesture {
            Gesture::Hair => {
                // From her temple down along the hair
                let down = (part * 1.3 - 0.25).clamp(0.0, 1.0);
                arm(&mut hands, 1, Quat::IDENTITY, Quat::IDENTITY, turn(0.0, 0.0, 10.0), Hand::Relaxed);
                places.push((1, at + Vec3::new(0.15 + down * 0.04, 0.09 - down * 0.24, -0.09), Vec3::new(1.0, -0.5, 0.0)));
                nod = turn(0.0, 0.0, -9.0);
            }
            Gesture::Stretch => {
                for (side, x) in [(0, -1.0), (1, 1.0)] {
                    arm(&mut hands, side, Quat::IDENTITY, Quat::IDENTITY, Quat::IDENTITY, Hand::Relaxed);
                    places.push((side, at + Vec3::new(x * 0.1, 0.06, 0.06), Vec3::new(x, 0.35, 0.0)));
                }
                nod = turn(5.0, 0.0, (part * TAU).sin() * 7.0);
            }
            Gesture::Think => {
                arm(&mut hands, 0, Quat::IDENTITY, Quat::IDENTITY, Quat::IDENTITY, Hand::Point);
                places.push((0, at + Vec3::new(-0.1, -0.17, -0.12), left));
                nod = turn(0.0, 0.0, 8.0);
            }
            Gesture::Kiss => {
                arm(&mut hands, 1, Quat::IDENTITY, Quat::IDENTITY, Quat::IDENTITY, Hand::Open);
                let place = if part < 0.45 { Vec3::new(0.1, -0.15, -0.12) } else { Vec3::new(0.2, -0.12, -0.36) };
                places.push((1, at + place, right));
                nod = turn(0.0, 0.0, if part < 0.45 { 0.0 } else { -9.0 });
            }
            Gesture::Beckon => {
                // Her palm is up, and the finger calls you.
                let calls = (part * TAU * 3.0).sin() > 0.0;
                arm(&mut hands, 0, Quat::IDENTITY, Quat::IDENTITY, turn(if calls { -22.0 } else { 14.0 }, 0.0, if calls { -24.0 } else { 6.0 }), if calls { Hand::Fist } else { Hand::Point });
                places.push((0, at + Vec3::new(-0.2, -0.21, -0.27), left));
                nod = turn(-3.0, 0.0, 8.0);
            }
            Gesture::Wag => {
                let wag = (part * TAU * 3.5).sin();
                arm(&mut hands, 0, Quat::IDENTITY, Quat::IDENTITY, turn(0.0, 0.0, wag * 20.0), Hand::Point);
                places.push((0, at + Vec3::new(-0.21 + wag * 0.018, -0.13, -0.19), left));
                nod = turn(0.0, wag * -5.0, 4.0);
            }
            Gesture::Wink => {
                hand_on_hip(&mut hands, 0);
                hand_on_hip(&mut hands, 1);
                nod = turn(0.0, 0.0, 10.0);
            }
            Gesture::Hush => {
                arm(&mut hands, 0, Quat::IDENTITY, Quat::IDENTITY, turn(0.0, 0.0, 6.0), Hand::Point);
                places.push((0, at + Vec3::new(-0.05, -0.15, -0.13), left));
                nod = turn(-2.0, 0.0, 5.0);
            }
            Gesture::Lean => {
                hand_on_hip(&mut hands, 0);
                hand_on_hip(&mut hands, 1);
                nod = turn(8.0, 0.0, 6.0);
            }
        }
        if gesture == Gesture::Lean {
            for (bone, q) in [("spine", turn(-9.0, 0.0, 0.0)), ("chest", turn(-5.0, 0.0, 3.0))] {
                if let Some(&node) = self.model.bones.get(bone) {
                    goal[node] *= q;
                }
            }
        }
        for (bone, q) in hands {
            if let Some(&node) = self.model.bones.get(bone) {
                goal[node] = q;
            }
        }
        for (side, place, elbow) in places {
            self.bend(goal, side, place, elbow);
        }
        goal[head] *= nod;
    }

    /// For the renderer: where the cheeks are, where she stands, and how red she is.
    pub fn cheek(&self) -> Vec4 {
        Vec4::new(self.cheek.0, self.cheek.1, self.place, self.blush)
    }

    fn lowest_ankle(&self) -> f32 {
        let height = LEGS.iter().filter_map(|l| self.model.bones.get(l[2])).map(|&n| self.world[n].w_axis.y).fold(f32::MAX, f32::min);
        if height == f32::MAX { 0.0 } else { height }
    }

    fn place_bones(&mut self, swing: bool, dt: f32) {
        let root = Mat4::from_rotation_translation(Quat::from_rotation_y(self.facing), Vec3::new(self.place, self.hop + self.sink, 0.0));
        // Colliders sit on bones that hair does not move, so place everything stiffly first.
        for &n in &self.model.order {
            let node = &self.model.nodes[n];
            let parent = node.parent.map_or(root, |p| self.world[p]);
            self.world[n] = parent * Mat4::from_scale_rotation_translation(node.scale, self.turns[n] * node.rotation, node.position);
        }
        if swing {
            let balls: Vec<Vec<(Vec3, f32)>> = self.model.springs.iter().map(|s| s.colliders.iter().map(|c| (self.world[c.node].transform_point3(c.offset), c.radius + s.radius)).collect()).collect();
            for &n in &self.model.order {
                let node = &self.model.nodes[n];
                let parent = node.parent.map_or(root, |p| self.world[p]);
                let mut rotation = self.turns[n] * node.rotation;
                if let Some(l) = self.link_of[n] {
                    let link = &mut self.links[l];
                    let spring = &self.model.springs[link.spring];
                    let base = parent.transform_point3(node.position);
                    let still = parent.to_scale_rotation_translation().1 * rotation;
                    let length = link.end.length();
                    let axis = link.end / length;
                    let momentum = (link.now - link.before) * (1.0 - spring.drag);
                    let mut next = link.now + momentum + still * axis * spring.stiffness * dt + spring.gravity * dt;
                    next = base + (next - base).try_normalize().unwrap_or(still * axis) * length;
                    for &(center, radius) in &balls[link.spring] {
                        let away = next - center;
                        if away.length_squared() < radius * radius {
                            let pushed = center + away.try_normalize().unwrap_or(Vec3::Y) * radius;
                            next = base + (pushed - base).try_normalize().unwrap_or(still * axis) * length;
                        }
                    }
                    link.before = link.now;
                    link.now = next;
                    let bend = Quat::from_rotation_arc((still * axis).normalize(), ((next - base) / length).normalize());
                    rotation = parent.to_scale_rotation_translation().1.inverse() * bend * still;
                }
                self.world[n] = parent * Mat4::from_scale_rotation_translation(node.scale, rotation.normalize(), node.position);
            }
        }
        for (mesh, bones) in self.model.meshes.iter().zip(&mut self.bones) {
            for (&(node, bind), out) in mesh.joints.iter().zip(bones) {
                *out = self.world[node] * bind;
            }
        }
    }

    fn move_face(&mut self, act: &Act, dt: f32) {
        let (shown, strength) = expression(act.mood);
        // Joy already closes the eyes, and speaking needs the mouth.
        let calm = if shown == "joy" { 1.0 - act.lips.open * 0.5 } else { 1.0 - act.lips.open * 0.25 };
        // Vowels: "o" for round sounds, "ee" for bright ones and "a" between them
        let round = (1.0 - act.lips.wide * 2.5).clamp(0.0, 1.0);
        let wide = (act.lips.wide * 2.0 - 0.8).clamp(0.0, 1.0);
        let mut changed = false;
        for (name, now) in &mut self.face {
            let (goal, rate) = match name.as_str() {
                "blink" if shown == "joy" => (0.0, 30.0),
                "blink" => (act.eyes_closed, 30.0),
                // The eye that her hair does not cover
                "blink_l" => (if act.gesture.is_some_and(|(g, part)| g == Gesture::Wink && (0.3..0.62).contains(&part) || g == Gesture::Kiss && (0.55..0.8).contains(&part)) { 1.0 } else { 0.0 }, 22.0),
                "a" => (act.lips.open * (1.0 - round * 0.6 - wide * 0.6), 35.0),
                "o" => (act.lips.open * round * 0.7, 35.0),
                "i" => (act.lips.open * wide * 0.8, 35.0),
                n if n == shown => (strength * calm, 8.0),
                _ => (0.0, 8.0),
            };
            let next = *now + (goal - *now) * (1.0 - (-rate * dt).exp());
            let next = if (next - goal).abs() < 0.004 { goal } else { next };
            changed |= next != *now;
            *now = next;
        }
        if !changed {
            return;
        }
        for (m, (mesh, points)) in self.model.meshes.iter().zip(&mut self.points).enumerate() {
            if points.is_empty() {
                continue;
            }
            for (to, from) in points.iter_mut().zip(&mesh.vertices) {
                to.position = from.position;
            }
            for (name, strength) in self.face.iter().filter(|f| f.1 > 0.0) {
                for &(_, shape, weight) in self.model.expressions[name].iter().filter(|b| b.0 == m) {
                    for (to, by) in points.iter_mut().zip(&mesh.shapes[shape]) {
                        to.position += *by * (weight * strength);
                    }
                }
            }
            if !self.face_changed.contains(&m) {
                self.face_changed.push(m);
            }
        }
    }

    /// Meshes whose points changed since the last call.
    pub fn new_faces(&mut self) -> Vec<(usize, &[Vertex])> {
        let changed = std::mem::take(&mut self.face_changed);
        changed.into_iter().map(|m| (m, self.points[m].as_slice())).collect()
    }

    /// All faces must be sent again, because the renderer is new.
    pub fn resend_faces(&mut self) {
        self.face_changed = (0..self.points.len()).filter(|&m| !self.points[m].is_empty()).collect();
    }

    /// How far the part that has moved most is from where it was, in metres. `seen` is what the last picture showed.
    /// A point of her skin is at most a hand's width from the bone that moves it, so turning counts as well.
    pub fn moved(&self, seen: &[Mat4]) -> f32 {
        const REACH: f32 = 0.12;
        if seen.len() != self.world.len() {
            return f32::MAX;
        }
        let far = |(now, was): (&Mat4, &Mat4)| {
            let turned = (now.x_axis - was.x_axis).length().max((now.y_axis - was.y_axis).length()).max((now.z_axis - was.z_axis).length());
            (now.w_axis - was.w_axis).length() + turned * REACH
        };
        self.world.iter().zip(seen).map(far).fold(0.0, f32::max)
    }

    /// Where everything is now, to compare with later.
    pub fn pose(&self) -> &[Mat4] {
        &self.world
    }

    /// One moment of standing still.
    #[cfg(test)]
    pub fn rest_for_test(&mut self) {
        self.update(&Act { mood: Mood::Happy, dance: None, eyes_closed: 0.0, lips: Lips::default(), talking: false, pet: None, point: None, thumb: false, eyes_only: false, blush: 0.0, look: (0.0, 0.1), speed: 0.0, gesture: None, time: 1.0 }, 0.03);
    }

    #[cfg(test)]
    pub fn is_healthy(&self) -> bool {
        self.world.iter().all(|m| m.is_finite())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::gpu::Gpu;
    use tiny_skia::*;

    const ACT: Act = Act { mood: Mood::Happy, dance: None, eyes_closed: 0.0, lips: Lips { open: 0.0, wide: 0.0 }, talking: false, pet: None, point: None, thumb: false, eyes_only: false, blush: 0.0, look: (0.0, 0.15), speed: 0.0, gesture: None, time: 0.0 };

    fn her() -> Body {
        Body::new(crate::vrm::load(include_bytes!("../model/companion.vrm")).unwrap()).unwrap()
    }

    fn run(body: &mut Body, act: Act, seconds: f32) {
        for i in 0..(seconds / 0.03) as usize {
            body.update(&Act { time: act.time + i as f32 * 0.03, ..act }, 0.03);
        }
    }

    /// Saves pictures to target/, to look at after changing poses.
    #[test]
    fn draws_poses() {
        let mut gpu = Gpu::new(&her().model, include_bytes!("../model/companion.vrm")).unwrap();
        let mut sheet = |name: &str, acts: Vec<(Act, f32)>| {
            let (w, h) = ((crate::draw::WIDTH) as u32, crate::draw::FULL_HEIGHT as u32);
            let mut out = Pixmap::new(w * acts.len() as u32, h).unwrap();
            out.fill(Color::from_rgba8(150, 165, 175, 255));
            for (i, (act, seconds)) in acts.into_iter().enumerate() {
                let mut body = her();
                run(&mut body, act, seconds);
                assert!(body.is_healthy());
                for (mesh, points) in body.new_faces() {
                    gpu.reshape(mesh, points);
                }
                let mut map = Pixmap::new(w, h).unwrap();
                let camera = crate::draw::camera(w as f32, h as f32, body.place);
                gpu.draw(&body.model, camera, crate::draw::LIGHT, body.cheek(), &body.bones, &mut map, h as f32).unwrap();
                out.draw_pixmap((i as u32 * w) as i32, 0, map.as_ref(), &PixmapPaint::default(), Transform::identity(), None);
            }
            out.save_png(format!("target/{name}.png")).unwrap();
        };
        let moods = [Mood::Happy, Mood::Proud, Mood::Suspicious, Mood::Angry, Mood::Disappointed];
        sheet("moods", moods.into_iter().map(|mood| (Act { mood, ..ACT }, 1.5)).collect());
        sheet("walk", [0.9, 1.1, 1.3, 1.5, 1.7].into_iter().map(|t| (Act { speed: 1.1, ..ACT }, t)).collect());
        let say = |open, wide| Act { talking: true, lips: Lips { open, wide }, mood: Mood::Proud, ..ACT };
        sheet("talk", vec![(say(0.0, 0.3), 1.5), (say(1.0, 0.0), 1.5), (say(1.0, 0.4), 1.5), (say(1.0, 1.0), 1.5), (Act { mood: Mood::Delighted, blush: 1.0, ..ACT }, 2.0)]);
        sheet("pet", [(0.35, 1.5), (0.4, 1.1), (0.35, 0.6), (0.1, 1.2), (0.9, 0.2)].into_iter().map(|p| (Act { mood: Mood::Proud, pet: Some(p), blush: 1.0, look: (0.3, 0.2), ..ACT }, 2.0)).collect());
        let exercise = |point, look, eyes_closed| Act { point: Some(point), eyes_only: true, look, eyes_closed, ..ACT };
        sheet("exercise", vec![(exercise((1.2, 1.0), (0.6, 0.1), 0.0), 2.0), (exercise((-1.2, 1.0), (-0.6, 0.1), 0.0), 2.0), (exercise((-0.3, 1.9), (-0.2, -0.4), 0.0), 2.0), (exercise((0.03, 1.42), (0.0, 0.1), 0.0), 2.0), (Act { point: Some((0.8, 1.7)), look: (0.5, -0.15), ..ACT }, 2.0), (Act { point: Some((0.2, 1.24)), thumb: true, look: (0.2, 0.15), ..ACT }, 2.0)]);
        sheet("gestures", [(Gesture::Beckon, 0.08), (Gesture::Beckon, 0.25), (Gesture::Wag, 0.07), (Gesture::Wink, 0.45), (Gesture::Hush, 0.5), (Gesture::Lean, 0.5), (Gesture::Kiss, 0.3)].into_iter().map(|g| (Act { gesture: Some(g), mood: Mood::Proud, ..ACT }, 1.5)).collect());
        sheet("standing", [0.5, 4.0, 8.0, 11.0].into_iter().map(|time| (Act { time, ..ACT }, 1.2)).collect());
        sheet("dances", (0..DANCES.len()).map(|d| (Act { mood: Mood::Delighted, dance: Some(d), ..ACT }, 1.45)).collect());
    }

    #[test]
    fn survives_anything_and_stays_in_one_piece() {
        let mut body = her();
        for (dt, speed) in [(0.03, 1.0), (0.0, 0.0), (0.1, -3.0), (0.03, 30.0), (0.1, -30.0)] {
            for i in 0..200 {
                body.update(&Act { speed, time: i as f32 * dt, mood: Mood::Angry, look: (3.0, -3.0), ..ACT }, dt);
            }
            assert!(body.is_healthy(), "dt {dt}, speed {speed}");
        }
        for link in &body.links {
            let base = body.world[link.node].transform_point3(Vec3::ZERO);
            assert!(((link.now - base).length() - link.end.length()).abs() < 0.01, "hair must keep its length");
        }
    }

    #[test]
    fn hand_reaches_what_she_pets() {
        let mut body = her();
        for (x, y) in [(0.35, 1.4), (0.4, 1.0), (0.3, 0.9)] {
            run(&mut body, Act { mood: Mood::Proud, pet: Some((x, y)), ..ACT }, 2.0);
            let hand = body.world[body.model.bones["leftHand"]].w_axis;
            let off = ((body.place - hand.x - x).powi(2) + (hand.y - y).powi(2)).sqrt();
            assert!(off < 0.2, "hand is {off} m from ({x}, {y})");
        }
        for (x, y, arm) in [(0.3, 1.3, "leftHand"), (-0.3, 1.3, "rightHand"), (-0.1, 1.4, "rightHand"), (0.3, 1.5, "leftHand")] {
            run(&mut body, Act { point: Some((x, y)), ..ACT }, 2.0);
            let hand = body.world[body.model.bones[arm]].w_axis;
            let off = ((body.place - hand.x - x).powi(2) + (hand.y - y).powi(2)).sqrt();
            assert!(off < 0.16, "{arm} is {off} m from ({x}, {y})");
        }
        // Wherever she points, her hand must be visible: the window ends 0.44 m beside her, and at 1.8 m.
        for (x, y) in [(3.0, 1.2), (-3.0, 1.2), (0.0, 5.0), (2.0, 4.0), (-2.0, -1.0), (0.0, 1.25)] {
            run(&mut body, Act { point: Some((x, y)), ..ACT }, 2.0);
            let hand = body.world[body.model.bones[ARMS[body.pointing][3]]].w_axis;
            assert!((hand.x - body.place).abs() < 0.37 && hand.y < 1.69, "pointing at ({x}, {y}) puts the hand at ({}, {})", body.place - hand.x, hand.y);
        }
        // Far away she only stretches towards it.
        run(&mut body, Act { pet: Some((5.0, -3.0)), ..ACT }, 1.0);
        assert!(body.is_healthy());
    }

    /// Run with: cargo test --release body_speed -- --ignored --nocapture
    #[test]
    #[ignore = "a measurement, not a check"]
    fn body_speed() {
        let mut body = her();
        let mut gpu = Gpu::new(&body.model, include_bytes!("../model/companion.vrm")).unwrap();
        let (w, h) = (744, 857);
        let mut map = Pixmap::new(w, h).unwrap();
        for (name, act) in [("calm", ACT), ("talking", Act { talking: true, lips: Lips { open: 0.7, wide: 0.4 }, ..ACT }), ("blinking", Act { eyes_closed: 1.0, ..ACT })] {
            let (mut update, mut face, mut draw) = (0.0, 0.0, 0.0);
            let frames = 200;
            for i in 0..frames {
                let mut act = Act { time: i as f32 * 0.03, ..act };
                act.lips.open *= (i as f32).sin().abs(); // keeps the face moving
                act.eyes_closed *= (i % 2) as f32;
                let t = std::time::Instant::now();
                body.update(&act, 0.03);
                update += t.elapsed().as_secs_f64();
                let t = std::time::Instant::now();
                for (mesh, points) in body.new_faces() {
                    gpu.reshape(mesh, points);
                }
                face += t.elapsed().as_secs_f64();
                let t = std::time::Instant::now();
                let camera = crate::draw::camera(w as f32, 1525.0, body.place);
                gpu.draw(&body.model, camera, crate::draw::LIGHT, body.cheek(), &body.bones, &mut map, 1525.0).unwrap();
                draw += t.elapsed().as_secs_f64();
            }
            let ms = |s: f64| s * 1000.0 / frames as f64;
            println!("{name}: skeleton and face {:.2} ms, sending the face {:.2} ms, drawing {:.2} ms", ms(update), ms(face), ms(draw));
        }
    }

    /// Between two pictures nothing may jump, or she looks like a puppet.
    #[test]
    fn moves_softly() {
        let mut body = her();
        run(&mut body, ACT, 2.0);
        let parts = ["leftHand", "rightHand", "head"].map(|b| body.model.bones[b]);
        let spots = |b: &Body| parts.map(|n| b.world[n].w_axis.truncate() - Vec3::X * b.place);
        let mut before = spots(&body);
        let mut speeds = [0.0f32; 3];
        let calm = |time| Act { time, ..ACT };
        let mut acts: Vec<Act> = Vec::new();
        for g in Gesture::IDLE.into_iter().chain([Gesture::Kiss, Gesture::Wag, Gesture::Hush]) {
            let n = (g.seconds() / 0.03) as usize;
            acts.extend((0..n).map(|i| Act { gesture: Some((g, i as f32 / n as f32)), ..ACT }));
            acts.extend([ACT; 30]);
        }
        acts.extend([Act { speed: 0.85, ..ACT }; 60]);
        acts.extend([ACT; 40]);
        for (i, act) in acts.iter().enumerate() {
            body.update(&Act { time: calm(2.0 + i as f32 * 0.03).time, ..*act }, 0.03);
            let now = spots(&body);
            for p in 0..3 {
                let speed = (now[p] - before[p]).length() / 0.03;
                assert!(speed < 3.2 && (speed - speeds[p]).abs() < 1.6, "part {p} jumps in picture {i}: {} to {speed} m/s", speeds[p]);
                speeds[p] = speed;
            }
            before = now;
        }
    }

    /// How many pictures a second are really needed. Run with: cargo test pictures_needed -- --ignored --nocapture
    #[test]
    #[ignore = "a measurement, not a check"]
    fn pictures_needed() {
        const PIXELS: f32 = 834.0; // per metre on the user's screen
        type Look = fn(f32) -> (f32, f32);
        let still: Look = |_| (0.0, 0.1);
        let mouse: Look = |t| if t % 6.0 < 3.0 { (0.5 * (t * 1.9).sin(), 0.12 + 0.1 * (t * 3.1).sin()) } else { (0.2, 0.1) };
        for (name, look) in [("standing", still), ("following the mouse", mouse)] {
            for limit in [0.1, 0.25, 0.35, 0.5, 0.75, 1.0] {
                let mut body = her();
                run(&mut body, ACT, 2.0);
                let (mut seen, mut pictures, mut worst) = (Vec::new(), 0, 0.0f32);
                for i in 0..60 * 30 {
                    let t = i as f32 / 60.0;
                    let goal = look(t);
                    body.update(&Act { time: 2.0 + t, look: goal, ..ACT }, 1.0 / 60.0);
                    let moved = body.moved(&seen) * PIXELS;
                    if moved >= limit {
                        worst = if seen.is_empty() { 0.0 } else { worst.max(moved) };
                        seen = body.pose().to_vec();
                        pictures += 1;
                    }
                }
                println!("{name}, at {limit} pixels: {:.1} pictures a second, largest step {worst:.2} pixels", pictures as f32 / 30.0);
            }
        }
    }

    #[test]
    fn hands_rest_while_she_talks() {
        let mut body = her();
        for mood in [Mood::Proud, Mood::Happy, Mood::Disappointed] {
            let act = Act { mood, talking: true, lips: Lips { open: 0.6, wide: 0.4 }, ..ACT };
            run(&mut body, act, 2.0);
            let spots = |b: &Body| ["leftHand", "rightHand"].map(|h| b.world[b.model.bones[h]].w_axis.truncate());
            let start = spots(&body);
            for i in 0..200 {
                body.update(&Act { time: 2.0 + i as f32 * 0.03, ..act }, 0.03);
                let moved = spots(&body).iter().zip(&start).map(|(a, b)| (*a - *b).length()).fold(0.0, f32::max);
                assert!(moved < 0.09, "{mood:?}: a hand moved {moved} m");
            }
        }
    }

    #[test]
    fn feet_do_not_slide() {
        // While a foot is on the ground it must stay in place, although she moves.
        let mut body = her();
        run(&mut body, Act { speed: 1.0, ..ACT }, 2.0);
        let feet = LEGS.map(|l| body.model.bones[l[2]]);
        let mut slide = 0.0f32;
        let spot = |body: &Body, f: usize, i: i32| (body.world[f].w_axis.x - body.place - i as f32 * 0.03, body.world[f].w_axis.y);
        let mut before = feet.map(|f| spot(&body, f, -1));
        for i in 0..80 {
            body.update(&Act { speed: 1.0, time: i as f32 * 0.03, ..ACT }, 0.03);
            let now = feet.map(|f| spot(&body, f, i));
            // The planted foot is the one in the first half of its cycle. Skip the moment of changing feet.
            let cycle = body.step / TAU;
            let planted = if cycle < 0.5 { 0 } else { 1 };
            if (0.05..0.45).contains(&(cycle % 0.5)) {
                slide += (now[planted].0 - before[planted].0).abs();
                let height = now[0].1.min(now[1].1);
                assert!((height - body.ankle).abs() < 0.002, "foot at {height} instead of {}", body.ankle);
            }
            before = now;
        }
        let walked = 80.0 * 0.03;
        assert!(slide < walked * 0.05, "slid {slide} m while walking {walked} m");
    }
}
