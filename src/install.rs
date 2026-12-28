//! Her own setup: one file that asks its questions, copies itself to where your programs are, and can take itself away
//! again. It needs no administrator, because it only touches your own account.

use crate::{journal, keeper};
use std::{fs, io, path::{Path, PathBuf}, process::Command, ptr::null_mut, time::{Duration, Instant}};
use windows::{core::{Interface, HSTRING}, Win32::{
    System::Com::{CoCreateInstance, CoInitializeEx, IPersistFile, CLSCTX_INPROC_SERVER, COINIT_APARTMENTTHREADED},
    UI::Shell::{IShellLinkW, ShellLink},
}};
use windows_sys::{core::w, Win32::{System::Registry::*, UI::WindowsAndMessaging::*}};

pub const NAME: &str = "Eyes on Me";
const PROGRAM: &str = "eyes-on-me.exe";
/// Test builds leave the real entry alone.
const ENTRY: *const u16 = if cfg!(debug_assertions) {
    w!("Software\\Microsoft\\Windows\\CurrentVersion\\Uninstall\\EyesOnMe-test")
} else {
    w!("Software\\Microsoft\\Windows\\CurrentVersion\\Uninstall\\EyesOnMe")
};

/// The setup is the program itself under another name, for example EyesOnMe-Setup.exe.
pub fn is_setup() -> bool {
    std::env::args().any(|a| a == "--setup") || std::env::current_exe().ok().and_then(|p| Some(p.file_stem()?.to_string_lossy().to_lowercase().contains("setup"))).unwrap_or(false)
}

fn place(variable: &str, rest: &str) -> io::Result<PathBuf> {
    std::env::var_os(variable).map(|p| PathBuf::from(p).join(rest)).ok_or_else(|| io::Error::other(format!("Windows does not say where {variable} is")))
}

fn folder() -> io::Result<PathBuf> {
    place("LOCALAPPDATA", &format!("Programs\\{NAME}"))
}

fn shortcut() -> io::Result<PathBuf> {
    place("APPDATA", &format!("Microsoft\\Windows\\Start Menu\\Programs\\{NAME}.lnk"))
}

/// Puts her where programs belong and starts her there.
pub fn install(with_windows: bool) -> io::Result<()> {
    let folder = folder()?;
    let program = folder.join(PROGRAM);
    fs::create_dir_all(&folder)?;
    copy(&std::env::current_exe()?, &program)?;
    // Without these two she still works, so a mistake there does not stop her.
    if let Err(e) = shortcut().and_then(|link| link_to(&program, &link)) {
        journal::note(&format!("no entry in the start menu: {e}"));
    }
    register(&program);
    keeper::start_program(&program, with_windows);
    journal::note(&format!("installed in {}", folder.display()));
    Command::new(&program).spawn().map(|_| ())
}

/// Copies the program over the old one. That works only once the old one has gone.
fn copy(from: &Path, to: &Path) -> io::Result<()> {
    if from == to {
        return Ok(());
    }
    send_away();
    let began = Instant::now();
    loop {
        // Under another name first, so that there is never half a program.
        let new = to.with_extension("new");
        match fs::copy(from, &new).and_then(|_| fs::rename(&new, to)) {
            Err(_) if began.elapsed() < Duration::from_secs(8) => std::thread::sleep(Duration::from_millis(200)),
            result => {
                let _ = fs::remove_file(&new);
                return result;
            }
        }
    }
}

/// Asks a copy that is running to go.
fn send_away() {
    if cfg!(debug_assertions) {
        return; // the checkup has only its own copy, and yours is none of its business
    }
    unsafe {
        let her = FindWindowW(w!("EyesOnMe"), null_mut());
        if !her.is_null() {
            PostMessageW(her, WM_CLOSE, 0, 0);
        }
    }
}

fn link_to(program: &Path, link: &Path) -> io::Result<()> {
    let make = || unsafe {
        let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
        let shell: IShellLinkW = CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER)?;
        shell.SetPath(&HSTRING::from(program))?;
        shell.SetDescription(&HSTRING::from("Vexie keeps an eye on you"))?;
        shell.cast::<IPersistFile>()?.Save(&HSTRING::from(link), true)
    };
    make().map_err(io::Error::other)
}

