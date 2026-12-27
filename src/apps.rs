//! Works out what an unknown program is for, without a list of names: what Windows knows about it,
//! where it is installed, which files lie beside it, and how it describes itself.

use crate::brain::Lessons;
use std::{collections::HashMap, fs, path::Path, ptr::{null, null_mut}};
use windows_sys::{core::w, Win32::{Foundation::ERROR_SUCCESS, Storage::FileSystem::*, System::Registry::*}};

/// What gave a program away.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Clue {
    /// Windows keeps a list of games for its Game Mode.
    WindowsSaysGame,
    /// Installed by a game shop, or built with a game engine.
    GameFiles,
    /// How it describes itself.
    Words,
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Verdict {
    Fun(Clue),
    /// Clearly a tool for work or studying.
    Work,
    /// Neutral, useful, or not clear enough to act.
    Fine,
}

/// Closing the wrong program is worse than missing one, so words alone must be very clear.
pub const SURE: f32 = 0.9;

/// This likely to be about studying or technology makes it work.
const WORK: f32 = 0.6;

/// Folders in which game shops install their games.
const GAME_FOLDERS: [&str; 8] = ["\\steamapps\\common\\", "\\epic games\\", "\\gog galaxy\\games\\", "\\gog games\\", "\\riot games\\", "\\xboxgames\\", "\\ea games\\", "\\ubisoft game launcher\\games\\"];
/// Parts of game engines and shops that lie beside a game.
const GAME_FILES: [&str; 8] = ["unityplayer.dll", "steam_api64.dll", "steam_api.dll", "galaxy64.dll", "eossdk-win64-shipping.dll", "easyanticheat", "battleye", "fmod.dll"];

/// Remembers its verdicts: the files are read only once per program.
#[derive(Default)]
pub struct Apps {
    known: HashMap<String, Verdict>,
}

impl Apps {
    /// After a correction everything is looked at again.
    pub fn forget(&mut self) {
        self.known.clear();
    }

    /// `path` is the full path of the program.
    pub fn judge(&mut self, path: &str, lessons: &Lessons) -> Verdict {
        let key = path.to_lowercase();
        if let Some(&verdict) = self.known.get(&key) {
            return verdict;
        }
        let verdict = examine(&key, windows_says_game(&key), &files_beside(path), &describe(path), lessons);
        self.known.insert(key, verdict);
        verdict
    }
}

fn examine(path: &str, listed: bool, beside: &[String], words: &str, lessons: &Lessons) -> Verdict {
    // Windows itself, and its Store apps for settings and the like
    if path.is_empty() || path.contains("\\windows\\") {
        return Verdict::Fine;
    }
    let guess = lessons.read(words);
    if listed && guess.learn < 0.6 {
        return Verdict::Fun(Clue::WindowsSaysGame);
    }
    // Tools for making games carry the same files, but describe themselves as tools.
    let in_shop = GAME_FOLDERS.iter().any(|f| path.contains(f));
    let engine = beside.iter().any(|f| GAME_FILES.iter().any(|g| f.starts_with(g)));
    if (in_shop || engine) && guess.learn < 0.6 {
        return Verdict::Fun(Clue::GameFiles);
    }
    if words.chars().filter(|c| c.is_alphabetic()).count() >= 4 && guess.fun >= SURE {
        return Verdict::Fun(Clue::Words);
    }
    if guess.learn >= WORK { Verdict::Work } else { Verdict::Fine }
}

fn files_beside(path: &str) -> Vec<String> {
    let Some(folder) = Path::new(path).parent() else { return Vec::new() };
    let Ok(files) = fs::read_dir(folder) else { return Vec::new() };
    files.flatten().take(2_000).map(|f| f.file_name().to_string_lossy().to_lowercase()).collect()
}

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain([0]).collect()
}

/// Whether the program is in the list of games that Windows keeps.
fn windows_says_game(path: &str) -> bool {
    unsafe {
        let mut root = null_mut();
        if RegOpenKeyExW(HKEY_CURRENT_USER, w!("System\\GameConfigStore\\Children"), 0, KEY_READ, &mut root) != ERROR_SUCCESS {
            return false;
        }
        let mut name = [0u16; 256];
        let mut found = false;
        for i in 0.. {
            let mut len = name.len() as u32;
            if found || RegEnumKeyExW(root, i, name.as_mut_ptr(), &mut len, null(), null_mut(), null_mut(), null_mut()) != ERROR_SUCCESS {
                break;
            }
            let mut text = [0u16; 1024];
            let mut size = std::mem::size_of_val(&text) as u32;
            if RegGetValueW(root, name.as_ptr(), w!("MatchedExeFullPath"), RRF_RT_REG_SZ, null_mut(), text.as_mut_ptr() as _, &mut size) == ERROR_SUCCESS {
                let len = text.iter().position(|&c| c == 0).unwrap_or(0);
                found = len > 0 && String::from_utf16_lossy(&text[..len]).to_lowercase() == path;
            }
        }
        RegCloseKey(root);
        found
    }
}

