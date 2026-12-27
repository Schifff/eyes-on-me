//! What you told her yourself: programs and video channels that are for work, or are not.
//! Your word always counts more than her own guess.

use std::{collections::BTreeMap, fs, io, path::Path};

#[derive(Default, Debug, PartialEq)]
pub struct Rules {
    /// "app:" and the path of a program, or "channel:" and its name. True means for work.
    known: BTreeMap<String, bool>,
}

pub fn app(path: &str) -> String {
    format!("app:{}", path.to_lowercase())
}

pub fn channel(name: &str) -> String {
    format!("channel:{}", name.trim().to_lowercase())
}

impl Rules {
    pub fn load(path: &Path) -> Rules {
        Self::read(&fs::read_to_string(path).unwrap_or_default())
    }

    /// One rule per line, starting with + or -. Lines she does not understand are skipped.
    fn read(text: &str) -> Rules {
        let line = |l: &str| Some((l.get(1..)?.trim().to_string(), match l.chars().next()? { '+' => true, '-' => false, _ => return None }));
        Rules { known: text.lines().filter_map(line).filter(|r| r.0.contains(':')).collect() }
    }

    fn write(&self) -> String {
        self.known.iter().map(|(what, work)| format!("{}{what}\n", if *work { '+' } else { '-' })).collect()
    }

    pub fn set(&mut self, what: String, for_work: bool, path: &Path) -> io::Result<()> {
        self.known.insert(what.replace(['\r', '\n'], " "), for_work);
        fs::write(path, self.write())
    }

    pub fn get(&self, what: &str) -> Option<bool> {
        self.known.get(what).copied()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn remembers_what_you_said() {
        let file = std::env::temp_dir().join("focus-companion-rules-test.txt");
        let _ = fs::remove_file(&file);
        let mut r = Rules::load(&file);
        assert_eq!(r, Rules::default());
        r.set(channel(" 3Blue1Brown "), true, &file).unwrap();
        r.set(app("C:\\Games\\X.exe"), true, &file).unwrap();
        r.set(app("C:\\Games\\X.exe"), false, &file).unwrap();
        r.set(channel("a\nb"), false, &file).unwrap();
        let again = Rules::load(&file);
        assert_eq!(again, r);
        assert_eq!((again.get("channel:3blue1brown"), again.get("app:c:\\games\\x.exe"), again.get("channel:b")), (Some(true), Some(false), None));
        fs::remove_file(&file).unwrap();
        assert_eq!(Rules::read("nonsense\n+\n\n?x:y\n+channel:ok\nї+channel:x"), Rules::read("+channel:ok"));
    }
}
