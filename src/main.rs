#![windows_subsystem = "windows"]

mod apps;
mod body;
mod brain;
mod breaks;
#[cfg(test)]
mod chaos;
mod day;
mod draw;
mod exercise;
mod gpu;
mod install;
mod journal;
mod hours;
mod letter;
mod keeper;
mod media;
mod memory;
mod mood;
mod night;
#[cfg(test)]
mod rule_tests;
#[cfg(test)]
mod everyday_tests;
mod rules;
mod settings;
mod settings_window;
mod sites;
mod sprint;
mod textures;
mod video;
mod voice;
#[rustfmt::skip]
mod voice_clips;
mod vrm;

use apps::{Apps, Verdict};
use brain::Lessons;
use body::{Act, Body, Gesture, DANCES};
use breaks::{Breaks, Due};
use exercise::{Glow, Kind, Moment, Next, Session, Show, Side, You};
use day::{Day, Grade, Part};
use draw::{Align, Font, Label};
use gpu::Gpu;
use letter::{Letter, Step};
use keeper::{Leaving, Reply};
use memory::{Absence, Drift, Endurance, Presence, Stamina, Temptation, Temptations};
use mood::{Activity, Companion, Mood, GIFTS, TREATS};
use night::{Event, Night};
use rules::Rules;
use settings::Group;
use sprint::{Coach, Feed, News, Offences};
use video::{Page, Question, Scout, Seen};
use voice::Speech;
use std::sync::{atomic::{AtomicBool, Ordering::Relaxed}, mpsc, Arc, Mutex};
use std::time::Instant;
use std::{cell::RefCell, collections::HashMap, fs, io::{self, Write}, path::PathBuf, mem::{size_of, zeroed}, ptr::{null, null_mut}};
use tiny_skia::Pixmap;
use windows_sys::{
    core::w,
    Win32::{
        Foundation::*,
        Graphics::{Dwm::DwmFlush, Gdi::*},
        Security::*,
        System::{Diagnostics::ToolHelp::*, LibraryLoader::GetModuleHandleW, Registry::*, RemoteDesktop::{WTSRegisterSessionNotification, NOTIFY_FOR_THIS_SESSION}, SystemServices::GUID_CONSOLE_DISPLAY_STATE, Power::{RegisterPowerSettingNotification, POWERBROADCAST_SETTING, IsPwrHibernateAllowed, SetSuspendState}, Shutdown::{InitiateSystemShutdownExW, SHTDN_REASON_FLAG_PLANNED}, SystemInformation::{GetLocalTime, GetTickCount, GetTickCount64}, Threading::*},
        UI::{Accessibility::{SetWinEventHook, UnhookWinEvent, HWINEVENTHOOK}, HiDpi::*, Input::KeyboardAndMouse::*, Shell::*, WindowsAndMessaging::*},
    },
};

/// Her picture in the program file, see build.rs
pub const ICON: *const u16 = 1 as *const u16;
/// How often she moves. Everything that takes time uses the clock, because timers run late.
const TICK_MS: u32 = 30;
/// While she is hidden, only the rules need her.
const HIDDEN_MS: u32 = GUARD_MS as u32;
/// Nobody can see her: she only looks now and then whether you are back.
const UNSEEN_MS: u32 = 250;
const UNSEEN_LONG_MS: u64 = 60_000;
/// While she moves, a new picture comes with every picture of the screen, but not more often than this.
const SMOOTH_MS: f32 = 11.0;
/// Even standing still she is painted this often, for example because the bar at her feet grows.
const STILL_MS: u128 = 200;
/// How fast she gets up to speed and slows down, in metres per second, every second.
const PUSH: f32 = 1.7;
const ANGRY_PUSH: f32 = 3.5;
/// So much of her window must leave the screen until nothing of her is seen.
const OUT: f32 = 0.85;
/// About this long she stands still between two small gestures.
const GESTURE_PAUSE_MS: u64 = 25_000;
/// Holding Esc this long puts her letter away.
const PUT_AWAY_MS: u64 = 600;
/// Your mouse on her face makes her talk at most this often.
const TEASE_PAUSE_MS: u64 = 10 * 60_000;
/// She has just told you off, so for so long she only wags her finger.
const SCOLD_PAUSE_MS: u64 = 3 * 60_000;
/// Standing quietly in her corner she needs fewer pictures, and even fewer while you are away.
const AWAY_FRAME_MS: u64 = 100;
const SAVING_FRAME_MS: u64 = 60;
const BUBBLE_MS: u64 = 6_000;
/// Her size compared to normal text size, unless the screen is too small for her full height.
const SIZE: f32 = 1.35;
const JOY_MS: u64 = 10_000;
/// How long she pets your mouse, with the walk there.
const PET_MS: u64 = 9_000;
/// How far beside her the hand strokes, in metres.
const PET_REACH: f32 = 0.36;
/// How long she waits before trying the graphics card again, after it failed.
const GPU_RETRY_MS: u64 = 3_000;
/// Walking speed in metres per second.
const WALK: f32 = 0.8;
const ANGRY_WALK: f32 = 1.3;
static HER: &[u8] = include_bytes!("../model/companion.vrm");
/// Pause between scoldings while a banned page stays open.
const NAG_MS: u64 = 60_000;
const HIDE_MS: u64 = 60 * 60 * 1000;
const CALL_CHECK_MS: u64 = 2_000;

/// An answer can get lost when you change pages at that moment. Asking a site takes longer.
const ASK_AGAIN_MS: u64 = 1_000;
/// The address of a page that has just appeared is read this often.
const ASK_NEW_MS: u64 = 250;
/// If the browser does not tell the address at all, the title has to do.
const NO_ANSWER_MS: u64 = 4_000;
/// A title this likely to be about studying needs no second look.
const LEARNING: f32 = 0.6;
/// Seconds without touching anything during a video, after which she no longer believes that you are watching.
const LONGEST_VIDEO: u32 = 45 * 60;
/// How often she looks for something banned in front.
const GUARD_MS: u64 = 200;
/// After every change of a window she looks that often for so long.
const ALERT_MS: u64 = 3_000;
/// And how often in the other windows that you can see. Mostly Windows tells her earlier.
const GUARD_ALL_MS: u64 = 1_000;
/// How often she goes through the tabs that you do not see. With large pages that takes a quarter of a second, so it
/// waits while a new page appears.
const SWEEP_MS: u64 = 8_000;
const NEW_PAGE_MS: u64 = 1_500;
/// She waits this long for news about a hidden tab before she tries again.
const SWEEP_AGAIN_MS: u64 = 15_000;
/// One window is not told to close a tab more often than this.
const CLOSE_AGAIN_MS: u64 = 400;
/// So long she uses the keyboard after the button of a tab did not work.
const BY_KEYBOARD_MS: u64 = 3_000;
/// Pause after closing something, so that a slow browser is not told twice and loses another tab.
const CLOSE_PAUSE_MS: u64 = 1_500;
/// A program that is asked to close gets so much time for its own questions. Shorter than the time after which it would
/// count as another offence.
const GENTLE_PAUSE_MS: u64 = 6_000;
/// How long she stays angry after she had to close something.
const ANGER_MS: u64 = 6_000;
/// Hold Esc this long to end a break early, or to quit at once.
const ESCAPE_MS: u64 = 10_000;
const BREAK_COINS: u32 = 5;
/// How dark the screen gets during a break, out of 255.
const DARKNESS: u64 = 251;

const TRAY_MESSAGE: u32 = WM_APP + 1;
/// A window has changed, or the scout has found something out. She looks at once.
const LOOK_MESSAGE: u32 = WM_APP + 2;
/// Opens the settings.
const SETTINGS_MESSAGE: u32 = WM_APP + 3;
const PICK_MESSAGE: u32 = WM_APP + 4;
const MENU_QUIT: usize = 1;
const MENU_HIDE: usize = 2;
const MENU_SHOW: usize = 3;
const MENU_FOR_WORK: usize = 4;
const MENU_DISTRACTS: usize = 5;
const MENU_START: usize = 6;
const MENU_DIARY: usize = 7;
const MENU_LATER: usize = 8;
const MENU_REPORT: usize = 9;
const MENU_SETTINGS: usize = 10;
const MENU_FIVE: usize = 11;
const MENU_FREE: usize = 12;
const MENU_PROMISE: usize = 13;
const MENU_HOURS: usize = 14;
const MENU_DANCE: usize = 100;
const MENU_GIFT: usize = 200;
const MENU_TREAT: usize = 300;

/// What you have in front of you.
struct Front {
    window: HWND,
    path: String,
    title: String,
}

impl Front {
    /// File name of the program.
    fn exe(&self) -> &str {
        self.path.rsplit('\\').next().unwrap_or_default()
    }

    fn is_browser(&self) -> bool {
        mood::is_browser(self.exe())
    }

    fn is(&self, exe: &str) -> bool {
        self.exe().eq_ignore_ascii_case(exe)
    }
}

/// The page she is finding out about.
struct Asked {
    title: String,
    site: bool,
    first: u64,
    last: u64,
}

/// Puts her on the screen. Windows takes most of a picture's time for that, so another thread does it
/// while the next picture is being painted.
/// Starts a thread with a name, so that the checkup can say which one works how much.
pub fn named(name: &str, work: impl FnOnce() + Send + 'static) {
    if let Err(e) = std::thread::Builder::new().name(name.into()).spawn(work) {
        journal::note(&format!("the thread {name} could not be started: {e}"));
    }
}

/// What to show, where, how large, with which words, and whether the next one follows at once
type Picture = (Pixmap, (i32, i32), f32, Option<String>, bool);

/// So little that it does not count
fn no_picture() -> Pixmap {
    Pixmap::new(1, 1).expect("one point")
}

struct Screen {
    pictures: mpsc::SyncSender<Picture>,
    /// Pictures that were shown, to paint on them again.
    used: mpsc::Receiver<Pixmap>,
}

impl Screen {
    fn new(window: HWND) -> Screen {
        let ((pictures, to_show), (done, used)) = (mpsc::sync_channel::<Picture>(1), mpsc::channel());
        let window = window as isize;
        named("screen", move || {
            let mut sheet: Option<Sheet> = None;
            for (map, pos, scale, text, keep) in to_show {
                let size = (map.width(), map.height());
                // With words beside her it is a rare picture, and those take the long way.
                if text.is_none() && keep {
                    sheet = sheet.filter(|s| s.size == size).or_else(|| unsafe { Sheet::new(size) });
                    if let Some(sheet) = &mut sheet {
                        let part = journal::cost("filled", || filled(&map));
                        journal::cost("copy", || unsafe { sheet.take(&map, part) });
                        journal::cost("show", || unsafe { put_on_screen(window as HWND, sheet.dc, part, pos, (part[0], part[1])) });
                        let _ = done.send(map);
                        continue;
                    }
                }
                let words = text.as_ref().map(|text| Label { text, area: draw::TEXT_BOX, size: 14.0, rgb: 0x3a2a4d, font: Font::Bold, align: Align::Middle, turn: 0.0 });
                sheet = None;
                unsafe { show(window as HWND, &map, pos, scale, words.as_slice()) };
                if keep {
                    let _ = done.send(map);
                }
            }
        });
        Screen { pictures, used }
    }

    /// Takes the picture and leaves an empty one, or none at all if it need not `keep` them for the next.
    /// It never waits: Windows may be asking this thread something
    /// meanwhile, and then both would wait forever.
    /// False if it is still busy with the one before.
    fn show(&self, map: &mut Pixmap, pos: (i32, i32), scale: f32, text: Option<String>, keep: bool) -> bool {
        let (w, h) = (map.width(), map.height());
        let used = self.used.try_iter().find(|m| (m.width(), m.height()) == (w, h));
        let next = if keep { used.or_else(|| Pixmap::new(w, h)) } else { Some(no_picture()) };
        let Some(next) = next else { return false };
        if let Err(mpsc::TrySendError::Full(late) | mpsc::TrySendError::Disconnected(late)) = self.pictures.try_send((std::mem::replace(map, next), pos, scale, text, keep)) {
            *map = late.0;
            return false;
        }
        true
    }
}

/// Windows that have appeared, come to the front or changed their title since she looked last.
static CHANGED: Mutex<Vec<isize>> = Mutex::new(Vec::new());

/// Windows calls this for every change of a window, also while she is busy. So it only takes a note.
unsafe extern "system" fn on_change(_: HWINEVENTHOOK, event: u32, window: HWND, object: i32, child: i32, _: u32, _: u32) {
    journal::cost(if event == EVENT_OBJECT_NAMECHANGE { "event name" } else { "event" }, || note_change(window, object, child));
}

unsafe fn note_change(window: HWND, object: i32, child: i32) {
    if object != OBJID_WINDOW || child != 0 || window.is_null() || GetAncestor(window, GA_ROOT) != window {
        return;
    }
    let Ok(mut changed) = CHANGED.lock() else { return };
    if !changed.contains(&(window as isize)) {
        changed.push(window as isize);
    }
    if changed.len() == 1 {
        PostThreadMessageW(GetCurrentThreadId(), LOOK_MESSAGE, 0, 0);
    }
}

/// Firefox, or a browser that is made like Chrome. Other programs are made like Chrome as well.
unsafe fn is_browser_window(window: HWND) -> bool {
    let mut name = [0u16; 32];
    let len = GetClassNameW(window, name.as_mut_ptr(), name.len() as i32).max(0) as usize;
    ["MozillaWindowClass", "Chrome_WidgetWin_1"].contains(&String::from_utf16_lossy(&name[..len]).as_str())
}

unsafe fn program_of(window: HWND) -> u32 {
    let mut program = 0;
    GetWindowThreadProcessId(window, &mut program);
    program
}

/// It is somewhere on the screen, though maybe behind others.
unsafe fn is_open(window: HWND) -> bool {
    IsWindowVisible(window) != 0 && IsIconic(window) == 0
}

/// All browser windows, also those that are minimised.
unsafe fn browser_windows() -> Vec<HWND> {
    unsafe extern "system" fn each(window: HWND, list: LPARAM) -> i32 {
        if IsWindowVisible(window) != 0 && is_browser_window(window) {
            (*(list as *mut Vec<HWND>)).push(window);
        }
        1
    }
    let mut list: Vec<HWND> = Vec::new();
    EnumWindows(Some(each), &mut list as *mut _ as LPARAM);
    list
}

/// What is painted by hand around her: the bar at her feet, the bubble with its words, and hearts.
#[derive(Clone, PartialEq, Default)]
struct Extras {
    /// In small steps, and whether it is a sprint
    bar: Option<(u32, bool)>,
    bubble: Option<String>,
    /// The moment, because hearts always move
    hearts: Option<u64>,
    /// Where, if there is anything at all
    place: Option<((i32, i32), (u32, u32))>,
}

/// The PC is locked, so nobody sees her.
static LOCKED: AtomicBool = AtomicBool::new(false);
/// The screen itself is switched off, as Windows does after some minutes without you.
/// You have free time, so for now no rules count.
static FREE: AtomicBool = AtomicBool::new(false);
/// How long that is, and how often on a day. Whoever may take a pause need not send her away.
const FREE_MS: u64 = 15 * 60_000;
const FREE_SOON_MS: u64 = 60_000;
const FREE_TIMES: u32 = 2;

/// The screen itself is switched off, as Windows does after some minutes without you.
static DARK: AtomicBool = AtomicBool::new(false);

/// Nobody can see her, so there is nothing to paint.
fn is_unseen() -> bool {
    LOCKED.load(Relaxed) || DARK.load(Relaxed)
}

/// Paints the heart on the letter 30 times a second, until this is dropped.
struct Beating(Arc<AtomicBool>);

impl Drop for Beating {
    fn drop(&mut self) {
        self.0.store(true, Relaxed);
    }
}

impl Beating {
    fn start(letter: Arc<Letter>, window: HWND, place: RECT, scale: f32) -> Beating {
        let stop = Arc::new(AtomicBool::new(false));
        let (stopped, window) = (stop.clone(), window as isize);
        std::thread::spawn(move || {
            let began = Instant::now();
            let [left, top, right, bottom] = letter::MOVING;
            let Some(mut map) = Pixmap::new(((right - left) * scale) as u32, ((bottom - top) * scale) as u32) else { return };
            let pos = (place.left + (left * scale) as i32, place.top + (top * scale) as i32);
            while !stopped.load(Relaxed) {
                let step = Step::at(letter.row_count(), Part::Verdict, began.elapsed().as_millis() as u64);
                map.fill(tiny_skia::Color::TRANSPARENT);
                letter.paint_moving(&mut map, scale, step);
                unsafe { show(window as HWND, &map, pos, scale, &letter.moving_labels(step)) };
                std::thread::sleep(std::time::Duration::from_millis(25));
            }
        });
        Beating(stop)
    }
}

