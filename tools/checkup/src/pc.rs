//! The Windows side: windows, processes, the mouse, and what a program uses.

use std::{path::Path, process::{Command, Stdio}, time::{Duration, Instant}};
use windows_sys::{
    core::w,
    Win32::{
        Foundation::*,
        System::{Power::*, ProcessStatus::*, SystemInformation::GetLocalTime, Threading::*, WindowsProgramming::QueryProcessCycleTime},
        UI::{Input::KeyboardAndMouse::*, WindowsAndMessaging::*},
    },
};

/// A window as a number, so that it can be sent anywhere.
pub type Window = isize;

pub fn wait(limit: Duration, mut done: impl FnMut() -> bool) -> Option<Duration> {
    let began = Instant::now();
    loop {
        if done() {
            return Some(began.elapsed());
        }
        if began.elapsed() > limit {
            return None;
        }
        std::thread::sleep(Duration::from_millis(10));
    }
}

/// Visible windows and hidden ones.
pub fn windows(class: &str) -> Vec<Window> {
    unsafe extern "system" fn each(window: HWND, list: LPARAM) -> i32 {
        (*(list as *mut Vec<Window>)).push(window as Window);
        1
    }
    let mut all: Vec<Window> = Vec::new();
    unsafe { EnumWindows(Some(each), &mut all as *mut _ as LPARAM) };
    all.retain(|&w| class_of(w) == class);
    all
}

/// Every window that you could see
pub fn all_visible() -> Vec<Window> {
    unsafe extern "system" fn each(window: HWND, list: LPARAM) -> i32 {
        (*(list as *mut Vec<Window>)).push(window as Window);
        1
    }
    let mut all: Vec<Window> = Vec::new();
    unsafe { EnumWindows(Some(each), &mut all as *mut _ as LPARAM) };
    all.retain(|&w| is_visible(w));
    all
}

fn class_of(window: Window) -> String {
    let mut buf = [0u16; 64];
    let len = unsafe { GetClassNameW(window as HWND, buf.as_mut_ptr(), buf.len() as i32) }.max(0) as usize;
    String::from_utf16_lossy(&buf[..len])
}

pub fn title(window: Window) -> String {
    let mut buf = [0u16; 512];
    let len = unsafe { GetWindowTextW(window as HWND, buf.as_mut_ptr(), buf.len() as i32) }.max(0) as usize;
    String::from_utf16_lossy(&buf[..len])
}

pub fn process_of(window: Window) -> u32 {
    let mut pid = 0;
    unsafe { GetWindowThreadProcessId(window as HWND, &mut pid) };
    pid
}

pub fn is_visible(window: Window) -> bool {
    unsafe { IsWindowVisible(window as HWND) != 0 }
}

pub fn is_there(window: Window) -> bool {
    unsafe { IsWindow(window as HWND) != 0 }
}

pub fn size(window: Window) -> (i32, i32) {
    let mut r = RECT::default();
    unsafe { GetWindowRect(window as HWND, &mut r) };
    (r.right - r.left, r.bottom - r.top)
}

