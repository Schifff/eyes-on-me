//! The window with the settings, painted in the colours of her cards. Mouse and keyboard both work:
//! Tab goes on, Space presses, the arrows change a number, Esc closes. The second page has one row for every site and
//! program, and what you type there goes into the field at the bottom.

use crate::{
    draw::{Align, Font, Label},
    journal,
    settings::{self, Item, Refused, Settings, Wish, DAYS, GROUPS},
};
use std::{cell::{Cell, RefCell}, ptr::{null, null_mut}};
use tiny_skia::{Color, FillRule, Paint, Path, PathBuilder, Pixmap, Stroke, Transform};
use windows_sys::{
    core::w,
    Win32::{
        Foundation::*,
        Graphics::Gdi::*,
        System::{DataExchange::*, LibraryLoader::GetModuleHandleW, Memory::{GlobalLock, GlobalUnlock}},
        UI::{HiDpi::{AdjustWindowRectExForDpi, GetDpiForSystem}, Input::KeyboardAndMouse::*, WindowsAndMessaging::*},
    },
};

const WIDTH: f32 = 480.0;
/// So many of your own sites and programs are visible at once.
const ROWS: usize = 4;
const BACK: u32 = 0x1e1626;
const PANEL: u32 = 0x2b2036;
const QUIET: u32 = 0x4a3a58;
const RED: u32 = 0xe0526a;
const TEXT: u32 = 0xf4e9f0;
const SOFT: u32 = 0xb5a3bf;
const ROSE: u32 = 0xff9db2;
const LATER: u32 = 0xb0763a;
const WORK: u32 = 0x3f8f6b;

#[derive(Clone, Copy, PartialEq, Debug)]
enum Action {
    /// None for a switch, otherwise less or more
    Change(Item, Option<bool>),
    Page(usize),
    /// The list of your own ones, up or down
    Scroll(bool),
    Add,
    /// Your one thing for today
    Promise,
    /// Whether she starts with Windows. That is not in her settings but in those of Windows.
    Startup,
    /// Only in the setup: one page back or on. After the last one she moves in.
    Step(bool),
}

/// Something you can press. A number has two of them: one for less and one for more.
#[derive(Clone, Copy, PartialEq, Debug)]
struct Button {
    action: Action,
    /// Left, top, right, bottom
    area: [f32; 4],
}

struct Text {
    words: String,
    area: [f32; 4],
    size: f32,
    rgb: u32,
    align: Align,
    font: Font,
}

#[derive(Default)]
struct Page {
    buttons: Vec<Button>,
    texts: Vec<Text>,
    panels: Vec<[f32; 4]>,
    /// Where you type
    field: Option<[f32; 4]>,
    /// Small hearts: where, and whether they are full
    hearts: Vec<(f32, f32, bool)>,
    /// Her lipstick
    kiss: Option<(f32, f32)>,
}

/// The pages, as in the window, and in the setup with one before and one after them.
const PAGES: [&str; 3] = ["Your day", "Temptations", "Vexie"];
const STEPS: usize = PAGES.len() + 2;

/// What the window remembers while it is open
#[derive(Clone, Default)]
struct View {
    page: usize,
    /// Which button the keyboard is on
    focus: usize,
    /// How many of your own ones are above the list
    above: usize,
    typed: String,
    refused: Option<Refused>,
    /// The first time she asks you all this: which step. Then `page` follows it.
    setup: Option<usize>,
    /// The setup copies her to your programs, and does not only ask.
    installs: bool,
    startup: bool,
    /// Not the settings at all: she only asks for your one thing for today.
    asks: bool,
    /// What she says about your last change
    said: &'static str,
}

thread_local! {
    static WINDOW: Cell<HWND> = const { Cell::new(null_mut()) };
    static VIEW: RefCell<View> = RefCell::new(View::default());
    /// The setup has been answered to the end.
    static AGREED: Cell<bool> = const { Cell::new(false) };
}

impl Page {
    fn text(&mut self, words: &str, x: f32, y: f32, w: f32, size: f32, rgb: u32, align: Align) {
        self.texts.push(Text { words: words.to_string(), area: [x, y, x + w, y + 30.0], size, rgb, align, font: Font::Bold });
    }

    fn pen(&mut self, words: &str, area: [f32; 4], size: f32, rgb: u32) {
        self.texts.push(Text { words: words.to_string(), area, size, rgb, align: Align::Left, font: Font::Pen });
    }

    fn head(&mut self, words: &str, y: f32, height: f32) {
        self.pen(words, [24.0, y - 32.0, 460.0, y - 2.0], 16.0, ROSE);
        self.panels.push([16.0, y, WIDTH - 16.0, y + height]);
    }

    fn button(&mut self, action: Action, area: [f32; 4]) {
        self.buttons.push(Button { action, area });
    }

    fn switch(&mut self, action: Action, y: f32) {
        self.button(action, [WIDTH - 82.0, y + 3.0, WIDTH - 36.0, y + 27.0]);
    }

    fn number(&mut self, s: &Settings, item: Item, end: f32, y: f32) {
        self.wide_number(s, item, end, y, 66.0);
    }

    fn wide_number(&mut self, s: &Settings, item: Item, end: f32, y: f32, wide: f32) {
        let start = end - wide - 52.0;
        self.button(Action::Change(item, Some(false)), [start, y + 2.0, start + 26.0, y + 28.0]);
        self.button(Action::Change(item, Some(true)), [end - 26.0, y + 2.0, end, y + 28.0]);
        self.text(&s.shown(item), start + 26.0, y, wide, 15.0, TEXT, Align::Middle);
    }

    fn row(&mut self, words: &str, y: f32) {
        self.text(words, 36.0, y + 5.0, 260.0, 15.0, TEXT, Align::Left);
    }
}

fn height(view: &View) -> f32 {
    if view.asks { 214.0 } else if view.setup.is_some() { 702.0 } else { 660.0 }
}