/// Her evening report, while she gives it.
struct Report {
    grade: Grade,
    /// What she has not said yet.
    speech: std::vec::IntoIter<(Part, &'static str)>,
    part: Part,
    next: u64,
    /// Set after the last sentence.
    ends: Option<u64>,
    letter: Arc<Letter>,
    /// Paints the beating heart, because two big pictures in one moment would make her jerk.
    beating: Option<Beating>,
    /// The empty paper, and who is painting it: that takes too long to do it between two pictures.
    paper: Option<Pixmap>,
    painter: Option<std::thread::JoinHandle<Option<Pixmap>>>,
    /// When she began with this part.
    since: u64,
    /// When she arrived and showed you the letter.
    shown: Option<u64>,
    /// When she began to say what she thinks of your day.
    verdict: Option<u64>,
    /// What is on the screen, so that it is only painted again after a change.
    painted: Option<(Step, RECT)>,
}

/// Something she had to judge by herself.
#[derive(Clone)]
struct Guessed {
    /// How it is called in your rules.
    rule: String,
    /// How it is called in her menu.
    name: String,
    /// What she knows about it, to learn from.
    words: String,
}

/// A break that is happening now.
struct Rest {
    session: Session,
    /// What she shows at the moment. None until the first tick.
    moment: Option<Moment>,
    started: u64,
    last: u64,
    escape_since: Option<u64>,
    /// What stands on her card, and what is already on the screen.
    orders: draw::Orders,
    shown: Option<draw::Orders>,
    /// How the light looks, and since when.
    glow: (Glow, u64),
    /// The arrow key that was down in the last tick.
    arrow: Option<Side>,
    /// The space bar or mouse button was down in the last tick.
    tapping: bool,
    next_keyboard: u64,
    /// The window you were using, to give it back afterwards.
    before: HWND,
}

struct App {
    /// Covers the screen during a break.
    curtain: HWND,
    breaks: Breaks,
    rest: Option<Rest>,
    /// A video is playing in front of you.
    watching_video: bool,
    /// How your day went, and the report about it.
    day: Day,
    report: Option<Report>,
    card: HWND,
    /// The heart and the stamp on the letter.
    heart: HWND,
    /// The card with her orders in a break.
    orders: HWND,
    /// Shows the light to follow during a break.
    light: HWND,
    /// Short breaks so far, so that they take turns.
    breaks_taken: usize,
    next_guard: u64,
    /// Until then something may still be going on in the windows, so she looks more often.
    alert_until: u64,
    /// Programs with windows like those of browsers, and what tells her about new titles there. None if it is no browser.
    followed: Vec<(u32, Option<HWINEVENTHOOK>)>,
    next_guard_all: u64,
    next_sweep: u64,
    /// Hidden tabs that are being closed, by window and name, and since when.
    swept: HashMap<(isize, String), u64>,
    /// When a window was told to close its tab, and whether that only works with the keyboard there.
    closing: HashMap<isize, u64>,
    by_keyboard: HashMap<isize, u64>,
    scout: Scout,
    /// Looks after the tabs you do not see. While Firefox loads a page that can take seconds, and the page in front must
    /// not wait for it.
    sweeper: Scout,
    /// The page in front, as she last saw it.
    seen: HashMap<isize, Seen>,
    asked: HashMap<isize, Asked>,
    offences: Offences,
    apps: Apps,
    rules: Rules,
    /// What she learned from your corrections.
    lessons: Lessons,
    /// The last thing she had to guess about, so that you can correct her.
    guessed: Option<Guessed>,
    leaving: Leaving,
    coach: Coach,
    feed: Feed,
    temptations: Temptations,
    drift: Drift,
    presence: Presence,
    /// When you usually slip, and the hour she has warned you about last.
    weak_hours: Vec<u16>,
    stamina: Stamina,
    absence: Absence,
    weak_hours_of: u32,
    warned: Option<u16>,
    night: Night,
    next_second: u64,
    /// How often Windows wakes her at the moment
    timer: u32,
    /// The last window in which you worked.
    last_work: HWND,
    escape_since: Option<u64>,
    anger_until: u64,
    scale: f32,
    map: Pixmap,
    body: Body,
    gpu: Option<Gpu>,
    next_gpu: u64,
    speech: Option<Speech>,
    /// Windows sound is at zero. Only then her words are written in a bubble.
    silent: bool,
    /// 0 when you see her to the waist, 1 at her full height.
    /// All of her is shown. In her corner it is only half.
    full: bool,
    /// She was not there, so she walks in instead of popping up.
    enters: bool,
    /// She is moving, so pictures must come evenly.
    screen: Screen,
    pos: (i32, i32),
    lively: bool,
    /// Her own clock. The one of Windows jumps by 16 ms, and so would she.
    clock: (Instant, u64),
    last_picture: Instant,
    seconds: f32,
    talked: u64,
    /// What the last picture showed besides her, where it was, and for how many pictures that has been so.
    painted_on: Option<(bool, bool, bool, (u32, u32), (i32, i32))>,
    same_place: u32,
    /// Her main window. It gets the messages, and shows what is painted by hand.
    window: HWND,
    stage: HWND,
    /// Where the stage is: left, top, width and height
    stage_area: (i32, i32, i32, i32),
    /// What was painted by hand last, and where
    extras: Option<Extras>,
    drawn_at: Instant,
    blush_drawn: f32,
    locked_since: Option<u64>,
    /// Since when you hold Esc to put the letter away.
    put_away_since: Option<u64>,
    /// Every picture, to measure how smoothly she moves: when, checks and painting in ms, place, whether all of her is shown.
    #[cfg(debug_assertions)]
    pace: Vec<(f32, f32, f32, f32, bool, f32)>,
    gesture: Option<(Gesture, u64)>,
    next_gesture: u64,
    /// How far she has walked from the right corner, in pixels.
    walked: f32,
    /// Pixels per second, to the left.
    speed: f32,
    look: (f32, f32),
    last_tick: u64,
    mouse: (i32, i32),
    lively_until: u64,
    companion: Companion,
    mood: Mood,
    /// Milliseconds since Windows started, read once per tick.
    now: u64,
    next_watch: u64,
    next_call_check: u64,
    quiet_at: u64,
    said_count: usize,
    /// The mood she last spoke about.
    spoken_mood: Mood,
    text: String,
    taskbar_created: u32,
    joy_until: u64,
    pet_until: u64,
    /// Since when your mouse has been resting on her face.
    touched: Option<u64>,
    next_tease: u64,
    /// When she may speak again without a need, and when she may tell you off again.
    next_chat: u64,
    hours: hours::Hours,
    /// When your free time ends, and whether she has said that it ends soon.
    free_until: u64,
    free_ends: bool,
    next_scolding: u64,
    hidden_until: u64,
    /// Your work is over, so she leaves, unless you want to see her anyway.
    off_duty: bool,
    show_off_duty: bool,
    in_call: bool,
    /// You asked to see her during this call anyway.
    show_in_call: bool,
    visible: bool,
}

thread_local! {
    static APP: RefCell<Option<App>> = const { RefCell::new(None) };
}

fn main() {
    // The reason of a crash goes into the diary, because there is no window to show it.
    std::panic::set_hook(Box::new(|info| journal::note(&format!("crashed: {info}"))));
    let asked = |word: &str| std::env::args().any(|a| a == word);
    if asked("--uninstall") {
        return install::uninstall();
    }
    #[cfg(debug_assertions)]
    if asked("--uninstall-now") {
        std::process::exit(!install::uninstall_now() as i32);
    }
    let installs = install::is_setup();
    // The first time she asks how you want her. Test builds only do that when they are told to.
    if installs || !cfg!(debug_assertions) && !asked(keeper::HER) && !settings::exist() {
        unsafe { SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2) };
        settings::load();
        let Some(with_windows) = settings_window::ask(installs) else { return };
        if installs {
            if let Err(e) = install::install(with_windows) {
                journal::note(&format!("the setup failed: {e}"));
                let text: Vec<u16> = format!("I could not move in: {e}\n\nClose what may be using my folder, and try again.").encode_utf16().chain([0]).collect();
                unsafe { MessageBoxW(null_mut(), text.as_ptr(), w!("Eyes on Me"), MB_OK | MB_ICONWARNING) };
            }
            return;
        }
        keeper::start_with_windows(with_windows);
    }
    // A test build has a keeper only when it is asked for.
    if asked(keeper::HER) || cfg!(debug_assertions) && !asked("--keep") {
        run();
        return;
    }
    unsafe {
        CreateMutexW(null(), 0, w!("Local\\eyes-on-me-keeper"));
        if GetLastError() == ERROR_ALREADY_EXISTS {
            return;
        }
    }
    if !cfg!(debug_assertions) {
        keeper::set_up_start();
    }
    keeper::keep();
}

fn run() {
    unsafe {
        // A test build may run beside the real one.
        CreateMutexW(null(), 0, if cfg!(debug_assertions) { w!("Local\\eyes-on-me-test") } else { w!("Local\\eyes-on-me") });
        if GetLastError() == ERROR_ALREADY_EXISTS {
            return;
        }
        SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
        let instance = GetModuleHandleW(null());
        let class = WNDCLASSW { lpfnWndProc: Some(on_message), hInstance: instance, lpszClassName: w!("EyesOnMe"), ..zeroed() };
        RegisterClassW(&class);
        let curtain_class = WNDCLASSW { lpfnWndProc: Some(on_curtain_message), lpszClassName: w!("EyesOnMeCurtain"), hbrBackground: CreateSolidBrush(0x00301c22), ..class };
        RegisterClassW(&curtain_class);
        let curtain = CreateWindowExW(WS_EX_LAYERED | WS_EX_TOPMOST | WS_EX_TOOLWINDOW, curtain_class.lpszClassName, w!("Eye break"), WS_POPUP, 0, 0, 0, 0, null_mut(), null_mut(), instance, null());
        assert!(!curtain.is_null(), "could not create the break window");
        // The curtain owns her window, so she always stands in front of it. Clicks pass through her, and she never takes the keyboard focus.
        let style = WS_EX_LAYERED | WS_EX_TRANSPARENT | WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE;
        let hwnd = CreateWindowExW(style, class.lpszClassName, w!("Eyes on Me"), WS_POPUP, 0, 0, 0, 0, curtain, null_mut(), instance, null());
        assert!(!hwnd.is_null(), "could not create the window");
        // It has a class of its own, so that it never answers messages meant for her.
        let light_class = WNDCLASSW { lpfnWndProc: Some(DefWindowProcW), lpszClassName: w!("EyesOnMeLight"), ..class };
        RegisterClassW(&light_class);
        let light = CreateWindowExW(style, light_class.lpszClassName, w!("Light"), WS_POPUP, 0, 0, 0, 0, curtain, null_mut(), instance, null());
        assert!(!light.is_null(), "could not create the light");
        let card = CreateWindowExW(style, light_class.lpszClassName, w!("Report"), WS_POPUP, 0, 0, 0, 0, curtain, null_mut(), instance, null());
        assert!(!card.is_null(), "could not create the report card");
        let heart = CreateWindowExW(style, light_class.lpszClassName, w!("Heart"), WS_POPUP, 0, 0, 0, 0, curtain, null_mut(), instance, null());
        assert!(!heart.is_null(), "could not create the heart");
        let orders = CreateWindowExW(style, light_class.lpszClassName, w!("Orders"), WS_POPUP, 0, 0, 0, 0, curtain, null_mut(), instance, null());
        assert!(!orders.is_null(), "could not create the card with her orders");

        let scale = fitting_scale(&work_area());
        let _ = fs::create_dir_all(journal::folder());
        settings::load();
        let companion = load();
        let body = vrm::load(HER).and_then(Body::new).expect("the model is built in and tested");
        // You see her, but screen shares, recordings and screenshots do not. Debug builds stay
        // capturable, so the drawing can be checked with a screenshot.
        // She herself stands on a stage of her own, as wide as the screen. Windows fills it right from the graphics card, and
        // clicks go through it. What is painted by hand stays in the window above.
        let stage = CreateWindowExW(style | WS_EX_NOREDIRECTIONBITMAP, light_class.lpszClassName, w!("Stage"), WS_POPUP, 0, 0, 0, 0, curtain, null_mut(), instance, null());
        assert!(!stage.is_null(), "could not create the stage");
        SetLayeredWindowAttributes(stage, 0, 255, LWA_ALPHA);
        let private = cfg!(debug_assertions) || [hwnd, stage, curtain, light, card, heart, orders].iter().all(|&w| SetWindowDisplayAffinity(w, WDA_EXCLUDEFROMCAPTURE) != 0);
        let now = GetTickCount64();
        #[cfg(debug_assertions)]
        let breaks = std::env::var("TEST_BREAK").ok().and_then(|n| n.parse().ok()).map_or_else(Breaks::default, Breaks::due);
        #[cfg(not(debug_assertions))]
        let breaks = Breaks::default();
        let rules = Rules::load(&rules_path());
        let hello = if !private { mood::NOT_PRIVATE } else if companion.worked == 0 { mood::INTRODUCTION } else if had_a_hard_day() { mood::SMALL_DAY } else { mood::HELLO };
        let thread = GetCurrentThreadId();
        let wake = move || {
            PostThreadMessageW(thread, LOOK_MESSAGE, 0, 0);
        };
        let app = App {
            curtain,
            breaks,
            rest: None,
            watching_video: false,
            day: fs::read_to_string(day_path()).ok().and_then(|t| Day::read(&t)).unwrap_or_default(),
            report: None,
            card,
            heart,
            orders,
            light,
            // Which exercises come first can be chosen for a test.
            breaks_taken: if cfg!(debug_assertions) { std::env::var("TEST_TURN").ok().and_then(|n| n.parse().ok()).unwrap_or(0) } else { 0 },
            next_guard: 0,
            alert_until: 0,
            followed: Vec::new(),
            next_guard_all: 0,
            next_sweep: 0,
            swept: HashMap::new(),
            closing: HashMap::new(),
            by_keyboard: HashMap::new(),
            scout: Scout::start(wake),
            sweeper: Scout::start(wake),
            seen: HashMap::new(),
            asked: HashMap::new(),
            offences: Offences::default(),
            apps: Apps::default(),
            lessons: rules.lessons(),
            rules,
            guessed: None,
            leaving: Leaving::default(),
            coach: Coach::default(),
            feed: Feed::default(),
            temptations: Temptations::default(),
            drift: Drift::default(),
            presence: Presence::default(),
            weak_hours: Vec::new(),
            stamina: Stamina::read(&fs::read_to_string(stamina_path()).unwrap_or_default()),
            absence: Absence::default(),
            weak_hours_of: 0,
            warned: None,
            night: Night::default(),
            next_second: 0,
            timer: TICK_MS,
            last_work: null_mut(),
            escape_since: None,
            anger_until: 0,
            scale,
            map: no_picture(),
            body,
            gpu: None,
            next_gpu: 0,
            speech: None,
            silent: false,
            companion,
            full: false,
            enters: true,
            screen: Screen::new(hwnd),
            window: hwnd,
            stage,
            stage_area: (0, 0, 0, 0),
            extras: None,
            pos: (0, 0),
            lively: false,
            clock: (Instant::now(), now),
            last_picture: Instant::now(),
            seconds: 0.0,
            talked: 0,
            painted_on: None,
            same_place: 0,
            drawn_at: Instant::now(),
            blush_drawn: 0.0,
            locked_since: None,
            put_away_since: None,
            #[cfg(debug_assertions)]
            pace: Vec::new(),
            gesture: None,
            next_gesture: now + GESTURE_PAUSE_MS,
            walked: 0.0,
            speed: 0.0,
            look: (0.0, 0.0),
            last_tick: now,
            mouse: (0, 0),
            lively_until: 0,
            mood: Mood::Happy,
            now,
            next_watch: now + 1000,
            next_call_check: now,
            quiet_at: now + BUBBLE_MS,
            said_count: 0,
            spoken_mood: Mood::Happy,
            text: hello.to_string(),
            taskbar_created: RegisterWindowMessageW(w!("TaskbarCreated")),
            joy_until: 0,
            pet_until: 0,
            touched: None,
            next_tease: 0,
            next_chat: now + settings::get().talk as u64 * 60_000,
            next_scolding: 0,
            hours: hours::Hours::default(),
            free_until: 0,
            free_ends: false,
            hidden_until: 0,
            off_duty: false,
            // Whoever meets her for the first time should see her, at whatever hour.
            show_off_duty: hello == mood::INTRODUCTION,
            in_call: false,
            show_in_call: false,
            visible: true,
        };
        let mut app = app;
        app.off_duty = app.is_off_duty();
        if app.off_duty && !app.show_off_duty {
            app.quiet_at = now;
        } else if ![mood::HELLO, mood::SMALL_DAY].contains(&hello) || settings::get().talk > 0 {
            app.say(hello);
        }
        body::forget_tiny_numbers();
        APP.set(Some(app));
        tray(hwnd, NIM_ADD);
        WTSRegisterSessionNotification(hwnd, NOTIFY_FOR_THIS_SESSION);
        RegisterPowerSettingNotification(hwnd, &GUID_CONSOLE_DISPLAY_STATE, DEVICE_NOTIFY_WINDOW_HANDLE);
        ShowWindow(hwnd, SW_SHOWNOACTIVATE);
        // Changes of titles come only from browsers, see `follow`: other programs send dozens of them every second.
        for event in [EVENT_SYSTEM_FOREGROUND, EVENT_OBJECT_SHOW] {
            SetWinEventHook(event, event, null_mut(), Some(on_change), 0, 0, WINEVENT_OUTOFCONTEXT | WINEVENT_SKIPOWNPROCESS);
        }
        SetTimer(hwnd, 1, TICK_MS, None);

        let mut msg = zeroed();
        'running: loop {
            if APP.with_borrow(|app| app.as_ref().is_some_and(|a| a.lively)) {
                while PeekMessageW(&mut msg, null_mut(), 0, 0, PM_REMOVE) != 0 {
                    if msg.message == WM_QUIT {
                        break 'running;
                    }
                    dispatch(&msg);
                }
                // Wait for the screen. If it is off, there is nothing to wait for.
                let asked = Instant::now();
                if DwmFlush() != 0 || asked.elapsed().as_millis() == 0 {
                    std::thread::sleep(std::time::Duration::from_millis(2));
                }
                with_her(|app| {
                    if app.last_picture.elapsed().as_secs_f32() * 1000.0 >= SMOOTH_MS {
                        journal::cost("tick", || app.tick(hwnd));
                    }
                });
            } else if GetMessageW(&mut msg, null_mut(), 0, 0) > 0 {
                dispatch(&msg);
            } else {
                break;
            }
        }
        // Let go of the graphics card while its helper threads still run, or the program never ends.
        APP.set(None);
    }
}

/// What a tab is that you do not see. Only what is certain counts: your own rules, sites that are known, and videos.
fn judge_hidden(page: &Page, title: &str, rules: &Rules, lessons: &Lessons) -> Activity {
    let allowed = |yes: bool| if yes { Activity::Work } else { Activity::Fun };
    match page {
        Page::Video(v) => judge_video(page, title, rules.get(&rules::channel(&v.channel)), lessons),
        Page::Site(site, _) => match mood::known_site(site) {
            Some(Activity::YouTube) => Activity::Work, // the start page only matters while you scroll there
            Some(known) => known,
            None if sites::is_institution(site) => Activity::Work,
            None => allowed(rules.get(&rules::site(site)).unwrap_or(sites::known_fun(site).is_none())),
        },
        _ => Activity::Work,
    }
}

/// `said` is what you told her about its channel. Without that, songs count as music, the rest depends on the video.
fn judge_video(page: &Page, title: &str, said: Option<bool>, lessons: &Lessons) -> Activity {
    let group = if video::is_song(page) { Group::Music } else { Group::YouTube };
    for_fun(group, said.unwrap_or_else(|| video::may_stay(page, title, lessons)))
}

/// Entertainment, unless it is for studying. What that means for this group is up to you.
fn for_fun(group: Group, studying: bool) -> Activity {
    if studying { Activity::Work } else { settings::get().group(group, Activity::Fun) }
}

/// Lets her do something, unless she is in the middle of something else. While a call into Windows waits, for example for
/// opening a file, Windows may hand over a message in between. That one has to be skipped, or she would crash.
fn with_her(then: impl FnOnce(&mut App)) {
    APP.with(|app| {
        if let Some(app) = app.try_borrow_mut().ok().as_mut().and_then(|a| a.as_mut()) {
            then(app);
        }
    });
}

fn same_guid(a: &windows_sys::core::GUID, b: &windows_sys::core::GUID) -> bool {
    (a.data1, a.data2, a.data3, a.data4) == (b.data1, b.data2, b.data3, b.data4)
}

/// Hands a message to its window, or lets her look at what has changed.
unsafe fn dispatch(msg: &MSG) {
    if msg.hwnd.is_null() && msg.message == LOOK_MESSAGE {
        with_her(|app| journal::cost("look around", || app.look_around()));
    } else {
        TranslateMessage(msg); // for what you type into the settings
        DispatchMessageW(msg);
    }
}

unsafe extern "system" fn on_message(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    match msg {
        WM_TIMER => with_her(|app| {
            // While she moves, the main loop does this. A menu stops that loop, but not this timer.
            if !app.lively || app.last_picture.elapsed().as_millis() > 40 {
                journal::cost("tick", || app.tick(hwnd));
            }
        }),
        SETTINGS_MESSAGE => settings_window::open(),
        // The checkup presses everything in the menu this way.
        PICK_MESSAGE if cfg!(debug_assertions) => pick(hwnd, wp),
        TRAY_MESSAGE if matches!(lp as u32, WM_LBUTTONUP | WM_RBUTTONUP) => tray_menu(hwnd),
        // The screen goes off, on, or only gets darker.
        WM_POWERBROADCAST if wp as u32 == PBT_POWERSETTINGCHANGE && lp != 0 => {
            let news = &*(lp as *const POWERBROADCAST_SETTING);
            if same_guid(&news.PowerSetting, &GUID_CONSOLE_DISPLAY_STATE) {
                DARK.store(news.Data[0] == 0, Relaxed);
                journal::trace(|| format!("the screen is {}", ["off", "on", "dimmed"][news.Data[0].min(2) as usize]));
            }
        }
        // Locked or unlocked. This can arrive while she is busy, so it is only noted here.
        WM_WTSSESSION_CHANGE if [WTS_SESSION_LOCK, WTS_SESSION_UNLOCK].contains(&(wp as u32)) => LOCKED.store(wp as u32 == WTS_SESSION_LOCK, Relaxed),
        // Windows is shutting down or you are signing out
        WM_ENDSESSION if wp != 0 => {
            save();
            // Windows would end her anyway. This way the keeper knows that it is not a crash.
            TerminateProcess(GetCurrentProcess(), 0);
        }
        WM_DESTROY => {
            voice::silence();
            save();
            tray(hwnd, NIM_DELETE);
            PostQuitMessage(0);
        }
        // Explorer restarted, so the tray icon is gone. Without it there is no way to quit.
        _ if msg >= 0xC000 && APP.with(|a| a.try_borrow().is_ok_and(|a| a.as_ref().is_some_and(|a| a.taskbar_created == msg))) => tray(hwnd, NIM_ADD),
        _ => return DefWindowProcW(hwnd, msg, wp, lp),
    }
    0
}

/// The dark screen behind her during a break.
unsafe extern "system" fn on_curtain_message(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    match msg {
        WM_CLOSE => 0, // Alt+F4 does not end a break
        WM_PAINT => {
            let mut paint: PAINTSTRUCT = zeroed();
            let dc = BeginPaint(hwnd, &mut paint);
            let mut window: RECT = zeroed();
            GetWindowRect(hwnd, &mut window);
            let mut area = work_area();
            OffsetRect(&mut area, -window.left, -window.top);
            let size = GetDpiForSystem() as i32 / 6;
            area.top += size;
            area.left += size;
            let font = CreateFontW(-size, 0, 0, 0, FW_NORMAL as i32, 0, 0, 0, DEFAULT_CHARSET as _, 0, 0, CLEARTYPE_QUALITY as _, 0, w!("Segoe UI"));
            let old = SelectObject(dc, font);
            SetBkMode(dc, TRANSPARENT as _);
            SetTextColor(dc, 0x00b8a8b0);
            DrawTextW(dc, w!("Emergency? Hold Esc for 10 seconds."), -1, &mut area, DT_LEFT | DT_TOP | DT_SINGLELINE);
            SelectObject(dc, old);
            DeleteObject(font);
            EndPaint(hwnd, &paint);
            0
        }
        _ => DefWindowProcW(hwnd, msg, wp, lp),
    }
}

