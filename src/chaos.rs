//! Throws random and damaged input at everything that reads the outside world. Nothing may crash,
//! and some things must hold whatever happens.

use crate::{brain::Lessons, exercise::*, mood::*, night::{Event, Night}, rules::Rules, sprint::*, video, vrm};

struct Dice(u64);

impl Dice {
    fn roll(&mut self, sides: usize) -> usize {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 >> 11) as usize % sides
    }

    fn chance(&mut self) -> f32 {
        self.roll(10_000) as f32 / 10_000.0
    }

    /// Glues random pieces together, with some random characters in between.
    fn text(&mut self, pieces: &[&str], most: usize) -> String {
        let mut out = String::new();
        for _ in 0..self.roll(most + 1) {
            if self.roll(5) == 0 {
                let c = [self.roll(0x80), self.roll(0x500), 0x1f300 + self.roll(0x300), 0x200b + self.roll(5)][self.roll(4)];
                out.extend(char::from_u32(c as u32));
            } else {
                out.push_str(pieces[self.roll(pieces.len())]);
            }
        }
        out
    }
}

const TITLE: &[&str] = &[
    "Mozilla Firefox", "Mozilla Firefox Privater Modus", "Microsoft\u{200b} Edge", "Google Chrome", "Opera", "Brave", "YouTube", "- YouTube", " - YouTube", "(3) ", "(99+) ", "(", ") ", " — ", " – ", " - ", " / X", "X", "Instagram", "• Instagram",
    "Discord |", "chess.com", "lichess", " and 3 more pages", " und 1 weitere Seite", " и ещё 2 страницы", "Originalprofil", "Лекція", "Straße", "İstanbul", "ẞ", "ﬁ", "🎉", "\u{200b}", " ", "\t", "\0", "Netflix", "Python tutorial", "MOZILLA FIREFOX",
];

#[test]
fn any_window_title() {
    let (mut dice, lessons) = (Dice(1), Lessons::default());
    for _ in 0..60_000 {
        let title = dice.text(TITLE, 8);
        for exe in ["firefox.exe", "msedge.exe", "Discord.exe", "x", ""] {
            classify(exe, &title);
        }
        assert!(video_title(&title).is_none_or(|t| !t.is_empty()), "{title:?}");
        // The name must not change when it is taken again, or a page would be looked up forever.
        let page = page_title(&title);
        assert!(page.len() <= title.len(), "{title:?} became longer: {page:?}");
        let g = lessons.read(&title);
        assert!((g.learn + g.plain + g.fun - 1.0).abs() < 1e-3, "{title:?} {g:?}");
    }
}

#[test]
fn a_counter_never_makes_a_new_page() {
    // Notifications arrive while you watch: "(1) Lecture", "(2) Lecture", ...
    let mut dice = Dice(2);
    for _ in 0..20_000 {
        let name = dice.text(&["Lecture", " 1", "Лекція", ": ", "мережі", " (part 2)", "C++", " #5"], 5);
        let full = |n: &str| format!("{n}{name} - YouTube — Originalprofil — Mozilla Firefox");
        assert_eq!(page_title(&full("(1) ")), page_title(&full("(27) ")), "{name:?}");
        assert_eq!(video_title(&full("(1) ")), video_title(&full("")), "{name:?}");
    }
}

#[test]
fn any_address_and_any_page() {
    let mut dice = Dice(3);
    let address = ["https://", "http://", "www.", "youtube.com", "youtu.be", "/", "watch", "?", "v=", "aircAruvnKk", "&", "#", "shorts/", "m.", ".", ":", "localhost", "192.168.1.1", "ё", "🎉", " ", "%2F"];
    let html = [
        "<title", ">", "</title>", "<TITLE>", "<meta", " name=\"description\"", " content=", "\"", "'", "text", "ШІ", "ẞİ", "🎉", "ytInitialPlayerResponse = {", "}", "\"videoDetails\":{", "\"title\":\"x\"", ",", "\"keywords\":[", "]", "&amp;", "\\u0", "<", "og:site_name\"",
    ];
    for _ in 0..60_000 {
        let a = dice.text(&address, 9);
        if let Some(id) = video::video_id(&a) {
            assert!(id.len() == 11 && id.is_ascii() && !id.contains(['/', '&', '%']), "{a:?} gives {id:?}");
        }
        if let video::Place::Site(h) = video::place(&a) {
            assert!(h.contains('.') && !h.contains(['/', ' ', ':', '?']), "{a:?}");
        }
        let page = dice.text(&html, 14);
        assert!(video::describe(&page).chars().count() <= 500);
        video::read_page(&page);
    }
}

