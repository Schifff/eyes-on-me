//! Her diary: what she closed and why, and what went wrong. It stays on this PC.

use std::{fs, io::Write, path::{Path, PathBuf}};
use windows_sys::Win32::System::SystemInformation::GetLocalTime;

/// A year of diary is a few hundred kilobytes. Beyond this, the older half moves to another file.
const FULL: u64 = 1 << 20;

/// Her files are in the home folder rather than AppData, so a copy started from a packaged app sees the same ones.
pub fn folder() -> PathBuf {
    std::env::home_dir().unwrap_or_default().join(".eyes-on-me")
}

/// Everything she writes there. The old half of the diary has a name of its own.
pub const ALL_FILES: [&str; 9] = ["save", "day", "history", "stamina", "rules", "settings", "log", "trace", "pace"];

pub fn file(name: &str) -> PathBuf {
    folder().join(format!("{name}.txt"))
}

pub fn path() -> PathBuf {
    file("log")
}

pub fn note(text: &str) {
    let mut t = unsafe { std::mem::zeroed() };
    unsafe { GetLocalTime(&mut t) };
    let when = format!("{:04}-{:02}-{:02} {:02}:{:02}:{:02}", t.wYear, t.wMonth, t.wDay, t.wHour, t.wMinute, t.wSecond);
    // A diary that cannot be written is no reason to stop working.
    let _ = write(&path(), &when, text);
}

fn write(path: &Path, when: &str, text: &str) -> std::io::Result<()> {
    if fs::metadata(path).is_ok_and(|m| m.len() > FULL) {
        fs::rename(path, path.with_extension("old.txt"))?;
    }
    let text: String = text.chars().map(|c| if c.is_control() { ' ' } else { c }).take(400).collect();
    if let Some(folder) = path.parent() {
        fs::create_dir_all(folder)?;
    }
    // One write per line, so that two programs cannot mix their lines.
    fs::OpenOptions::new().create(true).append(true).open(path)?.write_all(format!("{when}  {text}\r\n").as_bytes())
}

/// With TEST_TRACE, what she notices is written with the time in milliseconds, to find out where time is lost.
#[cfg(debug_assertions)]
pub fn trace(what: impl FnOnce() -> String) {
    use std::io::Write;
    static ON: std::sync::LazyLock<bool> = std::sync::LazyLock::new(|| std::env::var_os("TEST_TRACE").is_some());
    if *ON {
        let ms = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |t| t.as_millis() % 1_000_000);
        // Kept open: opening it again every time cost more than what is measured.
        static FILE: std::sync::LazyLock<Option<std::fs::File>> = std::sync::LazyLock::new(|| std::fs::OpenOptions::new().append(true).create(true).open(file("trace")).ok());
        if let Some(mut f) = FILE.as_ref() {
            let _ = f.write_all(format!("{ms} {}\n", what()).as_bytes());
        }
    }
}

/// With TEST_TRACE, adds up the processor cycles this thread spends in a part of the program. They end up in the trace.
#[cfg(debug_assertions)]
pub fn cost<T>(what: &'static str, part: impl FnOnce() -> T) -> T {
    use std::{cell::RefCell, collections::BTreeMap, time::Instant};
    use windows_sys::Win32::System::{Threading::GetCurrentThread, WindowsProgramming::QueryThreadCycleTime};
    thread_local!(static SUM: RefCell<(BTreeMap<&'static str, (u32, u64)>, Option<Instant>)> = const { RefCell::new((BTreeMap::new(), None)) });
    let cycles = || unsafe { let mut c = 0; QueryThreadCycleTime(GetCurrentThread(), &mut c); c };
    let before = cycles();
    let result = part();
    let used = cycles() - before;
    let report = SUM.with_borrow_mut(|(sum, since)| {
        let entry = sum.entry(what).or_default();
        *entry = (entry.0 + 1, entry.1 + used);
        if since.get_or_insert_with(Instant::now).elapsed().as_secs() < 10 {
            return None;
        }
        *since = None;
        Some(std::mem::take(sum))
    });
    if let Some(sum) = report {
        trace(|| format!("COST per second: {}", sum.iter().map(|(k, v)| format!("{k} {:.1}x {:.1} Mcycles", v.0 as f32 / 10.0, v.1 as f64 / 1e7)).collect::<Vec<_>>().join(" | ")));
    }
    result
}

#[cfg(not(debug_assertions))]
pub fn cost<T>(_: &'static str, part: impl FnOnce() -> T) -> T {
    part()
}

#[cfg(not(debug_assertions))]
pub fn trace(_: impl FnOnce() -> String) {}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keeps_one_line_per_note_and_does_not_grow_forever() {
        let path = std::env::temp_dir().join("eyes-on-me-journal-test.txt");
        let old = path.with_extension("old.txt");
        let (_, _) = (fs::remove_file(&path), fs::remove_file(&old));
        write(&path, "T", "closed \"a\nb\r\"").unwrap();
        write(&path, "T", &"x".repeat(900)).unwrap();
        let text = fs::read_to_string(&path).unwrap();
        assert_eq!(text.lines().count(), 2);
        assert!(text.starts_with("T  closed \"a b \"\r\n") && text.lines().nth(1).unwrap().len() == 403);
        fs::write(&path, vec![b'x'; FULL as usize + 1]).unwrap();
        write(&path, "T", "new").unwrap();
        assert_eq!(fs::read_to_string(&path).unwrap(), "T  new\r\n");
        assert_eq!(fs::metadata(&old).unwrap().len(), FULL + 1);
        let (_, _) = (fs::remove_file(&path), fs::remove_file(&old));
    }
}
