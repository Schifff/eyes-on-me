//! A Firefox of its own, with an empty profile, and a small web site on this PC with harmless pages that carry
//! dangerous names.

use crate::pc::{self, Window};
use std::{io::{Read, Write}, net::TcpListener, path::{Path, PathBuf}, process::{Command, Stdio}, time::Duration};
use windows::Win32::{
    Foundation::HWND,
    System::{Com::*, Variant::VARIANT},
    UI::Accessibility::*,
};

const SETTINGS: &str = r#"
user_pref("browser.aboutwelcome.enabled", false);
user_pref("browser.shell.checkDefaultBrowser", false);
user_pref("browser.startup.homepage_override.mstone", "ignore");
user_pref("browser.startup.page", 0);
user_pref("browser.newtabpage.enabled", false);
user_pref("datareporting.policy.dataSubmissionEnabled", false);
user_pref("toolkit.telemetry.reportingpolicy.firstRun", false);
user_pref("trailhead.firstrun.didSeeAboutWelcome", true);
user_pref("termsofuse.bypassNotification", true);
user_pref("browser.sessionstore.resume_from_crash", false);
user_pref("browser.tabs.warnOnClose", false);
user_pref("browser.warnOnQuit", false);
user_pref("browser.profiles.enabled", false);
user_pref("media.volume_scale", "0.0");
"#;

pub struct Firefox {
    program: PathBuf,
    profile: PathBuf,
    tools: IUIAutomation,
    /// Where the pages of this PC are.
    pub here: String,
    windows: Vec<Window>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Tab {
    pub name: String,
    pub selected: bool,
}

/// Answers every address with a page that is called like it.
fn serve() -> std::io::Result<String> {
    let listener = TcpListener::bind("127.0.0.1:0")?;
    let here = format!("http://localhost:{}", listener.local_addr()?.port());
    std::thread::spawn(move || {
        for mut stream in listener.incoming().flatten() {
            let mut request = [0u8; 2048];
            let n = stream.read(&mut request).unwrap_or(0);
            let name = String::from_utf8_lossy(&request[..n]).split_whitespace().nth(1).unwrap_or("/").trim_matches('/').replace("%20", " ");
            let page = format!("<!doctype html><meta charset=utf-8><title>{name}</title><h1>{name}</h1>");
            let _ = write!(stream, "HTTP/1.1 200 OK\r\nContent-Type: text/html\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{page}", page.len());
        }
    });
    Ok(here)
}

impl Firefox {
    pub fn new(root: &Path) -> Result<Firefox, String> {
        let program = PathBuf::from(std::env::var("ProgramFiles").unwrap_or_default()).join("Mozilla Firefox/firefox.exe");
        if !program.exists() {
            return Err("Firefox is not installed".into());
        }
        let profile = root.join("target/checkup/firefox");
        std::fs::create_dir_all(&profile).and_then(|_| std::fs::write(profile.join("user.js"), SETTINGS)).map_err(|e| e.to_string())?;
        let tools = unsafe {
            let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
            CoCreateInstance(&CUIAutomation, None, CLSCTX_INPROC_SERVER).map_err(|e| e.to_string())?
        };
        Ok(Firefox { program, profile, tools, here: serve().map_err(|e| e.to_string())?, windows: Vec::new() })
    }

    fn run(&self, how: &str, address: &str) {
        let _ = Command::new(&self.program).arg("-profile").arg(&self.profile).args([how, address]).stdout(Stdio::null()).stderr(Stdio::null()).spawn();
    }

    /// Opens a window and waits until its page is there.
    pub fn window(&mut self, address: &str) -> Result<Window, String> {
        let before = pc::windows("MozillaWindowClass");
        self.run("-new-window", address);
        let mut new = 0;
        pc::wait(Duration::from_secs(25), || {
            new = pc::windows("MozillaWindowClass").into_iter().find(|w| !before.contains(w) && pc::is_visible(*w) && !self.tabs(*w).is_empty()).unwrap_or(0);
            new != 0
        }).ok_or("no Firefox window within 25 s")?;
        self.windows.push(new);
        std::thread::sleep(Duration::from_millis(1_200));
        Ok(new)
    }

    /// Opens a tab in the window that was used last.
    pub fn tab(&self, address: &str) {
        self.run("-new-tab", address);
    }

    pub fn tabs(&self, window: Window) -> Vec<Tab> {
        let find = || unsafe {
            let class = self.tools.CreatePropertyConditionEx(UIA_ClassNamePropertyId, &VARIANT::from("tabbrowser-tab"), PropertyConditionFlags_MatchSubstring).ok()?;
            let kind = self.tools.CreatePropertyCondition(UIA_ControlTypePropertyId, &VARIANT::from(UIA_TabItemControlTypeId.0)).ok()?;
            let found = self.tools.ElementFromHandle(HWND(window as _)).ok()?.FindAll(TreeScope_Descendants, &self.tools.CreateAndCondition(&class, &kind).ok()?).ok()?;
            Some((0..found.Length().ok()?).filter_map(|i| {
                let tab = found.GetElement(i).ok()?;
                let selected = tab.GetCurrentPropertyValue(UIA_SelectionItemIsSelectedPropertyId).is_ok_and(|v| bool::try_from(&v).unwrap_or(false));
                Some(Tab { name: tab.CurrentName().ok()?.to_string(), selected })
            }).collect())
        };
        find().unwrap_or_default()
    }

    pub fn close_all(&mut self) {
        let mine = std::mem::take(&mut self.windows);
        mine.iter().filter(|w| pc::is_there(**w)).for_each(|&w| pc::ask_to_close(w));
        pc::wait(Duration::from_secs(8), || !mine.iter().any(|&w| pc::is_there(w)));
        std::thread::sleep(Duration::from_millis(700)); // Firefox lets go of its profile a little later
    }
}

impl Drop for Firefox {
    fn drop(&mut self) {
        self.close_all();
    }
}
