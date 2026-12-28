//! Collects the results and writes them down.

use std::{collections::BTreeMap, fmt::Write, time::Duration};

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Outcome {
    Passed,
    /// Only the second time. Worth a look if it happens often.
    Second,
    Failed,
    /// Could not be tried, for example because your own Discord is running.
    Skipped,
    /// A measurement without a limit.
    Info,
}

pub struct Check {
    pub part: &'static str,
    pub name: String,
    pub outcome: Outcome,
    pub detail: String,
}

#[derive(Default)]
pub struct Report {
    pub checks: Vec<Check>,
    pub about: Vec<(String, String)>,
    pub times: Vec<(&'static str, Duration)>,
}

impl Report {
    pub fn add(&mut self, part: &'static str, name: impl Into<String>, outcome: Outcome, detail: impl Into<String>) {
        let check = Check { part, name: name.into(), outcome, detail: detail.into() };
        if !matches!(outcome, Outcome::Passed) || part != "code" {
            println!("{:<8} {:<9} {}  {}", format!("{outcome:?}").to_uppercase(), check.part, check.name, check.detail);
        }
        self.checks.push(check);
    }

    pub fn check(&mut self, part: &'static str, name: impl Into<String>, ok: bool, detail: impl Into<String>) {
        self.add(part, name, if ok { Outcome::Passed } else { Outcome::Failed }, detail);
    }

    pub fn count(&self, outcome: Outcome) -> usize {
        self.checks.iter().filter(|c| c.outcome == outcome).count()
    }

    pub fn failed(&self) -> bool {
        self.count(Outcome::Failed) > 0
    }

    pub fn summary(&self) -> String {
        format!("{} passed, {} only the second time, {} FAILED, {} skipped, {} measurements", self.count(Outcome::Passed), self.count(Outcome::Second), self.count(Outcome::Failed), self.count(Outcome::Skipped), self.count(Outcome::Info))
    }

    pub fn markdown(&self) -> String {
        let clean = |s: &str| s.replace('|', "/").replace(['\r', '\n'], " ");
        let mut out = format!("# Checkup of Focus Companion\n\n**{}**\n\n", self.summary());
        for (what, value) in &self.about {
            let _ = writeln!(out, "- {what}: {value}");
        }
        out += "\n## By part\n\n| Part | Passed | Second time | Failed | Skipped | Seconds |\n|---|---|---|---|---|---|\n";
        for (part, time) in &self.times {
            let n = |o: Outcome| self.checks.iter().filter(|c| c.part == *part && c.outcome == o).count();
            let _ = writeln!(out, "| {part} | {} | {} | {} | {} | {:.0} |", n(Outcome::Passed), n(Outcome::Second), n(Outcome::Failed), n(Outcome::Skipped), time.as_secs_f32());
        }
        for (title, outcome) in [("Failed", Outcome::Failed), ("Only the second time", Outcome::Second), ("Measurements", Outcome::Info), ("Skipped", Outcome::Skipped)] {
            let found: Vec<_> = self.checks.iter().filter(|c| c.outcome == outcome).collect();
            if !found.is_empty() {
                let _ = writeln!(out, "\n## {title}\n");
                for c in found {
                    let _ = writeln!(out, "- **{}: {}** {}", c.part, clean(&c.name), clean(&c.detail));
                }
            }
        }
        out += "\n## Everything that passed\n";
        for (part, _) in &self.times {
            let passed: Vec<_> = self.checks.iter().filter(|c| c.part == *part && c.outcome == Outcome::Passed).collect();
            if passed.is_empty() {
                continue;
            }
            let _ = writeln!(out, "\n### {part}\n");
            if *part == "code" {
                // Hundreds of names: one line for each file.
                let mut files: BTreeMap<&str, Vec<&str>> = BTreeMap::new();
                for c in passed {
                    let (file, test) = c.name.split_once("::tests::").unwrap_or(("main", &c.name));
                    files.entry(file).or_default().push(test);
                }
                for (file, tests) in files {
                    let _ = writeln!(out, "- {file} ({}): {}", tests.len(), tests.join(", "));
                }
            } else {
                for c in passed {
                    let _ = writeln!(out, "- {}: {}", clean(&c.name), clean(&c.detail));
                }
            }
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_failure_is_never_hidden() {
        let mut r = Report::default();
        r.times.push(("tabs", Duration::from_secs(3)));
        r.check("tabs", "x.com", true, "closed after 50 ms");
        r.check("tabs", "a | b", false, "stayed\nopen");
        r.add("tabs", "Discord", Outcome::Skipped, "yours is running");
        let text = r.markdown();
        assert!(r.failed() && text.contains("1 FAILED") && text.contains("| tabs | 1 | 0 | 1 | 1 | 3 |"));
        assert!(text.contains("## Failed\n\n- **tabs: a / b** stayed open"));
    }
}