/// Where everything is and what it says.
fn page(s: &Settings, view: &View) -> Page {
    let mut p = Page::default();
    if view.asks {
        one_thing(&mut p, view);
        return p;
    }
    match view.setup {
        None => {
            for (i, words) in PAGES.into_iter().enumerate() {
                let x = 16.0 + i as f32 * 152.0;
                p.button(Action::Page(i), [x, 12.0, x + 144.0, 42.0]);
                p.text(words, x, 12.0, 144.0, 14.0, TEXT, Align::Middle);
            }
        }
        Some(step) => {
            (0..STEPS).for_each(|i| p.hearts.push((WIDTH - 28.0 - (STEPS - 1 - i) as f32 * 24.0, 20.0, i <= step)));
            p.text(&format!("Step {} of {STEPS}", step + 1), 24.0, 12.0, 200.0, 13.0, SOFT, Align::Left);
        }
    }
    match view.setup {
        Some(0) => hello(&mut p, s),
        Some(step) if step == STEPS - 1 => moving_in(&mut p, view),
        _ => match view.page {
            0 => your_day(&mut p, s),
            1 => temptations(&mut p, s, view),
            _ => about_me(&mut p, s, view),
        },
    }
    // What she thinks of it
    let said = view.refused.map_or(if view.said.is_empty() { first_words(view) } else { view.said }, Refused::why);
    let wide = if view.refused.is_some() { 450.0 } else { 410.0 };
    p.pen(said, [24.0, 612.0, wide, 648.0], 13.5, if view.refused.is_some() { RED } else { TEXT });
    if view.refused.is_none() {
        p.kiss = Some((444.0, 630.0));
    }
    if let Some(step) = view.setup {
        if step > 0 {
            p.button(Action::Step(false), [16.0, 658.0, 136.0, 690.0]);
            p.text("Back", 16.0, 659.0, 120.0, 14.0, TEXT, Align::Middle);
        }
        p.button(Action::Step(true), [WIDTH - 176.0, 658.0, WIDTH - 16.0, 690.0]);
        p.text(if step < STEPS - 1 { "Next" } else { "Let me in" }, WIDTH - 176.0, 659.0, 160.0, 14.0, TEXT, Align::Middle);
    }
    p
}

/// More would not fit into her letter.
const LONGEST_PROMISE: usize = 60;

fn one_thing(p: &mut Page, view: &View) {
    p.pen("One thing. Which one do you finish today?", [24.0, 16.0, 460.0, 52.0], 17.0, ROSE);
    p.text("Small enough for today. When it is done, tick it in my menu.", 24.0, 56.0, 440.0, 13.5, SOFT, Align::Left);
    p.panels.push([16.0, 92.0, WIDTH - 16.0, 140.0]);
    p.field = Some([32.0, 100.0, WIDTH - 32.0, 132.0]);
    let end: String = { let n = view.typed.chars().count(); view.typed.chars().skip(n.saturating_sub(46)).collect() };
    let (words, rgb) = if view.typed.is_empty() { ("Finish chapter three".to_string(), SOFT) } else { (format!("{end}|"), TEXT) };
    p.text(&words, 42.0, 106.0, 390.0, 14.0, rgb, Align::Left);
    p.button(Action::Promise, [WIDTH - 176.0, 158.0, WIDTH - 16.0, 192.0]);
    p.text("I promise", WIDTH - 176.0, 160.0, 160.0, 14.0, TEXT, Align::Middle);
}

/// What she says before you have touched anything.
fn first_words(view: &View) -> &'static str {
    match view.setup {
        Some(0) => "Come closer. I only bite when you slack off.",
        Some(step) if step == STEPS - 1 => "Last chance to run. You won't.",
        _ => match view.page {
            0 => "Tell Vexie when you belong to her.",
            1 => "Confess. What do you open when I'm not looking?",
            _ => "All about Vexie. My favourite subject.",
        },
    }
}

fn hello(p: &mut Page, s: &Settings) {
    p.pen("I'm Vexie. Let me look at you.", [24.0, 52.0, 460.0, 92.0], 22.0, ROSE);
    p.panels.push([16.0, 104.0, WIDTH - 16.0, 408.0]);
    let promises = [
        "I close what distracts you. At once, and without asking.",
        "I look after your eyes, your back and your sleep.",
        "When you work well, I notice. When you don't, I notice first.",
        "Every evening you get a letter from me. You may blush.",
        "My diary about you stays on this PC. To judge a video or a site I don't know, I only ask that site.",
    ];
    for (i, words) in promises.into_iter().enumerate() {
        let y = 118.0 + i as f32 * 56.0;
        p.hearts.push((44.0, y + 7.0, true));
        p.texts.push(Text { words: words.into(), area: [66.0, y, 450.0, y + 54.0], size: 14.5, rgb: TEXT, align: Align::Left, font: Font::Bold });
    }
    p.head("And who are you?", 462.0, 58.0);
    p.row("You are", 476.0);
    who(p, s, 476.0);
}

fn who(p: &mut Page, s: &Settings, y: f32) {
    p.button(Action::Change(Item::Call, None), [WIDTH - 156.0, y + 1.0, WIDTH - 36.0, y + 29.0]);
    p.text(&s.shown(Item::Call), WIDTH - 156.0, y, 120.0, 14.0, TEXT, Align::Middle);
}

