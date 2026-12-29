//! Starts the test build of her with a home of its own, and reads what she writes there.

use crate::pc::{self, Window};
use std::{fs, path::{Path, PathBuf}, process::{Child, Command, Stdio}, time::Duration};

pub struct Her {
    child: Child,
    home: PathBuf,
    pub window: Window,
    /// From the start until you can see her
    pub visible_after: Duration,
}

impl Her {
    /// `day` is her diary of today. The words in `env` are the test switches of the debug build, and `SETTINGS` is the
    /// content of the file with your choices.
    pub fn start(root: &Path, day: &str, env: &[(&str, &str)]) -> Result<Her, String> {
        let home = root.join("target/checkup/home");
        fs::create_dir_all(&home).map_err(|e| e.to_string())?;
        let _ = fs::remove_dir_all(home.join(".eyes-on-me"));
        fs::create_dir_all(home.join(".eyes-on-me")).map_err(|e| e.to_string())?;
        // Whoever has never worked with her meets her for the first time, and then she shows herself at any hour.
        let given = |name: &str| env.iter().find(|e| e.0 == name).map(|e| e.1);
        let _ = fs::write(home.join(".eyes-on-me/save.txt"), given("SAVE").unwrap_or("0 0 0 0 0"));
        if !day.is_empty() {
            let [y, m, d, ..] = pc::now();
            let _ = fs::write(home.join(".eyes-on-me/day.txt"), format!("{y}{m:02}{d:02} {day}"));
        }
        if let Some((_, settings)) = env.iter().find(|e| e.0 == "SETTINGS") {
            let _ = fs::write(home.join(".eyes-on-me/settings.txt"), settings);
        }
        let mut her = Command::new(root.join("target/debug/eyes-on-me.exe"));
        her.env("USERPROFILE", &home).envs(env.iter().copied()).stdout(Stdio::null()).stderr(Stdio::null());
        let child = her.spawn().map_err(|e| format!("she cannot be started: {e}"))?;
        let mut her = Her { child, home, window: 0, visible_after: Duration::ZERO };
        let pid = her.pid();
        let mut window = 0;
        let seen = pc::wait(Duration::from_secs(15), || {
            window = pc::windows("EyesOnMe").into_iter().find(|&w| pc::process_of(w) == pid && (given("SAVE").is_some() || pc::is_visible(w))).unwrap_or(0);
            window != 0 && (given("SAVE").is_some() || pc::size(window).0 > 50 || pc::windows("EyesOnMeLight").into_iter().any(|w| pc::process_of(w) == pid && pc::title(w) == "Stage" && pc::is_visible(w)))
        });
        her.window = window;
        her.visible_after = seen.ok_or("she did not appear within 15 s")?;
        Ok(her)
    }

    pub fn pid(&self) -> u32 {
        self.child.id()
    }

    /// Her diary, without titles of pages: windows of yours may be among them.
    pub fn diary(&self) -> Vec<String> {
        let text = fs::read(self.home.join(".eyes-on-me/log.txt")).unwrap_or_default();
        String::from_utf8_lossy(&text).lines().filter_map(|l| l.get(21..)).map(|l| l.split(" | ").next().unwrap_or(l).to_string()).collect()
    }

    pub fn wrote(&self, what: &str) -> bool {
        self.diary().iter().any(|l| l.contains(what))
    }

    /// What she notices, step by step. Needs TEST_TRACE.
    fn trace(&self) -> String {
        String::from_utf8_lossy(&fs::read(self.home.join(".eyes-on-me/trace.txt")).unwrap_or_default()).into_owned()
    }

    pub fn traced(&self, what: &str) -> bool {
        self.trace().contains(what)
    }

    /// How often she has spoken
    pub fn sentences(&self) -> usize {
        self.trace().matches("says something").count()
    }

    /// What the last ten seconds of her thread were spent on
    pub fn costs(&self) -> String {
        self.trace().lines().rev().find_map(|l| l.split_once("COST per second: ").map(|c| c.1.to_string())).unwrap_or_default()
    }

    pub fn settings(&self) -> String {
        fs::read_to_string(self.home.join(".eyes-on-me/settings.txt")).unwrap_or_default()
    }

    pub fn promise(&self) -> String {
        fs::read_to_string(self.home.join(".eyes-on-me/promise.txt")).unwrap_or_default()
    }

    pub fn day(&self) -> String {
        fs::read_to_string(self.home.join(".eyes-on-me/day.txt")).unwrap_or_default()
    }

    /// One of her other windows: the light, the report and so on.
    pub fn shows(&self, class: &str, title: &str) -> bool {
        pc::windows(class).into_iter().any(|w| pc::process_of(w) == self.pid() && pc::is_visible(w) && (title.is_empty() || pc::title(w) == title))
    }

    pub fn is_alive(&mut self) -> bool {
        matches!(self.child.try_wait(), Ok(None))
    }

    /// Asks her to go. An error if she does not, or if she crashed.
    pub fn stop(mut self) -> Result<Duration, String> {
        pc::ask_to_close(self.window);
        let mut code = None;
        let gone = pc::wait(Duration::from_secs(6), || {
            code = self.child.try_wait().ok().flatten();
            code.is_some()
        });
        if self.wrote("crashed") {
            return Err(format!("she crashed: {:?}", self.diary().into_iter().find(|l| l.contains("crashed"))));
        }
        match (gone, code.and_then(|c| c.code())) {
            (Some(time), Some(0)) => Ok(time),
            (Some(_), code) => Err(format!("she ended with code {code:?}")),
            (None, _) => Err("she did not go and had to be stopped".into()),
        }
    }
}

impl Drop for Her {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

/// Asks your copy to go. Gives where it is, if there was one, so that exactly this one can be started again.
pub fn send_yours_away() -> Result<Option<PathBuf>, String> {
    let yours = pc::windows("EyesOnMe");
    if yours.is_empty() {
        return Ok(None);
    }
    // Not a test build that was left over
    let program = yours.iter().filter_map(|&w| pc::program_of(w)).find(|p| !p.components().any(|c| c.as_os_str() == "debug"));
    yours.iter().for_each(|&w| pc::ask_to_close(w));
    let gone = pc::wait(Duration::from_secs(8), || !pc::is_running("eyes-on-me.exe"));
    gone.map(|_| program).ok_or("Your copy of her is still running. Quit her from the tray icon first.".into())
}