#[test]
fn any_saved_file() {
    let mut dice = Dice(4);
    let pieces = ["0", "1", " ", "-5", "99999999999999999999", "4294967295", "\n", "x", "\t", "+", "-", "channel:", "app:c:\\", "site:", ":", "\r", "ї", "\u{feff}"];
    for _ in 0..40_000 {
        let text = dice.text(&pieces, 12);
        if let Some(her) = Companion::load(&text, 5) {
            assert!(her.dance < 5);
            assert_eq!(Companion::load(&her.save(), 5), Some(her), "{text:?}");
        }
        // What she writes she must read the same way.
        let rules = Rules::read(&text);
        assert_eq!(Rules::read(&rules.write()), rules, "{text:?}");
        rules.lessons();
    }
}

#[test]
fn a_damaged_model_is_refused_without_a_crash() {
    let good = include_bytes!("../model/companion.vrm");
    let json = u32::from_le_bytes(good[12..16].try_into().unwrap()) as usize;
    let mut dice = Dice(5);
    let mut read = 0;
    for i in 0..120 {
        let mut bad = good.to_vec();
        for _ in 0..1 + dice.roll(6) {
            // Digits in the description are where the dangerous numbers are.
            let at = if i % 4 == 0 { dice.roll(20) } else { 20 + dice.roll(json) };
            bad[at] = if bad[at].is_ascii_digit() { b'0' + dice.roll(10) as u8 } else { dice.roll(256) as u8 };
        }
        read += vrm::load(&bad).is_some_and(|m| crate::body::Body::new(m).is_some()) as u32;
    }
    println!("{read} of 120 damaged models could still be read");
}

#[test]
fn any_clock_at_night() {
    let mut dice = Dice(6);
    for _ in 0..300 {
        let (mut n, mut t, mut granted) = (Night::default(), dice.roll(86_400) as u32, 0);
        for _ in 0..3_000 {
            // Mostly a normal second, sometimes sleep, or somebody changes the clock.
            t = match dice.roll(200) {
                0 => dice.roll(86_400) as u32,
                1 => (t + dice.roll(20_000) as u32) % 86_400,
                _ => (t + 1 + dice.roll(40) as u32) % 86_400,
            };
            let in_call = dice.roll(4) == 0;
            granted += (dice.roll(50) == 0 && n.extend()) as u32;
            if n.tick(t, in_call) == Some(Event::PowerOff) {
                assert!((5_400..21_600).contains(&t), "power off at {}:{:02}", t / 3600, t / 60 % 60);
                assert!(!in_call, "power off during a call");
            }
        }
        assert!(granted <= 3_000 / 10);
    }
}

#[test]
fn any_user_in_a_break() {
    let mut dice = Dice(7);
    for round in 0..400 {
        let steps = if round % 5 == 0 { LONG } else { SHORT[round % SHORT.len()] };
        let (mut s, mut time, mut kind, mut before) = (Session::new(steps, round as u32), 0.0f32, None, 0.0);
        loop {
            let dt = dice.chance() * 0.2;
            let arrow = [None, Some(Side::Left), Some(Side::Up), Some(Side::Down)][dice.roll(4) as usize];
            let you = You { aspect: 0.4 + dice.chance() * 3.0, still: dice.chance() * 8.0, tapped: dice.roll(3) == 0, held: dice.roll(2) == 0, arrow, listening: dice.roll(4) == 0 };
            match s.tick(dt, &you) {
                Next::Over(_) => break,
                Next::Go(m) => {
                    if s.kind() != kind {
                        (kind, before) = (s.kind(), 0.0);
                    } else {
                        assert!(m.done >= before, "progress must not go back");
                        before = m.done;
                    }
                    assert!(m.left.is_finite());
                }
            }
            time += dt;
            assert!(time < 1_500.0, "round {round} never ends");
        }
    }
}

#[test]
fn any_day_with_the_coach() {
    let mut dice = Dice(8);
    for _ in 0..200 {
        let (mut c, mut f, mut o) = (Coach::default(), Feed::default(), Offences::default());
        let mut sprint = 0u32;
        for t in 0..20_000u64 {
            if dice.roll(400) == 0 {
                c.strike(t, 3);
            }
            if dice.roll(900) == 0 {
                c.forgive();
            }
            c.tick(t, dice.roll(3) > 0);
            f.tick(dice.roll(3) == 0);
            o.is_new(["a", "b"][dice.roll(2)], t * 1000);
            sprint = if c.progress().is_some() { sprint + 1 } else { 0 };
            assert!(sprint <= 3_600, "a sprint must end");
            assert!(c.progress().is_none_or(|p| (0.0..=1.0).contains(&p)));
        }
    }
}