fn moving_in(p: &mut Page, view: &View) {
    p.pen("That's all I need to know.", [24.0, 52.0, 460.0, 92.0], 22.0, ROSE);
    p.panels.push([16.0, 104.0, WIDTH - 16.0, 408.0]);
    let facts = [
        if view.installs { "I move in with your programs, only for you. No administrator needed." } else { "I stay in the folder where you started me." },
        "You find me beside the clock. A right click opens my menu, with my diary and all of these questions.",
        "I know Firefox best. In other browsers I may be slower, and I ask less.",
        "In a break the screen gets dark. In an emergency hold Esc for 10 seconds.",
        "In a call or an exam I disappear by myself.",
    ];
    for (i, words) in facts.into_iter().enumerate() {
        let y = 118.0 + i as f32 * 56.0;
        p.hearts.push((44.0, y + 7.0, true));
        p.texts.push(Text { words: words.into(), area: [66.0, y, 450.0, y + 54.0], size: 14.5, rgb: TEXT, align: Align::Left, font: Font::Bold });
    }
    p.head("One more thing", 462.0, 58.0);
    p.row("I start together with Windows", 476.0);
    p.switch(Action::Startup, 476.0);
}

fn your_day(p: &mut Page, s: &Settings) {
    let (left, right) = (36.0, WIDTH - 36.0);
    p.head("When you're mine", 84.0, 146.0);
    let wide = (right - left + 8.0) / 7.0;
    for day in 0..7 {
        let x = left + day as f32 * wide;
        p.button(Action::Change(Item::Day(day), None), [x, 98.0, x + wide - 8.0, 128.0]);
        p.text(DAYS[day], x, 98.0, wide - 8.0, 14.0, TEXT, Align::Middle);
    }
    p.row("You work for me from", 142.0);
    p.number(s, Item::WorkFrom, right, 142.0);
    p.row("until", 184.0);
    p.number(s, Item::WorkTo, right, 184.0);

    p.head("When you may breathe", 272.0, 134.0);
    p.row("Eye exercises, led by me", 284.0);
    p.switch(Action::Change(Item::EyeBreaks, None), 284.0);
    p.row("On your feet when I say so", 322.0);
    p.switch(Action::Change(Item::LongBreaks, None), 322.0);
    p.row("One of them every", 360.0);
    p.number(s, Item::BreakEvery, right, 360.0);

    p.head("Before I let you go", 448.0, 134.0);
    for (words, item, time, y) in [("My evening letter", Item::Report, Item::ReportAt, 460.0), ("I call you to bed", Item::Remind, Item::RemindAt, 498.0), ("I turn the PC off", Item::PowerOff, Item::PowerOffAt, 536.0)] {
        p.row(words, y);
        p.number(s, time, right - 62.0, y);
        p.switch(Action::Change(item, None), y);
    }
}

fn temptations(p: &mut Page, s: &Settings, view: &View) {
    const HIGH: f32 = 31.0;
    let row = |p: &mut Page, which: usize, y: f32| {
        let name = s.name(which);
        let short: String = if name.chars().count() > 22 { name.chars().take(21).chain(['\u{2026}']).collect() } else { name.to_string() };
        p.row(&short, y);
        if matches!(s.wish(which), Some(Wish::Until(_))) {
            p.number(s, Item::WishUntil(which), 340.0, y);
        }
        p.button(Action::Change(Item::Wish(which), None), [348.0, y + 2.0, 432.0, y + 28.0]);
        p.text(&s.shown(Item::Wish(which)), 348.0, y, 84.0, 13.5, TEXT, Align::Middle);
        if which >= GROUPS.len() {
            p.button(Action::Change(Item::Remove(which), None), [437.0, y + 5.0, 457.0, y + 25.0]);
        }
    };
    p.head("I know these already", 84.0, GROUPS.len() as f32 * HIGH + 12.0);
    (0..GROUPS.len()).for_each(|i| row(p, i, 90.0 + i as f32 * HIGH));

    let top = 417.0;
    p.head("Your own weak spots", top, ROWS as f32 * HIGH + 60.0);
    if s.own.is_empty() {
        p.text("None? I don't believe you. Type one below.", 36.0, top + 12.0, 400.0, 14.0, SOFT, Align::Left);
    }
    (view.above..s.own.len()).take(ROWS).enumerate().for_each(|(at, i)| row(p, GROUPS.len() + i, top + 6.0 + at as f32 * HIGH));
    if s.own.len() > ROWS {
        p.button(Action::Scroll(false), [WIDTH - 72.0, top - 25.0, WIDTH - 48.0, top - 5.0]);
        p.button(Action::Scroll(true), [WIDTH - 44.0, top - 25.0, WIDTH - 20.0, top - 5.0]);
        p.text(&format!("{}-{} of {}", view.above + 1, (view.above + ROWS).min(s.own.len()), s.own.len()), WIDTH - 180.0, top - 30.0, 104.0, 13.0, SOFT, Align::Middle);
    }
    let y = top + ROWS as f32 * HIGH + 16.0;
    p.field = Some([32.0, y, 340.0, y + 32.0]);
    let end: String = { let n = view.typed.chars().count(); view.typed.chars().skip(n.saturating_sub(34)).collect() };
    let (words, rgb) = if view.typed.is_empty() { ("reddit.com or steam.exe".to_string(), SOFT) } else { (format!("{end}|"), TEXT) };
    p.text(&words, 42.0, y + 6.0, 290.0, 14.0, rgb, Align::Left);
    p.button(Action::Add, [348.0, y + 1.0, 432.0, y + 31.0]);
    p.text("Confess", 348.0, y + 1.0, 84.0, 14.0, TEXT, Align::Middle);
}

fn about_me(p: &mut Page, s: &Settings, view: &View) {
    let right = WIDTH - 36.0;
    p.head("How I talk to you", 84.0, 198.0);
    p.row("You are", 92.0);
    who(p, s, 92.0);
    p.row("How loud I am", 130.0);
    p.wide_number(s, Item::Volume, right, 130.0, 80.0);
    p.row("Write it down as well", 168.0);
    p.switch(Action::Change(Item::Written, None), 168.0);
    p.row("My voice", 206.0);
    p.wide_number(s, Item::Voice, right, 206.0, 92.0);
    p.row("I tease and praise you", 244.0);
    p.wide_number(s, Item::Talk, right, 244.0, 92.0);

    p.head("How strict I am", 320.0, 160.0);
    p.row("I'm proud of you after", 328.0);
    p.wide_number(s, Item::Session, right, 328.0, 80.0);
    p.row("Slips until I work beside you", 366.0);
    p.wide_number(s, Item::Strikes, right, 366.0, 80.0);
    p.row("You think before you leave me", 404.0);
    p.wide_number(s, Item::Think, right, 404.0, 80.0);
    p.row("I also close what you hide", 442.0);
    p.switch(Action::Change(Item::Hidden, None), 442.0);

    p.head("How much of me you get", 518.0, 84.0);
    p.row("My size", 526.0);
    p.wide_number(s, Item::Size, right, 526.0, 80.0);
    p.row("I start together with Windows", 564.0);
    p.switch(Action::Startup, 564.0);
    let _ = view;
}