/// Writes a text and returns its height. An empty one must never reach Windows: its address points nowhere,
/// and Windows reads it anyway.
unsafe fn write(dc: HDC, text: &str, area: &mut RECT, how: u32) -> i32 {
    if text.is_empty() {
        return 0;
    }
    let wide: Vec<u16> = text.encode_utf16().collect();
    DrawTextW(dc, wide.as_ptr(), wide.len() as i32, area, how)
}

fn save_path() -> PathBuf {
    journal::file("save")
}

/// One line for every day that is over.
fn history_path() -> PathBuf {
    journal::file("history")
}

/// The last day with her had less than an hour of work.
fn had_a_hard_day() -> bool {
    fs::read_to_string(history_path()).ok().and_then(|days| days.lines().rev().find_map(Day::read)).is_some_and(|d| d.worked < 3_600)
}

fn stamina_path() -> PathBuf {
    journal::file("stamina")
}

/// How long she makes you think before you may quit.
fn think_ms() -> u64 {
    settings::get().think as u64 * 60_000
}

fn break_plan() -> breaks::Plan {
    let s = settings::get();
    breaks::Plan { eyes: s.eye_breaks, long: s.long_breaks, every: s.break_every as u32 * 60 }
}

fn day_path() -> PathBuf {
    journal::file("day")
}

/// The one thing for today: the day, 1 if it is done, and what it is
fn promise_path() -> PathBuf {
    journal::file("promise")
}

fn read_promise(text: &str, today: u32) -> Option<(String, bool)> {
    let (date, rest) = text.trim().split_once(' ')?;
    let (done, what) = rest.split_once(' ')?;
    (date.parse() == Ok(today)).then(|| (what.to_string(), done == "1"))
}

/// Called by the window that asks for it.
pub fn promise(what: &str) {
    with_her(|app| {
        app.promise(what.to_string(), false);
        app.say(mood::PROMISED);
    });
}

fn hours_path() -> PathBuf {
    journal::file("time")
}

fn rules_path() -> PathBuf {
    journal::file("rules")
}

fn load() -> Companion {
    let path = save_path();
    let Ok(text) = fs::read_to_string(&path) else { return Companion::default() };
    Companion::load(&text, DANCES.len()).unwrap_or_else(|| {
        // Keep the damaged file so coins can be recovered by hand.
        let _ = fs::rename(&path, path.with_extension("damaged.txt"));
        journal::note("the save was damaged and has been set aside");
        Companion::default()
    })
}

fn save() {
    // Windows may ask for this in the middle of a tick. The last save is then at most a minute old.
    APP.with(|app| {
        if let Some(app) = app.try_borrow().ok().as_ref().and_then(|a| a.as_ref()) {
            // If this fails, the next minute tries again.
            let _ = write_save(&app.companion);
            let _ = fs::write(day_path(), app.day.write());
            #[cfg(debug_assertions)]
            if !app.pace.is_empty() {
                let rows: String = app.pace.iter().map(|p| format!("{:.2},{:.2},{:.2},{:.2},{},{:.2}\n", p.0, p.1, p.2, p.3, p.4 as u8, p.5)).collect();
                let _ = fs::write(journal::file("pace"), rows);
            }
        }
    });
}

/// Writes a new file and swaps it in, so a crash halfway cannot lose your coins.
fn write_save(companion: &Companion) -> io::Result<()> {
    let path = save_path();
    let new = path.with_extension("new");
    fs::write(&new, companion.save())?;
    fs::rename(new, path)
}

/// Turns a picture into an icon for Windows. Null if that fails.
unsafe fn to_icon(map: &Pixmap) -> HICON {
    let mut icon = null_mut();
    with_labels(map, 1.0, &[], |_, pixels| {
        let (w, h) = (map.width() as i32, map.height() as i32);
        let color = CreateBitmap(w, h, 1, 32, pixels.as_ptr() as _);
        // Where the picture is transparent is said by the picture itself, but Windows wants a mask as well.
        let mask = CreateBitmap(w, h, 1, 1, vec![0u8; ((w as usize + 15) / 16 * 2) * h as usize].as_ptr() as _);
        icon = CreateIconIndirect(&ICONINFO { fIcon: 1, xHotspot: 0, yHotspot: 0, hbmMask: mask, hbmColor: color });
        DeleteObject(color);
        DeleteObject(mask);
    });
    icon
}

unsafe fn tray(hwnd: HWND, action: NOTIFY_ICON_MESSAGE) {
    let mut icon: NOTIFYICONDATAW = zeroed();
    icon.cbSize = size_of::<NOTIFYICONDATAW>() as u32;
    icon.hWnd = hwnd;
    icon.uID = 1;
    icon.uFlags = NIF_ICON | NIF_MESSAGE | NIF_TIP;
    icon.uCallbackMessage = TRAY_MESSAGE;
    let own = draw::icon(GetSystemMetrics(SM_CXSMICON).max(16) as u32).map_or(null_mut(), |map| to_icon(&map));
    icon.hIcon = if own.is_null() { LoadIconW(null_mut(), IDI_APPLICATION) } else { own };
    for (to, from) in icon.szTip.iter_mut().zip("Vexie - Eyes on Me".encode_utf16()) {
        *to = from;
    }
    Shell_NotifyIconW(action, &icon);
    if !own.is_null() {
        DestroyIcon(own); // the taskbar has its own copy
    }
}

unsafe fn tray_menu(hwnd: HWND) {
    let mut now = None;
    with_her(|a| now = Some((a.companion.clone(), a.visible, a.guessed.clone(), a.leaving.waiting(a.now, think_ms()), a.night.may_ask(), (a.day.promise.clone(), a.day.free, a.coach.progress().is_some(), a.free_until.saturating_sub(a.now)))));
    let Some((her, visible, guessed, waiting, may_ask, (promise, free, together, free_left))) = now else { return };
    let add = |menu, flags, id, text: String| {
        let wide: Vec<u16> = text.encode_utf16().chain([0]).collect();
        AppendMenuW(menu, flags, id, wide.as_ptr());
    };
    let menu = CreatePopupMenu();
    let minutes = her.worked / 60;
    let coins = if mood::COINS { format!("{} coins, ", her.coins) } else { String::new() };
    add(menu, MF_GRAYED, 0, format!("{}: {coins}{}h {}m worked", her.rank(), minutes / 60, minutes % 60));
    AppendMenuW(menu, MF_SEPARATOR, 0, null());
    match promise {
        Some((what, done)) => add(menu, if done { MF_CHECKED } else { MF_STRING }, MENU_PROMISE, format!("Today: {}", what.replace('&', "&&"))),
        None => add(menu, MF_STRING, MENU_PROMISE, "My one thing for today...".into()),
    }
    if FREE.load(Relaxed) {
        add(menu, MF_STRING, MENU_FREE, format!("Back to work ({} min left)", free_left.div_ceil(60_000)));
    } else if mood::is_working_hour(this_hour()) {
        if !together {
            AppendMenuW(menu, MF_STRING, MENU_FIVE, w!("Only 5 minutes, with you"));
        }
        let left = FREE_TIMES.saturating_sub(free);
        add(menu, if left > 0 { MF_STRING } else { MF_GRAYED }, MENU_FREE, format!("15 free minutes ({left} left today)"));
    }
    AppendMenuW(menu, MF_SEPARATOR, 0, null());
    for (i, (name, price)) in DANCES.iter().enumerate() {
        let id = MENU_DANCE + i;
        if her.owns(i) {
            add(menu, if her.dance == i { MF_CHECKED } else { MF_STRING }, id, format!("Dance: {name}"));
        } else {
            let flags = if her.coins >= *price { MF_STRING } else { MF_GRAYED };
            add(menu, flags, id, format!("Buy dance: {name} ({price} coins)"));
        }
    }
    let shop = [("Give her", MENU_GIFT, &GIFTS), ("Treat yourself to", MENU_TREAT, &TREATS)];
    for (title, first, rewards) in shop.into_iter().filter(|_| mood::COINS) {
        AppendMenuW(menu, MF_SEPARATOR, 0, null());
        for (i, reward) in rewards.iter().enumerate() {
            let flags = if her.coins >= reward.price { MF_STRING } else { MF_GRAYED };
            add(menu, flags, first + i, format!("{title} {} ({} coins)", reward.name, reward.price));
        }
    }
    if let Some(Guessed { name, .. }) = guessed {
        // A single & would underline the next letter.
        let name: String = name.replace('&', "&&").chars().take(50).collect();
        AppendMenuW(menu, MF_SEPARATOR, 0, null());
        add(menu, MF_STRING, MENU_FOR_WORK, format!("\u{201c}{name}\u{201d} is for work"));
        add(menu, MF_STRING, MENU_DISTRACTS, format!("\u{201c}{name}\u{201d} distracts me"));
    }
    AppendMenuW(menu, MF_SEPARATOR, 0, null());
    if visible {
        AppendMenuW(menu, MF_STRING, MENU_HIDE, w!("Hide Vexie for 1 hour"));
    } else {
        AppendMenuW(menu, MF_STRING, MENU_SHOW, w!("Show Vexie now"));
    }
    if may_ask {
        AppendMenuW(menu, MF_STRING, MENU_LATER, w!("15 more minutes, please"));
    }
    AppendMenuW(menu, MF_STRING, MENU_SETTINGS, w!("Settings..."));
    AppendMenuW(menu, MF_STRING, MENU_REPORT, w!("How was I today?"));
    AppendMenuW(menu, MF_STRING, MENU_HOURS, w!("Where did my day go?"));
    AppendMenuW(menu, if keeper::starts_with_windows() { MF_CHECKED } else { MF_STRING }, MENU_START, w!("Start with Windows"));
    AppendMenuW(menu, MF_STRING, MENU_DIARY, w!("Open Vexie's diary"));
    let quit = match waiting {
        Some(left) if left > 0 => format!("Quit (in {} min, or hold Esc for 10 seconds)", left.div_ceil(60_000)),
        _ => "Quit".to_string(),
    };
    add(menu, MF_STRING, MENU_QUIT, quit);

    let mut at: POINT = zeroed();
    GetCursorPos(&mut at);
    SetForegroundWindow(hwnd); // otherwise the menu does not close when you click elsewhere
    // Timers keep running while the menu is open, so APP must not be borrowed here.
    let picked = TrackPopupMenu(menu, TPM_RETURNCMD | TPM_NONOTIFY, at.x, at.y, 0, hwnd, null()) as usize;
    DestroyMenu(menu);
    pick(hwnd, picked);
}

/// Does what was picked in the menu. What opens another window must not happen while she is busy with herself.
unsafe fn pick(hwnd: HWND, item: usize) {
    match item {
        0 => {}
        MENU_QUIT => {
            let mut leave = false;
            with_her(|app| leave = app.wants_to_leave());
            if leave {
                DestroyWindow(hwnd);
            }
        }
        MENU_SETTINGS => settings_window::open(),
        MENU_PROMISE if { let mut none = false; with_her(|app| none = app.day.promise.is_none()); none } => settings_window::ask_promise(),
        MENU_DIARY => {
            if !journal::path().exists() {
                journal::note("my diary about you begins here, and it is still empty"); // on the first day there is no file yet
            }
            open_file(journal::path());
        }
        MENU_HOURS => {
            with_her(|app| {
                let _ = fs::write(hours_path(), app.hours.write());
            });
            open_file(hours_path());
        }
        _ => {
            with_her(|app| app.picked(item));
            save();
        }
    }
}

/// Opens a file with the program that Windows has for it. That can take seconds, so she does not wait for it.
fn open_file(path: PathBuf) {
    named("open", move || {
        use windows::Win32::System::Com::{CoInitializeEx, COINIT_APARTMENTTHREADED};
        let path: Vec<u16> = path.to_string_lossy().encode_utf16().chain([0]).collect();
        let done = unsafe {
            let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
            ShellExecuteW(null_mut(), w!("open"), path.as_ptr(), null(), null(), SW_SHOWNORMAL)
        };
        if done as usize <= 32 {
            journal::note(&format!("the diary could not be opened: error {}", done as usize));
        }
    });
}

/// Whether any program is using the microphone or camera, from the list Windows keeps for its
/// privacy settings. A stop time of zero means "still in use".
unsafe fn in_call() -> bool {
    let hour = this_hour();
    let root = "Software\\Microsoft\\Windows\\CurrentVersion\\CapabilityAccessManager\\ConsentStore\\";
    ["microphone", "microphone\\NonPackaged", "webcam", "webcam\\NonPackaged"].iter().any(|device| {
        let wide: Vec<u16> = format!("{root}{device}").encode_utf16().chain([0]).collect();
        let mut key = null_mut();
        if RegOpenKeyExW(HKEY_CURRENT_USER, wide.as_ptr(), 0, KEY_READ, &mut key) != ERROR_SUCCESS {
            return false;
        }
        let mut name = [0u16; 256];
        let mut used = false;
        for i in 0.. {
            let mut len = name.len() as u32;
            if RegEnumKeyExW(key, i, name.as_mut_ptr(), &mut len, null(), null_mut(), null_mut(), null_mut()) != ERROR_SUCCESS {
                break;
            }
            let mut stopped = 1u64;
            let mut size = size_of::<u64>() as u32;
            let found = RegGetValueW(key, name.as_ptr(), w!("LastUsedTimeStop"), RRF_RT_REG_QWORD, null_mut(), &mut stopped as *mut _ as _, &mut size);
            // Desktop programs are listed by path, like C:#Folder#App.exe. A banned one is not a meeting.
            let name = String::from_utf16_lossy(&name[..len as usize]);
            let banned = mood::must_close(name.rsplit('#').next().unwrap_or_default(), hour);
            used |= found == ERROR_SUCCESS && stopped == 0 && !banned;
        }
        RegCloseKey(key);
        used
    })
}

/// The hour and the day of the week, as the settings count them.
fn this_hour() -> settings::When {
    let now = unsafe { local_time() };
    // No working day reaches the hour 24.
    settings::When { hour: if FREE.load(Relaxed) { 24 } else { now.wHour }, day: (now.wDayOfWeek as usize + 6) % 7 }
}

unsafe fn local_time() -> SYSTEMTIME {
    let mut now = zeroed();
    GetLocalTime(&mut now);
    // For trying her out at any hour. Not in the release build, or it would be a way to cheat.
    #[cfg(debug_assertions)]
    if let Some(hour) = std::env::var("TEST_HOUR").ok().and_then(|h| h.parse().ok()) {
        now.wHour = hour;
    }
    now
}

/// Ends every process of the program with exactly this file name. False if none could be closed.
/// Some may fail harmlessly: they are already ending because their parent was closed.
unsafe fn close_program(exe: &str) -> bool {
    let list = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0);
    if list == INVALID_HANDLE_VALUE {
        return false;
    }
    let mut entry: PROCESSENTRY32W = zeroed();
    entry.dwSize = size_of::<PROCESSENTRY32W>() as u32;
    let mut any_closed = false;
    let mut more = Process32FirstW(list, &mut entry);
    while more != 0 {
        let len = entry.szExeFile.iter().position(|&c| c == 0).unwrap_or(entry.szExeFile.len());
        if String::from_utf16_lossy(&entry.szExeFile[..len]).eq_ignore_ascii_case(exe) {
            let process = OpenProcess(PROCESS_TERMINATE, 0, entry.th32ProcessID);
            if !process.is_null() {
                any_closed |= TerminateProcess(process, 1) != 0;
                CloseHandle(process);
            }
        }
        more = Process32NextW(list, &mut entry);
    }
    CloseHandle(list);
    any_closed
}

/// Closes the tab in front with the browser's own shortcut, Ctrl+W. False if this is not a safe moment.
unsafe fn close_tab(window: HWND, title: &str) -> bool {
    // With Shift held, the same keys would close the whole window.
    if [VK_SHIFT, VK_CONTROL, VK_MENU, VK_LWIN, VK_RWIN].iter().any(|&k| GetAsyncKeyState(k as i32) < 0) {
        return false;
    }
    // You may have switched to another tab since the title was read.
    let now = front();
    if now.window != window || now.title != title {
        return false;
    }
    let key = |key: u16, flags| INPUT { r#type: INPUT_KEYBOARD, Anonymous: INPUT_0 { ki: KEYBDINPUT { wVk: key, wScan: 0, dwFlags: flags, time: 0, dwExtraInfo: 0 } } };
    let keys = [key(VK_CONTROL, 0), key(b'W' as u16, 0), key(b'W' as u16, KEYEVENTF_KEYUP), key(VK_CONTROL, KEYEVENTF_KEYUP)];
    SendInput(keys.len() as u32, keys.as_ptr(), size_of::<INPUT>() as i32) == keys.len() as u32
}

/// A full-screen game, video or presentation is in front.
unsafe fn full_screen() -> bool {
    let mut state = 0;
    SHQueryUserNotificationState(&mut state) == 0 && matches!(state, QUNS_BUSY | QUNS_RUNNING_D3D_FULL_SCREEN | QUNS_PRESENTATION_MODE)
}

/// Windows only lets the program in front hand over the keyboard, so join its input for a moment.
unsafe fn take_keyboard(hwnd: HWND) {
    let window = GetForegroundWindow();
    if IsHungAppWindow(window) != 0 {
        SetForegroundWindow(hwnd); // joining a frozen program would freeze her too
        return;
    }
    let front = GetWindowThreadProcessId(window, null_mut());
    let mine = GetCurrentThreadId();
    let joined = front != 0 && front != mine && AttachThreadInput(mine, front, 1) != 0;
    SetForegroundWindow(hwnd);
    if joined {
        AttachThreadInput(mine, front, 0);
    }
}

/// Whether a browser window belongs to one installed web app. Firefox gives those windows the ID of
/// the app, like f558166c-bf8b-45a6-a7d1-6f36d210ff54. Its normal windows have a short number.
fn is_web_app(hwnd: HWND) -> bool {
    use windows::Win32::{
        Foundation::PROPERTYKEY,
        System::Com::{CoTaskMemFree, StructuredStorage::PropVariantToStringAlloc},
        UI::Shell::PropertiesSystem::{IPropertyStore, SHGetPropertyStoreForWindow},
    };
    const APP_ID: PROPERTYKEY = PROPERTYKEY { fmtid: windows::core::GUID::from_u128(0x9f4c2855_9f79_4b39_a8d0_e1d42de1d5f3), pid: 5 };
    let id = || unsafe {
        let store: IPropertyStore = SHGetPropertyStoreForWindow(windows::Win32::Foundation::HWND(hwnd))?;
        let text = PropVariantToStringAlloc(&store.GetValue(&APP_ID)?)?;
        let id = text.to_string();
        CoTaskMemFree(Some(text.0 as _));
        windows::core::Result::Ok(id.unwrap_or_default())
    };
    id().is_ok_and(|id| id.len() == 36 && id.bytes().filter(|&b| b == b'-').count() == 4)
}

/// The window you are using. The path is empty if Windows does not tell.
unsafe fn front() -> Front {
    describe(GetForegroundWindow())
}

unsafe fn describe(window: HWND) -> Front {
    let mut buf = [0u16; 1024];
    let len = GetWindowTextW(window, buf.as_mut_ptr(), buf.len() as i32);
    let title = String::from_utf16_lossy(&buf[..len.max(0) as usize]);
    let mut pid = 0;
    GetWindowThreadProcessId(window, &mut pid);
    let mut path = String::new();
    let process = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid);
    if !process.is_null() {
        let mut len = buf.len() as u32;
        if QueryFullProcessImageNameW(process, PROCESS_NAME_WIN32, buf.as_mut_ptr(), &mut len) != 0 {
            path = String::from_utf16_lossy(&buf[..len as usize]);
        }
        CloseHandle(process);
    }
    Front { window, path, title }
}

