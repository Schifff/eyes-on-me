//! Tries everything she can do, for real, and writes a report to target/checkup/report.md.
//!
//!     cargo run -p checkup                 everything, about six minutes
//!     cargo run -p checkup -- tabs apps    only these parts
//!
//! It opens windows and moves the mouse by a point, so keep your hands off meanwhile. Your own copy of her is sent away
//! first and started again at the end. She runs with a home of her own: your diary and your rules are not touched.

mod firefox;
mod her;
mod pc;
mod report;

use firefox::Firefox;
use her::Her;
use report::{Outcome, Report};
use std::{path::{Path, PathBuf}, process::Command, time::{Duration, Instant}};

/// No sprints and no anger about many things in a row, while each of them is tried alone.
const CALM: (&str, &str) = ("TEST_CALM", "1");
const NOON: (&str, &str) = ("TEST_HOUR", "12");
/// The targets that were agreed on, in megabytes and percent.
const MOST_MEMORY: f64 = 200.0;
const MOST_GRAPHICS_MEMORY: f64 = 150.0;
const MOST_GRAPHICS: f64 = 25.0;
const MOST_HIDDEN: f64 = 25.0;
/// So many points of a picture may differ a little from the one that was approved. The packed skin and hair alone make
/// about 430 of 265 000, on average by half a step of 255, which nobody sees.
const MOST_DIFFERENT: usize = 600;