/// What she says about a change.
fn remark(item: Item, before: &Settings, after: &Settings) -> &'static str {
    let on = after.is_on(item) == Some(true);
    let pick = |yes: &'static str, no: &'static str| if on { yes } else { no };
    let grew = |a: u16, b: u16, more: &'static str, less: &'static str| if b > a { more } else { less };
    // Nights go over midnight.
    let late = |m: u16| (m + 12 * 60) % (24 * 60);
    match item {
        Item::Day(day) => match (on, after.days.iter().filter(|d| **d).count()) {
            (true, 7) => "All seven days. You can't get enough of me.",
            (true, _) => "One more day with me. Good choice.",
            (_, 0) => "No day at all? Then why did you let me in?",
            _ if day >= 5 => "A free day? Fine. You'll miss me by noon.",
            _ => "A weekday without me? Bold.",
        },
        Item::WorkFrom => grew(before.work.0, after.work.0, "Sleeping in? I'll allow it.", "That early? I like them eager."),
        Item::WorkTo => grew(before.work.1, after.work.1, "Longer? I knew you'd want more of me.", "Done already? We'll see about that."),
        Item::EyeBreaks => pick("Good. Look exactly where I tell you to.", "Those pretty eyes are mine. Don't ruin them."),
        Item::LongBreaks => pick("Up when I say up. You'll thank me.", "Sitting all day? Your back will tell on you."),
        Item::BreakEvery => grew(before.break_every, after.break_every, "So long without me? Don't forget to blink.", "More breaks with me? I don't mind."),
        Item::Report => pick("I'll write down everything. Everything.", "No letter? Afraid of what I'd write?"),
        Item::ReportAt => "I'll be waiting then. Don't be late.",
        Item::Remind => pick("I'll come and get you.", "Up all night without me? We'll talk tomorrow."),
        Item::RemindAt => grew(late(before.remind_at), late(after.remind_at), "That late? You need your beauty sleep.", "Early to bed. So obedient."),
        Item::PowerOff => pick("Lights out when I say so. No arguing.", "You keep the switch. For now."),
        Item::PowerOffAt => "Then it goes dark. Ready or not.",
        Item::Call => ["My boy. Yes, that suits you.", "My girl. Yes, that suits you.", "Darling. Mysterious. I like it."][after.call as usize],
        Item::Volume if after.volume == 0 => "You silence me? I can still write.",
        Item::Volume => grew(before.volume, after.volume, "Louder? You do like my voice.", "Shy about me? Use headphones."),
        Item::Size => grew(before.size, after.size, "More of me. Naturally.", "Smaller, but I still see everything."),
        Item::Written => pick("In writing, so you can't deny it.", "Then listen closely."),
        Item::Talk if after.talk == 0 => "Only orders, then. How serious of you.",
        Item::Talk => grew(before.step(item), after.step(item), "I knew you'd miss my teasing.", "Fine. I'll watch you in silence."),
        Item::Voice => ["Deep and slow. You like it when I mean it.", "Warm. Like a hand on your shoulder.", "Light and sweet. Don't let it fool you."][after.step(item) as usize],
        Item::Strikes if after.strikes == 0 => "No consequences? How boring.",
        Item::Strikes => grew(if before.strikes == 0 { 99 } else { before.strikes }, after.strikes, "More chances? Don't get used to them.", "Stricter? You asked for it."),
        Item::Session => grew(before.session, after.session, "Longer? Prove it.", "Short and focused. I can work with that."),
        Item::Think if after.think == 0 => "So you can run any time. You won't.",
        Item::Think => grew(before.think, after.think, "Harder to leave me? I'm touched.", "An easy way out? You won't need it."),
        Item::Hidden => pick("Nothing stays hidden from me.", "Fine. I won't look behind your back."),
        Item::Wish(which) => match after.wish(which) {
            Some(Wish::Banned) => "Hands off. That's mine to close.",
            Some(Wish::Until(_)) => "Until then you belong to me.",
            Some(Wish::Allowed) => "Allowed. I'm watching anyway.",
            _ => "For work? I'll pretend to believe you.",
        },
        Item::WishUntil(which) => match (before.wish(which), after.wish(which)) {
            (Some(Wish::Until(a)), Some(Wish::Until(b))) => grew(a, b, "Later? Patience looks good on you.", "Sooner? Somebody is greedy."),
            _ => "",
        },
        Item::Remove(_) => "Over it already? I'll remember.",
    }
}

fn rounded([left, top, right, bottom]: [f32; 4], r: f32) -> Option<Path> {
    let mut p = PathBuilder::new();
    p.move_to(left + r, top);
    p.line_to(right - r, top);
    p.quad_to(right, top, right, top + r);
    p.line_to(right, bottom - r);
    p.quad_to(right, bottom, right - r, bottom);
    p.line_to(left + r, bottom);
    p.quad_to(left, bottom, left, bottom - r);
    p.line_to(left, top + r);
    p.quad_to(left, top, left + r, top);
    p.close();
    p.finish()
}