/// The screen without the taskbar.
/// One step of walking: gets up to speed, and slows down in time to stop at the goal.
fn walk(place: f32, speed: f32, goal: f32, near: f32, top: f32, push: f32, dt: f32) -> (f32, f32) {
    let away = goal - place;
    if away.abs() <= near && speed == 0.0 {
        return (if near <= 1.0 { goal } else { place }, 0.0);
    }
    let wanted = away.signum() * top.min((2.0 * 0.8 * push * away.abs()).sqrt());
    let speed = speed + (wanted - speed).clamp(-push * dt, push * dt);
    let step = speed * dt;
    if step * away > 0.0 && step.abs() >= away.abs() || away.abs() <= 1.0 {
        return (goal, 0.0);
    }
    (place + step, speed)
}

/// Makes everything transparent from this column on.
fn clear_right_of(map: &mut Pixmap, column: i32) {
    let (w, column) = (map.width() as usize, column.max(0) as usize);
    if column < w {
        map.data_mut().chunks_exact_mut(w * 4).for_each(|row| row[column * 4..].fill(0));
    }
}

unsafe fn work_area() -> RECT {
    let mut area = zeroed();
    SystemParametersInfoW(SPI_GETWORKAREA, 0, &mut area as *mut RECT as _, 0);
    area
}

/// Seconds since you touched the mouse or the keyboard.
unsafe fn still_secs() -> f32 {
    let mut last = LASTINPUTINFO { cbSize: size_of::<LASTINPUTINFO>() as u32, dwTime: 0 };
    GetLastInputInfo(&mut last);
    // An input that arrives right now can seem to be in the future.
    (GetTickCount().wrapping_sub(last.dwTime) as i32).max(0) as f32 / 1000.0
}

/// Turns the PC off without losing anything: everything that is open comes back when it is switched on.
/// Where Windows cannot do that, it is a normal shutdown with a minute's notice, and unsaved work can stop it.
unsafe fn power_off() {
    if cfg!(debug_assertions) {
        journal::note("(a test build never turns the PC off)");
        return;
    }
    // Every user may turn the PC off, but a program has to ask for that right.
    let mut token = null_mut();
    if OpenProcessToken(GetCurrentProcess(), TOKEN_ADJUST_PRIVILEGES | TOKEN_QUERY, &mut token) != 0 {
        let mut right = TOKEN_PRIVILEGES { PrivilegeCount: 1, Privileges: [LUID_AND_ATTRIBUTES { Luid: zeroed(), Attributes: SE_PRIVILEGE_ENABLED }] };
        if LookupPrivilegeValueW(null(), w!("SeShutdownPrivilege"), &mut right.Privileges[0].Luid) != 0 {
            AdjustTokenPrivileges(token, 0, &right, 0, null_mut(), null_mut());
        }
        CloseHandle(token);
    }
    if IsPwrHibernateAllowed() && SetSuspendState(true, false, false) {
        return;
    }
    let done = InitiateSystemShutdownExW(null(), w!("It is bedtime. Good night."), 60, 0, 0, SHTDN_REASON_FLAG_PLANNED);
    if done == 0 {
        journal::note(&format!("turning off failed: error {}", GetLastError()));
    }
}

/// Her size, so that all of her fits on the screen.
fn fitting_scale(area: &RECT) -> f32 {
    (unsafe { GetDpiForSystem() } as f32 / 96.0 * SIZE).min((area.bottom - area.top) as f32 / draw::FULL_HEIGHT).max(0.3) * settings::get().size as f32 / 100.0
}

unsafe fn idle_secs() -> u32 {
    still_secs() as u32
}

impl App {
    /// Every time she wakes up costs energy, also if she then has nothing to do.
    unsafe fn pace(&mut self, hwnd: HWND, ms: u32) {
        if self.timer != ms && SetTimer(hwnd, 1, ms, None) != 0 {
            self.timer = ms;
        }
    }

    unsafe fn tick(&mut self, hwnd: HWND) {
        #[cfg(debug_assertions)]
        let began = Instant::now();
        self.now = self.clock.1 + self.clock.0.elapsed().as_millis() as u64;
        if self.now >= self.next_call_check {
            self.next_call_check = self.now + CALL_CHECK_MS;
            self.in_call = journal::cost(" microphone", || in_call()) || self.is_serious();
            self.show_in_call &= self.in_call;
            self.silent = journal::cost(" sound", voice::is_silent); // you may switch the sound off while she talks
        }
        if self.now >= self.next_second {
            self.next_second = self.now + 1000;
            self.watch_the_clock();
        }
        self.hear();
        if is_unseen() {
            self.pace(hwnd, UNSEEN_MS);
            self.wait_until_unlocked();
            return;
        }
        if let Some(since) = self.locked_since.take() {
            // Your eyes had a rest from the screen.
            self.breaks.away(((self.now - since) / 1000) as u32);
        }
        let visible = !self.is_hidden();
        if visible != self.visible {
            self.visible = visible;
            self.enters |= visible;
            ShowWindow(hwnd, if visible { SW_SHOWNOACTIVATE } else { SW_HIDE });
            if !visible {
                ShowWindow(self.stage, SW_HIDE); // it comes back with her first picture
                self.let_go_of_the_card();
            }
        }
        if !visible {
            self.pace(hwnd, HIDDEN_MS);
            self.next_watch = self.now + 1000;
            self.end_rest();
            self.lively = false;
            self.interrupt_report();
            self.last_tick = self.now;
            if self.speech.take().is_some() {
                voice::silence();
            }
            // Hidden by hand she still keeps the rules, but silently. In a call she touches nothing.
            if !self.in_call && self.now >= self.next_guard {
                self.next_guard = self.now + self.guard_pause();
                journal::cost(" guard", || self.guard_all());
            }
            return;
        }
        let holding = self.leaving.waiting(self.now, think_ms()).is_some_and(|left| left > 0) && self.rest.is_none() && GetAsyncKeyState(VK_ESCAPE as i32) < 0;
        self.escape_since = if holding { self.escape_since.or(Some(self.now)) } else { None };
        if self.escape_since.is_some_and(|since| self.now - since >= ESCAPE_MS) {
            self.escape_since = None;
            journal::note("you quit at once by holding Esc");
            PostMessageW(hwnd, WM_CLOSE, 0, 0);
        }
        if self.rest.is_none() && self.now >= self.next_guard {
            self.next_guard = self.now + self.guard_pause();
            journal::cost(" guard", || self.guard_all());
        }
        if self.rest.is_some() {
            self.next_watch = self.now + 1000;
            self.guide_rest();
        } else if self.now >= self.next_watch {
            // Catch up on small delays, but do not count time the PC was asleep.
            let late = self.now - self.next_watch;
            self.breaks.away((late / 1000) as u32);
            self.next_watch = if late > 5_000 { self.now } else { self.next_watch } + 1000;
            journal::cost(" watch", || self.watch());
        }

        let mut mouse: POINT = zeroed();
        GetCursorPos(&mut mouse);
        // Joy never hides that you are breaking the rules.
        let exercise = self.rest.as_ref().map(|rest| rest.moment.as_ref().map_or(Show::Standing, |m| m.show));
        self.go_on_with_report();
        let reporting = self.report.is_some() && exercise.is_none();
        let joyful = self.now < self.joy_until && self.mood != Mood::Angry && exercise.is_none();
        let petting = self.now < self.pet_until && self.mood != Mood::Angry && exercise.is_none() && !joyful;
        let mood = match exercise {
            Some(Show::Standing) => Mood::Proud,
            Some(Show::Light { glow: Glow::Missed, .. }) => Mood::Suspicious,
            Some(_) => Mood::Happy,
            None if self.now < self.anger_until => Mood::Angry,
            None if reporting => match self.report.as_ref().map(|r| r.grade) {
                Some(Grade::Star | Grade::A) => Mood::Proud,
                Some(Grade::B | Grade::C) => Mood::Suspicious,
                _ => Mood::Disappointed,
            },
            None if joyful => Mood::Delighted,
            None if petting => Mood::Proud,
            None => self.mood,
        };
        // Standing quietly in her corner she needs few pictures. That saves the battery.
        if (mouse.x, mouse.y) != self.mouse {
            self.mouse = (mouse.x, mouse.y);
            self.lively_until = self.now + 1_500;
        }
        if let Some((g, since)) = &mut self.gesture {
            if self.speed != 0.0 {
                *since = self.now; // first she arrives, or you would not see it
            } else if (self.now - *since) as f32 >= g.seconds() * 1000.0 {
                self.gesture = None;
            }
        }
        if exercise.is_some() || reporting || joyful || petting || mood == Mood::Angry || self.speech.is_some() || self.speed != 0.0 {
            self.next_gesture = self.next_gesture.max(self.now + 5_000);
        } else if self.now >= self.next_gesture {
            // Not always the same one, and not after the same pause.
            let any = (self.now / 1_000) as usize;
            self.gesture = Some((Gesture::IDLE[any % Gesture::IDLE.len()], self.now));
            self.next_gesture = self.now + GESTURE_PAUSE_MS + any as u64 % 20 * 1_000;
        }
        let acts = self.gesture.is_some() || exercise.is_some() || reporting || joyful || petting || mood == Mood::Angry || self.speech.is_some() || self.full || self.walked != 0.0;
        // Only following your mouse she needs no more pictures than for standing there: the timer is enough.
        self.lively = acts;
        let saves = !acts && self.now >= self.lively_until;
        let pause = if saves && idle_secs() >= memory::AWAY_SECS { AWAY_FRAME_MS } else { SAVING_FRAME_MS };
        self.pace(hwnd, if saves { pause as u32 } else { TICK_MS });
        // Changes of windows wake her in between.
        if saves && self.now - self.last_tick < pause - 10 {
            return;
        }
        let area = work_area();
        self.scale = fitting_scale(&area); // the screen may have changed

        #[cfg(debug_assertions)]
        let checked = began.elapsed();
        #[cfg(debug_assertions)]
        let at = self.clock.0.elapsed();
        let dt = self.last_picture.elapsed().as_secs_f32().min(0.1);
        self.last_picture = Instant::now();
        self.last_tick = self.now;
        self.seconds = (self.seconds + dt) % 3_600.0;

        // Angry, she stands up and walks to your mouse. Happy, she walks out, dances and comes back.
        let width = (draw::WIDTH * self.scale) as i32;
        let room = ((area.right - area.left - width) as f32).max(0.0);
        let goal = match mood {
            // Beside the middle, where the light begins
            _ if exercise.is_some() => room * 0.2,
            _ if reporting => (area.right - width - self.beside_letter(&area)) as f32,
            Mood::Angry => ((area.right - width / 2 - mouse.x) as f32).clamp(0.0, room),
            Mood::Delighted => room * 0.4,
            // Beside your mouse, so that it is under her hand
            _ if petting => ((area.right - width / 2 - mouse.x) as f32 + PET_REACH * self.scale / draw::METRES).clamp(0.0, room),
            _ => 0.0,
        };
        // To show all of her she walks out of the picture, and comes back in from there. The same on her way home.
        let wants = exercise.is_some() || reporting || joyful || petting || mood == Mood::Angry;
        // She finishes what she is showing you before she goes home.
        let stays = !wants && self.full && self.gesture.is_some() && self.speed == 0.0 && self.walked > 0.0;
        let (wants, goal) = if stays { (true, self.walked) } else { (wants, goal) };
        let out = width as f32 * OUT;
        if std::mem::take(&mut self.enters) {
            (self.walked, self.speed) = (-out, 0.0);
        }
        if self.full != wants && self.walked <= 1.0 - out {
            self.full = wants;
        }
        let leaves = self.full != wants;
        let goal = if leaves { -out } else { goal };
        let away = goal - self.walked;
        // Small movements of your mouse are not worth a walk.
        let near = if self.speed == 0.0 && goal > 0.0 && self.walked > 0.0 { 60.0 * self.scale } else { 1.0 };
        let pixels_per_metre = self.scale / draw::METRES;
        let (top, push) = if mood == Mood::Angry { (ANGRY_WALK, ANGRY_PUSH) } else { (WALK, PUSH) };
        (self.walked, self.speed) = walk(self.walked, self.speed, goal, near, top * pixels_per_metre, push * pixels_per_metre, dt);
        self.walked = self.walked.clamp(-out, room);
        if away.abs() <= near {
            self.speed = 0.0;
        }

        let height = if self.full { draw::FULL_HEIGHT } else { draw::HEIGHT };
        let size = (width as u32, (height * self.scale) as u32);
        let pos = (area.right - width - self.walked as i32, area.bottom - size.1 as i32);
        // How far the mouse is from her eyes, as an angle
        let (eye_x, eye_y) = (pos.0 as f32 + draw::EYES.0 * self.scale, pos.1 as f32 + draw::EYES.1 * self.scale);
        let look = |distance: f32| (distance / (900.0 * self.scale)).atan();
        // During exercises she shows where to look. Otherwise she looks at your mouse.
        let (mut target, mut point) = ((mouse.x as f32, mouse.y as f32), None);
        let place = |x: f32, y: f32| Some(((x - eye_x) / pixels_per_metre, draw::height_at((y - pos.1 as f32) / self.scale)));
        match exercise {
            // While she explains she looks at you.
            Some(Show::Light { .. }) if self.rest.as_ref().is_some_and(|r| r.session.is_explaining()) => {}
            Some(Show::Light { at, .. }) => {
                target = (area.left as f32 + at.0 * (area.right - area.left) as f32, area.top as f32 + at.1 * (area.bottom - area.top) as f32);
                point = place(target.0, target.1);
            }
            Some(Show::Thumb) => {
                target = (eye_x + 0.2 * pixels_per_metre, eye_y + 0.16 * pixels_per_metre);
                point = place(target.0, target.1);
            }
            Some(Show::Distance) => {
                target = (eye_x + 1.2 * pixels_per_metre, eye_y - 0.3 * pixels_per_metre);
                point = place(target.0, target.1);
            }
            // She shows you a line of her letter, and then tells you what she thinks of it.
            _ => {
                if let Some(Report { part: Part::Row(i), since, shown: Some(_), letter, .. }) = &self.report {
                    let (paper, scale) = letter_place(&area);
                    let y = paper.top as f32 + scale * (letter.row_top(*i) + 16.0);
                    // Her hand goes down the letter with the lines.
                    point = place(paper.right as f32 - 40.0 * scale, y);
                    if self.now - since < 900 {
                        target = (paper.right as f32 - 200.0 * scale, y);
                    }
                }
            }
        }
        let look_goal = (look(target.0 - eye_x).clamp(-0.6, 0.6), look(target.1 - eye_y).clamp(-0.25, 0.4));
        let calm = 1.0 - (-5.0 * dt).exp();
        self.look = (self.look.0 + (look_goal.0 - self.look.0) * calm, self.look.1 + (look_goal.1 - self.look.1) * calm);

        let pet = petting.then(|| ((mouse.x as f32 - eye_x) / pixels_per_metre, draw::height_at((mouse.y - pos.1) as f32 / self.scale)));
        // Your mouse on her face makes her shy.
        let on_face = (mouse.x as f32 - eye_x).abs() < 45.0 * self.scale && (mouse.y as f32 - eye_y).abs() < 50.0 * self.scale;
        self.touched = if on_face { self.touched.or(Some(self.now)) } else { None };
        let shy = self.touched.is_some_and(|since| self.now - since > 600) && mood != Mood::Angry;
        // She has something to say about that, but not every time.
        if shy && settings::get().talk > 0 && self.now >= self.next_tease && self.speech.is_none() && self.now >= self.quiet_at && self.report.is_none() && exercise.is_none() {
            self.next_tease = self.now + TEASE_PAUSE_MS;
            self.gesture = Some((if self.now % 2 == 0 { Gesture::Wag } else { Gesture::Wink }, self.now));
            self.say(mood::TOUCHED[(self.now / 1_000) as usize % mood::TOUCHED.len()]);
        }
        let blush = match mood {
            Mood::Delighted => 1.0,
            _ if petting || shy => 0.85,
            Mood::Proud => 0.35,
            Mood::Angry => 0.25,
            _ => 0.0,
        };
        if self.speech.as_ref().is_some_and(|s| self.now >= s.ends()) {
            self.speech = None;
        }
        let closed = match exercise {
            Some(Show::Eyes { shut }) => shut,
            // Not like a clock, and sometimes twice
            _ => [0, 3_100, 7_900, 8_200, 12_400].contains(&(self.now % 15_000 / 100 * 100)),
        };
        // Between two sentences her hands do not drop.
        if self.speech.is_some() {
            self.talked = self.now;
        }
        let act = Act {
            mood,
            dance: joyful.then_some(self.companion.dance),
            eyes_closed: if closed { 1.0 } else { 0.0 },
            lips: self.speech.as_ref().map(|s| s.mouth(self.now)).unwrap_or_default(),
            talking: self.talked > 0 && self.now - self.talked < 1_200,
            pet,
            point,
            thumb: exercise == Some(Show::Thumb),
            eyes_only: matches!(exercise, Some(Show::Light { .. })),
            blush,
            look: self.look,
            speed: -self.speed / pixels_per_metre,
            gesture: self.gesture.map(|(g, since)| (g, (self.now - since) as f32 / 1000.0 / g.seconds())),
            time: self.seconds,
        };
        if self.painted_on.is_none() {
            // Before anybody sees her, her arms come down, and her hair comes to rest.
            (0..30).for_each(|_| self.body.update(&act, 0.033));
        }
        journal::cost(" body", || self.body.update(&act, dt));

        let bubble = (self.now < self.quiet_at || exercise.is_some()) && (self.silent || settings::get().written);
        // A picture in which nothing has moved by half a point looks the same as the last one.
        let painted_on = (bubble, joyful, self.full, size, pos);
        self.same_place = if self.painted_on == Some(painted_on) { self.same_place + 1 } else { 0 };
        self.painted_on = Some(painted_on);
        if self.same_place >= 3 && !joyful && !self.body.has_new_face() && self.drawn_at.elapsed().as_millis() < STILL_MS && self.is_still(size) {
            self.draw_light(&area);
            self.draw_letter(&area);
            return;
        }
        self.drawn_at = Instant::now();
        let bar = if self.full { None } else { self.coach.progress().map(|part| (part, true)).or_else(|| {
            let session = self.companion.worked % mood::session();
            (session >= 60).then_some((session as f32 / mood::session() as f32, false))
        }) };
        if journal::cost(" draw her", || self.perform(&area, size, pos)) {
            self.pos = pos;
            let mut extras = Extras { bar: bar.map(|(part, sprint)| ((part * 300.0) as u32, sprint)), bubble: bubble.then(|| self.text.clone()), hearts: joyful.then_some(self.now), place: None };
            if extras != Extras::default() {
                extras.place = Some((pos, size));
            }
            // Most of the time nothing of this changes for many seconds.
            if self.extras.as_ref() != Some(&extras) {
                if !self.fit_map(size) {
                    return;
                }
                self.map.fill(tiny_skia::Color::TRANSPARENT);
                if joyful {
                    draw::hearts(&mut self.map, self.scale, (JOY_MS - (self.joy_until - self.now)) as f32 / 1000.0);
                }
                if let Some((part, sprint)) = bar {
                    draw::progress(&mut self.map, self.scale, part, sprint);
                }
                clear_right_of(&mut self.map, area.right - pos.0);
                if bubble {
                    draw::bubble(&mut self.map, self.scale);
                }
                // If the one before is still being shown, this one has to wait for the next picture.
                // Only hearts move. Otherwise the next change is seconds away, and until then pictures would only take 8 MB.
                if self.screen.show(&mut self.map, pos, self.scale, extras.bubble.clone(), joyful) {
                    self.extras = Some(extras);
                }
            }
        } else {
            self.extras = None;
            if IsWindowVisible(self.stage) != 0 {
                ShowWindow(self.stage, SW_HIDE);
            }
            if !self.fit_map(size) {
                return;
            }
            // A picture from a moment ago belongs where she was a moment ago.
            let was = std::mem::replace(&mut self.pos, pos);
            let pos = if journal::cost(" draw her", || self.draw_her()) { was } else { pos };
            if self.full {
                draw::floor_shadow(&mut self.map, self.scale);
            }
            if joyful {
                draw::hearts(&mut self.map, self.scale, (JOY_MS - (self.joy_until - self.now)) as f32 / 1000.0);
            }
            if !self.full {
                let session = self.companion.worked % mood::session();
                if let Some(part) = self.coach.progress() {
                    draw::progress(&mut self.map, self.scale, part, true);
                } else if session >= 60 {
                    draw::progress(&mut self.map, self.scale, session as f32 / mood::session() as f32, false);
                }
            }
            // Beside this screen there may be another one.
            clear_right_of(&mut self.map, area.right - pos.0);
            if bubble {
                draw::bubble(&mut self.map, self.scale);
            }
            journal::cost(" hand over", || self.screen.show(&mut self.map, pos, self.scale, bubble.then(|| self.text.clone()), true));
        }
        self.draw_light(&area);
        self.draw_letter(&area);
        #[cfg(debug_assertions)]
        let painted = began.elapsed();
        #[cfg(debug_assertions)]
        if std::env::var_os("TEST_PACE").is_some() {
            let ms = |d: std::time::Duration| d.as_secs_f32() * 1000.0;
            self.pace.push((ms(at), ms(checked), ms(painted - checked), self.walked, self.full, ms(began.elapsed() - painted)));
        }
    }