/// How many points of her red hair there are on the screen, in the part where she stands: the lower right one, or all of
/// it. A window may say that it is visible and still show nothing.
pub fn red_hair(everywhere: bool) -> usize {
    use windows_sys::Win32::Graphics::Gdi::*;
    unsafe {
        SetProcessDPIAware(); // otherwise Windows talks about smaller points than there are
        let mut area = RECT::default();
        SystemParametersInfoW(SPI_GETWORKAREA, 0, &mut area as *mut RECT as _, 0);
        let (all_w, all_h) = (area.right - area.left, area.bottom - area.top);
        let (w, h) = if everywhere { (all_w, all_h) } else { (all_w / 4, all_h * 2 / 3) };
        let mut info: BITMAPINFO = std::mem::zeroed();
        info.bmiHeader = BITMAPINFOHEADER { biSize: size_of::<BITMAPINFOHEADER>() as u32, biWidth: w, biHeight: -h, biPlanes: 1, biBitCount: 32, ..std::mem::zeroed() };
        let screen = GetDC(std::ptr::null_mut());
        let (dc, mut bits) = (CreateCompatibleDC(screen), std::ptr::null_mut());
        let bitmap = CreateDIBSection(dc, &info, DIB_RGB_COLORS, &mut bits, std::ptr::null_mut(), 0);
        let mut found = 0;
        if !bitmap.is_null() {
            let old = SelectObject(dc, bitmap);
            BitBlt(dc, 0, 0, w, h, screen, area.right - w, area.bottom - h, SRCCOPY | CAPTUREBLT);
            GdiFlush();
            let points = std::slice::from_raw_parts(bits as *const u8, (w * h * 4) as usize);
            // Blue, green, red
            found = points.chunks_exact(4).filter(|p| (120..235).contains(&p[2]) && (p[1] as i32 * 100 / p[2] as i32 - 48).abs() < 9 && (p[0] as i32 * 100 / p[2] as i32 - 34).abs() < 10).count();
            SelectObject(dc, old);
            DeleteObject(bitmap);
        }
        DeleteDC(dc);
        ReleaseDC(std::ptr::null_mut(), screen);
        found
    }
}

pub fn ask_to_close(window: Window) {
    unsafe { PostMessageW(window as HWND, WM_CLOSE, 0, 0) };
}

/// Asks her to open the settings, as her menu does.
pub fn open_settings(her: Window) {
    unsafe { PostMessageW(her as HWND, WM_APP + 3, 0, 0) };
}

/// Picks something in her menu. Only test builds listen to that.
pub fn pick(her: Window, item: usize) {
    unsafe { PostMessageW(her as HWND, WM_APP + 4, item, 0) };
}

pub fn key(window: Window, key: u16) {
    unsafe { PostMessageW(window as HWND, WM_KEYDOWN, key as WPARAM, 0) };
    std::thread::sleep(Duration::from_millis(60));
}

pub fn type_text(window: Window, text: &str) {
    for c in text.encode_utf16() {
        unsafe { PostMessageW(window as HWND, WM_CHAR, c as WPARAM, 0) };
    }
    std::thread::sleep(Duration::from_millis(150));
}

/// 0 is Monday.
pub fn weekday() -> usize {
    unsafe {
        let mut t = std::mem::zeroed();
        GetLocalTime(&mut t);
        (t.wDayOfWeek as usize + 6) % 7
    }
}

/// Windows only lets the program in front hand over the front, so for a moment we belong to it.
pub fn to_front(window: Window) {
    unsafe {
        let front = GetForegroundWindow();
        if front as Window == window {
            return;
        }
        let (theirs, ours) = (GetWindowThreadProcessId(front, std::ptr::null_mut()), GetCurrentThreadId());
        AttachThreadInput(ours, theirs, 1);
        BringWindowToTop(window as HWND);
        SetForegroundWindow(window as HWND);
        AttachThreadInput(ours, theirs, 0);
    }
}

/// Moves the mouse by a point and back, as a sign that somebody is there.
pub fn nudge() {
    for step in [1, -1] {
        unsafe { mouse_event(MOUSEEVENTF_MOVE, step, step, 0, 0) };
    }
}

pub fn mouse() -> (i32, i32) {
    let mut p = POINT::default();
    unsafe { GetCursorPos(&mut p) };
    (p.x, p.y)
}

/// Percent, and whether it is on battery.
pub fn battery() -> (u8, bool) {
    unsafe {
        let mut p: SYSTEM_POWER_STATUS = std::mem::zeroed();
        GetSystemPowerStatus(&mut p);
        (p.BatteryLifePercent, p.ACLineStatus == 0)
    }
}

/// Year, month, day, hour, minute
pub fn now() -> [u16; 5] {
    unsafe {
        let mut t = std::mem::zeroed();
        GetLocalTime(&mut t);
        [t.wYear, t.wMonth, t.wDay, t.wHour, t.wMinute]
    }
}