fn paint(s: &Settings, view: &View, scale: f32) -> Option<(Pixmap, Page)> {
    let mut map = Pixmap::new((WIDTH * scale) as u32, (height(view) * scale) as u32)?;
    let color = |rgb: u32| Color::from_rgba8((rgb >> 16) as u8, (rgb >> 8) as u8, rgb as u8, 255);
    let ink = |rgb: u32| { let mut p = Paint { anti_alias: true, ..Paint::default() }; p.set_color(color(rgb)); p };
    let at = Transform::from_scale(scale, scale);
    map.fill(color(BACK));
    let page = page(s, view);
    let mut fill = |area: [f32; 4], r: f32, rgb: u32| if let Some(path) = rounded(area, r) { map.fill_path(&path, &ink(rgb), FillRule::Winding, at, None) };
    page.panels.iter().for_each(|&area| fill(area, 14.0, PANEL));
    if let Some(area) = page.field {
        fill(area, 9.0, BACK);
    }
    for b in &page.buttons {
        let [l, t, r, bottom] = b.area;
        let (x, y) = ((l + r) / 2.0, (t + bottom) / 2.0);
        match b.action {
            Action::Page(i) => fill(b.area, 10.0, if i == view.page { RED } else { PANEL }),
            Action::Step(on) => fill(b.area, 10.0, if on { RED } else { QUIET }),
            Action::Change(Item::Call, _) => fill(b.area, 10.0, RED),
            Action::Add | Action::Promise => fill(b.area, 10.0, if view.typed.is_empty() { QUIET } else { RED }),
            Action::Change(Item::Day(day), _) => fill(b.area, 10.0, if s.days[day] { RED } else { QUIET }),
            Action::Change(Item::Wish(which), _) => fill(b.area, 10.0, match s.wish(which) {
                Some(Wish::Banned) => RED,
                Some(Wish::Until(_)) => LATER,
                Some(Wish::ForWork) => WORK,
                _ => QUIET,
            }),
            Action::Change(Item::Remove(_), _) => {
                // A cross out of small steps, because everything here stands upright
                for i in -4..=4 {
                    let d = i as f32;
                    fill([x + d - 1.0, y + d - 1.0, x + d + 1.0, y + d + 1.0], 0.5, SOFT);
                    fill([x + d - 1.0, y - d - 1.0, x + d + 1.0, y - d + 1.0], 0.5, SOFT);
                }
            }
            Action::Scroll(down) => {
                fill(b.area, 7.0, QUIET);
                for i in 0..5 {
                    let (wide, high) = (5.0 - i as f32, if down { i as f32 } else { -(i as f32) } + if down { -2.0 } else { 2.0 });
                    fill([x - wide, y + high - 0.7, x + wide, y + high + 0.7], 0.3, TEXT);
                }
            }
            Action::Startup | Action::Change(_, None) => {
                let on = if let Action::Change(item, _) = b.action { s.is_on(item) == Some(true) } else { view.startup };
                fill(b.area, 12.0, if on { RED } else { QUIET });
                let x = if on { r - 21.0 } else { l + 3.0 };
                fill([x, t + 3.0, x + 18.0, bottom - 3.0], 9.0, TEXT);
            }
            Action::Change(_, Some(up)) => {
                fill(b.area, 9.0, QUIET);
                fill([x - 6.0, y - 1.0, x + 6.0, y + 1.0], 0.5, TEXT);
                if up {
                    fill([x - 1.0, y - 6.0, x + 1.0, y + 6.0], 0.5, TEXT);
                }
            }
        }
    }
    if let Some(heart) = crate::draw::heart() {
        for &(x, y, full) in &page.hearts {
            let at = at.pre_translate(x, y).pre_scale(0.62, 0.62);
            if full {
                crate::draw::fill(&mut map, &heart, 0xff8aa3, RED, at);
            }
            crate::draw::stroke(&mut map, &heart, if full { RED } else { QUIET }, 2.0, at);
        }
    }
    if let Some((x, y)) = page.kiss {
        crate::letter::kiss(&mut map, at.pre_translate(x, y).pre_concat(Transform::from_rotate(-14.0)).pre_scale(0.72, 0.72));
    }
    if let Some(b) = page.buttons.get(view.focus) {
        let [l, t, r, bottom] = b.area;
        if let Some(path) = rounded([l - 3.0, t - 3.0, r + 3.0, bottom + 3.0], 12.0) {
            map.stroke_path(&path, &ink(TEXT), &Stroke { width: 1.5, ..Stroke::default() }, at, None);
        }
    }
    Some((map, page))
}

fn labels(page: &Page) -> Vec<Label<'_>> {
    page.texts.iter().map(|t| Label { text: &t.words, area: t.area, size: t.size, rgb: t.rgb, font: t.font, align: t.align, turn: 0.0 }).collect()
}

fn button_at(page: &Page, x: f32, y: f32) -> Option<usize> {
    page.buttons.iter().position(|b| (b.area[0] - 3.0..b.area[2] + 3.0).contains(&x) && (b.area[1] - 2.0..b.area[3] + 2.0).contains(&y))
}

/// What happens when a button is pressed. Gives the new settings if they have changed.
fn press(s: &Settings, view: &mut View, which: usize, up: Option<bool>) -> Option<Settings> {
    let action = page(s, view).buttons.get(which)?.action;
    view.focus = which;
    view.refused = None;
    let last = |own: usize| own.saturating_sub(ROWS);
    match action {
        Action::Page(page) => {
            (view.page, view.above, view.said) = (page, 0, "");
            None
        }
        Action::Promise => None, // see `act`
        Action::Startup => {
            view.startup = !view.startup;
            view.said = if view.startup { "I'll be there before your coffee." } else { "Then you'll have to call me yourself." };
            None
        }
        Action::Step(on) => {
            let step = view.setup.unwrap_or(0);
            let step = if on { step + 1 } else { step.saturating_sub(1) }.min(STEPS - 1);
            (view.setup, view.page, view.above, view.said) = (Some(step), step.saturating_sub(1).min(PAGES.len() - 1), 0, "");
            view.focus = page(s, view).buttons.len() - 1; // Enter goes on
            None
        }
        Action::Scroll(down) => {
            view.above = if down { view.above + 1 } else { view.above.saturating_sub(1) }.min(last(s.own.len()));
            None
        }
        Action::Add => match s.clone().add(&view.typed) {
            Ok(new) => {
                view.typed.clear();
                view.said = "Noted. That one won't tempt you again.";
                view.above = last(new.own.len()); // the new one is at the end
                Some(new)
            }
            Err(why) => {
                view.refused = Some(why);
                None
            }
        },
        Action::Change(item, more) => {
            let new = s.change(item, up.or(more).unwrap_or(true));
            view.above = view.above.min(last(new.own.len()));
            if new != *s {
                view.said = remark(item, s, &new);
            }
            Some(new).filter(|n| n != s)
        }
    }
}