    /// Makes the picture for what is painted by hand as large as it has to be.
    fn fit_map(&mut self, size: (u32, u32)) -> bool {
        if (self.map.width(), self.map.height()) != size {
            match Pixmap::new(size.0, size.1) {
                Some(map) => self.map = map,
                None => return false,
            }
        }
        true
    }

    /// The light is a small window of its own, so that moving it costs almost nothing.
    unsafe fn draw_light(&mut self, area: &RECT) {
        let Some(Moment { show: Show::Light { at, .. }, .. }) = self.rest.as_ref().and_then(|r| r.moment.as_ref()) else {
            if IsWindowVisible(self.light) != 0 {
                ShowWindow(self.light, SW_HIDE);
            }
            return;
        };
        let size = (draw::LIGHT_SIZE * self.scale) as u32;
        let Some(mut map) = Pixmap::new(size, size) else { return };
        let (glow, since) = self.rest.as_ref().map_or((Glow::Calm, 0), |r| r.glow);
        draw::light(&mut map, self.scale, glow, (self.now - since) as f32 / 1000.0, self.seconds);
        let x = area.left + (at.0 * (area.right - area.left) as f32) as i32 - size as i32 / 2;
        let y = area.top + (at.1 * (area.bottom - area.top) as f32) as i32 - size as i32 / 2;
        show(self.light, &map, (x, y), self.scale, &[]);
        if IsWindowVisible(self.light) == 0 {
            SetWindowPos(self.light, HWND_TOPMOST, 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_SHOWWINDOW);
        }
    }

    /// Draws the model. Graphics cards can vanish for a moment, for example during a driver update.
    /// Draws the model. True if the picture shows her a moment ago.
    /// Draws her on the stage. False if this PC has none: then she is painted the long way.
    unsafe fn perform(&mut self, area: &RECT, size: (u32, u32), pos: (i32, i32)) -> bool {
        self.prepare_card();
        // The stage never moves, only she does. Moving the window as well would make her tremble.
        let high = (draw::FULL_HEIGHT * self.scale) as i32;
        let place = (area.left, area.bottom - high, area.right - area.left, high);
        let Some(gpu) = self.gpu.as_mut().filter(|g| g.is_on_stage()) else { return false };
        for (mesh, points) in self.body.new_faces() {
            gpu.reshape(mesh, points);
        }
        let full = draw::FULL_HEIGHT * self.scale;
        let camera = draw::camera(size.0 as f32, full, self.body.place);
        let at = (pos.0 - place.0, pos.1 - place.1);
        if gpu.perform(&self.body.model, camera, draw::LIGHT, self.body.cheek(), &self.body.bones, size, full, at, self.full.then_some(self.scale)).is_err() {
            self.gpu = None; // the card is gone for a moment, for example during an update of its driver
            return true;
        }
        if self.stage_area != place || IsWindowVisible(self.stage) == 0 {
            self.stage_area = place;
            SetWindowPos(self.stage, HWND_TOPMOST, place.0, place.1, place.2, place.3, SWP_NOACTIVATE | SWP_SHOWWINDOW);
            SetWindowPos(self.stage, self.window, 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE); // behind the bubble
        }
        true
    }

    fn is_still(&mut self, size: (u32, u32)) -> bool {
        let full = draw::FULL_HEIGHT * self.scale;
        let camera = draw::camera(size.0 as f32, full, self.body.place);
        let blush = self.body.cheek().w;
        self.gpu.as_mut().is_some_and(|g| (blush - self.blush_drawn).abs() < 0.02 && g.is_still(camera, &self.body.bones, size, full))
    }

    /// Gets the graphics card ready, if that is needed.
    fn prepare_card(&mut self) {
        self.blush_drawn = self.body.cheek().w;
        let full = draw::FULL_HEIGHT * self.scale;
        if self.gpu.as_ref().is_some_and(|g| g.seen_at < full * 0.95) {
            (self.gpu, self.next_gpu) = (None, 0); // a larger screen needs finer textures
        }
        if self.gpu.is_none() && self.now >= self.next_gpu {
            self.next_gpu = self.now + GPU_RETRY_MS;
            self.gpu = Gpu::new(&self.body.model, HER, full).ok();
            if let Some(gpu) = &mut self.gpu {
                gpu.ahead = true;
                if std::env::var_os("TEST_NO_STAGE").is_none() {
                    if let Err(e) = gpu.appear_in(self.stage) {
                        journal::note(&format!("no stage on this PC, so she is painted the long way: {e}"));
                    }
                }
            }
            self.body.resend_faces();
        }
    }

    fn draw_her(&mut self) -> bool {
        self.prepare_card();
        let full = draw::FULL_HEIGHT * self.scale;
        let Some(gpu) = &mut self.gpu else {
            self.map.fill(tiny_skia::Color::TRANSPARENT);
            return false;
        };
        for (mesh, points) in self.body.new_faces() {
            gpu.reshape(mesh, points);
        }
        let camera = draw::camera(self.map.width() as f32, full, self.body.place);
        match gpu.draw(&self.body.model, camera, draw::LIGHT, self.body.cheek(), &self.body.bones, &mut self.map, full) {
            Ok(late) => late,
            Err(_) => {
                self.gpu = None;
                self.map.fill(tiny_skia::Color::TRANSPARENT);
                false
            }
        }
    }

    /// An exam or a live lecture is in front. The microphone is often off there, but nothing may disturb it.
    unsafe fn is_serious(&mut self) -> bool {
        let front = front();
        if !front.is_browser() {
            return ["zoom.exe", "ms-teams.exe", "teams.exe", "webexmta.exe", "ciscocollabhost.exe"].iter().any(|p| front.is(p));
        }
        let title = mood::page_title(&front.title);
        let site = match self.look(&front, &title, false) {
            Some(Page::Site(site, _)) => site,
            _ => String::new(),
        };
        sites::is_serious(&site, &title)
    }

    /// The clock on the wall counts here, not your free time.
    fn is_off_duty(&self) -> bool {
        let now = unsafe { local_time() };
        let when = settings::When { hour: now.wHour, day: (now.wDayOfWeek as usize + 6) % 7 };
        settings::get().is_off_duty(when, now.wMinute, self.day.reported)
    }

    /// By hand, because of a call, or because your work is over.
    fn is_hidden(&self) -> bool {
        // She does not vanish in the middle of something, and what you ask her for you also see.
        let busy = self.show_off_duty || self.report.is_some() || self.rest.is_some() || self.full || self.now < self.quiet_at.max(self.joy_until).max(self.pet_until);
        self.now < self.hidden_until || (self.in_call && !self.show_in_call) || self.off_duty && !busy
    }

    /// A call or a locked PC interrupts the report. She starts again afterwards.
    unsafe fn interrupt_report(&mut self) {
        if self.report.take().is_some() {
            self.day.reported = false;
            journal::note("report interrupted");
        }
        ShowWindow(self.heart, SW_HIDE);
        ShowWindow(self.card, SW_HIDE);
    }

    /// While nobody sees her she needs neither the graphics card nor pictures. She comes back in a fifth of a second.
    fn let_go_of_the_card(&mut self) {
        if let Some(gpu) = self.gpu.take() {
            gpu.leave();
            self.next_gpu = 0;
        }
        (self.map, self.extras) = (no_picture(), None);
        self.screen = Screen::new(self.window);
    }

    /// Nobody is there: she paints nothing, says nothing and begins nothing. An eye break goes on afterwards.
    unsafe fn wait_until_unlocked(&mut self) {
        // Many lock their screen only for a moment.
        if self.now - *self.locked_since.get_or_insert(self.now) >= UNSEEN_LONG_MS {
            self.let_go_of_the_card();
        }
        self.lively = false;
        self.next_watch = self.now + 1000;
        self.last_tick = self.now;
        self.last_picture = Instant::now();
        if let Some(rest) = &mut self.rest {
            rest.last = self.now;
        }
        self.interrupt_report();
        if self.speech.take().is_some() {
            voice::silence();
        }
    }

    /// Bedtime. Also works while she is hidden.
    unsafe fn watch_the_clock(&mut self) {
        let now = local_time();
        let before = self.day.clone();
        self.day.turn_page(now.wYear as u32 * 10_000 + now.wMonth as u32 * 100 + now.wDay as u32);
        if self.day.date != before.date || self.weak_hours_of != self.day.date {
            if self.day.date != before.date && before.worked + before.caught > 0 {
                // One line for every day that is over
                let _ = fs::OpenOptions::new().create(true).append(true).open(history_path()).and_then(|mut f| f.write_all((before.write() + "\n").as_bytes()));
            }
            self.weak_hours_of = self.day.date;
            self.hours = hours::Hours::read(&fs::read_to_string(hours_path()).unwrap_or_default(), self.day.date);
            self.day.promise = read_promise(&fs::read_to_string(promise_path()).unwrap_or_default(), self.day.date);
            let today = format!("{:04}-{:02}-{:02}", now.wYear, now.wMonth, now.wDay);
            self.weak_hours = memory::weak_hours(&String::from_utf8_lossy(&fs::read(journal::path()).unwrap_or_default()), &today);
        }
        self.watch_free_time();
        self.off_duty = self.is_off_duty();
        self.show_off_duty &= self.off_duty;
        // She waits until you are there to hear it.
        let chosen = settings::get();
        let report = chosen.report && chosen.days[this_hour().day] && self.day.is_due(now.wHour, chosen.report_at);
        if report && self.rest.is_none() && self.report.is_none() && !self.is_hidden() && !is_unseen() && idle_secs() < 30 && !full_screen() {
            self.day.reported = true;
            let _ = fs::write(day_path(), self.day.write());
            self.give_report();
        }
        let second = (now.wHour as u32 * 60 + now.wMinute as u32) * 60 + now.wSecond as u32;
        self.night.plan = night::Plan { reminder: chosen.remind.then(|| night::from_noon(chosen.remind_at)), off: chosen.power_off.then(|| night::from_noon(chosen.power_off_at)) };
        match self.night.tick(second, self.in_call) {
            Some(Event::Say(line)) => {
                self.hidden_until = 0; // this you should hear
                self.end_rest();
                journal::note(line);
                self.say(line);
            }
            Some(Event::PowerOff) => {
                journal::note("bedtime: turning the PC off");
                let _ = write_save(&self.companion);
                power_off();
            }
            None => {}
        }
    }

    fn watch_free_time(&mut self) {
        if !FREE.load(Relaxed) {
            return;
        }
        if self.now >= self.free_until {
            FREE.store(false, Relaxed);
            journal::note("free time is over");
            self.say(mood::FREE_OVER);
        } else if !self.free_ends && self.now + FREE_SOON_MS >= self.free_until {
            self.free_ends = true;
            self.say(mood::FREE_SOON);
        }
    }

    fn promise(&mut self, what: String, done: bool) {
        let _ = fs::write(promise_path(), format!("{} {} {what}", self.day.date, done as u32));
        self.day.promise = Some((what, done));
    }

    fn give_report(&mut self) {
        if self.rest.is_some() {
            return; // one thing at a time
        }
        self.day.trend = memory::trend(&fs::read_to_string(history_path()).unwrap_or_default(), &self.day);
        let grade = self.day.grade();
        journal::note(&format!("report: {} ({:.0} points): {:?}", grade.letter(), self.day.score(), self.day.rows().into_iter().map(|r| r.0).collect::<Vec<_>>()));
        (self.joy_until, self.pet_until) = (0, 0);
        self.report = Some(Report { grade, speech: self.day.speech().into_iter(), part: Part::Opening, next: self.now, ends: None, letter: Arc::new(Letter::new(&self.day, settings::get().call)), beating: None, paper: None, painter: None, since: self.now, shown: None, verdict: None, painted: None });
    }

    /// Sentence by sentence, then she praises you or sends you off.
    fn go_on_with_report(&mut self) {
        // Holding Esc for a moment puts the letter away. A short press is meant for the program you are using.
        let held = self.report.as_ref().is_some_and(|r| r.shown.is_some()) && unsafe { GetAsyncKeyState(VK_ESCAPE as i32) } < 0;
        self.put_away_since = if held { self.put_away_since.or(Some(self.now)) } else { None };
        if self.put_away_since.is_some_and(|since| self.now - since >= PUT_AWAY_MS) {
            self.report = None;
            journal::note("report put away with Esc");
        }
        let Some(report) = &mut self.report else { return };
        if self.now < report.next || self.speech.as_ref().is_some_and(|s| self.now < s.ends()) {
            return;
        }
        if let Some(ends) = report.ends {
            if self.now >= ends {
                let grade = report.grade;
                self.report = None;
                if grade == Grade::Star {
                    self.pet_until = self.now + PET_MS;
                }
            }
            return;
        }
        // After the first sentence you get time to look at the letter, and she does not go on without it.
        let opened = report.speech.as_slice().first().is_some_and(|(part, _)| *part != Part::Opening);
        if opened && report.shown.is_none_or(|since| self.now - since < 900) {
            return;
        }
        report.next = self.now + 700; // a short breath between sentences
        match report.speech.next() {
            Some((part, line)) => {
                report.part = part;
                report.since = self.now;
                if part == Part::Verdict {
                    self.gesture = Some((if report.grade >= Grade::A { Gesture::Wink } else { Gesture::Wag }, self.now));
                }
                if part == Part::Verdict {
                    report.verdict = Some(self.now);
                }
                self.say(line);
            }
            None => {
                report.ends = Some(self.now + 9_000); // time to read the letter
                // That has to be earned.
                if report.grade >= Grade::A {
                    self.gesture = Some((Gesture::Kiss, self.now));
                }
            }
        }
    }

    /// Where her left side is while she stands beside the letter.
    fn beside_letter(&self, area: &RECT) -> i32 {
        letter_place(area).0.right - (LETTER_OVERLAP * self.scale) as i32
    }

    /// The letter hangs beside her and fills while she talks.
    unsafe fn draw_letter(&mut self, area: &RECT) {
        let Some(report) = &mut self.report else {
            if IsWindowVisible(self.card) != 0 {
                ShowWindow(self.card, SW_HIDE);
                ShowWindow(self.heart, SW_HIDE);
            }
            return;
        };
        let (place, scale) = letter_place(area);
        let size = ((letter::SIZE.0 * scale) as u32, (letter::SIZE.1 * scale) as u32);
        if report.paper.as_ref().is_none_or(|p| (p.width(), p.height()) != size) {
            match report.painter.take() {
                Some(painter) if painter.is_finished() => report.paper = painter.join().ok().flatten(),
                Some(painter) => report.painter = Some(painter),
                None => report.painter = Some(std::thread::spawn(move || letter::paper(scale))),
            }
            return;
        }
        if report.shown.is_none() && (!self.full || self.speed != 0.0 || self.walked <= 0.0) {
            return; // she brings it when she has arrived
        }
        report.shown.get_or_insert(self.now);
        let step = Step::at(report.letter.row_count(), report.part, report.verdict.map_or(0, |v| self.now - v));
        let front = |window: HWND| {
            if IsWindowVisible(window) == 0 {
                SetWindowPos(window, HWND_TOPMOST, 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_SHOWWINDOW);
            }
        };
        let same = |a: &RECT, b: &RECT| (a.left, a.top, a.right, a.bottom) == (b.left, b.top, b.right, b.bottom);
        if !report.painted.as_ref().is_some_and(|(s, p)| report.letter.is_same(*s, step) && same(p, &place)) {
            let Some(mut map) = report.paper.clone() else { return };
            report.letter.paint(&mut map, scale, step);
            show(self.card, &map, (place.left, place.top), scale, &report.letter.labels(step));
            if report.painted.is_some_and(|(_, p)| !same(&p, &place)) {
                report.beating = None; // the screen has changed, so the heart belongs somewhere else
            }
            report.painted = Some((step, place));
            front(self.card);
        }
        if step.filled > 0.0 && report.beating.is_none() {
            report.beating = Some(Beating::start(report.letter.clone(), self.heart, place, scale));
            front(self.heart);
        }
    }

    /// Puts the window in which you last worked in front of you.
    unsafe fn return_to_work(&self) {
        if IsWindow(self.last_work) == 0 {
            return;
        }
        if IsIconic(self.last_work) != 0 {
            ShowWindowAsync(self.last_work, SW_RESTORE);
        }
        take_keyboard(self.last_work);
    }

    unsafe fn watch(&mut self) {
        let front = front();
        let activity = self.judge(&front);
        #[cfg(debug_assertions)]
        let activity = std::env::var("TEST_APP").map_or(activity, |exe| mood::classify(&exe, ""));
        let now = local_time();
        let mut idle = idle_secs();
        // Whoever watches a lecture touches nothing for a long time, but is there.
        self.watching_video = mood::video_title(&front.title).is_some() && activity != Activity::Fun && idle < LONGEST_VIDEO && voice::is_anything_playing();
        if self.watching_video {
            idle = 0;
        }
        let when = this_hour();
        let working_hour = mood::is_working_hour(when);
        let working = activity == Activity::Work && idle < memory::AWAY_SECS;
        if working && !front.is("explorer.exe") {
            self.last_work = front.window;
        }
        if working_hour && idle < memory::AWAY_SECS && !front.is("eyes-on-me.exe") && !front.path.is_empty() {
            let name = self.name_of(&front);
            if let Some(text) = self.hours.tick(&name, self.day.date) {
                let _ = fs::write(hours_path(), text);
            }
        }
        self.feed.tick(working_hour && activity == Activity::YouTube && mood::video_title(&front.title).is_none());
        if !working_hour {
            self.coach.stop();
        }
        match self.coach.tick(self.now / 1000, working) {
            Some(News::Halfway) => self.chat(sprint::HALFWAY),
            Some(News::FiveDone) => {
                journal::note("five minutes done");
                self.leaving.earned(self.now, think_ms());
                self.say(sprint::FIVE_DONE);
                self.gesture = Some((Gesture::Wink, self.now));
            }
            Some(News::Finished) => {
                journal::note("sprint finished");
                self.day.sprints += 1;
                self.say(sprint::FINISHED);
                self.gesture = Some((Gesture::Wink, self.now));
            }
            None => {}
        }
        // Outside the ban, a chess game may finish before the break.
        // shortcut: any open chess page counts as a game, until the Firefox extension can see the clocks.
        let hold = self.report.is_some() || full_screen() || matches!(activity, Activity::Later(_)) && !mood::forbidden(activity, when);
        if let Some(due) = self.breaks.tick(idle, hold, break_plan()) {
            self.start_rest(due);
            return;
        }
        let before = self.companion.worked;
        let mood = self.companion.tick(activity, when, idle);
        self.day.worked += self.companion.worked - before;
        let away = self.presence.tick(idle, self.companion.worked != before);
        if away > 0 {
            self.companion.take_back(away);
            self.coach.take_back(away);
            self.stamina.take_back(away);
            self.day.worked = self.day.worked.saturating_sub(away);
        }
        let back = self.absence.tick(idle);
        if back {
            self.stamina.rested();
        }
        let endurance = (self.companion.worked != before).then(|| self.stamina.work()).flatten();
        if self.day.worked % 60 == 59 {
            let _ = fs::write(day_path(), self.day.write());
        }
        if self.companion.worked != before && self.companion.worked % 60 == 0 || mood == Mood::Angry && now.wSecond % 10 == 0 {
            let _ = write_save(&self.companion);
        }
        // For more than a moment: usually she has closed it by now, and says so herself.
        let still_angry = mood == Mood::Angry && self.mood == Mood::Angry;
        self.mood = mood;
        // Only anger may interrupt what she is saying, and it always speaks. She repeats it while you keep going.
        let angry = still_angry && self.now >= self.next_scolding && idle < 60;
        let line = mood::line(mood, activity, self.said_count);
        if let Some(praise) = self.companion.finish_session(before, GetTickCount() / 7) {
            if praise == mood::RARE_PRAISE {
                self.pet_until = self.now + PET_MS;
            }
            self.gesture = Some((Gesture::Wink, self.now));
            self.chat(praise);
            let _ = write_save(&self.companion);
        } else if angry {
            self.next_scolding = self.now + NAG_MS;
            self.say(line);
            self.said_count += 1;
        } else if mood != self.spoken_mood && mood != Mood::Angry {
            self.chat(line);
        } else if let Some(endurance) = endurance.filter(|_| working_hour) {
            self.chat(match endurance {
                Endurance::Soon => memory::SOON[self.said_count % memory::SOON.len()],
                Endurance::Longer => memory::LONGER[self.said_count % memory::LONGER.len()],
            });
            self.gesture = Some((if endurance == Endurance::Soon { Gesture::Lean } else { Gesture::Wink }, self.now));
        } else if back && working_hour {
            self.chat(memory::BACK[self.said_count % memory::BACK.len()]);
            self.gesture = Some((Gesture::Beckon, self.now));
        } else if working_hour && idle < 60 && self.weak_hours.contains(&now.wHour) && self.warned != Some(now.wHour) {
            self.warned = Some(now.wHour);
            self.chat(memory::WEAK_HOUR[now.wDay as usize % memory::WEAK_HOUR.len()]);
        }
        self.spoken_mood = mood;
        if self.drift.tick(activity, working_hour && idle < memory::AWAY_SECS) {
            journal::note("drifting");
            self.chat(memory::DRIFTING[self.said_count % memory::DRIFTING.len()]);
            self.gesture = Some((Gesture::Lean, self.now));
        }
    }

