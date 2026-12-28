//! Her diary: what she closed and why, and what went wrong. It stays on this PC.

use std::{fs, io::Write, path::{Path, PathBuf}};
use windows_sys::Win32::System::SystemInformation::GetLocalTime;

/// A year of diary is a few hundred kilobytes. Beyond this, the older half moves to another file.
const FULL: u64 = 1 << 20;

/// Her files are in the home folder rather than AppData, so a copy started from a packaged app sees the same ones.
pub fn file(name: &str) -> PathBuf {
    std::env::home_dir().unwrap_or_default().join(format!(".focus-companion{name}.txt"))
}

pub fn path() -> PathBuf {
    file("-log")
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
        if let Ok(mut f) = std::fs::OpenOptions::new().append(true).create(true).open(file("-trace")) {
            let _ = writeln!(f, "{ms} {}", what());
        }
    }
}

#[cfg(not(debug_assertions))]
pub fn trace(_: impl FnOnce() -> String) {}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keeps_one_line_per_note_and_does_not_grow_forever() {
        let path = std::env::temp_dir().join("focus-companion-journal-test.txt");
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