/// The name, description and maker that a program states in its file, with its own name if it says nothing.
pub fn describe(path: &str) -> String {
    let name = Path::new(path).file_stem().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
    unsafe {
        let file = wide(path);
        let size = GetFileVersionInfoSizeW(file.as_ptr(), null_mut());
        let mut data = vec![0u8; size as usize];
        if size == 0 || GetFileVersionInfoW(file.as_ptr(), 0, size, data.as_mut_ptr() as _) == 0 {
            return name;
        }
        let (mut start, mut len) = (null_mut(), 0);
        if VerQueryValueW(data.as_ptr() as _, w!("\\VarFileInfo\\Translation"), &mut start, &mut len) == 0 || len < 4 {
            return name;
        }
        let language = std::slice::from_raw_parts(start as *const u16, 2);
        let mut words: Vec<String> = vec![name];
        for field in ["FileDescription", "ProductName", "CompanyName"] {
            let key = wide(&format!("\\StringFileInfo\\{:04x}{:04x}\\{field}", language[0], language[1]));
            if VerQueryValueW(data.as_ptr() as _, key.as_ptr(), &mut start, &mut len) != 0 && len > 1 {
                let text = String::from_utf16_lossy(std::slice::from_raw_parts(start as *const u16, len as usize - 1));
                let text = text.trim_matches(['\0', ' ']).to_string();
                if !words.contains(&text) {
                    words.push(text);
                }
            }
        }
        words.join(" ")
    }
}

/// For measuring: everything the decision is based on.
#[cfg(test)]
pub fn explain(path: &str) -> (Verdict, crate::brain::Guess, String) {
    let words = describe(path);
    let low = path.to_lowercase();
    (examine(&low, windows_says_game(&low), &files_beside(path), &words, &Lessons::default()), Lessons::default().read(&words), words)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn see(path: &str, listed: bool, beside: &[&str], words: &str) -> Verdict {
        examine(path, listed, &beside.iter().map(|s| s.to_string()).collect::<Vec<_>>(), words, &Lessons::default())
    }

    #[test]
    fn finds_games_without_knowing_their_names() {
        let nothing = "qwx";
        assert_eq!(see("d:\\steam\\steamapps\\common\\qwx\\qwx.exe", false, &[], nothing), Verdict::Fun(Clue::GameFiles));
        assert_eq!(see("d:\\stuff\\qwx.exe", false, &["qwx.exe", "unityplayer.dll"], nothing), Verdict::Fun(Clue::GameFiles));
        assert_eq!(see("d:\\stuff\\qwx.exe", true, &[], nothing), Verdict::Fun(Clue::WindowsSaysGame));
        assert_eq!(see("d:\\stuff\\qwx.exe", false, &["qt6core.dll"], nothing), Verdict::Fine);
        assert_eq!(see("c:\\windows\\explorer.exe", true, &["steam_api.dll"], "steam games"), Verdict::Fine);
        assert_eq!(see("", false, &[], ""), Verdict::Fine);
    }

    #[test]
    fn never_calls_your_work_programs_fun() {
        for words in ["Code Visual Studio Code Microsoft Corporation", "pycharm64 PyCharm JetBrains s.r.o.", "VirtualBox Oracle VirtualBox Manager", "soffice LibreOffice The Document Foundation", "xournalpp Xournal++", "Telegram Telegram Desktop Telegram FZ-LLC",
            "WhatsApp WhatsApp Inc.", "claude Claude Anthropic", "mspaint Paint Microsoft Corporation", "firefox Firefox Mozilla Corporation", "Wireshark Wireshark Foundation", "x"] {
            assert!(!matches!(see("c:\\program files\\some\\app.exe", false, &[], words), Verdict::Fun(_)), "{words}: {:?}", Lessons::default().read(words));
        }
    }

    /// Judges every program in the Start menu of this PC. Look through the list after training.
    #[test]
    #[ignore = "depends on this PC"]
    fn judge_this_pc() {
        let list = std::fs::read_to_string("target/programs.txt").expect("a list of program paths");
        for path in list.lines().filter(|l| !l.trim().is_empty()) {
            let (verdict, g, words) = explain(path);
            println!("{} learn {:.2} plain {:.2} fun {:.2} | {}", match verdict { Verdict::Fun(c) => format!("CLOSE {c:?}"), Verdict::Work => "work".into(), Verdict::Fine => "ok".into() }, g.learn, g.plain, g.fun, words);
        }
    }
}