    /// What you are using, as you would call it: a site or a program. What is private stays private.
    fn name_of(&self, front: &Front) -> String {
        if !front.is_browser() {
            return front.exe().trim_end_matches(".exe").to_string();
        }
        if mood::title_for_diary(&front.title) != front.title {
            return "a private window".into();
        }
        match self.seen.get(&(front.window as isize)).map(|s| &s.answer.page) {
            Some(Page::Site(site, _)) => site.clone(),
            Some(Page::Video(_)) => "youtube.com".into(),
            Some(Page::Local) => "your own pages".into(),
            _ => front.exe().trim_end_matches(".exe").to_string(),
        }
    }

    /// Takes in what the scout has found out, and acts on it at once.
    unsafe fn hear(&mut self) {
        let mut about = Vec::new();
        while let Ok(reply) = self.scout.replies.try_recv().or_else(|_| self.sweeper.replies.try_recv()) {
            match reply {
                video::Reply::Page(answer) => {
                    let window = answer.window;
                    about.push(window);
                    let before = self.seen.remove(&window);
                    self.seen.insert(window, Seen::hear(before, answer, self.now));
                }
                video::Reply::Tabs(window, tabs) => {
                    if self.may_guard() {
                        self.sweep(window, tabs);
                    }
                }
                video::Reply::Hidden(window, name, done) => {
                    let name = mood::page_title(&name);
                    if done {
                        let shown = describe(window as HWND).title;
                        let private = mood::title_for_diary(&shown) != shown;
                        journal::note(&format!("closed in the background: {}", if private { "(a private window)" } else { &name }));
                    }
                    self.swept.remove(&(window, name));
                }
                video::Reply::NotClosed(window) => {
                    self.by_keyboard.insert(window, self.now);
                    self.closing.remove(&window);
                }
            }
        }
        // Forget windows that are gone.
        if self.seen.len() > 40 {
            self.seen.retain(|&w, _| unsafe { IsWindow(w as HWND) } != 0);
            self.asked.retain(|&w, _| unsafe { IsWindow(w as HWND) } != 0);
            self.closing.retain(|&w, _| unsafe { IsWindow(w as HWND) } != 0);
            self.by_keyboard.retain(|&w, _| unsafe { IsWindow(w as HWND) } != 0);
        }
        if self.may_guard() {
            let front = GetForegroundWindow();
            about.into_iter().for_each(|w| self.guard(w as HWND, w as HWND == front));
        }
    }

    /// Something has changed: looks at once instead of waiting for the next round.
    unsafe fn look_around(&mut self) {
        self.now = self.clock.1 + self.clock.0.elapsed().as_millis() as u64;
        self.hear();
        let changed = CHANGED.lock().map(|mut c| std::mem::take(&mut *c)).unwrap_or_default();
        if !changed.is_empty() {
            self.alert_until = self.now + ALERT_MS;
        }
        for &window in changed.iter().filter(|&&w| is_browser_window(w as HWND)) {
            self.follow(window as HWND);
        }
        if self.may_guard() {
            let front = GetForegroundWindow();
            self.guard(front, true);
            for window in changed.into_iter().map(|w| w as HWND).filter(|&w| w != front) {
                self.guard(window, false);
            }
        }
    }

    /// Not in a call, not in a break, and not while the PC is locked.
    fn may_guard(&self) -> bool {
        !self.in_call && self.rest.is_none() && !is_unseen()
    }

    /// Pages can change without a word, so browsers are looked at more often. For everything else Windows wakes her.
    unsafe fn guard_pause(&self) -> u64 {
        let front = program_of(GetForegroundWindow());
        if self.now < self.alert_until || self.followed.iter().any(|(program, hook)| *program == front && hook.is_some()) { GUARD_MS } else { GUARD_ALL_MS }
    }

    /// From now on Windows tells her about new titles in this browser.
    unsafe fn follow(&mut self, window: HWND) {
        let program = program_of(window);
        if program == 0 || self.followed.iter().any(|f| f.0 == program) {
            return;
        }
        if !describe(window).is_browser() {
            self.followed.push((program, None));
            return;
        }
        let hook = SetWinEventHook(EVENT_OBJECT_NAMECHANGE, EVENT_OBJECT_NAMECHANGE, null_mut(), Some(on_change), program, 0, WINEVENT_OUTOFCONTEXT);
        if !hook.is_null() {
            self.followed.push((program, Some(hook)));
        }
    }

    /// The regular round, in case Windows did not tell about something.
    unsafe fn guard_all(&mut self) {
        let front = GetForegroundWindow();
        self.guard(front, true);
        if self.now >= self.next_guard_all {
            self.next_guard_all = self.now + GUARD_ALL_MS;
            let windows = browser_windows();
            let open: Vec<u32> = windows.iter().map(|&w| program_of(w)).collect();
            self.followed.retain(|(program, hook)| {
                let stays = open.contains(program);
                if let Some(hook) = hook.filter(|_| !stays) {
                    UnhookWinEvent(hook);
                }
                stays
            });
            for window in windows {
                self.follow(window);
                if window != front {
                    self.guard(window, false);
                }
            }
        }
        let page_appears = self.asked.values().any(|a| self.now - a.first < NEW_PAGE_MS);
        // But not forever, if you open one page after the other.
        if self.now >= self.next_sweep + if page_appears { 2 * SWEEP_MS } else { 0 } && mood::is_working_hour(this_hour()) && settings::get().hidden {
            self.next_sweep = self.now + SWEEP_MS;
            for window in browser_windows().into_iter().filter(|&w| describe(w).is_browser()) {
                self.sweeper.sweep(window as isize);
            }
        }
    }

    /// Closes the banned ones among tabs that you do not see. That happens quietly: they may still be there from
    /// yesterday evening.
    unsafe fn sweep(&mut self, window: isize, tabs: Vec<(String, String, Page)>) {
        let hour = this_hour();
        self.swept.retain(|_, when| self.now - *when < SWEEP_AGAIN_MS);
        let tried = self.swept.clone(); // two of the same name may go in one round
        for (name, address, page) in tabs {
            // The one you see is closed by `guard`, and she has something to say about it.
            let seen = self.seen.get(&window).is_some_and(|s| s.answer.visible && video::is_same_spot(&s.answer.address, &address));
            let key = (window, mood::page_title(&name));
            if seen || tried.contains_key(&key) || !mood::forbidden(judge_hidden(&page, &key.1, &self.rules, &self.lessons), hour) {
                continue;
            }
            self.swept.insert(key, self.now);
            self.sweeper.close_hidden(window, name, address);
        }
    }

    /// Whether the address was read just now. If not, that happens first.
    fn is_certain(&mut self, front: &Front) -> bool {
        let (window, title) = (front.window as isize, mood::page_title(&front.title));
        let seen = self.seen.get(&window).filter(|s| s.is_about(window, &title));
        if seen.is_some_and(|s| s.is_certain(self.now)) {
            return true;
        }
        let nothing_yet = seen.is_none();
        self.ask(window, &title, false, ASK_NEW_MS);
        // Without any answer the title has already been accepted above.
        nothing_yet && self.asked.get(&window).is_some_and(|a| self.now - a.first > NO_ANSWER_MS)
    }

    /// Finds out about a page, at most every `again` milliseconds.
    fn ask(&mut self, window: isize, title: &str, site: bool, again: u64) {
        let same = self.asked.get(&window).filter(|a| a.title == title);
        if same.is_some_and(|a| (a.site || !site) && self.now - a.last < again) {
            return;
        }
        let first = same.map_or(self.now, |a| a.first);
        self.asked.insert(window, Asked { title: title.to_string(), site, first, last: self.now });
        self.scout.ask(Question { window, title: title.to_string(), ask_site: site });
    }

    /// What is known about a page, if anything.
    fn look(&mut self, front: &Front, title: &str, site: bool) -> Option<Page> {
        let window = front.window as isize;
        let seen = self.seen.get(&window).filter(|s| s.is_about(window, title));
        let fresh = seen.is_some_and(|s| s.is_fresh(self.now) && !(site && matches!(&s.answer.page, Page::Site(host, None) if !sites::is_decided(host) && mood::known_site(host).is_none())));
        // Reading costs little, and what a site says about itself is remembered. A new page may still change.
        let again = if seen.is_none_or(|s| s.is_new(self.now)) { ASK_NEW_MS } else { ASK_AGAIN_MS };
        let page = seen.map(|s| s.answer.page.clone());
        if !fresh {
            self.ask(window, title, site, again);
        }
        page
    }

    /// What a page is. The address decides, because titles can say anything: a project of yours on
    /// localhost may well be called "Discord".
    fn judge_page(&mut self, front: &Front) -> Activity {
        let by_title = mood::classify(front.exe(), &front.title);
        // In the evening it is nobody's business what you look at.
        if !mood::is_working_hour(this_hour()) {
            return by_title;
        }
        // The window of a web app is only for this one site and says so from the start, long before the page is there.
        let as_app = mood::classify_web_app(&front.title);
        if mood::forbidden(as_app, this_hour()) && is_web_app(front.window) {
            return as_app;
        }
        let title = mood::page_title(&front.title);
        let guess = self.lessons.read(&title);
        let Some(page) = self.look(front, &title, guess.learn < LEARNING) else {
            let silent = self.asked.get(&(front.window as isize)).is_some_and(|a| self.now - a.first > NO_ANSWER_MS);
            return if silent || by_title == Activity::Work { by_title } else { Activity::Unknown };
        };
        match &page {
            Page::Local => Activity::Work,
            Page::Video(v) => {
                let rule = rules::channel(&v.channel);
                let said = self.rules.get(&rule);
                self.guessed = Some(Guessed { rule, name: v.channel.clone(), words: v.words() });
                judge_video(&page, &title, said, &self.lessons)
            }
            Page::Site(site, about) => match mood::known_site(site) {
                // The start page is fine for a short search, but not to live there.
                Some(Activity::YouTube) if mood::video_title(&front.title).is_none() && (self.feed.is_full() || self.coach.progress().is_some()) => for_fun(Group::YouTube, false),
                Some(known) => known,
                None if sites::is_institution(site) => Activity::Work,
                None if sites::known_fun(site).is_some() && self.rules.get(&rules::site(site)).is_none() => {
                    self.guessed = Some(Guessed { rule: rules::site(site), name: site.clone(), words: title });
                    Activity::Fun
                }
                None => {
                    let rule = rules::site(site);
                    let said = self.rules.get(&rule);
                    self.guessed = Some(Guessed { rule, name: site.clone(), words: title });
                    let words = about.as_ref().map(|a| self.lessons.read(&a.words).fun);
                    match said {
                        Some(true) => Activity::Work,
                        Some(false) => Activity::Fun,
                        None if video::is_fun(guess.fun, words) => for_fun(Group::Other, false),
                        // Shopping is allowed, but it is not work.
                        None if sites::is_known_shop(site) => Activity::Unknown,
                        None if guess.learn < LEARNING && about.as_ref().is_some_and(|a| video::is_a_shop(a, &self.lessons)) => Activity::Unknown,
                        None => Activity::Work,
                    }
                }
            },
            Page::Unknown => match mood::video_title(&front.title) {
                Some(name) => for_fun(Group::YouTube, video::may_stay(&page, &name, &self.lessons)),
                None => by_title,
            },
        }
    }

    /// What you are doing. Things that are on no list are looked at more closely.
    fn judge(&mut self, front: &Front) -> Activity {
        let activity = mood::classify(front.exe(), &front.title);
        // While her menu is open she is in front herself. That must not replace what you want to correct.
        if front.is("eyes-on-me.exe") {
            return activity;
        }
        if front.is_browser() {
            return self.judge_page(front);
        }
        if let Some(chosen) = mood::chosen_app(front.exe()) {
            return chosen;
        }
        match activity {
            // Store apps all share one program, so only the title says what they are.
            Activity::Unknown if front.is("ApplicationFrameHost.exe") && sites::is_fun_app(&front.title) => for_fun(Group::Games, false),
            Activity::Unknown if !front.path.is_empty() && !front.path.to_lowercase().contains("\\windows\\") => {
                let rule = rules::app(&front.path);
                let known = self.rules.get(&rule);
                let name = front.exe().trim_end_matches(".exe").to_string();
                if self.guessed.as_ref().is_none_or(|g| g.rule != rule) {
                    self.guessed = Some(Guessed { rule, name, words: apps::describe(&front.path) });
                }
                match known {
                    Some(true) => Activity::Work,
                    Some(false) => Activity::Fun,
                    None => match self.apps.judge(&front.path, &self.lessons) {
                        Verdict::Fun | Verdict::Game => for_fun(Group::Games, false),
                        Verdict::Work => Activity::Work,
                        Verdict::Fine => activity,
                    },
                }
            }
            _ => activity,
        }
    }

    /// Closes something banned as soon as you can see it. `in_front` means that you are using it.
    unsafe fn guard(&mut self, window: HWND, in_front: bool) {
        if window.is_null() || !in_front && !is_open(window) {
            return;
        }
        let front = describe(window);
        let hour = this_hour();
        let browser = front.is_browser();
        if !in_front && !browser && !mood::must_close(front.exe(), hour) {
            return; // other programs only matter while you use them
        }
        // A program's question whether to save belongs to its window, and must not be closed while you answer it.
        let id = if browser { window } else { GetAncestor(window, GA_ROOTOWNER) } as isize;
        if browser && self.swept.keys().any(|(w, name)| *w == id && mood::is_title_of(&front.title, name)) {
            return; // she is just closing this one herself, you have not opened it
        }
        let guessed = self.guessed.clone();
        let activity = self.judge(&front);
        journal::trace(|| format!("window {id:x} front {in_front} {activity:?} {} | {}", front.exe(), front.title.chars().take(50).collect::<String>()));
        if !in_front {
            self.guessed = guessed; // corrections are about what you use
        }
        if self.closing.get(&id).is_some_and(|&when| self.now.saturating_sub(when) < CLOSE_AGAIN_MS) {
            return; // it has just been told
        }
        if mood::forbidden(activity, hour) {
            self.alert_until = self.now + ALERT_MS; // she watches it until it is gone
        }
        // The button did not work just now. The keyboard only reaches the window in front.
        let by_keyboard = in_front && self.by_keyboard.get(&id).is_some_and(|&when| self.now.saturating_sub(when) < BY_KEYBOARD_MS);
        let mut gently = false;
        let closed = if mood::must_close(front.exe(), hour) {
            close_program(front.exe())
        } else if !mood::forbidden(activity, hour) {
            return;
        } else if browser && is_web_app(front.window) {
            PostMessageW(front.window, WM_CLOSE, 0, 0) != 0
        } else if browser && !self.is_certain(&front) {
            return; // the page is being read
        } else if browser && !in_front && !self.seen.get(&id).is_some_and(|s| s.answer.certain && s.answer.visible) {
            return; // behind other windows it does not disturb
        } else if let Some(address) = self.seen.get(&id).filter(|s| browser && s.answer.certain && !by_keyboard).map(|s| s.answer.address.clone()) {
            self.scout.close(id, &address);
            true
        } else if browser {
            if !in_front || !close_tab(front.window, &front.title) {
                return; // not a safe moment, try again in an instant
            }
            true
        } else if self.apps.judge(&front.path, &self.lessons) == Verdict::Game && settings::get().own_app(front.exe()).is_none() {
            close_program(front.exe())
        } else {
            // She could be wrong, so be gentle: the program may still ask you to save.
            gently = true;
            PostMessageW(front.window, WM_CLOSE, 0, 0) != 0
        };
        journal::trace(|| format!("told window {id:x} to close: {closed}"));
        // Ctrl+W hits whatever is there, so a slow browser must not be told twice.
        let pause = if by_keyboard { CLOSE_PAUSE_MS - CLOSE_AGAIN_MS } else if gently { GENTLE_PAUSE_MS } else { 0 };
        self.closing.insert(id, self.now + pause);
        let what = if browser { mood::page_title(&front.title) } else { front.exe().to_string() };
        if !self.offences.is_new(&what, self.now) {
            return;
        }
        // Opening it again and again must not cut every sentence short.
        let speaking = self.now < self.anger_until && self.speech.is_some();
        self.anger_until = self.now + ANGER_MS;
        (self.joy_until, self.pet_until) = (0, 0);
        self.companion.caught();
        self.gesture = Some((Gesture::Wag, self.now));
        self.day.caught += 1;
        let address = self.seen.get(&id).map(|s| s.answer.address.clone()).filter(|a| browser && !a.is_empty() && !a.starts_with("about:"));
        let remark = self.temptations.caught(Temptation::of(activity, address.as_deref().unwrap_or(if browser { &front.title } else { front.exe() }), browser), self.day.date, self.said_count);
        let kind = if let Activity::Later(_) = activity { "Later".to_string() } else { format!("{activity:?}") };
        journal::note(&format!("{} {kind}: {} | {}", if closed { "closed" } else { "could not close" }, front.exe(), mood::title_for_diary(&front.title)));
        let usual = self.stamina.usual();
        if let Some(worked) = self.stamina.slipped() {
            journal::note(&format!("  that was after {} min of work{}", worked / 60, usual.map_or(String::new(), |u| format!(", usually it is {}", u / 60))));
            let _ = fs::write(stamina_path(), self.stamina.write());
        }
        let calm = cfg!(debug_assertions) && std::env::var_os("TEST_CALM").is_some(); // no sprints while measuring
        if self.visible && !calm && self.coach.strike(self.now / 1000, settings::get().strikes as usize) {
            journal::note("a sprint begins");
            self.say(sprint::START);
            self.gesture = Some((Gesture::Lean, self.now));
            self.return_to_work();
        } else if !speaking && (!closed || self.now >= self.next_scolding) {
            self.next_scolding = self.now + if closed { SCOLD_PAUSE_MS } else { NAG_MS };
            let feed = activity == Activity::Fun && mood::classify(front.exe(), &front.title) == Activity::YouTube && mood::video_title(&front.title).is_none();
            self.say(if !closed { mood::CANNOT_CLOSE } else if feed { mood::ENOUGH_FEED[0] } else { remark });
            self.said_count += 1;
        }
        self.spoken_mood = Mood::Angry;
    }

    unsafe fn start_rest(&mut self, due: Due) {
        let steps = match due {
            Due::Short => {
                self.breaks_taken += 1;
                exercise::SHORT[(self.breaks_taken - 1) % exercise::SHORT.len()]
            }
            Due::Long => exercise::LONG,
        };
        journal::note(if due == Due::Short { "break: eye exercises" } else { "break: stand up" });
        if self.watching_video {
            media::stop();
        }
        self.rest = Some(Rest { session: Session::new(steps, self.now as u32), moment: None, orders: draw::Orders::default(), shown: None, glow: (Glow::Calm, self.now), arrow: None, started: self.now, last: self.now, escape_since: None, tapping: true, next_keyboard: self.now + 500, before: GetForegroundWindow() });
        let (x, y) = (GetSystemMetrics(SM_XVIRTUALSCREEN), GetSystemMetrics(SM_YVIRTUALSCREEN));
        let (w, h) = (GetSystemMetrics(SM_CXVIRTUALSCREEN), GetSystemMetrics(SM_CYVIRTUALSCREEN));
        SetLayeredWindowAttributes(self.curtain, 0, 0, LWA_ALPHA);
        SetWindowPos(self.curtain, HWND_TOPMOST, x, y, w, h, SWP_SHOWWINDOW);
        take_keyboard(self.curtain);
        self.gesture = Some((Gesture::Beckon, self.now));
    }