/// Presses it for real: saves, and writes into the diary what has changed.
unsafe fn act(window: HWND, which: usize, up: Option<bool>) {
    let before = settings::get();
    let (new, setup, action, startup) = VIEW.with_borrow_mut(|view| {
        let setup = view.setup;
        let action = page(&before, view).buttons.get(which).map(|b| b.action);
        (press(&before, view, which, up), setup, action, view.startup)
    });
    if action == Some(Action::Step(true)) && setup == Some(STEPS - 1) {
        AGREED.set(true);
        DestroyWindow(window);
        return;
    }
    if action == Some(Action::Promise) {
        let what = VIEW.with_borrow(|v| v.typed.trim().to_string());
        if !what.is_empty() {
            DestroyWindow(window);
            crate::promise(&what);
        }
        return;
    }
    if action == Some(Action::Startup) && setup.is_none() {
        crate::keeper::start_with_windows(startup);
    }
    // During the setup nothing counts before the end.
    if let (Some(new), true) = (&new, setup.is_some()) {
        settings::try_out(new.clone());
    } else if let Some(new) = new {
        let (old, now) = (before.write(), new.write());
        let changed: Vec<&str> = now.lines().filter(|l| !old.lines().any(|o| o == *l)).collect();
        let gone: Vec<&str> = if changed.is_empty() { old.lines().filter(|l| !now.lines().any(|n| n == *l)).collect() } else { Vec::new() };
        journal::note(&if gone.is_empty() { format!("settings: {}", changed.join(", ")) } else { format!("settings: removed {}", gone.join(", ")) });
        settings::set(new);
    }
    InvalidateRect(window, null(), 0);
}

/// What is in the clipboard, if that is text.
unsafe fn pasted() -> String {
    const TEXT_FORMAT: u32 = 13; // CF_UNICODETEXT
    if OpenClipboard(null_mut()) == 0 {
        return String::new();
    }
    let data = GetClipboardData(TEXT_FORMAT);
    let text = GlobalLock(data) as *const u16;
    let out = if text.is_null() { String::new() } else { String::from_utf16_lossy(std::slice::from_raw_parts(text, (0..300).take_while(|&i| *text.add(i) != 0).count())) };
    if !text.is_null() {
        GlobalUnlock(data);
    }
    CloseClipboard();
    out
}

/// Shows the window, or brings it to the front if it is open already.
pub unsafe fn open() {
    show(View { startup: crate::keeper::starts_with_windows(), ..View::default() });
}

/// Asks for the one thing you want to finish today.
pub unsafe fn ask_promise() {
    if !WINDOW.get().is_null() {
        DestroyWindow(WINDOW.get());
    }
    show(View { asks: true, ..View::default() });
}

