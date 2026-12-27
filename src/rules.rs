//! What you told her yourself: programs and video channels that are for work, or are not.
//! Your word always counts more than her own guess.

use crate::brain::Lessons;
use std::{collections::BTreeMap, fs, io, path::Path};

#[derive(Clone, Debug, PartialEq)]
struct Rule {
    for_work: bool,
    /// How the thing described itself, so that she can learn from it.
    words: String,
}

#[derive(Default, Debug, PartialEq)]
pub struct Rules {
    /// "app:" and the path of a program, "channel:" and its name, or "site:" and its address.
    known: BTreeMap<String, Rule>,
}

pub fn app(path: &str) -> String {
    format!("app:{}", path.to_lowercase())
}

pub fn channel(name: &str) -> String {
    format!("channel:{}", name.trim().to_lowercase())
}

pub fn site(host: &str) -> String {
    format!("site:{}", host.trim_start_matches("www.").to_lowercase())
}

impl Rules {
    pub fn load(path: &Path) -> Rules {
        Self::read(&fs::read_to_string(path).unwrap_or_default())
    }

    /// One rule per line: + or -, what it is about, and after a tab its words. Other lines are skipped.
    pub fn read(text: &str) -> Rules {
        let line = |l: &str| {
            let for_work = match l.chars().next()? {
                '+' => true,
                '-' => false,
                _ => return None,
            };
            let (what, words) = l[1..].split_once('\t').unwrap_or((&l[1..], ""));
            Some((what.trim().to_string(), Rule { for_work, words: words.trim().to_string() }))
        };
        Rules { known: text.lines().filter_map(line).filter(|r| r.0.contains(':')).collect() }
    }

    pub fn write(&self) -> String {
        self.known.iter().map(|(what, r)| format!("{}{what}\t{}\n", if r.for_work { '+' } else { '-' }, r.words)).collect()
    }

    pub fn set(&mut self, what: &str, words: &str, for_work: bool, path: &Path) -> io::Result<()> {
        let one_line = |s: &str| s.replace(['\r', '\n', '\t'], " ").trim().to_string();
        self.known.insert(one_line(what), Rule { for_work, words: one_line(words) });
        fs::write(path, self.write())
    }

    pub fn get(&self, what: &str) -> Option<bool> {
        self.known.get(what).map(|r| r.for_work)
    }

    /// Everything you have said, as lessons for things she does not know yet.
    pub fn lessons(&self) -> Lessons {
        let mut lessons = Lessons::default();
        self.known.values().filter(|r| !r.words.is_empty()).for_each(|r| lessons.teach(&r.words, r.for_work));
        lessons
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
        r.set(&channel(" 3Blue1Brown "), "Neural networks 3Blue1Brown", true, &file).unwrap();
        r.set(&app("C:\\Games\\X.exe"), "x", true, &file).unwrap();
        r.set(&app("C:\\Games\\X.exe"), "x", false, &file).unwrap();
        r.set(&channel("a\nb"), "tab\there", false, &file).unwrap();
        r.set(&site("www.Example.org"), "", true, &file).unwrap();
        let again = Rules::load(&file);
        assert_eq!(again, r);
        assert_eq!((again.get("channel:3blue1brown"), again.get("app:c:\\games\\x.exe"), again.get("channel:b"), again.get("site:example.org")), (Some(true), Some(false), None, Some(true)));
        fs::remove_file(&file).unwrap();
        // Rules from before she learned words, and nonsense
        assert_eq!(Rules::read("nonsense\n+\n\n?x:y\n+channel:ok\nї+channel:x"), Rules::read("+channel:ok\t"));
    }

    #[test]
    fn learns_from_what_you_said() {
        let rules = Rules::read("+channel:chessdojo\tSicilian Defense best opening traps ChessDojo\n-app:x\n");
        let alike = "Najdorf Defense best opening traps ChessDojo";
        assert!(rules.lessons().read(alike).learn > Lessons::default().read(alike).learn + 0.15);
    }
}