    /// Runs every frame during a break.
    unsafe fn guide_rest(&mut self) {
        let listening = self.speech.as_ref().is_some_and(|s| self.now < s.ends());
        let Some(rest) = &mut self.rest else { return };
        let darkness = ((self.now - rest.started) * DARKNESS / 1_000).min(DARKNESS);
        SetLayeredWindowAttributes(self.curtain, 0, darkness as u8, LWA_ALPHA);

        let escape = GetAsyncKeyState(VK_ESCAPE as i32) < 0;
        rest.escape_since = if escape { rest.escape_since.or(Some(self.now)) } else { None };
        if rest.escape_since.is_some_and(|since| self.now - since >= ESCAPE_MS) {
            journal::note("break ended by holding Esc");
            self.day.skipped += 1;
            self.end_rest();
            self.breaks.postpone(break_plan());
            self.say(mood::BREAK_ESCAPED);
            return;
        }

        let area = work_area();
        let (w, h) = ((area.right - area.left) as f32, (area.bottom - area.top) as f32);
        let down = [VK_SPACE, VK_LBUTTON].iter().any(|&k| GetAsyncKeyState(k as i32) < 0);
        let arrow = [(VK_LEFT, Side::Left), (VK_RIGHT, Side::Right), (VK_UP, Side::Up), (VK_DOWN, Side::Down)].into_iter().find(|a| GetAsyncKeyState(a.0 as i32) < 0).map(|a| a.1);
        let you = You {
            aspect: w / h,
            still: still_secs(),
            tapped: down && !rest.tapping,
            held: down,
            arrow: arrow.filter(|_| arrow != rest.arrow),
            listening,
        };
        (rest.tapping, rest.arrow) = (down, arrow);
        // Your taps must not end up in the document behind the dark screen.
        if self.now >= rest.next_keyboard {
            rest.next_keyboard = self.now + 500;
            if GetForegroundWindow() != self.curtain {
                take_keyboard(self.curtain);
            }
        }
        let dt = ((self.now - rest.last) as f32 / 1000.0).min(0.2) * test_speed();
        rest.last = self.now;
        match rest.session.tick(dt, &you) {
            Next::Go(moment) => {
                let say = moment.say;
                if let Show::Light { glow, .. } = moment.show {
                    if glow != rest.glow.0 {
                        rest.glow = (glow, self.now);
                    }
                }
                if let Some(kind) = rest.session.kind() {
                    let secs = moment.left.ceil() as u32;
                    rest.orders.key = kind.key();
                    rest.orders.left = if kind.is_counted() { format!("{secs}\u{d7}") } else { format!("{}:{:02}", secs / 60, secs % 60) };
                    rest.orders.hearts = (moment.done * draw::HEARTS as f32) as u32;
                }
                rest.orders.pressed = down || arrow.is_some();
                if let Some(line) = say {
                    rest.orders.text = line.to_string();
                }
                rest.moment = Some(moment);
                if say.is_some() && rest.session.kind() == Some(Kind::CloseEyes) {
                    self.gesture = Some((Gesture::Hush, self.now));
                }
                if let Some(line) = say {
                    self.text = line.to_string();
                    self.speak(line);
                }
                self.draw_orders(&area);
            }
            Next::Over(mistakes) => {
                let perfect = mistakes == 0;
                journal::note(&format!("break done, mistakes: {mistakes}"));
                self.end_rest();
                self.day.breaks += 1;
                self.day.perfect += perfect as u32;
                self.companion.earn(BREAK_COINS);
                let _ = write_save(&self.companion);
                // Following every step is the least she expects, so there is praise, but no petting.
                self.say(exercise::verdict(mistakes, self.breaks_taken));
                self.gesture = Some((if perfect { Gesture::Wink } else { Gesture::Wag }, self.now));
            }
        }
    }

    /// The card with her orders, on the left side of the dark screen. Only painted again after a change.
    unsafe fn draw_orders(&mut self, area: &RECT) {
        let Some(rest) = self.rest.as_mut().filter(|r| r.shown.as_ref() != Some(&r.orders)) else { return };
        let (w, h) = ((area.right - area.left) as f32, (area.bottom - area.top) as f32);
        let scale = (w * 0.27 / draw::ORDERS.0).min(h * 0.4 / draw::ORDERS.1);
        let Some(mut map) = Pixmap::new((draw::ORDERS.0 * scale) as u32, (draw::ORDERS.1 * scale) as u32) else { return };
        rest.orders.paint(&mut map, scale);
        show(self.orders, &map, (area.left + (w * 0.035) as i32, area.top + (h * 0.3) as i32), scale, &rest.orders.labels());
        rest.shown = Some(rest.orders.clone());
        if IsWindowVisible(self.orders) == 0 {
            SetWindowPos(self.orders, HWND_TOPMOST, 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_SHOWWINDOW);
        }
    }

    unsafe fn end_rest(&mut self) {
        if let Some(rest) = self.rest.take() {
            // Hand the keyboard back while we still have it.
            if IsWindow(rest.before) != 0 {
                SetForegroundWindow(rest.before);
            }
            ShowWindow(self.light, SW_HIDE);
            ShowWindow(self.orders, SW_HIDE);
            ShowWindow(self.curtain, SW_HIDE);
            // Not into a call that has just begun
            if !self.in_call {
                media::go_on();
            }
        }
    }

    fn picked(&mut self, item: usize) {
        match item {
            MENU_LATER => {
                if self.night.extend() {
                    journal::note("15 more minutes");
                    self.say(night::GRANTED);
                }
            }
            MENU_FIVE => {
                journal::note("only five minutes");
                self.coach.five(self.now / 1000);
                self.say(sprint::FIVE_START);
                self.gesture = Some((Gesture::Beckon, self.now));
            }
            MENU_FREE if FREE.load(Relaxed) => self.free_until = self.now, // you want to go on with your work
            MENU_FREE if self.day.free < FREE_TIMES => {
                journal::note("free time");
                self.day.free += 1;
                let _ = fs::write(day_path(), self.day.write());
                FREE.store(true, Relaxed);
                (self.free_until, self.free_ends) = (self.now + FREE_MS, false);
                self.coach.stop();
                self.say(mood::FREE);
                self.gesture = Some((Gesture::Wink, self.now));
            }
            MENU_FREE => {}
            MENU_PROMISE => {
                if let Some((what, done)) = self.day.promise.clone() {
                    self.promise(what, !done);
                    if !done {
                        journal::note("a promise is kept");
                        self.say(mood::KEPT);
                        self.gesture = Some((Gesture::Kiss, self.now));
                    }
                }
            }
            MENU_REPORT => self.give_report(),
            MENU_START => keeper::start_with_windows(!keeper::starts_with_windows()),
            MENU_HIDE => {
                self.hidden_until = self.now + HIDE_MS;
                self.show_off_duty = false;
            }
            MENU_SHOW => {
                self.hidden_until = 0;
                self.show_in_call = self.in_call;
                self.show_off_duty = self.off_duty;
            }
            MENU_FOR_WORK | MENU_DISTRACTS => {
                if let Some(Guessed { rule, name, words }) = self.guessed.clone() {
                    journal::note(&format!("you said: {name} {}", if item == MENU_FOR_WORK { "is for work" } else { "distracts me" }));
                    // If the file cannot be written, the rule still counts until she quits.
                    let _ = self.rules.set(&rule, &words, item == MENU_FOR_WORK, &rules_path());
                    self.lessons = self.rules.lessons();
                    self.apps.forget();
                    if item == MENU_FOR_WORK {
                        self.coach.forgive();
                    }
                    self.say(mood::RULE_LEARNED);
                }
            }
            MENU_TREAT.. => self.buy(&TREATS[item - MENU_TREAT]),
            MENU_GIFT.. => self.buy(&GIFTS[item - MENU_GIFT]),
            _ => {
                let dance = item - MENU_DANCE;
                let new = !self.companion.owns(dance);
                if self.companion.choose(dance, DANCES[dance].1) {
                    if new {
                        self.delight(mood::NEW_DANCE);
                    } else {
                        self.joy_until = self.now + JOY_MS; // show it
                    }
                }
            }
        }
    }

    /// Whether you may quit now. In working hours she wants you to think about it first.
    fn wants_to_leave(&mut self) -> bool {
        let working = mood::is_working_hour(this_hour());
        match self.leaving.ask(self.now, working, think_ms()) {
            Reply::Go => {
                journal::note("you quit");
                true
            }
            Reply::Wait(left) => {
                if left == think_ms() {
                    journal::note("you asked to quit in working hours");
                    self.say(mood::THINK_ABOUT_IT);
                }
                false
            }
        }
    }

    fn buy(&mut self, reward: &mood::Reward) {
        if self.companion.pay(reward.price) {
            self.delight(reward.thanks);
        }
    }

    fn delight(&mut self, text: &'static str) {
        self.joy_until = self.now + JOY_MS;
        self.say(text);
    }

    /// Something nice to hear, but nothing you need. Mostly she keeps it to herself: every word costs you your thought.
    fn chat(&mut self, text: &str) {
        let pause = settings::get().talk as u64 * 60_000;
        if pause == 0 || self.now < self.next_chat || self.now < self.quiet_at || self.watching_video || self.report.is_some() || self.is_hidden() {
            return;
        }
        self.next_chat = self.now + pause;
        self.said_count += 1;
        self.say(text);
    }

    fn say(&mut self, text: &str) {
        journal::trace(|| "says something".into());
        let text = mood::for_you(text, settings::get().call);
        self.text = text.to_string();
        self.speak(text);
        let spoken = self.speech.as_ref().map_or(0, |s| s.ends() + 1_000);
        self.quiet_at = spoken.max(self.now + BUBBLE_MS);
    }

    fn speak(&mut self, text: &str) {
        if self.is_hidden() || is_unseen() {
            return;
        }
        self.speech = voice::say(mood::for_you(text, settings::get().call), self.now);
        self.silent = voice::is_silent();
    }
}

/// Makes exercises shorter, to try a whole break in seconds.
fn test_speed() -> f32 {
    #[cfg(debug_assertions)]
    if let Some(speed) = std::env::var("TEST_SPEED").ok().and_then(|s| s.parse().ok()) {
        return speed;
    }
    1.0
}

/// The room around her in her picture, so that she stands close to the letter.
const LETTER_OVERLAP: f32 = 85.0;

/// Nearly as high as the screen, and together with her in the middle of it. Also gives the size of one unit.
fn letter_place(area: &RECT) -> (RECT, f32) {
    let (w, h) = ((area.right - area.left) as f32, (area.bottom - area.top) as f32);
    let scale = (h * 0.9 / letter::SIZE.1).min(w * 0.5 / letter::SIZE.0).max(0.1);
    let (width, height) = (letter::SIZE.0 * scale, letter::SIZE.1 * scale);
    let her = (draw::WIDTH - 2.0 * LETTER_OVERLAP) * fitting_scale(area);
    let left = area.left + ((w - width - her) / 2.0).max(0.0) as i32;
    let top = area.top + ((h - height) / 2.0) as i32;
    (RECT { left, top, right: left + width as i32, bottom: top + height as i32 }, scale)
}

/// Copies a row of pixels. Windows wants blue first. All four bytes at once, because this runs for every pixel of her.
fn copy_row(to: &mut [u8], from: &[u8]) {
    for (to, from) in to.chunks_exact_mut(4).zip(from.chunks_exact(4)) {
        let p = u32::from_le_bytes([from[0], from[1], from[2], from[3]]);
        to.copy_from_slice(&(p & 0xff00_ff00 | p >> 16 & 0xff | (p & 0xff) << 16).to_le_bytes());
    }
}

/// Left, top, right and bottom of what is painted. In steps, so that the window does not change its size all the time.
fn filled(map: &Pixmap) -> [usize; 4] {
    const STEP: usize = 32;
    let (w, h) = (map.width() as usize, map.height() as usize);
    let is_painted = |pixels: &[u8]| pixels.iter().fold(0, |all, b| all | b) != 0;
    let (mut left, mut right, mut top, mut bottom) = (w, 0, h, 0);
    for (y, row) in map.data().chunks_exact(w * 4).enumerate() {
        // Only the empty edges are looked at: from both sides until something is painted.
        let Some(first) = row.chunks(STEP * 4).position(is_painted) else { continue };
        let last = row.chunks(STEP * 4).rposition(is_painted).unwrap_or(first);
        (left, right) = (left.min(first * STEP), right.max(((last + 1) * STEP).min(w)));
        (top, bottom) = (top.min(y / STEP * STEP), ((y / STEP + 1) * STEP).min(h));
    }
    if left >= right { [0, 0, 1, 1] } else { [left, top, right, bottom] }
}

/// Writes the labels on a picture and hands over the result, as Windows sees it. False if a text was too long.
unsafe fn with_labels(map: &Pixmap, scale: f32, labels: &[Label], then: impl FnOnce(HDC, &[u8])) -> bool {
    with_part(map, [0, 0, map.width() as usize, map.height() as usize], scale, labels, then)
}

/// A picture as Windows wants it, kept for the next one. Asking for a new one 60 times a second costs more than
/// painting on it. Only the thread that shows her keeps one.
struct Sheet {
    dc: HDC,
    bitmap: HBITMAP,
    old: HGDIOBJ,
    bits: *mut u8,
    size: (u32, u32),
}

impl Sheet {
    unsafe fn new(size: (u32, u32)) -> Option<Sheet> {
        let mut info: BITMAPINFO = zeroed();
        info.bmiHeader.biSize = size_of::<BITMAPINFOHEADER>() as u32;
        info.bmiHeader.biWidth = size.0 as i32;
        info.bmiHeader.biHeight = -(size.1 as i32); // top row first
        info.bmiHeader.biPlanes = 1;
        info.bmiHeader.biBitCount = 32;
        let (dc, mut bits) = (CreateCompatibleDC(null_mut()), null_mut());
        let bitmap = CreateDIBSection(dc, &info, DIB_RGB_COLORS, &mut bits, null_mut(), 0);
        if bitmap.is_null() {
            DeleteDC(dc);
            return None;
        }
        Some(Sheet { dc, bitmap, old: SelectObject(dc, bitmap), bits: bits as *mut u8, size })
    }

    /// Takes over a part of a picture of the same size. The rest stays as it was.
    unsafe fn take(&mut self, map: &Pixmap, [left, top, right, bottom]: [usize; 4]) {
        GdiFlush(); // Windows may still be reading the picture before
        let row = self.size.0 as usize * 4;
        let out = std::slice::from_raw_parts_mut(self.bits, row * self.size.1 as usize);
        for (to, from) in out.chunks_exact_mut(row).zip(map.data().chunks_exact(row)).take(bottom).skip(top) {
            copy_row(&mut to[left * 4..right * 4], &from[left * 4..right * 4]);
        }
    }
}

impl Drop for Sheet {
    fn drop(&mut self) {
        unsafe {
            SelectObject(self.dc, self.old);
            DeleteObject(self.bitmap);
            DeleteDC(self.dc);
        }
    }
}

/// The same for a part of the picture. Labels need all of it.
unsafe fn with_part(map: &Pixmap, [left, top, right, bottom]: [usize; 4], scale: f32, labels: &[Label], then: impl FnOnce(HDC, &[u8])) -> bool {
    let (w, h) = ((right - left) as i32, (bottom - top) as i32);
    let mut info: BITMAPINFO = zeroed();
    info.bmiHeader.biSize = size_of::<BITMAPINFOHEADER>() as u32;
    info.bmiHeader.biWidth = w;
    info.bmiHeader.biHeight = -h; // top row first
    info.bmiHeader.biPlanes = 1;
    info.bmiHeader.biBitCount = 32;

    let dc = CreateCompatibleDC(null_mut());
    let mut bits = null_mut();
    let bitmap = CreateDIBSection(dc, &info, DIB_RGB_COLORS, &mut bits, null_mut(), 0);
    if bitmap.is_null() {
        DeleteDC(dc);
        return false;
    }
    let old_bitmap = SelectObject(dc, bitmap);
    let out = std::slice::from_raw_parts_mut(bits as *mut u8, w as usize * h as usize * 4);
    let rows = map.data().chunks_exact(map.width() as usize * 4).skip(top);
    for (to, from) in out.chunks_exact_mut(w as usize * 4).zip(rows) {
        copy_row(to, &from[left * 4..right * 4]);
    }

    let mut fits = true;
    SetGraphicsMode(dc, GM_ADVANCED); // allows turned text
    SetBkMode(dc, TRANSPARENT as _);
    for label in labels.iter().filter(|l| !l.text.is_empty()) {
        let [left, top, right, bottom] = label.area.map(|v| (v * scale) as i32);
        let (weight, name) = match label.font {
            Font::Bold => (FW_SEMIBOLD, w!("Segoe UI")),
            Font::Pen => (FW_BOLD, w!("Segoe Script")),
            Font::Note => (FW_NORMAL, w!("Segoe Print")),
            Font::NoteBold => (FW_BOLD, w!("Segoe Print")),
        };
        let font = CreateFontW(-(label.size * scale) as i32, 0, 0, 0, weight as i32, 0, 0, 0, DEFAULT_CHARSET as _, 0, 0, ANTIALIASED_QUALITY as _, 0, name);
        let old_font = SelectObject(dc, font);
        SetTextColor(dc, label.rgb.swap_bytes() >> 8); // Windows wants blue first
        let (sin, cos) = label.turn.to_radians().sin_cos();
        let (x, y) = ((left + right) as f32 / 2.0, (top + bottom) as f32 / 2.0);
        SetWorldTransform(dc, &XFORM { eM11: cos, eM12: sin, eM21: -sin, eM22: cos, eDx: x - x * cos + y * sin, eDy: y - x * sin - y * cos });
        let how = DT_WORDBREAK | DT_NOCLIP | if label.align == Align::Left { DT_LEFT } else { DT_CENTER };
        let mut area = RECT { left, top, right, bottom };
        let height = write(dc, label.text, &mut area, how | DT_CALCRECT);
        let fit = height <= bottom - top && area.right - area.left <= right - left;
        #[cfg(test)]
        if !fit {
            println!("too long: {:?} needs {} x {height}, has {} x {}", label.text, area.right - area.left, right - left, bottom - top);
        }
        fits &= fit;
        let top_pad = if label.align == Align::Middle { (bottom - top - height) / 2 } else { 0 };
        let mut area = RECT { left, top: top + top_pad, right, bottom };
        write(dc, label.text, &mut area, how);
        SelectObject(dc, old_font);
        DeleteObject(font);
    }
    GdiFlush();
    // Writing clears the transparency, so take it from the picture again.
    if !labels.is_empty() {
        for (to, from) in out.chunks_exact_mut(4).zip(map.data().chunks_exact(4)) {
            to[3] = from[3];
        }
    }
    then(dc, out);
    SelectObject(dc, old_bitmap);
    DeleteObject(bitmap);
    DeleteDC(dc);
    fits
}

/// Puts the picture on screen with real transparency.
unsafe fn show(hwnd: HWND, map: &Pixmap, pos: (i32, i32), scale: f32, labels: &[Label]) {
    // The empty space around her would be more work than she is.
    let part = if labels.is_empty() { filled(map) } else { [0, 0, map.width() as usize, map.height() as usize] };
    with_part(map, part, scale, labels, |dc, _| unsafe { put_on_screen(hwnd, dc, part, pos, (0, 0)) });
}