/// The program file that a window belongs to
pub fn program_of(window: Window) -> Option<std::path::PathBuf> {
    unsafe {
        let process = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, process_of(window));
        if process.is_null() {
            return None;
        }
        let mut path = [0u16; 1024];
        let mut len = path.len() as u32;
        let known = QueryFullProcessImageNameW(process, PROCESS_NAME_WIN32, path.as_mut_ptr(), &mut len) != 0;
        CloseHandle(process);
        known.then(|| String::from_utf16_lossy(&path[..len as usize]).into())
    }
}

pub fn is_running(exe: &str) -> bool {
    let out = Command::new("tasklist").args(["/fo", "csv", "/nh", "/fi", &format!("imagename eq {exe}")]).output();
    out.is_ok_and(|o| String::from_utf8_lossy(&o.stdout).to_lowercase().contains(&exe.to_lowercase()))
}

/// Megabytes of its own memory, and millions of processor cycles so far.
pub fn usage(pid: u32) -> (f64, f64) {
    unsafe {
        let process = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid);
        let mut m: PROCESS_MEMORY_COUNTERS_EX = std::mem::zeroed();
        let mut cycles = 0;
        K32GetProcessMemoryInfo(process, &mut m as *mut _ as *mut PROCESS_MEMORY_COUNTERS, size_of::<PROCESS_MEMORY_COUNTERS_EX>() as u32);
        QueryProcessCycleTime(process, &mut cycles);
        CloseHandle(process);
        (m.PrivateUsage as f64 / 1_048_576.0, cycles as f64 / 1e6)
    }
}

/// Millions of cycles that each thread has used so far, by its number, with its name.
pub fn threads(pid: u32) -> Vec<(u32, String, f64)> {
    use windows_sys::Win32::System::{Diagnostics::ToolHelp::*, WindowsProgramming::QueryThreadCycleTime};
    let mut all = Vec::new();
    unsafe {
        let list = CreateToolhelp32Snapshot(TH32CS_SNAPTHREAD, 0);
        let mut entry: THREADENTRY32 = std::mem::zeroed();
        entry.dwSize = size_of::<THREADENTRY32>() as u32;
        let mut more = Thread32First(list, &mut entry);
        while more != 0 {
            if entry.th32OwnerProcessID == pid {
                let thread = OpenThread(THREAD_QUERY_LIMITED_INFORMATION, 0, entry.th32ThreadID);
                let (mut cycles, mut name) = (0, std::ptr::null_mut());
                if QueryThreadCycleTime(thread, &mut cycles) != 0 {
                    GetThreadDescription(thread, &mut name);
                    let len = if name.is_null() { 0 } else { (0..64).take_while(|&i| *name.add(i) != 0).count() };
                    let name = if len == 0 { String::new() } else { String::from_utf16_lossy(std::slice::from_raw_parts(name, len)) };
                    all.push((entry.th32ThreadID, name, cycles as f64 / 1e6));
                }
                CloseHandle(thread);
            }
            more = Thread32Next(list, &mut entry);
        }
        CloseHandle(list);
    }
    all
}

/// What the graphics chip did, in percent, and the graphics memory of one program in megabytes.
#[derive(Default, Debug)]
pub struct Graphics {
    pub hers: f64,
    pub most: f64,
    pub memory: f64,
    /// By program, the largest first
    pub all: Vec<(String, f64)>,
}

/// Windows only tells this through its counters, and PowerShell reads those without a page of code.
pub fn graphics(pid: u32, secs: u32) -> Graphics {
    let script = format!(
        r#"$n=0;$s=@{{}};$t=[Diagnostics.Stopwatch]::StartNew()
while($t.Elapsed.TotalSeconds -lt {secs}){{ $a=(Get-Counter '\GPU Engine(*engtype_3D)\Utilization Percentage' -ErrorAction SilentlyContinue).CounterSamples; $n++; $h=0
 $a|?{{$_.CookedValue -gt 0}}|%{{ $k=[int]($_.InstanceName -replace '^pid_(\d+)_.*','$1'); $s[$k]+=$_.CookedValue; if($k -eq {pid}){{$h+=$_.CookedValue}} }}; "most $h" }}
$s.GetEnumerator()|%{{ "use $($_.Key) $($_.Value/$n) $((Get-Process -Id $_.Key -ErrorAction SilentlyContinue).Name)" }}
$m=(Get-Counter '\GPU Process Memory(pid_{pid}_*)\Shared Usage','\GPU Process Memory(pid_{pid}_*)\Dedicated Usage' -ErrorAction SilentlyContinue).CounterSamples; "memory $(($m|Measure-Object CookedValue -Sum).Sum/1MB)""#
    );
    let script = format!("[Threading.Thread]::CurrentThread.CurrentCulture='en-US'\n{script}");
    let Ok(out) = Command::new("powershell").args(["-NoProfile", "-Command", &script]).stderr(Stdio::null()).output() else { return Graphics::default() };
    read_graphics(&String::from_utf8_lossy(&out.stdout), pid)
}