/// The list of installed programs in the settings of Windows
fn register(program: &Path) {
    let size = fs::metadata(program).map_or(0, |m| m.len() / 1024) as u32;
    let texts = [
        (w!("DisplayName"), NAME.to_string()),
        (w!("DisplayVersion"), env!("CARGO_PKG_VERSION").to_string()),
        (w!("Publisher"), NAME.to_string()),
        (w!("DisplayIcon"), program.display().to_string()),
        (w!("UninstallString"), format!("\"{}\" --uninstall", program.display())),
    ];
    unsafe {
        for (name, text) in texts {
            let wide: Vec<u16> = text.encode_utf16().chain([0]).collect();
            RegSetKeyValueW(HKEY_CURRENT_USER, ENTRY, name, REG_SZ, wide.as_ptr() as _, wide.len() as u32 * 2);
        }
        for (name, number) in [(w!("EstimatedSize"), size), (w!("NoModify"), 1), (w!("NoRepair"), 1)] {
            RegSetKeyValueW(HKEY_CURRENT_USER, ENTRY, name, REG_DWORD, &number as *const u32 as _, 4);
        }
    }
}

/// Takes her away again. Her diary only goes if you say so.
pub fn uninstall() {
    let ask = |text: &str, how: MESSAGEBOX_STYLE| {
        let wide: Vec<u16> = text.encode_utf16().chain([0]).collect();
        unsafe { MessageBoxW(null_mut(), wide.as_ptr(), w!("Eyes on Me"), how | MB_SETFOREGROUND) }
    };
    if ask("You really want Vexie to go?", MB_YESNO | MB_ICONQUESTION | MB_DEFBUTTON2) != IDYES {
        return;
    }
    let forget = ask("Shall I take my diary and your settings with me?\n\nNo keeps them, in case you miss me.", MB_YESNO | MB_ICONQUESTION | MB_DEFBUTTON2) == IDYES;
    let done = remove(forget);
    ask(if done { "Gone. The room is quiet now. You know where to find me." } else { "I am still running, or a file is in use. Quit me from the tray first, then try again." }, if done { MB_OK } else { MB_OK | MB_ICONWARNING });
}

fn remove(forget: bool) -> bool {
    send_away();
    let Ok(folder) = folder() else { return false };
    let program = folder.join(PROGRAM);
    // A program cannot delete itself while it runs, but it can move out of the way, on the same drive. What is left of
    // it goes a moment after its end.
    let aside = folder.with_file_name(format!("eyes-on-me-{}.old", std::process::id()));
    let began = Instant::now();
    while program.exists() && fs::rename(&program, &aside).is_err() && fs::remove_file(&program).is_err() {
        if began.elapsed() > Duration::from_secs(8) {
            return false;
        }
        std::thread::sleep(Duration::from_millis(200));
    }
    if aside.exists() {
        use std::os::windows::process::CommandExt;
        const NO_WINDOW: u32 = 0x0800_0000;
        let _ = Command::new("cmd").raw_arg(format!("/d /c \"ping -n 4 127.0.0.1 >nul & del /f /q \"{}\"\"", aside.display())).creation_flags(NO_WINDOW).current_dir(std::env::temp_dir()).spawn();
    }
    // Only if nothing of yours is in it
    let _ = fs::remove_dir(&folder);
    if let Ok(link) = shortcut() {
        let _ = fs::remove_file(link);
    }
    keeper::forget_start();
    unsafe { RegDeleteTreeW(HKEY_CURRENT_USER, ENTRY) };
    if forget {
        // Only what she wrote herself, never a whole folder.
        for name in journal::ALL_FILES {
            let _ = fs::remove_file(journal::file(name));
        }
        let _ = fs::remove_file(journal::path().with_extension("old.txt"));
        let _ = fs::remove_dir(journal::folder());
    }
    true
}

/// For the checkup: whether Windows lists her among your programs.
#[cfg(debug_assertions)]
pub fn is_listed() -> bool {
    let mut size = 0;
    unsafe { RegGetValueW(HKEY_CURRENT_USER, ENTRY, w!("UninstallString"), RRF_RT_REG_SZ, null_mut(), null_mut(), &mut size) == 0 }
}

/// For the checkup, which cannot press the buttons of a question: `--uninstall-now` answers yes, and `forget` goes with it.
#[cfg(debug_assertions)]
pub fn uninstall_now() -> bool {
    remove(true) && !is_listed()
}