/// `part` is what is shown of the whole picture, and `from` is where that lies on the bitmap.
unsafe fn put_on_screen(hwnd: HWND, dc: HDC, part: [usize; 4], pos: (i32, i32), from: (usize, usize)) {
    let [left, top, right, bottom] = part.map(|v| v as i32);
    let at = POINT { x: pos.0 + left, y: pos.1 + top };
    let size = SIZE { cx: right - left, cy: bottom - top };
    let from = POINT { x: from.0 as i32, y: from.1 as i32 };
    let blend = BLENDFUNCTION { BlendOp: AC_SRC_OVER as u8, BlendFlags: 0, SourceConstantAlpha: 255, AlphaFormat: AC_SRC_ALPHA as u8 };
    SetWorldTransform(dc, &XFORM { eM11: 1.0, eM12: 0.0, eM21: 0.0, eM22: 1.0, eDx: 0.0, eDy: 0.0 });
    UpdateLayeredWindow(hwnd, null_mut(), &at, &size, dc, &from, 0, &blend, ULW_ALPHA);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn writes_any_text() {
        unsafe {
            let dc = CreateCompatibleDC(null_mut());
            let mut area = RECT { left: 0, top: 0, right: 200, bottom: 200 };
            assert_eq!(write(dc, "", &mut area, DT_LEFT | DT_WORDBREAK), 0);
            assert!(write(dc, "Світло — 0:12", &mut area, DT_LEFT | DT_WORDBREAK) > 0);
            DeleteDC(dc);
        }
    }

    /// Every order must fit on its card. Saved to target/orders.png, together with the light.
    #[test]
    fn orders_fit_their_card() {
        let scale = 1.6;
        let (w, h) = ((draw::ORDERS.0 * scale) as u32, (draw::ORDERS.1 * scale) as u32);
        let mut sheet = Pixmap::new(w * 3, h + 240).unwrap();
        sheet.fill(tiny_skia::Color::from_rgba8(30, 22, 38, 255));
        let kinds = exercise::SHORT.into_iter().chain([exercise::LONG]).flatten().map(|s| s.kind.key());
        for (i, ((text, _), key)) in exercise::lines().into_iter().zip(kinds.cycle()).enumerate() {
            let orders = draw::Orders { text: text.to_string(), key, pressed: i % 3 == 1, hearts: i as u32 % 11, left: ["0:24", "15\u{d7}", "5:00"][i % 3].to_string() };
            let mut map = Pixmap::new(w, h).unwrap();
            orders.paint(&mut map, scale);
            let mut written = map.clone();
            let fits = unsafe {
                with_labels(&map, scale, &orders.labels(), |_, out| {
                    written.data_mut().chunks_exact_mut(4).zip(out.chunks_exact(4)).for_each(|(to, from)| to.copy_from_slice(&[from[2], from[1], from[0], from[3]]));
                })
            };
            assert!(fits, "{text}");
            if i < 3 {
                sheet.draw_pixmap((i as u32 * w) as i32, 0, written.as_ref(), &tiny_skia::PixmapPaint::default(), tiny_skia::Transform::identity(), None);
            }
        }
        for (i, (glow, age)) in [(Glow::Calm, 1.0), (Glow::Heart, 0.12), (Glow::Heart, 0.5), (Glow::Caught, 0.12), (Glow::Caught, 0.3), (Glow::Missed, 0.2)].into_iter().enumerate() {
            let mut map = Pixmap::new(240, 240).unwrap();
            draw::light(&mut map, 1.6, glow, age, 1.0);
            sheet.draw_pixmap(40 + i as i32 * 260, h as i32, map.as_ref(), &tiny_skia::PixmapPaint::default(), tiny_skia::Transform::identity(), None);
        }
        sheet.save_png("target/orders.png").unwrap();
    }

    /// Every letter she can write must fit on its paper. Some are saved to target/letters.png, to look at.
    #[test]
    fn letters_fit_their_paper() {
        let scale = 1.4;
        let (w, h) = ((letter::SIZE.0 * scale) as u32, (letter::SIZE.1 * scale) as u32);
        let mut sheet = Pixmap::new(w * 4, h).unwrap();
        let mut all_fit = true;
        for (i, (worked, caught)) in [(24_000, 0), (13_000, 3), (4_500, 9), (0, 0), (18_000, 1), (7_300, 12), (86_400, 10_000)].into_iter().enumerate() {
            let day = Day { date: 20260929 + i as u32 % 2, worked, caught, breaks: 5, perfect: 4, skipped: caught, sprints: caught / 3, promise: (i > 2).then(|| ("WWWW a very long promise that never ends".into(), i == 4)), ..Day::default() }; let day = Day { trend: if caught > 2 { memory::Trend::Worse } else { memory::Trend::Better }, ..day };
            let letter = Letter::new(&day, [settings::Call::Boy, settings::Call::Girl, settings::Call::Darling][i % 3]);
            let step = Step::at(letter.row_count(), Part::Closing, 99_250);
            let mut map = letter::paper(scale).unwrap();
            letter.paint(&mut map, scale, step);
            let write = |map: &Pixmap, labels: &[Label]| {
                let mut written = map.clone();
                let fits = unsafe {
                    with_labels(map, scale, labels, |_, out| {
                        written.data_mut().chunks_exact_mut(4).zip(out.chunks_exact(4)).for_each(|(to, from)| to.copy_from_slice(&[from[2], from[1], from[0], from[3]]));
                    })
                };
                (written, fits)
            };
            let (mut written, fits) = write(&map, &letter.labels(step));
            all_fit &= fits;
            let [left, top, right, bottom] = letter::MOVING;
            let mut moving = Pixmap::new(((right - left) * scale) as u32, ((bottom - top) * scale) as u32).unwrap();
            // Also while the stamp comes down
            for step in [Step::at(letter.row_count(), Part::Verdict, 1_400), step] {
                moving.fill(tiny_skia::Color::TRANSPARENT);
                letter.paint_moving(&mut moving, scale, step);
                let edge = (0..moving.width()).flat_map(|x| [(x, 0), (x, moving.height() - 1)]).chain((0..moving.height()).flat_map(|y| [(0, y), (moving.width() - 1, y)]));
                assert!(edge.into_iter().all(|(x, y)| moving.pixel(x, y).unwrap().alpha() == 0), "the heart is cut off: {day:?}");
            }
            let (moving, fits) = write(&moving, &letter.moving_labels(step));
            all_fit &= fits;
            written.draw_pixmap((left * scale) as i32, (top * scale) as i32, moving.as_ref(), &tiny_skia::PixmapPaint::default(), tiny_skia::Transform::identity(), None);
            assert!(written.data() != map.data(), "something must be written");
            sheet.draw_pixmap((i as u32 * w) as i32, 0, written.as_ref(), &tiny_skia::PixmapPaint::default(), tiny_skia::Transform::identity(), None);
        }
        sheet.save_png("target/letters.png").unwrap();
        assert!(all_fit);
    }

    /// Run with: cargo test --release picture_cost -- --ignored --nocapture
    #[test]
    #[ignore = "a measurement, not a check"]
    fn picture_cost() {
        let scale = 2.02;
        let time = |name: &str, f: &mut dyn FnMut()| {
            let mut ms: Vec<f32> = (0..60).map(|_| { let t = Instant::now(); f(); t.elapsed().as_secs_f32() * 1000.0 }).collect();
            ms.sort_by(f32::total_cmp);
            println!("{name}: {:.1} ms, worst {:.1}", ms[30], ms[59]);
        };
        let mut body = Body::new(vrm::load(HER).unwrap()).unwrap();
        let began = Instant::now();
        let mut gpu = Gpu::new(&body.model, HER, 1528.0).unwrap();
        println!("getting ready: {} ms", began.elapsed().as_millis());
        let mut map = Pixmap::new(745, 1528).unwrap();
        let act = Act { mood: Mood::Happy, dance: None, eyes_closed: 0.0, lips: Default::default(), talking: false, pet: None, point: None, thumb: false, eyes_only: false, blush: 0.0, look: (0.0, 0.0), speed: 0.5, gesture: None, time: 0.0 };
        time("body", &mut || body.update(&act, 0.016));
        time("graphics card", &mut || assert!(!gpu.draw(&body.model, draw::camera(745.0, 1528.0, body.place), draw::LIGHT, body.cheek(), &body.bones, &mut map, 1528.0).unwrap()));
        time("her window's bitmap", &mut || unsafe { with_labels(&map, scale, &[], |_, _| ()); });
        let letter = Letter::new(&Day { date: 20261228, worked: 20_000, sprints: 1, ..Day::default() }, settings::Call::Boy);
        let mut paper = letter::paper(scale).unwrap();
        let all = Step::at(4, Part::Closing, 5_000);
        time("empty paper", &mut || drop(letter::paper(scale)));
        time("letter", &mut || letter.paint(&mut paper, scale, all));
        let mut moving = Pixmap::new(909, 363).unwrap();
        time("heart and stamp", &mut || letter.paint_moving(&mut moving, scale, all));
        time("letter's texts", &mut || unsafe { with_labels(&paper, scale, &letter.labels(all), |_, _| ()); });
    }

    /// The work of this thread for putting one picture on the screen, part by part.
    /// Run with: cargo test showing_cost -- --ignored --nocapture
    #[test]
    #[ignore = "a measurement, not a check"]
    fn showing_cost() {
        let cpu = || unsafe {
            let mut t: [windows_sys::Win32::Foundation::FILETIME; 4] = zeroed();
            let [a, b, kernel, user] = &mut t;
            GetThreadTimes(GetCurrentThread(), a, b, kernel, user);
            let ms = |f: &windows_sys::Win32::Foundation::FILETIME| ((f.dwHighDateTime as u64) << 32 | f.dwLowDateTime as u64) as f64 / 10_000.0;
            (ms(kernel), ms(user))
        };
        let time = |name: &str, f: &mut dyn FnMut()| {
            const TIMES: usize = 250;
            let (began, before) = (Instant::now(), cpu());
            (0..TIMES).for_each(|_| f());
            let now = cpu();
            println!("{name}: {:.2} ms, CPU {:.2} ms in Windows and {:.2} ms in the program", began.elapsed().as_secs_f64() * 1000.0 / TIMES as f64, (now.0 - before.0) / TIMES as f64, (now.1 - before.1) / TIMES as f64);
        };
        unsafe {
            let style = WS_EX_LAYERED | WS_EX_TRANSPARENT | WS_EX_NOACTIVATE | WS_EX_TOOLWINDOW;
            let window = CreateWindowExW(style, w!("STATIC"), w!(""), WS_POPUP | WS_VISIBLE, 0, 0, 0, 0, null_mut(), null_mut(), null_mut(), null());
            let picture = Pixmap::load_png("target/truth/cost-857.png").unwrap();
            let (w, h) = (picture.width() as usize, picture.height() as usize);
            // Nearly invisible, so that measuring does not disturb
            let mut faint = picture.clone();
            faint.data_mut().iter_mut().for_each(|b| *b /= 60);
            time("bitmap and colours", &mut || { with_labels(&faint, 2.0, &[], |_, _| ()); });
            time("everything", &mut || show(window, &faint, (0, 0), 2.0, &[]));
            let columns: Vec<usize> = (0..w).filter(|&x| (0..h).any(|y| faint.data()[(y * w + x) * 4 + 3] != 0)).collect();
            let rows: Vec<usize> = (0..h).filter(|&y| faint.data()[y * w * 4..][..w * 4].iter().any(|&b| b != 0)).collect();
            let (left, right, top) = (columns[0], columns[columns.len() - 1] + 1, rows[0]);
            println!("she fills {} x {} of {w} x {h}", right - left, h - top);
            let mut part = Pixmap::new((right - left) as u32, (h - top) as u32).unwrap();
            part.draw_pixmap(-(left as i32), -(top as i32), faint.as_ref(), &tiny_skia::PixmapPaint::default(), tiny_skia::Transform::identity(), None);
            time("only the part she fills", &mut || show(window, &part, (0, 0), 2.0, &[]));
            DestroyWindow(window);
        }
    }

    /// Writes model/eyes-on-me.res: her picture, and what Windows tells about the program. The format is the one that the
    /// resource compiler of Windows writes, so that nobody needs to have it.
    /// Run with: cargo test pack_resources -- --ignored
    #[test]
    #[ignore = "writes a file"]
    fn pack_resources() {
        let number = |out: &mut Vec<u8>, n: u16| out.extend(n.to_le_bytes());
        let pad = |out: &mut Vec<u8>| while out.len() % 4 != 0 { out.push(0) };
        let entry = |out: &mut Vec<u8>, kind: u16, id: u16, data: &[u8]| {
            out.extend((data.len() as u32).to_le_bytes());
            out.extend(32u32.to_le_bytes());
            [0xffff, kind, 0xffff, id].into_iter().for_each(|n| number(out, n));
            out.extend([0; 4]);
            [0x1030, if kind == 0 { 0 } else { 0x409 }].into_iter().for_each(|n| number(out, n));
            out.extend([0; 8]);
            out.extend(data);
            pad(out);
        };
        let mut out = Vec::new();
        entry(&mut out, 0, 0, &[]);
        const SIZES: [u32; 6] = [16, 24, 32, 48, 64, 256];
        let mut group = Vec::new();
        [0, 1, SIZES.len() as u16].into_iter().for_each(|n| number(&mut group, n));
        for (i, size) in SIZES.into_iter().enumerate() {
            let picture = draw::icon(size).unwrap().encode_png().unwrap();
            entry(&mut out, 3, i as u16 + 1, &picture);
            group.extend([size as u8, size as u8, 0, 0]); // 256 is written as 0
            [1, 32].into_iter().for_each(|n| number(&mut group, n));
            group.extend((picture.len() as u32).to_le_bytes());
            number(&mut group, i as u16 + 1);
        }
        entry(&mut out, 14, 1, &group);

        // Everything about the program is a tree of these: length, length of the value, whether it is text, name, value.
        fn node(name: &str, value: &[u8], text: bool, children: &[Vec<u8>]) -> Vec<u8> {
            let mut out = vec![0; 2];
            out.extend((if text { value.len() / 2 } else { value.len() } as u16).to_le_bytes());
            out.extend((text as u16).to_le_bytes());
            out.extend(name.encode_utf16().chain([0]).flat_map(u16::to_le_bytes));
            for part in std::iter::once(value).chain(children.iter().map(|c| c.as_slice())).filter(|p| !p.is_empty()) {
                while out.len() % 4 != 0 { out.push(0) }
                out.extend(part);
            }
            let length = (out.len() as u16).to_le_bytes();
            out[..2].copy_from_slice(&length);
            out
        }
        let version: Vec<u32> = env!("CARGO_PKG_VERSION").split('.').map(|n| n.parse().unwrap()).collect();
        let (high, low) = (version[0] << 16 | version[1], version[2] << 16);
        let fixed: Vec<u8> = [0xfeef04bdu32, 0x10000, high, low, high, low, 0x3f, 0, 0x40004, 1, 0, 0, 0].into_iter().flat_map(u32::to_le_bytes).collect();
        let words = [("FileDescription", "Eyes on Me"), ("ProductName", "Eyes on Me"), ("CompanyName", "Eyes on Me"), ("InternalName", "eyes-on-me"), ("OriginalFilename", "eyes-on-me.exe"), ("FileVersion", env!("CARGO_PKG_VERSION")), ("ProductVersion", env!("CARGO_PKG_VERSION"))];
        let words: Vec<_> = words.iter().map(|(name, value)| node(name, &value.encode_utf16().chain([0]).flat_map(u16::to_le_bytes).collect::<Vec<_>>(), true, &[])).collect();
        let about = node("VS_VERSION_INFO", &fixed, false, &[node("StringFileInfo", &[], true, &[node("040904b0", &[], true, &words)]), node("VarFileInfo", &[], true, &[node("Translation", &[9, 4, 0xb0, 4], false, &[])])]);
        entry(&mut out, 16, 1, &about);
        fs::write("model/eyes-on-me.res", out).unwrap();
    }

    #[test]
    fn makes_an_icon() {
        unsafe {
            let icon = to_icon(&draw::icon(32).unwrap());
            assert!(!icon.is_null());
            assert!(DestroyIcon(icon) != 0);
        }
        draw::icon(256).unwrap().save_png("target/icon.png").unwrap();
    }

    #[test]
    fn hidden_tabs_are_judged_only_when_certain() {
        let (rules, lessons) = (Rules::default(), Lessons::default());
        let site = |host: &str| judge_hidden(&Page::Site(host.into(), None), "Some title", &rules, &lessons);
        assert_eq!([site("x.com"), site("discord.com"), site("chess.com"), site("twitch.tv")], [Activity::Social, Activity::Social, Activity::Later(18), Activity::Fun]);
        for harmless in ["youtube.com", "moodle.ruhr-uni-bochum.de", "github.com", "amazon.de", "example.org"] {
            assert!(!mood::forbidden(site(harmless), 12), "{harmless}");
        }
        assert_eq!(judge_hidden(&Page::Local, "Discord", &rules, &lessons), Activity::Work);
        assert_eq!(judge_hidden(&Page::Unknown, "Instagram", &rules, &lessons), Activity::Work);
    }

    #[test]
    fn walks_softly_and_arrives() {
        for (start, goal, dt) in [(0.0, 900.0, 0.0166), (900.0, -640.0, 0.0166), (-640.0, 0.0, 0.033), (0.0, 30.0, 0.0166), (0.0, 1500.0, 0.1), (5.0, 5.0, 0.0166)] {
            let (mut place, mut speed, mut steps) = (start, 0.0f32, 0);
            while place != goal {
                let before = speed;
                (place, speed) = walk(place, speed, goal, 1.0, 660.0, 1400.0, dt);
                assert!((speed - before).abs() <= 1400.0 * dt + 1.0 || place == goal, "jerks from {before} to {speed}");
                steps += 1;
                assert!(steps < 1000 && speed.abs() <= 661.0, "from {start} to {goal}: at {place}");
            }
            assert_eq!(speed, 0.0);
        }
    }

    /// Pictures that come too quickly are left out, but the last one is always there to paint on, and nothing waits.
    #[test]
    fn screen_never_waits() {
        let screen = Screen::new(null_mut());
        let mut map = Pixmap::new(300, 600).unwrap();
        let began = Instant::now();
        for i in 0..2_000 {
            if i == 1_000 {
                map = Pixmap::new(300, 300).unwrap();
            }
            screen.show(&mut map, (0, 0), 1.0, (i % 2 == 0).then(|| "Hello".to_string()), true);
            assert_eq!((map.width(), map.height()), (300, if i < 1_000 { 600 } else { 300 }));
        }
        assert!(began.elapsed().as_secs() < 5);
    }

    /// What Windows gets must be the picture itself, wherever she is in it, with blue and red changed.
    #[test]
    fn only_empty_space_is_left_out() {
        for (width, height, dots) in [(200, 150, vec![(70, 40), (130, 100)]), (200, 150, vec![(0, 0)]), (200, 150, vec![(199, 149)]), (33, 33, vec![(32, 5), (0, 32)]), (90, 40, vec![])] {
            let mut map = Pixmap::new(width, height).unwrap();
            for &(x, y) in &dots {
                map.data_mut()[(y * width as usize + x) * 4..][..4].copy_from_slice(&[10, 20, 30, 40]);
            }
            let part @ [left, top, right, bottom] = filled(&map);
            assert!(right <= width as usize && bottom <= height as usize && left < right && top < bottom);
            let mut found = Vec::new();
            unsafe {
                with_part(&map, part, 1.0, &[], |_, out| {
                    for (i, p) in out.chunks_exact(4).enumerate().filter(|(_, p)| p[3] != 0) {
                        assert_eq!(p, [30, 20, 10, 40]);
                        found.push((left + i % (right - left), top + i / (right - left)));
                    }
                });
            }
            found.sort();
            let mut dots = dots;
            dots.sort();
            assert_eq!(found, dots);
        }
    }

    #[test]
    fn nothing_of_her_is_on_the_next_screen() {
        let mut map = Pixmap::new(10, 4).unwrap();
        map.fill(tiny_skia::Color::BLACK);
        clear_right_of(&mut map, 6);
        assert!((0..4).all(|y| map.pixel(5, y).unwrap().alpha() == 255 && map.pixel(6, y).unwrap().alpha() == 0));
        clear_right_of(&mut map, 50);
        clear_right_of(&mut map, -5);
        assert!(map.data().iter().all(|&b| b == 0));
    }

    #[test]
    fn letter_fits_any_screen() {
        for (w, h) in [(1920, 1032), (1366, 720), (2560, 1400), (3840, 2080), (1080, 1872), (800, 560), (3440, 1400)] {
            let (r, scale) = letter_place(&RECT { left: -w, top: 40, right: 0, bottom: 40 + h });
            assert!(r.left >= -w && r.right <= 0 && r.top >= 40 && r.bottom <= 40 + h && scale > 0.5, "{w}x{h}");
        }
    }
}