type Part = (&'static str, fn(&mut Report, &Path));
const PARTS: [Part; 15] = [
    ("code", code),
    ("pictures", pictures),
    ("sound", sound),
    ("start", start),
    ("setup", setup),
    ("menu", menu),
    ("apps", apps),
    ("tabs", tabs),
    ("hidden", hidden),
    ("hours", hours),
    ("settings", settings),
    ("sprint", sprint),
    ("report", evening_report),
    ("breaks", breaks),
    ("load", load),
];

fn main() {
    // A copy of this program that plays another one
    if let Ok(name) = std::env::var("CHECKUP_WINDOW") {
        return pc::show_plain_window(&name);
    }
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..");
    let root = root.canonicalize().map(|p| PathBuf::from(p.to_string_lossy().trim_start_matches(r"\\?\"))).unwrap_or(root);
    let asked: Vec<String> = std::env::args().skip(1).collect();
    let anyway = asked.iter().any(|a| a == "--anyway");
    let asked: Vec<&String> = asked.iter().filter(|a| !a.starts_with("--")).collect();
    if let Some(unknown) = asked.iter().find(|a| !PARTS.iter().any(|p| p.0 == a.as_str())) {
        eprintln!("There is no part {unknown}. Parts: {}", PARTS.map(|p| p.0).join(", "));
        std::process::exit(2);
    }
    let parts: Vec<Part> = PARTS.into_iter().filter(|p| asked.is_empty() || asked.iter().any(|a| a.as_str() == p.0)).collect();
    let live = parts.iter().any(|p| !["code", "pictures", "sound"].contains(&p.0));
    let [y, m, d, hour, minute] = pc::now();
    // She believes that it is noon, and would close what you may use in the evening.
    if live && !(8..20).contains(&hour) && !anyway {
        eprintln!("It is outside working hours, and she would close your own Discord and the like. Add --anyway if that is fine.");
        std::process::exit(2);
    }
    if !run_cargo(&root, &["build"]).0 {
        eprintln!("She does not build. Run: cargo build");
        std::process::exit(1);
    }
    let yours = if live { her::send_yours_away() } else { Ok(None) };
    let yours = yours.unwrap_or_else(|why| { eprintln!("{why}"); std::process::exit(2) });

    let mut report = Report::default();
    let git = |args: &[&str]| Command::new("git").current_dir(&root).args(args).output().map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string()).unwrap_or_default();
    let (charge, on_battery) = pc::battery();
    report.about = vec![
        ("When".into(), format!("{y}-{m:02}-{d:02} {hour:02}:{minute:02}")),
        ("Version".into(), format!("{}{}", git(&["log", "-1", "--format=%h %s"]), if git(&["status", "--short"]).is_empty() { "" } else { ", with changes that are not committed" })),
        ("Power".into(), format!("{}, {charge} %", if on_battery { "on battery" } else { "plugged in" })),
    ];
    if live {
        println!("Hands off the mouse and the keyboard, please.");
    }
    let (began, mouse) = (Instant::now(), pc::mouse());
    for (name, part) in parts {
        println!("== {name}");
        let began = Instant::now();
        part(&mut report, &root);
        report.times.push((name, began.elapsed()));
    }
    report.about.push(("Took".into(), format!("{} s", began.elapsed().as_secs())));
    if live && mouse != pc::mouse() {
        report.about.push(("Note".into(), "the mouse was moved meanwhile, so a failure may be yours".into()));
    }
    let path = root.join("target/checkup/report.md");
    let _ = std::fs::create_dir_all(root.join("target/checkup"));
    if let Err(e) = std::fs::write(&path, report.markdown()) {
        eprintln!("The report cannot be written: {e}");
    }
    if let Some(yours) = yours {
        // Without an output of ours, or whoever reads that would wait until she quits.
        let nothing = std::process::Stdio::null;
        let _ = Command::new(yours).stdin(nothing()).stdout(nothing()).stderr(nothing()).spawn();
    }
    println!("\n{}\nReport: {}", report.summary(), path.display());
    std::process::exit(report.failed() as i32);
}

fn run_cargo(root: &Path, args: &[&str]) -> (bool, String) {
    match Command::new("cargo").current_dir(root).args(args).output() {
        Ok(o) => (o.status.success(), String::from_utf8_lossy(&o.stdout).to_string() + &String::from_utf8_lossy(&o.stderr)),
        Err(e) => (false, e.to_string()),
    }
}

/// Real windows are not perfectly reliable, so everything has a second chance. But the report says so.
fn twice(report: &mut Report, part: &'static str, name: &str, mut attempt: impl FnMut() -> Result<String, String>) {
    match attempt() {
        Ok(detail) => report.add(part, name, Outcome::Passed, detail),
        Err(first) => match attempt() {
            Ok(detail) => report.add(part, name, Outcome::Second, format!("{detail}; the first time: {first}")),
            Err(second) => report.add(part, name, Outcome::Failed, second),
        },
    }
}

/// Starts her for a whole part. Nothing else can be tried there if she does not start.
fn with_her(report: &mut Report, part: &'static str, root: &Path, day: &str, env: &[(&str, &str)], then: impl FnOnce(&mut Report, &mut Her)) {
    match Her::start(root, day, env) {
        Ok(mut her) => {
            std::thread::sleep(Duration::from_millis(1_500));
            then(report, &mut her);
            let end = her.stop();
            report.check(part, "ends without a crash", end.is_ok(), end.map_or_else(|e| e, |t| format!("{} ms", t.as_millis())));
        }
        Err(why) => report.check(part, "starts", false, why),
    }
}

// ---- What needs no window

fn code(report: &mut Report, root: &Path) {
    for (package, args) in [("she", &["test"][..]), ("checkup", &["test", "-p", "checkup"][..])] {
        let (ok, out) = run_cargo(root, args);
        let mut any = false;
        for line in out.lines() {
            let Some((name, result)) = line.strip_prefix("test ").and_then(|l| l.split_once(" ... ")) else { continue };
            if !result.starts_with("ignored") {
                any = true;
                report.check("code", name, result.ends_with("ok"), "");
            }
        }
        let why: Vec<&str> = out.lines().filter(|l| l.starts_with("error") || l.contains("panicked at")).take(5).collect();
        if !ok || !any {
            report.check("code", format!("all tests of {package}"), false, why.join("; "));
        }
    }
}

fn pictures(report: &mut Report, root: &Path) {
    let (ok, out) = run_cargo(root, &["test", "--", "--ignored", "--nocapture", "--test-threads", "1", "drawing_cost", "where_the_time_goes"]);
    report.check("pictures", "she can be drawn", ok, "");
    let (ok, left) = run_cargo(root, &["test", "--", "--ignored", "--nocapture", "leaves_the_card"]);
    report.check("pictures", "she leaves the graphics card without a trace", ok, left.lines().filter(|l| l.contains("MB before")).last().unwrap_or(""));
    for (name, new, approved) in [("in her corner", "cost-857.png", "corner.png"), ("at full height", "cost-1528.png", "full.png")] {
        let load = |p: PathBuf| tiny_skia::Pixmap::load_png(&p).map_err(|e| format!("{}: {e}", p.display()));
        let result = load(root.join("target").join(new)).and_then(|new| Ok((new, load(root.join("tools/checkup/pictures").join(approved))?))).and_then(|(a, b)| different(&a, &b));
        let (ok, detail) = match result {
            Ok((n, all)) => (n <= MOST_DIFFERENT, format!("{n} of {all} points differ from the approved picture, at most {MOST_DIFFERENT} may")),
            Err(e) => (false, e),
        };
        report.check("pictures", name, ok, detail);
    }
    for line in out.lines().filter(|l| l.contains("| all ")) {
        let (height, all) = (line.split(':').next().unwrap_or("?"), line.rsplit("all ").next().unwrap_or("?"));
        report.add("pictures", format!("graphics chip for a picture {height} points high"), Outcome::Info, all);
    }
}

/// Her voice, and what it leaves behind in the sound process of Windows. She says one sentence twice.
fn sound(report: &mut Report, root: &Path) {
    for (test, name, line) in [("sounds_as_before", "a sentence is as loud and as long as it was recorded", "until (ms)"), ("leaves_nothing_behind", "thirty sentences leave nothing behind in Windows", "handles of")] {
        twice(report, "sound", name, || {
            let (ok, out) = run_cargo(root, &["test", "--", "--ignored", "--nocapture", test]);
            let said = out.lines().find_map(|l| l.find(line).map(|at| l[at..].to_string())).unwrap_or_else(|| "no speakers?".into());
            if ok { Ok(said) } else { Err(said) }
        });
    }
}

/// How many points differ visibly, and how many are not empty.
fn different(a: &tiny_skia::Pixmap, b: &tiny_skia::Pixmap) -> Result<(usize, usize), String> {
    if (a.width(), a.height()) != (b.width(), b.height()) {
        return Err(format!("{}x{} instead of {}x{}", a.width(), a.height(), b.width(), b.height()));
    }
    let points = || a.data().chunks_exact(4).zip(b.data().chunks_exact(4));
    Ok((points().filter(|(a, b)| a.iter().zip(*b).any(|(a, b)| a.abs_diff(*b) > 3)).count(), points().filter(|(a, _)| a[3] > 0).count()))
}

// ---- She herself

fn start(report: &mut Report, root: &Path) {
    twice(report, "start", "is there soon after the start", || {
        let her = Her::start(root, "", &[NOON])?;
        let time = her.visible_after;
        her.stop()?;
        if time > Duration::from_millis(2_500) { Err(format!("only after {} ms", time.as_millis())) } else { Ok(format!("after {} ms", time.as_millis())) }
    });
    for (name, env) in [("she can really be seen", &[NOON, CALM][..]), ("she can be seen on a PC without the short way", &[NOON, CALM, ("TEST_NO_STAGE", "1")][..])] {
        twice(report, "start", name, || {
            let without = pc::red_hair(false);
            let her = Her::start(root, "", env)?;
            std::thread::sleep(Duration::from_millis(3_500)); // she walks in
            let with = pc::red_hair(false);
            her.stop()?;
            std::thread::sleep(Duration::from_millis(400));
            let after = pc::red_hair(false);
            let detail = format!("points of her hair on the screen: {without} before, {with} with her, {after} afterwards");
            if with > without + 5_000 && with > after + 5_000 { Ok(detail) } else { Err(detail) }
        });
    }
    twice(report, "start", "a damaged save does no harm", || {
        let her = Her::start(root, "this is not a day", &[NOON])?;
        std::thread::sleep(Duration::from_secs(1));
        her.stop().map(|_| String::new())
    });
    // The keeper starts her again if she is killed.
    twice(report, "start", "comes back when she is killed", || {
        let home = root.join("target/checkup/home");
        let mut keeper = Command::new(root.join("target/debug/eyes-on-me.exe")).arg("--keep").env("USERPROFILE", home).env("TEST_HOUR", "12").spawn().map_err(|e| e.to_string())?;
        let hers = |not: u32| pc::windows("EyesOnMe").into_iter().find(|&w| pc::is_visible(w) && pc::process_of(w) != not);
        let result = (|| {
            pc::wait(Duration::from_secs(10), || hers(0).is_some()).ok_or("she did not appear")?;
            let first = hers(0).map(pc::process_of).unwrap_or(0);
            let _ = Command::new("taskkill").args(["/f", "/pid", &first.to_string()]).output();
            let time = pc::wait(Duration::from_secs(15), || hers(first).is_some()).ok_or("she stayed away")?;
            let again = hers(first).unwrap_or(0);
            std::thread::sleep(Duration::from_secs(1));
            pc::ask_to_close(again);
            pc::wait(Duration::from_secs(8), || matches!(keeper.try_wait(), Ok(Some(_)))).ok_or("the keeper did not end with her")?;
            Ok(format!("after {} ms", time.as_millis()))
        })();
        let _ = keeper.kill();
        let _ = keeper.wait();
        result
    });
}

const RETURN: u16 = 13;
const ESCAPE: u16 = 27;
const UP: u16 = 38;
const TAB: u16 = 9;
const SPACE: u16 = 32;

/// The setup, as somebody sees it who gets her for the first time: all questions, moving in, and moving out again.
/// Everything happens in folders of the checkup, and in entries of Windows that end in -test.
fn setup(report: &mut Report, root: &Path) {
    let home = root.join("target/checkup/new home");
    let _ = std::fs::remove_dir_all(&home);
    let (local, roaming) = (home.join("local"), home.join("roaming"));
    let program = local.join("Programs/Eyes on Me/eyes-on-me.exe");
    let link = roaming.join("Microsoft/Windows/Start Menu/Programs/Eyes on Me.lnk");
    let settings = home.join(".eyes-on-me/settings.txt");
    let file = home.join("EyesOnMe-Setup.exe");
    let ready = std::fs::create_dir_all(link.parent().unwrap_or(&home)).and_then(|_| std::fs::create_dir_all(&local)).and_then(|_| std::fs::copy(root.join("target/debug/eyes-on-me.exe"), &file));
    if let Err(e) = ready {
        return report.check("setup", "a new home can be made", false, e.to_string());
    }
    let run = |program: &Path, word: &str| {
        let mut c = Command::new(program);
        c.env("USERPROFILE", &home).env("LOCALAPPDATA", &local).env("APPDATA", &roaming).env("TEST_HOUR", "12").env("TEST_CALM", "1");
        if !word.is_empty() {
            c.arg(word);
        }
        c.spawn()
    };
    let window_of = |pid: u32| pc::windows("EyesOnMeSettings").into_iter().find(|&w| pc::process_of(w) == pid && pc::is_visible(w));
    let entry = |name: &str| Command::new("reg").args(["query", name]).args(if name.ends_with("Run") { vec!["/v", "EyesOnMe-test"] } else { vec![] }).output().is_ok_and(|o| o.status.success());
    const LIST: &str = r"HKCU\Software\Microsoft\Windows\CurrentVersion\Uninstall\EyesOnMe-test";
    const RUN: &str = r"HKCU\Software\Microsoft\Windows\CurrentVersion\Run";

    // What an interrupted try may have left
    let _ = Command::new("reg").args(["delete", LIST, "/f"]).output();
    // Somebody who changes their mind
    if let Ok(mut asked) = run(&file, "") {
        let opens = pc::wait(Duration::from_secs(8), || window_of(asked.id()).is_some());
        report.check("setup", "a file called Setup begins with her questions", opens.is_some(), opens.map_or("not within 8 s".into(), |t| format!("after {} ms", t.as_millis())));
        if let Some(window) = window_of(asked.id()) {
            pc::key(window, RETURN);
            pc::key(window, ESCAPE);
        }
        let ends = pc::wait(Duration::from_secs(5), || matches!(asked.try_wait(), Ok(Some(_))));
        let _ = asked.kill();
        report.check("setup", "closing the questions leaves nothing behind", ends.is_some() && !program.exists() && !settings.exists() && !entry(LIST), "");
    }
    // Somebody who takes Monday off and says yes to everything else
    let Ok(mut asked) = run(&file, "") else { return report.check("setup", "the setup starts", false, "") };
    pc::wait(Duration::from_secs(8), || window_of(asked.id()).is_some());
    if let Some(window) = window_of(asked.id()) {
        pc::key(window, RETURN);
        [TAB, SPACE, UP, RETURN, RETURN, RETURN].into_iter().for_each(|k| pc::key(window, k));
        report.check("setup", "nothing is installed before the last answer", !program.exists() && !settings.exists(), "");
        pc::key(window, RETURN);
    }
    let there = pc::wait(Duration::from_secs(20), || matches!(asked.try_wait(), Ok(Some(_))) && program.exists());
    let _ = asked.kill();
    report.check("setup", "she moves in", there.is_some(), there.map_or("not within 20 s".into(), |t| format!("after {} ms", t.as_millis())));
    let saved = std::fs::read_to_string(&settings).unwrap_or_default();
    report.check("setup", "she remembers your answers", saved.starts_with("days = Tue Wed Thu Fri Sat Sun"), saved.lines().next().unwrap_or("no settings").to_string());
    report.check("setup", "she is in the start menu", link.exists(), "");
    report.check("setup", "Windows lists her, and starts her", entry(LIST) && entry(RUN), "");
    let here = || pc::windows("EyesOnMe").into_iter().find(|&w| pc::is_visible(w));
    let runs = pc::wait(Duration::from_secs(10), || here().is_some());
    report.check("setup", "she runs from her new place", runs.is_some(), "");
    std::thread::sleep(Duration::from_secs(2));
    // An update is the same file once more, while she is away
    here().into_iter().for_each(pc::ask_to_close);
    let gone = pc::wait(Duration::from_secs(8), || !pc::is_running("eyes-on-me.exe"));
    report.check("setup", "she goes when she is asked to", gone.is_some(), "");
    let out = run(&program, "--uninstall-now").and_then(|mut c| c.wait());
    let clean = out.is_ok_and(|s| s.success()) && !program.exists() && !link.exists() && !home.join(".eyes-on-me").exists() && !entry(LIST) && !entry(RUN);
    report.check("setup", "she takes everything with her when she goes", clean, format!("program {}, link {}, diary {}, list {}, start {}", program.exists(), link.exists(), home.join(".eyes-on-me").exists(), entry(LIST), entry(RUN)));
    let empty = || std::fs::read_dir(local.join("Programs")).map_or(true, |mut d| d.next().is_none());
    report.check("setup", "not even an old file is left", pc::wait(Duration::from_secs(12), empty).is_some(), "");
}

/// Everything in her menu, one after the other. None of it may make her fall over.
fn menu(report: &mut Report, root: &Path) {
    const DIARY: usize = 7;
    let items = [("hide her", 2), ("show her", 3), ("is for work", 4), ("distracts me", 5), ("more minutes", 8), ("how was I today", 9), ("the first dance", 100), ("another dance", 101), ("only five minutes", 11), ("free time", 12), ("free time is over", 12), ("one thing for today", 13)];
    with_her(report, "menu", root, "21000 0 6 5 0 0 1", &[NOON, CALM], |report, her| {
        // The diary is a file, and Windows opens it with whatever program you have for that. On the first day it does not
        // even exist, so that is what is tried here. The program may use a window that is open already.
        let now = || pc::all_visible().into_iter().map(|w| (w, pc::title(w))).collect::<Vec<_>>();
        let before = now();
        let shows = |(w, title): &(pc::Window, String)| title.to_lowercase().contains("log") && !before.contains(&(*w, title.clone()));
        for _ in 0..3 {
            pc::pick(her.window, DIARY);
        }
        let opened = pc::wait(Duration::from_secs(12), || now().iter().any(shows));
        std::thread::sleep(Duration::from_secs(2));
        report.check("menu", "her diary opens", opened.is_some(), opened.map_or(format!("no window with it within 12 s; {:?}", her.diary().last()), |t| format!("after {} ms", t.as_millis())));
        report.check("menu", "she stays when her diary opens", her.is_alive() && !her.wrote("crashed"), "");
        now().iter().filter(|w| shows(w) && !before.iter().any(|b| b.0 == w.0)).for_each(|w| pc::ask_to_close(w.0));
        for (name, item) in items {
            pc::pick(her.window, item);
            std::thread::sleep(Duration::from_millis(700));
            report.check("menu", format!("she stays after: {name}"), her.is_alive() && !her.wrote("crashed"), "");
        }
        let asks = || pc::windows("EyesOnMeSettings").first().copied();
        if let Some(window) = asks() {
            pc::type_text(window, "Finish chapter three");
            pc::key(window, RETURN);
        }
        let promised = pc::wait(Duration::from_secs(2), || her.promise().ends_with(" 0 Finish chapter three") && asks().is_none());
        report.check("menu", "she remembers what you promise", promised.is_some(), her.promise());
        pc::pick(her.window, 13);
        report.check("menu", "a promise can be kept", pc::wait(Duration::from_secs(2), || her.promise().ends_with(" 1 Finish chapter three")).is_some(), her.promise());
        pc::pick(her.window, 1);
        std::thread::sleep(Duration::from_millis(800));
        report.check("menu", "quitting in working hours needs a second thought", her.is_alive() && her.wrote("you asked to quit"), "");
    });
    match Her::start(root, "21000 0 6 5 0 0 1", &[NOON, CALM, ("SETTINGS", "think = 0\n")]) {
        Ok(mut her) => {
            std::thread::sleep(Duration::from_secs(1));
            pc::pick(her.window, 1);
            let gone = pc::wait(Duration::from_secs(5), || !her.is_alive());
            report.check("menu", "she lets you go at once if you want that", gone.is_some() && !her.wrote("crashed"), "");
        }
        Err(why) => report.check("menu", "starts", false, why),
    }
}

/// Whether a program with this name is closed. `None` if yours is running: she would close that one too.
fn try_app(folder: &Path, exe: &str, must_go: bool) -> Option<Result<String, String>> {
    if pc::is_running(exe) {
        return None;
    }
    let mut app = match pc::pretend(folder, exe) {
        Ok(app) => app,
        Err(e) => return Some(Err(e.to_string())),
    };
    let gone = pc::wait(Duration::from_millis(if must_go { 6_000 } else { 2_500 }), || matches!(app.try_wait(), Ok(Some(_))));
    let _ = app.kill();
    let _ = app.wait();
    Some(match (gone, must_go) {
        (Some(t), true) => Ok(format!("closed after {} ms", t.as_millis())),
        (None, true) => Err("stayed open".into()),
        (Some(t), false) => Err(format!("was closed after {} ms", t.as_millis())),
        (None, false) => Ok("stayed open".into()),
    })
}

fn check_app(report: &mut Report, part: &'static str, folder: &Path, exe: &str, must_go: bool, more: &str) {
    if pc::is_running(exe) {
        return report.add(part, exe, Outcome::Skipped, "yours is running, and she would close it");
    }
    twice(report, part, &format!("{exe}{more} {}", if must_go { "is closed" } else { "may stay" }), || try_app(folder, exe, must_go).unwrap_or(Err("yours was started meanwhile".into())));
}

fn apps(report: &mut Report, root: &Path) {
    let plain = root.join("target/checkup/apps");
    let shop = root.join("target/checkup/steamapps/common/Some Quest");
    let engine = root.join("target/checkup/Another Quest");
    let _ = std::fs::create_dir_all(&engine).and_then(|_| std::fs::write(engine.join("UnityPlayer.dll"), ""));
    let tool = root.join("target/checkup/steamapps/common/krita");
    with_her(report, "apps", root, "", &[NOON, CALM, ("TEST_TRACE", "1")], |report, her| {
        for exe in ["Discord.exe", "DiscordPTB.exe", "DiscordCanary.exe", "LucasR.exe"] {
            check_app(report, "apps", &plain, exe, true, "");
        }
        check_app(report, "apps", &shop, "SomeQuest.exe", true, " from a game shop");
        check_app(report, "apps", &engine, "AnotherQuest.exe", true, " made with a game engine");
        let asked = pc::pretend(&shop, "AskingQuest.exe").map(|mut app| {
            let question = || pc::all_visible().into_iter().any(|w| pc::process_of(w) == app.id() && pc::title(w) == pc::QUESTION);
            let asks = pc::wait(Duration::from_secs(5), question).is_some();
            let stays = pc::wait(Duration::from_secs(4), || !question()).is_none();
            let _ = app.kill();
            let _ = app.wait();
            (asks, stays)
        });
        report.check("apps", "a program may ask whether to save, and you have time to answer", asked.as_ref().is_ok_and(|a| a.0 && a.1), format!("asks and stays: {asked:?}"));
        // One remark for all of them is enough. The other sentence is her greeting.
        let says = her.sentences();
        report.check("apps", "she does not comment on every single one", says <= 2, format!("{says} sentences"));
        check_app(report, "apps", &tool, "krita.exe", false, " from a game shop");
        for exe in ["SoundCloud.exe", "Spotify.exe", "vlc.exe", "StreamDeck.exe", "Code.exe", "pycharm64.exe", "Telegram.exe", "WhatsApp.exe", "soffice.exe", "xournalpp.exe", "VirtualBoxVM.exe", "Notes.exe", "Calculator2.exe"] {
            check_app(report, "apps", &plain, exe, false, "");
        }
    });
}

/// Sites that must go in working hours, all of them
const BANNED: [&str; 17] = [
    "https://x.com", "https://twitter.com", "https://www.instagram.com", "https://discord.com/app", "https://www.twitch.tv", "https://www.netflix.com", "https://www.tiktok.com",
    "https://www.chess.com", "https://lichess.org", "https://www.crunchyroll.com", "https://www.disneyplus.com", "https://kick.com", "https://9gag.com", "https://www.roblox.com", "https://www.primevideo.com", "https://listudy.org",
    "https://www.youtube.com/watch?v=J---aiyznGQ",
];
/// Sites that must never be touched
const ALLOWED: [&str; 16] = [
    "https://www.youtube.com/watch?v=dQw4w9WgXcQ", // a song
    "https://soundcloud.com", "https://open.spotify.com",
    "https://en.wikipedia.org/wiki/Chess", "https://de.wikipedia.org/wiki/Discord", "https://github.com/rust-lang/rust", "https://stackoverflow.com", "https://docs.python.org/3/", "https://arxiv.org", "https://moodle.ruhr-uni-bochum.de",
    "https://kpi.ua", "https://doc.rust-lang.org/book/", "https://www.amazon.de", "https://www.youtube.com/watch?v=aircAruvnKk", "https://duckduckgo.com/?q=discord", "https://www.deepl.com",
];

fn short(address: &str) -> &str {
    address.trim_start_matches("https://").trim_start_matches("www.")
}

fn tabs(report: &mut Report, root: &Path) {
    let mut firefox = match Firefox::new(root) {
        Ok(f) => f,
        Err(why) => return report.add("tabs", "Firefox", Outcome::Skipped, why),
    };
    let window = match firefox.window(&format!("{}/Mail", firefox.here)) {
        Ok(w) => w,
        Err(why) => return report.check("tabs", "Firefox opens", false, why),
    };
    with_her(report, "tabs", root, "", &[NOON, CALM, ("TEST_TRACE", "1")], |report, _| {
        for address in BANNED {
            twice(report, "tabs", &format!("{} is closed", short(address)), || {
                let before = firefox.tabs(window).len();
                pc::to_front(window);
                firefox.tab(address);
                pc::wait(Duration::from_secs(10), || firefox.tabs(window).len() > before).ok_or("the tab was never seen")?;
                // A very quick one is gone before it is seen twice.
                let gone = pc::wait(Duration::from_secs(12), || firefox.tabs(window).len() <= before);
                gone.map(|t| format!("after {} ms", t.as_millis())).ok_or("stayed open for 12 s".into())
            });
        }
        // Harmless pages on this PC with dangerous names, and real ones
        let own = ["Discord", "Instagram", "Netflix", "Chess.com", "X"].map(|n| format!("{}/{n}", firefox.here));
        for address in own.iter().map(String::as_str).chain(ALLOWED) {
            let name = address.strip_prefix(&firefox.here).map_or(short(address).to_string(), |n| format!("a page on this PC called {}", n.trim_matches('/')));
            twice(report, "tabs", &format!("{name} may stay"), || {
                let before = firefox.tabs(window).len();
                pc::to_front(window);
                firefox.tab(address);
                pc::wait(Duration::from_secs(10), || firefox.tabs(window).len() > before).ok_or("the tab was never seen")?;
                let gone = pc::wait(Duration::from_millis(2_500), || firefox.tabs(window).len() <= before);
                gone.map_or(Ok("still there".into()), |t| Err(format!("was closed after {} ms", t.as_millis())))
            });
        }
    });
}

fn hidden(report: &mut Report, root: &Path) {
    let mut firefox = match Firefox::new(root) {
        Ok(f) => f,
        Err(why) => return report.add("hidden", "Firefox", Outcome::Skipped, why),
    };
    let window = match firefox.window(&format!("{}/Mail", firefox.here)) {
        Ok(w) => w,
        Err(why) => return report.check("hidden", "Firefox opens", false, why),
    };
    // Banned and harmless ones mixed, and enough of them that the tabs become too narrow for a close button
    let banned = ["https://x.com", "https://www.twitch.tv", "https://www.chess.com", "https://www.youtube.com/watch?v=J---aiyznGQ", "https://lichess.org"];
    let allowed = ["https://en.wikipedia.org/wiki/Cryptography", "https://www.youtube.com/watch?v=aircAruvnKk", "https://github.com", "https://docs.python.org/3/"];
    let own = ["Notes", "Discord", "Homework", "Yours"].map(|n| format!("{}/{n}", firefox.here));
    for i in 0..5 {
        for address in [banned.get(i).copied(), allowed.get(i).copied(), own.get(i).map(String::as_str)].into_iter().flatten() {
            firefox.tab(address);
            std::thread::sleep(Duration::from_millis(700));
        }
    }
    std::thread::sleep(Duration::from_secs(4));
    firefox.tab(&format!("{}/Work", firefox.here));
    std::thread::sleep(Duration::from_secs(2));
    let name = |t: &firefox::Tab| t.name.to_lowercase();
    let is_banned = |t: &firefox::Tab| { let n = name(t); n.contains(" / x") || n.contains("twitch") || n.contains("chess") || n.contains("keyboard cat") };
    let before = firefox.tabs(window);
    let bad = before.iter().filter(|t| is_banned(t)).count();
    if bad < 3 {
        return report.add("hidden", "banned tabs in the background", Outcome::Skipped, format!("only {bad} of the pages could be loaded"));
    }
    // If something fails here, target/checkup/home/.eyes-on-me/trace.txt tells what she saw.
    with_her(report, "hidden", root, "", &[NOON, CALM, ("TEST_TRACE", "1")], |report, _| {
        pc::to_front(window);
        let (mut away, mut last) = (Duration::ZERO, Instant::now());
        let done = pc::wait(Duration::from_secs(50), || {
            let tabs = firefox.tabs(window);
            if tabs.iter().any(|t| t.selected && t.name != "Work") {
                away += last.elapsed();
            }
            last = Instant::now();
            std::thread::sleep(Duration::from_millis(80));
            !tabs.is_empty() && !tabs.iter().any(&is_banned)
        });
        let left: Vec<String> = firefox.tabs(window).into_iter().filter(|t| is_banned(t)).map(|t| t.name).collect();
        report.check("hidden", format!("all {bad} banned tabs in the background are closed"), done.is_some(), done.map_or(format!("left after 50 s: {}", left.join(", ")), |t| format!("within {} s", t.as_secs())));
        std::thread::sleep(Duration::from_secs(2));
        let after = firefox.tabs(window);
        let selected = after.iter().find(|t| t.selected).map(|t| t.name.clone()).unwrap_or_default();
        report.check("hidden", "your tab is in front again", selected == "Work", format!("in front: {selected}; others were for {} ms", away.as_millis()));
        let lost: Vec<String> = before.iter().filter(|b| !is_banned(b) && !after.iter().any(|a| a.name == b.name)).map(|t| t.name.clone()).collect();
        report.check("hidden", "no harmless tab is lost", lost.is_empty(), if lost.is_empty() { format!("{} are still there", after.len()) } else { format!("lost: {}", lost.join(", ")) });
    });
}

fn hours(report: &mut Report, root: &Path) {
    let plain = root.join("target/checkup/apps");
    const KNOWS_YOU: (&str, &str) = ("SAVE", "100 5000 0 0 0");
    let bed = format!("remind at = {}\n", (23 * 60 + pc::now()[4] + 3) % (24 * 60));
    for (name, hour, settings, there) in [("at work", "12", "", true), ("after work", "21", "", false), ("on a free day", "12", "days = \n", false), ("just before bedtime", "23", bed.as_str(), true)] {
        with_her(report, "hours", root, "0 0 0 0 0 0 1", &[("TEST_HOUR", hour), CALM, KNOWS_YOU, ("SETTINGS", settings)], |report, her| {
            std::thread::sleep(Duration::from_secs(5));
            let seen = |her: &Her| her.shows("EyesOnMeLight", "Stage");
            report.check("hours", format!("{name} she is {}", if there { "there" } else { "gone" }), seen(her) == there, format!("{:.0} MB", pc::usage(her.pid()).0));
            if name == "on a free day" {
                pc::pick(her.window, 9);
                report.check("hours", format!("{name} she still tells you how you were"), pc::wait(Duration::from_secs(8), || her.shows("EyesOnMeLight", "Report")).is_some(), "");
            } else if !there {
                pc::pick(her.window, 3);
                report.check("hours", format!("{name} she comes when you want her"), pc::wait(Duration::from_secs(3), || seen(her)).is_some(), "");
                pc::pick(her.window, 2);
                report.check("hours", format!("{name} she goes again"), pc::wait(Duration::from_secs(3), || !seen(her)).is_some(), "");
            }
        });
    }
    for (hour, discord, chess) in [("7", false, false), ("8", true, true), ("17", true, true), ("18", true, false), ("19", true, false), ("20", false, false), ("23", false, false)] {
        with_her(report, "hours", root, "0 0 0 0 0 0 1", &[("TEST_HOUR", hour), CALM], |report, _| {
            check_app(report, "hours", &plain, "Discord.exe", discord, &format!(" at {hour}:00"));
            check_app(report, "hours", &plain, "LucasR.exe", chess, &format!(" (chess) at {hour}:00"));
        });
    }
}

fn settings(report: &mut Report, root: &Path) {
    let plain = root.join("target/checkup/apps");
    let days = ["Mon", "Tue", "Wed", "Thu", "Fri", "Sat", "Sun"];
    let today = pc::weekday();
    let others: Vec<&str> = days.iter().enumerate().filter(|d| d.0 != today).map(|d| *d.1).collect();
    let free = format!("days = {}\n", others.join(" "));
    with_her(report, "settings", root, "21000 0 6 5 0 0 0", &[NOON, CALM, ("SETTINGS", &free)], |report, _| {
        check_app(report, "settings", &plain, "Discord.exe", false, " on a free day");
        check_app(report, "settings", &plain, "LucasR.exe", false, " (chess) on a free day");
    });
    with_her(report, "settings", root, "21000 0 6 5 0 0 0", &[("TEST_HOUR", "20"), CALM, ("SETTINGS", &free)], |report, her| {
        let comes = pc::wait(Duration::from_secs(8), || { pc::nudge(); her.shows("EyesOnMeLight", "Report") });
        report.check("settings", "no report on a free day", comes.is_none(), "");
    });
    let late = "work from = 10\nwork to = 22\nchess = until 12\nreport at = 17\n";
    with_her(report, "settings", root, "0 0 0 0 0 0 1", &[("TEST_HOUR", "9"), CALM, ("SETTINGS", late)], |report, _| check_app(report, "settings", &plain, "Discord.exe", false, " at 9:00, when you work from 10:00"));
    with_her(report, "settings", root, "21000 0 6 5 0 0 0", &[("TEST_HOUR", "17"), CALM, ("SETTINGS", late)], |report, her| {
        let comes = pc::wait(Duration::from_secs(15), || { pc::nudge(); her.shows("EyesOnMeLight", "Report") });
        report.check("settings", "her report comes at the hour you chose", comes.is_some(), "17:00");
    });
    with_her(report, "settings", root, "0 0 0 0 0 0 1", &[("TEST_HOUR", "21"), CALM, ("SETTINGS", late)], |report, _| {
        check_app(report, "settings", &plain, "Discord.exe", true, " at 21:00, when you work until 22:00");
        check_app(report, "settings", &plain, "LucasR.exe", false, " (chess) at 21:00, when it is allowed from 12:00");
    });
    let own = "discord = allowed\nchess = banned\nx = allowed\nsite example.com = banned\nsite chess.com = for work\napp notes.exe = banned\napp code.exe = until 11\ngames = allowed\n";
    let shop = root.join("target/checkup/steamapps/common/Some Quest");
    with_her(report, "settings", root, "", &[("TEST_HOUR", "10"), CALM, ("SETTINGS", own)], |report, _| {
        check_app(report, "settings", &plain, "Discord.exe", false, ", which you have allowed,");
        check_app(report, "settings", &plain, "LucasR.exe", true, " (chess), banned all day,");
        check_app(report, "settings", &plain, "Notes.exe", true, ", which you have banned yourself,");
        check_app(report, "settings", &plain, "Code.exe", true, " at 10:00, banned until 11:00,");
        check_app(report, "settings", &shop, "SomeQuest.exe", false, ", when games are allowed,");
        let Ok(mut firefox) = Firefox::new(root) else { return report.add("settings", "your own sites", Outcome::Skipped, "no Firefox") };
        let Ok(window) = firefox.window(&format!("{}/Mail", firefox.here)) else { return report.check("settings", "Firefox opens", false, "") };
        for (address, goes) in [("https://example.com", true), ("https://www.instagram.com", true), ("https://x.com", false), ("https://www.chess.com", false), ("https://example.org", false)] {
            twice(report, "settings", &format!("{} {}", short(address), if goes { "is closed" } else { "may stay" }), || {
                let before = firefox.tabs(window).len();
                pc::to_front(window);
                firefox.tab(address);
                pc::wait(Duration::from_secs(10), || firefox.tabs(window).len() > before).ok_or("the tab was never seen")?;
                let gone = pc::wait(Duration::from_millis(if goes { 12_000 } else { 4_000 }), || firefox.tabs(window).len() <= before);
                match (gone, goes) {
                    (Some(t), true) => Ok(format!("after {} ms", t.as_millis())),
                    (None, false) => Ok("still there".into()),
                    (Some(t), false) => Err(format!("was closed after {} ms", t.as_millis())),
                    (None, true) => Err("stayed open".into()),
                }
            });
        }
    });
    // An hour of work would start the break at once here.
    with_her(report, "settings", root, "", &[NOON, CALM, ("TEST_BREAK", "0"), ("SETTINGS", "eye breaks = off\nlong breaks = off\n")], |report, her| {
        let begins = pc::wait(Duration::from_secs(6), || her.wrote("break: "));
        report.check("settings", "no break when both are switched off", begins.is_none(), "");
    });
    with_her(report, "settings", root, "", &[NOON, ("SETTINGS", "strikes = 2\n")], |report, her| {
        ["Discord.exe", "LucasR.exe"].into_iter().for_each(|exe| { let _ = try_app(&plain, exe, true); });
        report.check("settings", "two slips are enough, if you want that", pc::wait(Duration::from_secs(3), || her.wrote("a sprint begins")).is_some(), "");
    });
    with_her(report, "settings", root, "", &[NOON, ("SETTINGS", "strikes = 0\n")], |report, her| {
        ["Discord.exe", "LucasR.exe", "DiscordPTB.exe", "DiscordCanary.exe"].into_iter().for_each(|exe| { let _ = try_app(&plain, exe, true); });
        report.check("settings", "no sprint at all, if you want that", pc::wait(Duration::from_secs(2), || her.wrote("a sprint begins")).is_none(), "");
    });
    // Written words are in her own window, which is empty otherwise.
    for (name, text, expected) in [("written = on\n", "her words are written beside her, if you want that", true), ("written = off\nvolume = 0\n", "her words are written when you have silenced her", true)] {
        with_her(report, "settings", root, "", &[NOON, CALM, ("SETTINGS", name)], |report, her| {
            let seen = pc::wait(Duration::from_secs(5), || pc::size(her.window).0 > 100);
            report.check("settings", text, seen.is_some() == expected, format!("{:?}", pc::size(her.window)));
        });
    }
    let mut hair = Vec::new();
    for size in ["size = 50\n", "size = 80\n", "size = 100\n"] {
        with_her(report, "settings", root, "", &[NOON, CALM, ("SETTINGS", size)], |_, _| {
            std::thread::sleep(Duration::from_millis(2_500));
            hair.push(pc::red_hair(true));
        });
    }
    report.check("settings", "she is as large as you want her", hair.len() == 3 && hair[0] > 3_000 && hair[0] * 2 < hair[1] && hair[1] * 5 < hair[2] * 4, format!("points of her hair at 50, 80 and 100 %: {hair:?}"));
    // The window itself, with the keyboard
    with_her(report, "settings", root, "", &[NOON, CALM], |report, her| {
        const RIGHT: u16 = 39;
        let find = || pc::windows("EyesOnMeSettings").into_iter().find(|&w| pc::process_of(w) == her.pid() && pc::is_visible(w));
        pc::open_settings(her.window);
        let opens = pc::wait(Duration::from_secs(4), || find().is_some());
        let Some(window) = find() else { return report.check("settings", "the window opens", false, "not within 4 s") };
        report.check("settings", "the window opens", true, format!("after {} ms", opens.unwrap_or_default().as_millis()));
        pc::open_settings(her.window);
        std::thread::sleep(Duration::from_millis(400));
        report.check("settings", "a second one is never opened", pc::windows("EyesOnMeSettings").len() == 1, "");
        check_app(report, "settings", &plain, "Discord.exe", true, " before anything is changed");
        (0..today + 3).for_each(|_| pc::key(window, TAB)); // behind the names of the three pages
        pc::key(window, SPACE);
        let saved = pc::wait(Duration::from_secs(2), || her.settings().lines().next() == Some(free.trim_end()));
        report.check("settings", "today is switched off and saved", saved.is_some(), her.settings().lines().next().unwrap_or("nothing").to_string());
        check_app(report, "settings", &plain, "Discord.exe", false, " right after that");
        pc::key(window, SPACE);
        check_app(report, "settings", &plain, "Discord.exe", true, " after switching today on again");
        (today..7).for_each(|_| pc::key(window, TAB)); // to the first number: when work begins
        pc::key(window, RIGHT);
        report.check("settings", "the arrows change a number", her.settings().contains("work from = 9"), "");
        // The other page: a program of your own
        (0..9).for_each(|_| pc::key(window, 38)); // up, to the name of the second page
        pc::key(window, SPACE);
        pc::type_text(window, "Notes");
        pc::key(window, RETURN);
        let added = pc::wait(Duration::from_secs(2), || her.settings().contains("app notes.exe = banned"));
        report.check("settings", "a program that you type is added", added.is_some(), "");
        check_app(report, "settings", &plain, "Notes.exe", true, " after adding it");
        pc::type_text(window, "firefox.exe");
        pc::key(window, RETURN);
        report.check("settings", "Firefox itself cannot be banned", !her.settings().contains("firefox"), "");
        pc::type_text(window, "\u{8}\u{8}\u{8}\u{8}\u{8}\u{8}\u{8}\u{8}\u{8}\u{8}\u{8}");
        // Everything once, forwards, wherever it stands
        (0..60).for_each(|i| pc::key(window, if i % 2 == 0 { TAB } else { SPACE }));
        report.check("settings", "pressing everything does no harm", her.is_alive() && pc::is_there(window), "");
        let starts = Command::new("reg").args(["query", r"HKCU\Software\Microsoft\Windows\CurrentVersion\Run", "/v", "EyesOnMe-test"]).output();
        report.check("settings", "a test build never starts with Windows", starts.is_ok_and(|o| !o.status.success()), "");
        pc::key(window, ESCAPE);
        let closed = pc::wait(Duration::from_secs(2), || !pc::is_there(window));
        report.check("settings", "Esc closes the window, and she stays", closed.is_some() && her.is_alive(), "");
    });
}

fn sprint(report: &mut Report, root: &Path) {
    let plain = root.join("target/checkup/apps");
    with_her(report, "sprint", root, "", &[NOON, CALM], |report, her| {
        pc::pick(her.window, 12);
        std::thread::sleep(Duration::from_millis(500));
        check_app(report, "sprint", &plain, "Discord.exe", false, " in your free time");
        pc::pick(her.window, 12);
        report.check("sprint", "free time can end early", pc::wait(Duration::from_secs(3), || her.wrote("free time is over")).is_some(), "");
        check_app(report, "sprint", &plain, "Discord.exe", true, " after your free time");
        for _ in 0..3 {
            pc::pick(her.window, 12);
            std::thread::sleep(Duration::from_millis(1_300));
        }
        report.check("sprint", "only twice a day", her.diary().iter().filter(|l| l.as_str() == "free time").count() == 2 && her.day().trim_end().ends_with(" 2"), her.day());
    });
    with_her(report, "sprint", root, "", &[NOON], |report, her| {
        for exe in ["Discord.exe", "LucasR.exe", "DiscordPTB.exe"] {
            if try_app(&plain, exe, true).is_none() {
                return report.add("sprint", "three strikes", Outcome::Skipped, format!("your {exe} is running"));
            }
        }
        let begins = pc::wait(Duration::from_secs(3), || her.wrote("a sprint begins"));
        report.check("sprint", "three strikes start a sprint", begins.is_some(), "");
        // What is not banned stays where it is, also now.
        std::thread::sleep(Duration::from_secs(1));
        check_app(report, "sprint", &plain, "Notes.exe", false, " during a sprint");
        report.check("sprint", "strikes are counted for the evening", her.wrote("closed Social") && her.wrote("closed Later"), "");
    });
}

fn evening_report(report: &mut Report, root: &Path) {
    // worked, caught, breaks, perfect, skipped, sprints, reported
    for (name, day, good) in [("a very good day", "21000 0 6 5 0 0 0", true), ("a bad day", "1800 14 0 0 5 0 0", false)] {
        with_her(report, "report", root, day, &[("TEST_HOUR", "20")], |report, her| {
            let seen = pc::wait(Duration::from_secs(20), || {
                pc::nudge(); // she waits until somebody is there
                std::thread::sleep(Duration::from_millis(200));
                her.shows("EyesOnMeLight", "Report")
            });
            report.check("report", format!("the letter comes after {name}"), seen.is_some(), seen.map_or("not within 20 s".into(), |t| format!("after {:.1} s", t.as_secs_f32())));
            let line = her.diary().into_iter().find(|l| l.starts_with("report: ")).unwrap_or_default();
            let is_a = line.starts_with("report: A") || line.starts_with("report: S");
            report.check("report", format!("the grade fits {name}"), !line.is_empty() && is_a == good, line);
            // It comes with the grade, after all lines have been read.
            let heart = pc::wait(Duration::from_secs(40), || her.shows("EyesOnMeLight", "Heart"));
            report.check("report", format!("the heart beats beside it after {name}"), heart.is_some(), heart.map_or("not within 40 s".into(), |t| format!("after {:.0} s", t.as_secs_f32())));
            if good {
                let away = pc::wait(Duration::from_secs(60), || !her.shows("EyesOnMeLight", "Report"));
                report.check("report", "she puts the letter away herself", away.is_some(), away.map_or("still there after 60 s".into(), |t| format!("after {:.0} s", t.as_secs_f32())));
                report.check("report", "she remembers that it was read", her.day().trim_end().ends_with(" 1 0"), "");
            }
        });
    }
    with_her(report, "report", root, "21000 0 6 5 0 0 1", &[("TEST_HOUR", "20")], |report, her| {
        let again = pc::wait(Duration::from_secs(8), || { pc::nudge(); her.shows("EyesOnMeLight", "Report") });
        report.check("report", "only once in an evening", again.is_none(), "");
    });
}

fn breaks(report: &mut Report, root: &Path) {
    for (turn, short, kind) in [("0", "0", "eye"), ("1", "0", "eye"), ("2", "0", "eye"), ("3", "0", "eye"), ("4", "0", "eye"), ("5", "0", "eye"), ("0", "2", "stand up")] {
        let name = if kind == "eye" { format!("eye exercise {}", turn.parse::<u32>().unwrap_or(0) + 1) } else { "the long break".to_string() };
        with_her(report, "breaks", root, "", &[NOON, ("TEST_BREAK", short), ("TEST_TURN", turn), ("TEST_SPEED", "12")], |report, her| {
            let begins = pc::wait(Duration::from_secs(15), || her.wrote(&format!("break: {kind}")));
            let dark = pc::wait(Duration::from_secs(3), || her.shows("EyesOnMeCurtain", ""));
            report.check("breaks", format!("{name} begins, and the screen gets dark"), begins.is_some() && dark.is_some(), begins.map_or("not within 15 s".into(), |t| format!("after {:.1} s", t.as_secs_f32())));
            let done = pc::wait(Duration::from_secs(60), || her.wrote("break done"));
            let mistakes = her.diary().into_iter().find(|l| l.starts_with("break done")).unwrap_or_default();
            report.check("breaks", format!("{name} ends by itself, although nobody does it"), done.is_some(), done.map_or("not within 60 s".into(), |t| format!("after {:.0} s, {mistakes}", t.as_secs_f32())));
            let light = pc::wait(Duration::from_secs(4), || !her.shows("EyesOnMeCurtain", ""));
            report.check("breaks", format!("the screen is bright again after {name}"), light.is_some(), "");
        });
    }
}

fn load(report: &mut Report, root: &Path) {
    let measure = |report: &mut Report, her: &Her, when: &str, secs: u32| {
        let (before, began) = (pc::usage(her.pid()).1, Instant::now());
        let threads = pc::threads(her.pid());
        // The most counts, not what it happens to be at the end.
        let watching = std::sync::atomic::AtomicBool::new(true);
        let (g, seen) = std::thread::scope(|s| {
            let seen = s.spawn(|| {
                let mut seen = Vec::new();
                while watching.load(std::sync::atomic::Ordering::Relaxed) {
                    seen.push(pc::usage(her.pid()).0);
                    std::thread::sleep(Duration::from_millis(100));
                }
                seen
            });
            let g = pc::graphics(her.pid(), secs);
            watching.store(false, std::sync::atomic::Ordering::Relaxed);
            (g, seen.join().unwrap_or_default())
        });
        let memory = seen.iter().copied().fold(0.0, f64::max);
        let cycles = pc::usage(her.pid()).1;
        let after = pc::threads(her.pid());
        let time = began.elapsed().as_secs_f64();
        let cycles = (cycles - before) / began.elapsed().as_secs_f64();
        report.check("load", format!("memory {when}"), memory > 0.0 && memory <= MOST_MEMORY, format!("{memory:.0} MB of at most {MOST_MEMORY}, {:.0} at the end", seen.last().unwrap_or(&0.0)));
        report.check("load", format!("graphics memory {when}"), g.memory > 0.0 && g.memory <= MOST_GRAPHICS_MEMORY, format!("{:.0} MB of at most {MOST_GRAPHICS_MEMORY}", g.memory));
        report.check("load", format!("graphics chip {when}"), g.hers <= MOST_GRAPHICS, format!("{:.1} % on average, {:.1} % at most", g.hers, g.most));
        let others: Vec<String> = g.all.iter().take(4).map(|(name, used)| format!("{name} {used:.1} %")).collect();
        report.add("load", format!("who uses the graphics chip {when}"), Outcome::Info, others.join(", "));
        // The first thread is hers, the ones without a name belong to Windows and the graphics driver.
        let first = after.first().map_or(0, |t| t.0);
        let mut by_thread: Vec<(f64, &str)> = after.iter().map(|(id, name, now)| {
            let used = now - threads.iter().find(|t| t.0 == *id).map_or(0.0, |t| t.2);
            (used / time, if *id == first { "she" } else if name.is_empty() { "driver" } else { name.as_str() })
        }).collect();
        by_thread.sort_by(|a, b| b.0.total_cmp(&a.0));
        let by_thread: Vec<String> = by_thread.iter().take(5).map(|(used, name)| format!("{name} {used:.0}")).collect();
        report.add("load", format!("processor {when}"), Outcome::Info, format!("{cycles:.0} million cycles a second: {}", by_thread.join(", ")));
    };
    with_her(report, "load", root, "", &[NOON, CALM, ("TEST_TRACE", "1")], |report, her| {
        std::thread::sleep(Duration::from_secs(12)); // her greeting is over
        measure(report, her, "in her corner", 10);
        report.add("load", "what that is, in millions a second", Outcome::Info, her.costs());
        let mut firefox = match Firefox::new(root) {
            Ok(f) => f,
            Err(why) => return report.add("load", "the jump", Outcome::Skipped, why),
        };
        if firefox.window(&format!("{}/Mail", firefox.here)).is_ok() {
            firefox.tab("https://x.com");
            if pc::wait(Duration::from_secs(12), || her.wrote("closed Social")).is_some() {
                measure(report, her, "while she jumps in to close a tab", 6);
            } else {
                report.check("load", "she jumps in to close a tab", false, "nothing was closed");
            }
        }
        report.check("load", "Windows tells her whether the screen is on", her.traced("the screen is on"), "");
        report.check("load", "still running well", her.is_alive(), "");
    });
    with_her(report, "load", root, "", &[NOON, CALM], |report, her| {
        std::thread::sleep(Duration::from_secs(4));
        pc::pick(her.window, 2);
        std::thread::sleep(Duration::from_secs(3));
        let (hidden, before) = (pc::usage(her.pid()), Instant::now());
        report.check("load", "she takes almost nothing while she is hidden", hidden.0 < MOST_HIDDEN, format!("{:.0} MB of at most {MOST_HIDDEN}", hidden.0));
        std::thread::sleep(Duration::from_secs(8));
        let cycles = (pc::usage(her.pid()).1 - hidden.1) / before.elapsed().as_secs_f64();
        report.add("load", "processor while she is hidden", Outcome::Info, format!("{cycles:.1} million cycles a second"));
        let without = pc::red_hair(false);
        pc::pick(her.window, 3);
        let back = pc::wait(Duration::from_secs(4), || pc::red_hair(false) > without + 3_000);
        report.check("load", "she comes back when you want her", back.is_some(), back.map_or("not within 4 s".into(), |t| format!("after {} ms", t.as_millis())));
    });
    with_her(report, "load", root, "21000 0 6 5 0 0 0", &[("TEST_HOUR", "20"), ("TEST_TRACE", "1")], |report, her| {
        pc::wait(Duration::from_secs(20), || { pc::nudge(); std::thread::sleep(Duration::from_millis(200)); her.shows("EyesOnMeLight", "Report") });
        measure(report, her, "at full height with the letter", 12);
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn counts_different_points() {
        let mut a = tiny_skia::Pixmap::new(4, 4).unwrap();
        a.fill(tiny_skia::Color::WHITE);
        let mut b = a.clone();
        assert_eq!(different(&a, &b), Ok((0, 16)));
        b.data_mut()[5] -= 3;
        assert_eq!(different(&a, &b), Ok((0, 16)), "too little to be seen");
        b.data_mut()[5] -= 1;
        assert_eq!(different(&a, &b), Ok((1, 16)));
        assert!(different(&a, &tiny_skia::Pixmap::new(5, 4).unwrap()).is_err());
    }

    #[test]
    fn no_site_is_both_banned_and_allowed() {
        assert!(!BANNED.iter().any(|b| ALLOWED.contains(b)));
        assert!(BANNED.iter().chain(&ALLOWED).all(|a| a.starts_with("https://")));
    }
}