fn read_graphics(text: &str, pid: u32) -> Graphics {
    let mut g = Graphics::default();
    let number = |s: Option<&str>| s.and_then(|s| s.replace(',', ".").parse::<f64>().ok()).unwrap_or(0.0);
    for line in text.lines() {
        let mut words = line.split_whitespace();
        match words.next() {
            Some("most") => g.most = g.most.max(number(words.next())),
            Some("memory") => g.memory = number(words.next()),
            Some("use") => {
                let id = number(words.next()) as u32;
                let used = number(words.next());
                if id == pid {
                    g.hers = used;
                }
                g.all.push((words.next().unwrap_or("?").to_string(), used));
            }
            _ => {}
        }
    }
    g.all.sort_by(|a, b| b.1.total_cmp(&a.1));
    g
}

pub const QUESTION: &str = "Save your work?";

/// Like a program with work that is not saved
unsafe extern "system" fn ask_before_closing(window: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    if msg == WM_CLOSE {
        let title: Vec<u16> = QUESTION.encode_utf16().chain([0]).collect();
        MessageBoxW(window, title.as_ptr(), title.as_ptr(), MB_OK);
        return 0;
    }
    DefWindowProcW(window, msg, wp, lp)
}

/// A plain window with this title, until it is closed. This is what the copies called Discord.exe and so on show.
pub fn show_plain_window(name: &str) {
    unsafe {
        let title: Vec<u16> = name.encode_utf16().chain([0]).collect();
        let window = CreateWindowExW(0, w!("STATIC"), title.as_ptr(), WS_OVERLAPPEDWINDOW | WS_VISIBLE, 200, 200, 420, 240, std::ptr::null_mut(), std::ptr::null_mut(), std::ptr::null_mut(), std::ptr::null());
        if name.starts_with("Asking") {
            SetWindowLongPtrW(window, GWLP_WNDPROC, ask_before_closing as *const () as isize);
        }
        SetForegroundWindow(window);
        let (mut msg, began) = (std::mem::zeroed(), Instant::now());
        // Never longer than a minute, whatever happens to the program that started it.
        while IsWindow(window) != 0 && began.elapsed().as_secs() < 60 {
            while PeekMessageW(&mut msg, std::ptr::null_mut(), 0, 0, PM_REMOVE) != 0 {
                DispatchMessageW(&msg);
            }
            std::thread::sleep(Duration::from_millis(10));
        }
    }
}

/// A copy of this program under another name, with a window. Gives its process.
pub fn pretend(folder: &Path, exe: &str) -> std::io::Result<std::process::Child> {
    std::fs::create_dir_all(folder)?;
    let path = folder.join(exe);
    std::fs::copy(std::env::current_exe()?, &path)?;
    Command::new(path).env("CHECKUP_WINDOW", exe.trim_end_matches(".exe")).spawn()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_what_the_graphics_chip_did() {
        let g = read_graphics("most 10\r\nmost 12.5\r\nuse 7 11.2 her\r\nuse 9 30 firefox\r\nuse 4 1\r\nmemory 96.4\r\n", 7);
        assert_eq!((g.hers, g.most, g.memory), (11.2, 12.5, 96.4));
        assert_eq!(g.all, [("firefox".to_string(), 30.0), ("her".to_string(), 11.2), ("?".to_string(), 1.0)]);
    }
}
