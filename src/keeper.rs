//! Keeps her alive: a tiny second process that starts her again if she crashes or is killed.
//! Quitting from her menu ends both. Also starts her together with Windows.

use crate::journal;
use std::{path::Path, process::Command, ptr::null_mut, time::{Duration, Instant}};
use windows_sys::{core::w, Win32::{Foundation::ERROR_SUCCESS, System::Registry::*}};

/// The keeper starts the program itself again with this word.
pub const HER: &str = "--her";
/// If she fails this often within ten minutes, starting her again does not help.
const TRIES: usize = 5;
const WINDOW: Duration = Duration::from_secs(600);

/// Runs until she quits properly.
pub fn keep() {
    let Ok(program) = std::env::current_exe() else { return };
    let mut falls: Vec<Instant> = Vec::new();
    loop {
        let end = Command::new(&program).arg(HER).spawn().and_then(|mut her| her.wait());
        match end {
            Ok(status) if status.success() => return,
            Ok(status) => journal::note(&format!("she stopped unexpectedly ({status}), starting her again")),
            Err(e) => journal::note(&format!("she could not be started: {e}")),
        }
        if !may_try_again(&mut falls, Instant::now()) {
            journal::note("she keeps stopping, giving up");
            return;
        }
        std::thread::sleep(Duration::from_secs(1));
    }
}

fn may_try_again(falls: &mut Vec<Instant>, now: Instant) -> bool {
    falls.retain(|&f| now.duration_since(f) < WINDOW);
    falls.push(now);
    falls.len() <= TRIES
}

const RUN: *const u16 = w!("Software\\Microsoft\\Windows\\CurrentVersion\\Run");
const NAME: *const u16 = if cfg!(debug_assertions) { w!("EyesOnMe-test") } else { w!("EyesOnMe") };

/// What is written in the list of programs that Windows starts. Empty means you switched it off.
fn start_entry() -> Option<String> {
    let mut text = [0u16; 1024];
    let mut size = std::mem::size_of_val(&text) as u32;
    let found = unsafe { RegGetValueW(HKEY_CURRENT_USER, RUN, NAME, RRF_RT_REG_SZ, null_mut(), text.as_mut_ptr() as _, &mut size) };
    (found == ERROR_SUCCESS).then(|| String::from_utf16_lossy(&text[..text.iter().position(|&c| c == 0).unwrap_or(0)]))
}

pub fn starts_with_windows() -> bool {
    start_entry().is_some_and(|e| !e.is_empty())
}

pub fn start_with_windows(on: bool) {
    // The checkup presses every switch. After the next start of Windows a test build would stand beside the real one.
    if cfg!(debug_assertions) {
        return;
    }
    if let Ok(program) = std::env::current_exe() {
        start_program(&program, on);
    }
}

/// Off is written down as well, so that she remembers it.
pub fn start_program(program: &Path, on: bool) {
    let command = if on { format!("\"{}\"", program.display()) } else { String::new() };
    let wide: Vec<u16> = command.encode_utf16().chain([0]).collect();
    let done = unsafe { RegSetKeyValueW(HKEY_CURRENT_USER, RUN, NAME, REG_SZ, wide.as_ptr() as _, wide.len() as u32 * 2) };
    journal::note(&format!("starting with Windows: {}", if done != ERROR_SUCCESS { "could not be changed" } else if on { "on" } else { "off" }));
}

/// When she is taken away again
pub fn forget_start() {
    unsafe { RegDeleteKeyValueW(HKEY_CURRENT_USER, RUN, NAME) };
}

/// On from the first start, until you switch it off. Follows the program when it is moved.
pub fn set_up_start() {
    let Ok(program) = std::env::current_exe() else { return };
    match start_entry() {
        Some(entry) if entry.is_empty() || entry == format!("\"{}\"", program.display()) => {}
        _ => start_with_windows(true),
    }
}

/// Quitting in working hours takes a second thought.
#[derive(Default)]
pub struct Leaving {
    asked: Option<u64>,
}

/// How long she makes you wait, and how long your request then stays valid.
#[cfg(test)]
pub const THINK_MS: u64 = 5 * 60 * 1000;
const VALID_MS: u64 = 60 * 60 * 1000;

#[derive(PartialEq, Debug)]
pub enum Reply {
    Go,
    /// Milliseconds until you may.
    Wait(u64),
}

impl Leaving {
    pub fn ask(&mut self, now: u64, working_hours: bool, think: u64) -> Reply {
        if !working_hours || think == 0 {
            return Reply::Go;
        }
        match self.waiting(now, think) {
            Some(0) => Reply::Go,
            Some(left) => Reply::Wait(left),
            None => {
                self.asked = Some(now);
                Reply::Wait(think)
            }
        }
    }

    /// You have done something for it, so for the next hour you may go at once.
    pub fn earned(&mut self, now: u64, think: u64) {
        self.asked = Some(now.saturating_sub(think));
    }

    /// Milliseconds left to wait. None if you have not asked, or changed your mind long ago.
    pub fn waiting(&self, now: u64, think: u64) -> Option<u64> {
        let passed = now - self.asked?;
        (passed <= VALID_MS).then(|| think.saturating_sub(passed))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn gives_up_only_after_many_falls_in_a_row() {
        let start = Instant::now();
        let mut falls = Vec::new();
        assert!((0..5).all(|i| may_try_again(&mut falls, start + Duration::from_secs(i))));
        assert!(!may_try_again(&mut falls, start + Duration::from_secs(6)));
        // One fall every five minutes is no reason to give up.
        let mut falls = Vec::new();
        assert!((0..50).all(|i| may_try_again(&mut falls, start + Duration::from_secs(i * 300))));
    }

    #[test]
    fn quitting_needs_a_second_thought() {
        let mut l = Leaving::default();
        assert_eq!(l.ask(0, false, THINK_MS), Reply::Go);
        assert_eq!(l.waiting(0, THINK_MS), None);
        assert_eq!(l.ask(1_000, true, THINK_MS), Reply::Wait(THINK_MS));
        assert_eq!(l.ask(61_000, true, THINK_MS), Reply::Wait(THINK_MS - 60_000));
        assert_eq!(l.ask(1_000 + THINK_MS, true, THINK_MS), Reply::Go);
        let mut worked = Leaving::default();
        worked.earned(2 * THINK_MS, THINK_MS);
        assert_eq!(worked.ask(2 * THINK_MS + 1, true, THINK_MS), Reply::Go);
        // Much later it is a new request.
        assert_eq!(l.ask(1_000 + VALID_MS + 1, true, THINK_MS), Reply::Wait(THINK_MS));
        assert_eq!(l.ask(1_000 + VALID_MS + 2, false, THINK_MS), Reply::Go, "evenings are free");
    }
}