/// The first time: asks everything, one page after the other. Gives whether she starts with Windows, or None if you
/// closed the window. Then nothing has been changed.
pub fn ask(installs: bool) -> Option<bool> {
    unsafe {
        let mut view = View { setup: Some(0), installs, startup: true, ..View::default() };
        view.focus = page(&settings::get(), &view).buttons.len() - 1;
        show(view);
        let mut msg = std::mem::zeroed();
        while !WINDOW.get().is_null() && GetMessageW(&mut msg, null_mut(), 0, 0) > 0 {
            TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
    }
    let agreed = AGREED.get();
    if agreed {
        settings::set((*settings::get()).clone());
    }
    agreed.then(|| VIEW.with_borrow(|v| v.startup))
}

unsafe fn show(view: View) {
    let open = WINDOW.get();
    if !open.is_null() {
        ShowWindow(open, SW_RESTORE);
        SetForegroundWindow(open);
        return;
    }
    let instance = GetModuleHandleW(null());
    let class = WNDCLASSW { lpfnWndProc: Some(on_message), hInstance: instance, hIcon: LoadIconW(instance, crate::ICON), hCursor: LoadCursorW(null_mut(), IDC_ARROW), lpszClassName: w!("EyesOnMeSettings"), ..std::mem::zeroed() };
    RegisterClassW(&class); // does nothing the second time
    let style = WS_CAPTION | WS_SYSMENU | WS_MINIMIZEBOX;
    let (dpi, mut screen) = (GetDpiForSystem(), RECT::default());
    SystemParametersInfoW(SPI_GETWORKAREA, 0, &mut screen as *mut RECT as _, 0);
    let mut r = RECT { left: 0, top: 0, right: (WIDTH * dpi as f32 / 96.0) as i32, bottom: (height(&view) * dpi as f32 / 96.0) as i32 };
    AdjustWindowRectExForDpi(&mut r, style, 0, 0, dpi);
    let (w, h) = (r.right - r.left, r.bottom - r.top);
    let (x, y) = ((screen.left + screen.right - w) / 2, ((screen.top + screen.bottom - h) / 2).max(screen.top));
    let title = if view.setup.is_some() { w!("Eyes on Me") } else if view.asks { w!("One thing - Eyes on Me") } else { w!("Vexie wants to know - Eyes on Me") };
    VIEW.set(view);
    let window = CreateWindowExW(0, class.lpszClassName, title, style, x, y, w, h, null_mut(), null_mut(), instance, null());
    WINDOW.set(window);
    ShowWindow(window, SW_SHOW);
    SetForegroundWindow(window);
}

unsafe extern "system" fn on_message(window: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    // On a low screen Windows makes the window smaller than asked, so everything follows its real size.
    let scale = {
        let mut inside = RECT::default();
        GetClientRect(window, &mut inside);
        let wanted = VIEW.with(|v| v.try_borrow().map_or(660.0, |v| height(&v)));
        (inside.bottom as f32 / wanted).min(inside.right as f32 / WIDTH).max(0.3)
    };
    match msg {
        WM_PAINT => {
            let mut how = PAINTSTRUCT::default();
            let dc = BeginPaint(window, &mut how);
            if let Some((map, page)) = VIEW.with_borrow(|view| paint(&settings::get(), view, scale)) {
                crate::with_labels(&map, scale, &labels(&page), |from, _| {
                    SetWorldTransform(from, &XFORM { eM11: 1.0, eM12: 0.0, eM21: 0.0, eM22: 1.0, eDx: 0.0, eDy: 0.0 });
                    BitBlt(dc, 0, 0, map.width() as i32, map.height() as i32, from, 0, 0, SRCCOPY);
                });
            }
            EndPaint(window, &how);
        }
        WM_ERASEBKGND => return 1, // everything is painted at once, so it does not flicker
        WM_LBUTTONDOWN | WM_LBUTTONDBLCLK => {
            let (x, y) = ((lp & 0xffff) as i16 as f32 / scale, (lp >> 16 & 0xffff) as i16 as f32 / scale);
            if let Some(which) = button_at(&VIEW.with_borrow(|v| page(&settings::get(), v)), x, y) {
                act(window, which, None);
            }
        }
        WM_MOUSEWHEEL => {
            let own = settings::get().own.len();
            let down = ((wp >> 16) & 0xffff) as i16 <= 0;
            VIEW.with_borrow_mut(|v| v.above = if down { v.above + 1 } else { v.above.saturating_sub(1) }.min(own.saturating_sub(ROWS)));
            InvalidateRect(window, null(), 0);
        }
        // What you type goes into the field, wherever the keyboard is.
        WM_CHAR => {
            let typed = VIEW.with_borrow_mut(|v| {
                let before = v.typed.clone();
                match (if v.asks { 1 } else { v.page }, char::from_u32(wp as u32)) {
                    (1, Some('\u{8}')) => { v.typed.pop(); }
                    (1, Some('\u{16}')) => v.typed.extend(pasted().chars().filter(|c| !c.is_control())),
                    (1, Some(c)) if !c.is_control() && !(c == ' ' && before.is_empty()) => v.typed.push(c),
                    _ => {}
                }
                if v.typed.chars().count() > if v.asks { LONGEST_PROMISE } else { 300 } {
                    v.typed = before.clone();
                }
                if v.typed != before {
                    v.refused = None;
                }
                v.typed != before
            });
            if typed {
                InvalidateRect(window, null(), 0);
            }
        }
        WM_KEYDOWN => {
            let (now, typing, page) = VIEW.with_borrow(|v| (v.focus, !v.typed.is_empty(), page(&settings::get(), v)));
            let all = page.buttons.len();
            let go = |to: usize| VIEW.with_borrow_mut(|v| v.focus = to);
            let back = GetKeyState(VK_SHIFT as i32) < 0;
            match wp as u16 {
                VK_ESCAPE => {
                    DestroyWindow(window);
                    return 0;
                }
                VK_RETURN if typing => {
                    if let Some(add) = page.buttons.iter().position(|b| [Action::Add, Action::Promise].contains(&b.action)) {
                        act(window, add, None);
                    }
                }
                VK_SPACE if typing => {} // a part of the name
                VK_SPACE | VK_RETURN => act(window, now, None),
                VK_LEFT => act(window, now, Some(false)),
                VK_RIGHT => act(window, now, Some(true)),
                VK_TAB if back => go((now + all - 1) % all),
                VK_UP => go((now + all - 1) % all),
                VK_TAB | VK_DOWN => go((now + 1) % all),
                _ => return DefWindowProcW(window, msg, wp, lp),
            }
            InvalidateRect(window, null(), 0);
        }
        WM_DPICHANGED => {
            let r = &*(lp as *const RECT);
            SetWindowPos(window, null_mut(), r.left, r.top, r.right - r.left, r.bottom - r.top, SWP_NOZORDER | SWP_NOACTIVATE);
        }
        WM_DESTROY => WINDOW.set(null_mut()),
        _ => return DefWindowProcW(window, msg, wp, lp),
    }
    0
}

#[cfg(test)]
mod tests {
    use super::*;

    fn example() -> Settings {
        let mut s = Settings::default().change(Item::Day(5), true).change(Item::Day(6), true).change(Item::LongBreaks, true);
        (0..8).for_each(|_| s = s.change(Item::BreakEvery, true));
        for name in ["reddit.com", "steam.exe", "a-very-long-name-of-a-site.example.org", "9gag.net", "figma.com", "spotify.exe", "pinterest.com"] {
            s = s.add(name).unwrap();
        }
        (0..s.own.len() + GROUPS.len()).for_each(|i| (0..i % 4).for_each(|_| s = s.change(Item::Wish(i), true)));
        s
    }

    /// Saved to target/settings-0.png and so on, to look at.
    #[test]
    fn everything_fits_and_can_be_pressed() {
        let s = example();
        let views = [View::default(), View { page: 2, ..View::default() }, View { page: 1, above: 2, typed: "https://www.instagram.com/some/very/long/address/that/nobody/types".into(), refused: Some(Refused::Nonsense), focus: 9, ..View::default() }, View { page: 1, ..View::default() }, View { setup: Some(0), installs: true, ..View::default() }, View { setup: Some(2), page: 1, ..View::default() }, View { setup: Some(STEPS - 1), page: 2, installs: true, startup: true, ..View::default() }, View { asks: true, ..View::default() }, View { asks: true, typed: "Read chapter three and write a summary of it for Monday now".into(), ..View::default() }];
        for (n, view) in views.iter().enumerate() {
            for scale in [1.0, 1.5, 1.86, 2.5] {
                let (map, page) = paint(&s, view, scale).unwrap();
                let mut written = map.clone();
                let fits = unsafe {
                    crate::with_labels(&map, scale, &labels(&page), |_, out| {
                        written.data_mut().chunks_exact_mut(4).zip(out.chunks_exact(4)).for_each(|(to, from)| to.copy_from_slice(&[from[2], from[1], from[0], from[3]]));
                    })
                };
                assert!(fits, "a text is too long at {scale}");
                if scale == 1.5 {
                    written.save_png(format!("target/settings-{n}.png")).unwrap();
                }
            }
            let page = page(&s, view);
            for (i, b) in page.buttons.iter().enumerate() {
                let [l, t, r, bottom] = b.area;
                assert_eq!(button_at(&page, (l + r) / 2.0, (t + bottom) / 2.0), Some(i), "{b:?}");
                assert!(l >= 16.0 && r <= WIDTH - 16.0 && t > 0.0 && bottom < height(view), "{b:?}");
                // Every one of them changes something, one way or the other.
                let changes = [true, false].iter().any(|&up| {
                    let mut v = View { focus: i, ..view.clone() };
                    let before = (v.page, v.above, v.refused, v.typed.clone(), v.setup, v.startup);
                    press(&s, &mut v, i, Some(up)).is_some() || (v.page, v.above, v.refused, v.typed, v.setup, v.startup) != before
                });
                assert!(changes || b.action == Action::Promise || b.action == Action::Page(view.page) || b.action == Action::Scroll(false) && view.above == 0 || b.action == Action::Step(true) && view.setup == Some(STEPS - 1), "{b:?}");
            }
            assert_eq!(button_at(&page, 2.0, 2.0), None);
        }
        assert_eq!(page(&s, &View::default()).buttons.len(), 3 + 7 + 5 + 2 * 6);
    }

    #[test]
    fn typing_adds_and_the_cross_removes() {
        let mut view = View { page: 1, typed: "reddit.com".into(), ..View::default() };
        let find = |s: &Settings, v: &View, a: Action| page(s, v).buttons.iter().position(|b| b.action == a).unwrap();
        let empty = Settings::default();
        let s = press(&empty, &mut view, find(&empty, &View { page: 1, ..View::default() }, Action::Add), None).unwrap();
        assert_eq!((s.own.len(), view.typed.as_str()), (1, ""));
        view.typed = "firefox.exe".into();
        let add = find(&s, &view, Action::Add);
        assert_eq!(press(&s, &mut view, add, None), None);
        assert_eq!((view.refused, view.typed.as_str()), (Some(Refused::Needed), "firefox.exe"));
        let cross = find(&s, &view, Action::Change(Item::Remove(GROUPS.len()), None));
        assert_eq!(press(&s, &mut view, cross, None), Some(empty));
        // The list follows when it gets shorter.
        let mut s = example();
        view.above = 2;
        while !s.own.is_empty() {
            let cross = find(&s, &view, Action::Change(Item::Remove(GROUPS.len() + view.above), None));
            s = press(&s, &mut view, cross, None).unwrap();
            assert!(view.above + ROWS <= s.own.len().max(ROWS));
        }
    }

    /// She has something to say about every change, and it always fits into her line.
    #[test]
    fn every_remark_fits() {
        let mut said = std::collections::HashSet::new();
        let mut random = 5u32;
        let (mut s, mut view) = (example(), View::default());
        for _ in 0..6_000 {
            random = random.wrapping_mul(1_103_515_245).wrapping_add(12_345);
            let all = page(&s, &view).buttons.len();
            view.said = "";
            let which = (random >> 16) as usize % all;
            let action = page(&s, &view).buttons[which].action;
            if let Some(new) = press(&s, &mut view, which, Some(random >> 9 & 1 == 0)) {
                assert!(!view.said.is_empty(), "{action:?}");
                s = new;
            }
            if s.own.len() < 7 {
                s = s.clone().add(&format!("site{}.com", random >> 20)).unwrap_or(s);
            }
            said.insert(view.said);
        }
        assert!(said.len() > 40, "only {}", said.len());
        for words in said.into_iter().filter(|w| !w.is_empty()) {
            for scale in [1.0, 1.5, 2.0] {
                let map = Pixmap::new((WIDTH * scale) as u32, (700.0 * scale) as u32).unwrap();
                let label = Label { text: words, area: [24.0, 612.0, 410.0, 648.0], size: 13.5, rgb: TEXT, font: Font::Pen, align: Align::Left, turn: 0.0 };
                assert!(unsafe { crate::with_labels(&map, scale, &[label], |_, _| ()) }, "{words}");
            }
        }
    }

    /// Enter alone leads through the setup, and Back leads back.
    #[test]
    fn the_setup_goes_on_and_back() {
        let s = Settings::default();
        let mut view = View { setup: Some(0), ..View::default() };
        let mut pages = Vec::new();
        for _ in 0..STEPS - 1 {
            let next = page(&s, &view).buttons.iter().position(|b| b.action == Action::Step(true)).unwrap();
            press(&s, &mut view, next, None);
            assert_eq!(page(&s, &view).buttons[view.focus].action, Action::Step(true));
            pages.push(view.page);
        }
        assert_eq!((view.setup, pages), (Some(STEPS - 1), vec![0, 1, 2, 2]));
        for _ in 0..STEPS + 2 {
            if let Some(back) = page(&s, &view).buttons.iter().position(|b| b.action == Action::Step(false)) {
                press(&s, &mut view, back, None);
            }
        }
        assert_eq!(view.setup, Some(0));
    }
}
