//! The window with the settings, painted in the colours of her cards. Mouse and keyboard both work:
//! Tab goes on, Space presses, the arrows change a number, Esc closes. The second page has one row for every site and
//! program, and what you type there goes into the field at the bottom.

use crate::{
    draw::{Align, Font, Label},
    journal,
    settings::{self, Item, Refused, Settings, Wish, DAYS, GROUPS},
};
use std::{cell::{Cell, RefCell}, ptr::{null, null_mut}};
use tiny_skia::{Color, FillRule, Paint, Path, PathBuilder, Pixmap, Stroke, Transform};
use windows_sys::{
    core::w,
    Win32::{
        Foundation::*,
        Graphics::Gdi::*,
        System::{DataExchange::*, LibraryLoader::GetModuleHandleW, Memory::{GlobalLock, GlobalUnlock}},
        UI::{HiDpi::{AdjustWindowRectExForDpi, GetDpiForSystem, GetDpiForWindow}, Input::KeyboardAndMouse::*, WindowsAndMessaging::*},
    },
};

const WIDTH: f32 = 480.0;
const HEIGHT: f32 = 650.0;
/// So many of your own sites and programs are visible at once.
const ROWS: usize = 5;
const BACK: u32 = 0x1e1626;
const PANEL: u32 = 0x2b2036;
const QUIET: u32 = 0x4a3a58;
const RED: u32 = 0xe0526a;
const TEXT: u32 = 0xf4e9f0;
const SOFT: u32 = 0xb5a3bf;
const LATER: u32 = 0xb0763a;
const WORK: u32 = 0x3f8f6b;

#[derive(Clone, Copy, PartialEq, Debug)]
enum Action {
    /// None for a switch, otherwise less or more
    Change(Item, Option<bool>),
    Page(usize),
    /// The list of your own ones, up or down
    Scroll(bool),
    Add,
}

/// Something you can press. A number has two of them: one for less and one for more.
#[derive(Clone, Copy, PartialEq, Debug)]
struct Button {
    action: Action,
    /// Left, top, right, bottom
    area: [f32; 4],
}

#[derive(Default)]
struct Page {
    buttons: Vec<Button>,
    texts: Vec<(String, [f32; 4], f32, u32, Align)>,
    panels: Vec<[f32; 4]>,
    /// Where you type
    field: Option<[f32; 4]>,
}

/// What the window remembers while it is open
#[derive(Clone, Default)]
struct View {
    page: usize,
    /// Which button the keyboard is on
    focus: usize,
    /// How many of your own ones are above the list
    above: usize,
    typed: String,
    refused: Option<Refused>,
}

thread_local! {
    static WINDOW: Cell<HWND> = const { Cell::new(null_mut()) };
    static VIEW: RefCell<View> = const { RefCell::new(View { page: 0, focus: 0, above: 0, typed: String::new(), refused: None }) };
}

impl Page {
    fn text(&mut self, words: &str, x: f32, y: f32, w: f32, size: f32, rgb: u32, align: Align) {
        self.texts.push((words.to_string(), [x, y, x + w, y + 30.0], size, rgb, align));
    }

    fn head(&mut self, words: &str, y: f32, height: f32) {
        self.text(words, 24.0, y - 21.0, 300.0, 13.0, SOFT, Align::Left);
        self.panels.push([16.0, y, WIDTH - 16.0, y + height]);
    }

    fn button(&mut self, action: Action, area: [f32; 4]) {
        self.buttons.push(Button { action, area });
    }

    fn switch(&mut self, item: Item, y: f32) {
        self.button(Action::Change(item, None), [WIDTH - 82.0, y + 3.0, WIDTH - 36.0, y + 27.0]);
    }

    fn number(&mut self, s: &Settings, item: Item, end: f32, y: f32) {
        self.button(Action::Change(item, Some(false)), [end - 118.0, y + 2.0, end - 92.0, y + 28.0]);
        self.button(Action::Change(item, Some(true)), [end - 26.0, y + 2.0, end, y + 28.0]);
        self.text(&s.shown(item), end - 92.0, y, 66.0, 15.0, TEXT, Align::Middle);
    }

    fn row(&mut self, words: &str, y: f32) {
        self.text(words, 36.0, y + 5.0, 230.0, 15.0, TEXT, Align::Left);
    }
}

/// Where everything is and what it says.
fn page(s: &Settings, view: &View) -> Page {
    let mut p = Page::default();
    for (i, (words, x)) in [("Your day", 16.0), ("Sites and apps", 146.0)].into_iter().enumerate() {
        p.button(Action::Page(i), [x, 12.0, x + 122.0, 42.0]);
        p.text(words, x, 12.0, 122.0, 14.0, TEXT, Align::Middle);
    }
    if view.page == 0 { your_day(&mut p, s) } else { sites_and_apps(&mut p, s, view) }
    p
}

fn your_day(p: &mut Page, s: &Settings) {
    let (left, right) = (36.0, WIDTH - 36.0);
    p.head("WORK", 84.0, 146.0);
    let wide = (right - left + 8.0) / 7.0;
    for day in 0..7 {
        let x = left + day as f32 * wide;
        p.button(Action::Change(Item::Day(day), None), [x, 98.0, x + wide - 8.0, 128.0]);
        p.text(DAYS[day], x, 98.0, wide - 8.0, 14.0, TEXT, Align::Middle);
    }
    p.row("You work from", 142.0);
    p.number(s, Item::WorkFrom, right, 142.0);
    p.row("until", 184.0);
    p.number(s, Item::WorkTo, right, 184.0);

    p.head("BREAKS", 276.0, 134.0);
    p.row("Exercises for your eyes", 288.0);
    p.switch(Item::EyeBreaks, 288.0);
    p.row("Standing up", 326.0);
    p.switch(Item::LongBreaks, 326.0);
    p.row("One of them every", 364.0);
    p.number(s, Item::BreakEvery, right, 364.0);

    p.head("EVENING", 456.0, 134.0);
    for (words, item, time, y) in [("Her report", Item::Report, Item::ReportAt, 468.0), ("Bedtime reminder", Item::Remind, Item::RemindAt, 506.0), ("Turn the PC off", Item::PowerOff, Item::PowerOffAt, 544.0)] {
        p.row(words, y);
        p.number(s, time, right - 62.0, y);
        p.switch(item, y);
    }
}

fn sites_and_apps(p: &mut Page, s: &Settings, view: &View) {
    const HIGH: f32 = 31.0;
    let row = |p: &mut Page, which: usize, y: f32| {
        let name = s.name(which);
        let short: String = if name.chars().count() > 24 { name.chars().take(23).chain(['\u{2026}']).collect() } else { name.to_string() };
        p.row(&short, y);
        if matches!(s.wish(which), Some(Wish::Until(_))) {
            p.number(s, Item::WishUntil(which), 340.0, y);
        }
        p.button(Action::Change(Item::Wish(which), None), [348.0, y + 2.0, 432.0, y + 28.0]);
        p.text(&s.shown(Item::Wish(which)), 348.0, y, 84.0, 13.5, TEXT, Align::Middle);
        if which >= GROUPS.len() {
            p.button(Action::Change(Item::Remove(which), None), [437.0, y + 5.0, 457.0, y + 25.0]);
        }
    };
    p.head("WHAT SHE KNOWS", 84.0, 8.0 * HIGH + 12.0);
    (0..GROUPS.len()).for_each(|i| row(p, i, 90.0 + i as f32 * HIGH));

    let top = 390.0;
    p.head("YOUR OWN", top, ROWS as f32 * HIGH + 60.0);
    if s.own.is_empty() {
        p.text("Nothing yet. Add what tempts you, or what you need.", 36.0, top + 12.0, 400.0, 14.0, SOFT, Align::Left);
    }
    (view.above..s.own.len()).take(ROWS).enumerate().for_each(|(at, i)| row(p, GROUPS.len() + i, top + 6.0 + at as f32 * HIGH));
    if s.own.len() > ROWS {
        p.button(Action::Scroll(false), [WIDTH - 72.0, top - 25.0, WIDTH - 48.0, top - 5.0]);
        p.button(Action::Scroll(true), [WIDTH - 44.0, top - 25.0, WIDTH - 20.0, top - 5.0]);
        p.text(&format!("{}-{} of {}", view.above + 1, (view.above + ROWS).min(s.own.len()), s.own.len()), WIDTH - 200.0, top - 30.0, 120.0, 13.0, SOFT, Align::Middle);
    }
    let y = top + ROWS as f32 * HIGH + 16.0;
    p.field = Some([32.0, y, 340.0, y + 32.0]);
    let end: String = { let n = view.typed.chars().count(); view.typed.chars().skip(n.saturating_sub(34)).collect() };
    let (words, rgb) = if view.typed.is_empty() { ("reddit.com or steam.exe".to_string(), SOFT) } else { (format!("{end}|"), TEXT) };
    p.text(&words, 42.0, y + 6.0, 290.0, 14.0, rgb, Align::Left);
    p.button(Action::Add, [348.0, y + 1.0, 432.0, y + 31.0]);
    p.text("Add", 348.0, y + 1.0, 84.0, 14.0, TEXT, Align::Middle);
    if let Some(refused) = view.refused {
        p.text(refused.why(), 24.0, y + 46.0, 440.0, 13.0, RED, Align::Left);
    }
}

fn rounded([left, top, right, bottom]: [f32; 4], r: f32) -> Option<Path> {
    let mut p = PathBuilder::new();
    p.move_to(left + r, top);
    p.line_to(right - r, top);
    p.quad_to(right, top, right, top + r);
    p.line_to(right, bottom - r);
    p.quad_to(right, bottom, right - r, bottom);
    p.line_to(left + r, bottom);
    p.quad_to(left, bottom, left, bottom - r);
    p.line_to(left, top + r);
    p.quad_to(left, top, left + r, top);
    p.close();
    p.finish()
}

fn paint(s: &Settings, view: &View, scale: f32) -> Option<(Pixmap, Page)> {
    let mut map = Pixmap::new((WIDTH * scale) as u32, (HEIGHT * scale) as u32)?;
    let color = |rgb: u32| Color::from_rgba8((rgb >> 16) as u8, (rgb >> 8) as u8, rgb as u8, 255);
    let ink = |rgb: u32| { let mut p = Paint { anti_alias: true, ..Paint::default() }; p.set_color(color(rgb)); p };
    let at = Transform::from_scale(scale, scale);
    map.fill(color(BACK));
    let page = page(s, view);
    let mut fill = |area: [f32; 4], r: f32, rgb: u32| if let Some(path) = rounded(area, r) { map.fill_path(&path, &ink(rgb), FillRule::Winding, at, None) };
    page.panels.iter().for_each(|&area| fill(area, 14.0, PANEL));
    if let Some(area) = page.field {
        fill(area, 9.0, BACK);
    }
    for b in &page.buttons {
        let [l, t, r, bottom] = b.area;
        let (x, y) = ((l + r) / 2.0, (t + bottom) / 2.0);
        match b.action {
            Action::Page(i) => fill(b.area, 10.0, if i == view.page { RED } else { PANEL }),
            Action::Add => fill(b.area, 10.0, if view.typed.is_empty() { QUIET } else { RED }),
            Action::Change(Item::Day(day), _) => fill(b.area, 10.0, if s.days[day] { RED } else { QUIET }),
            Action::Change(Item::Wish(which), _) => fill(b.area, 10.0, match s.wish(which) {
                Some(Wish::Banned) => RED,
                Some(Wish::Until(_)) => LATER,
                Some(Wish::ForWork) => WORK,
                _ => QUIET,
            }),
            Action::Change(Item::Remove(_), _) => {
                // A cross out of small steps, because everything here stands upright
                for i in -4..=4 {
                    let d = i as f32;
                    fill([x + d - 1.0, y + d - 1.0, x + d + 1.0, y + d + 1.0], 0.5, SOFT);
                    fill([x + d - 1.0, y - d - 1.0, x + d + 1.0, y - d + 1.0], 0.5, SOFT);
                }
            }
            Action::Scroll(down) => {
                fill(b.area, 7.0, QUIET);
                for i in 0..5 {
                    let (wide, high) = (5.0 - i as f32, if down { i as f32 } else { -(i as f32) } + if down { -2.0 } else { 2.0 });
                    fill([x - wide, y + high - 0.7, x + wide, y + high + 0.7], 0.3, TEXT);
                }
            }
            Action::Change(item, None) => {
                let on = s.is_on(item) == Some(true);
                fill(b.area, 12.0, if on { RED } else { QUIET });
                let x = if on { r - 21.0 } else { l + 3.0 };
                fill([x, t + 3.0, x + 18.0, bottom - 3.0], 9.0, TEXT);
            }
            Action::Change(_, Some(up)) => {
                fill(b.area, 9.0, QUIET);
                fill([x - 6.0, y - 1.0, x + 6.0, y + 1.0], 0.5, TEXT);
                if up {
                    fill([x - 1.0, y - 6.0, x + 1.0, y + 6.0], 0.5, TEXT);
                }
            }
        }
    }
    if let Some(b) = page.buttons.get(view.focus) {
        let [l, t, r, bottom] = b.area;
        if let Some(path) = rounded([l - 3.0, t - 3.0, r + 3.0, bottom + 3.0], 12.0) {
            map.stroke_path(&path, &ink(TEXT), &Stroke { width: 1.5, ..Stroke::default() }, at, None);
        }
    }
    Some((map, page))
}

fn labels(page: &Page) -> Vec<Label<'_>> {
    page.texts.iter().map(|(text, area, size, rgb, align)| Label { text, area: *area, size: *size, rgb: *rgb, font: Font::Bold, align: *align, turn: 0.0 }).collect()
}

fn button_at(page: &Page, x: f32, y: f32) -> Option<usize> {
    page.buttons.iter().position(|b| (b.area[0] - 3.0..b.area[2] + 3.0).contains(&x) && (b.area[1] - 2.0..b.area[3] + 2.0).contains(&y))
}

/// What happens when a button is pressed. Gives the new settings if they have changed.
fn press(s: &Settings, view: &mut View, which: usize, up: Option<bool>) -> Option<Settings> {
    let action = page(s, view).buttons.get(which)?.action;
    view.focus = which;
    view.refused = None;
    let last = |own: usize| own.saturating_sub(ROWS);
    match action {
        Action::Page(page) => {
            (view.page, view.above) = (page, 0);
            None
        }
        Action::Scroll(down) => {
            view.above = if down { view.above + 1 } else { view.above.saturating_sub(1) }.min(last(s.own.len()));
            None
        }
        Action::Add => match s.clone().add(&view.typed) {
            Ok(new) => {
                view.typed.clear();
                view.above = last(new.own.len()); // the new one is at the end
                Some(new)
            }
            Err(why) => {
                view.refused = Some(why);
                None
            }
        },
        Action::Change(item, more) => {
            let new = s.change(item, up.or(more).unwrap_or(true));
            view.above = view.above.min(last(new.own.len()));
            Some(new).filter(|n| n != s)
        }
    }
}

/// Presses it for real: saves, and writes into the diary what has changed.
unsafe fn act(window: HWND, which: usize, up: Option<bool>) {
    let before = settings::get();
    let new = VIEW.with_borrow_mut(|view| press(&before, view, which, up));
    if let Some(new) = new {
        let (old, now) = (before.write(), new.write());
        let changed: Vec<&str> = now.lines().filter(|l| !old.lines().any(|o| o == *l)).collect();
        let gone: Vec<&str> = if changed.is_empty() { old.lines().filter(|l| !now.lines().any(|n| n == *l)).collect() } else { Vec::new() };
        journal::note(&if gone.is_empty() { format!("settings: {}", changed.join(", ")) } else { format!("settings: removed {}", gone.join(", ")) });
        settings::set(new);
    }
    InvalidateRect(window, null(), 0);
}

/// What is in the clipboard, if that is text.
unsafe fn pasted() -> String {
    const TEXT_FORMAT: u32 = 13; // CF_UNICODETEXT
    if OpenClipboard(null_mut()) == 0 {
        return String::new();
    }
    let data = GetClipboardData(TEXT_FORMAT);
    let text = GlobalLock(data) as *const u16;
    let out = if text.is_null() { String::new() } else { String::from_utf16_lossy(std::slice::from_raw_parts(text, (0..300).take_while(|&i| *text.add(i) != 0).count())) };
    if !text.is_null() {
        GlobalUnlock(data);
    }
    CloseClipboard();
    out
}

/// Shows the window, or brings it to the front if it is open already.
pub unsafe fn open() {
    let open = WINDOW.get();
    if !open.is_null() {
        ShowWindow(open, SW_RESTORE);
        SetForegroundWindow(open);
        return;
    }
    let instance = GetModuleHandleW(null());
    let class = WNDCLASSW { lpfnWndProc: Some(on_message), hInstance: instance, hCursor: LoadCursorW(null_mut(), IDC_ARROW), lpszClassName: w!("FocusCompanionSettings"), ..std::mem::zeroed() };
    RegisterClassW(&class); // does nothing the second time
    let style = WS_CAPTION | WS_SYSMENU | WS_MINIMIZEBOX;
    let (dpi, mut screen) = (GetDpiForSystem(), RECT::default());
    let mut r = RECT { left: 0, top: 0, right: (WIDTH * dpi as f32 / 96.0) as i32, bottom: (HEIGHT * dpi as f32 / 96.0) as i32 };
    AdjustWindowRectExForDpi(&mut r, style, 0, 0, dpi);
    let (w, h) = (r.right - r.left, r.bottom - r.top);
    SystemParametersInfoW(SPI_GETWORKAREA, 0, &mut screen as *mut RECT as _, 0);
    let (x, y) = ((screen.left + screen.right - w) / 2, ((screen.top + screen.bottom - h) / 2).max(screen.top));
    let window = CreateWindowExW(0, class.lpszClassName, w!("Focus Companion - Settings"), style, x, y, w, h, null_mut(), null_mut(), instance, null());
    WINDOW.set(window);
    VIEW.set(View::default());
    ShowWindow(window, SW_SHOW);
    SetForegroundWindow(window);
}

unsafe extern "system" fn on_message(window: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    let scale = GetDpiForWindow(window).max(48) as f32 / 96.0;
    match msg {
        WM_PAINT => {
            let mut how = PAINTSTRUCT::default();
            let dc = BeginPaint(window, &mut how);
            if let Some((map, page)) = VIEW.with_borrow(|view| paint(&settings::get(), view, scale)) {
                crate::with_labels(&map, scale, &labels(&page), |from, _| {
                    SetWorldTransform(from, &XFORM { eM11: 1.0, eM12: 0.0, eM21: 0.0, eM22: 1.0, eDx: 0.0, eDy: 0.0 });
                    BitBlt(dc, 0, 0, map.width() as i32, map.height() as i32, from, 0, 0, SRCCOPY);
                });
            }
            EndPaint(window, &how);
        }
        WM_ERASEBKGND => return 1, // everything is painted at once, so it does not flicker
        WM_LBUTTONDOWN | WM_LBUTTONDBLCLK => {
            let (x, y) = ((lp & 0xffff) as i16 as f32 / scale, (lp >> 16 & 0xffff) as i16 as f32 / scale);
            if let Some(which) = button_at(&VIEW.with_borrow(|v| page(&settings::get(), v)), x, y) {
                act(window, which, None);
            }
        }
        WM_MOUSEWHEEL => {
            let own = settings::get().own.len();
            let down = ((wp >> 16) & 0xffff) as i16 <= 0;
            VIEW.with_borrow_mut(|v| v.above = if down { v.above + 1 } else { v.above.saturating_sub(1) }.min(own.saturating_sub(ROWS)));
            InvalidateRect(window, null(), 0);
        }
        // What you type goes into the field, wherever the keyboard is.
        WM_CHAR => {
            let typed = VIEW.with_borrow_mut(|v| {
                let before = v.typed.clone();
                match (v.page, char::from_u32(wp as u32)) {
                    (1, Some('\u{8}')) => { v.typed.pop(); }
                    (1, Some('\u{16}')) => v.typed.extend(pasted().chars().filter(|c| !c.is_control())),
                    (1, Some(c)) if !c.is_control() && !(c == ' ' && before.is_empty()) => v.typed.push(c),
                    _ => {}
                }
                if v.typed.chars().count() > 300 {
                    v.typed = before.clone();
                }
                if v.typed != before {
                    v.refused = None;
                }
                v.typed != before
            });
            if typed {
                InvalidateRect(window, null(), 0);
            }
        }
        WM_KEYDOWN => {
            let (now, typing, page) = VIEW.with_borrow(|v| (v.focus, !v.typed.is_empty(), page(&settings::get(), v)));
            let all = page.buttons.len();
            let go = |to: usize| VIEW.with_borrow_mut(|v| v.focus = to);
            let back = GetKeyState(VK_SHIFT as i32) < 0;
            match wp as u16 {
                VK_ESCAPE => {
                    DestroyWindow(window);
                    return 0;
                }
                VK_RETURN if typing => {
                    if let Some(add) = page.buttons.iter().position(|b| b.action == Action::Add) {
                        act(window, add, None);
                    }
                }
                VK_SPACE if typing => {} // a part of the name
                VK_SPACE | VK_RETURN => act(window, now, None),
                VK_LEFT => act(window, now, Some(false)),
                VK_RIGHT => act(window, now, Some(true)),
                VK_TAB if back => go((now + all - 1) % all),
                VK_UP => go((now + all - 1) % all),
                VK_TAB | VK_DOWN => go((now + 1) % all),
                _ => return DefWindowProcW(window, msg, wp, lp),
            }
            InvalidateRect(window, null(), 0);
        }
        WM_DPICHANGED => {
            let r = &*(lp as *const RECT);
            SetWindowPos(window, null_mut(), r.left, r.top, r.right - r.left, r.bottom - r.top, SWP_NOZORDER | SWP_NOACTIVATE);
        }
        WM_DESTROY => WINDOW.set(null_mut()),
        _ => return DefWindowProcW(window, msg, wp, lp),
    }
    0
}

#[cfg(test)]
mod tests {
    use super::*;

    fn example() -> Settings {
        let mut s = Settings::default().change(Item::Day(5), true).change(Item::Day(6), true).change(Item::LongBreaks, true);
        (0..8).for_each(|_| s = s.change(Item::BreakEvery, true));
        for name in ["reddit.com", "steam.exe", "a-very-long-name-of-a-site.example.org", "9gag.net", "figma.com", "spotify.exe", "pinterest.com"] {
            s = s.add(name).unwrap();
        }
        (0..s.own.len() + GROUPS.len()).for_each(|i| (0..i % 4).for_each(|_| s = s.change(Item::Wish(i), true)));
        s
    }

    /// Saved to target/settings-0.png and so on, to look at.
    #[test]
    fn everything_fits_and_can_be_pressed() {
        let s = example();
        let views = [View::default(), View { page: 1, above: 2, typed: "https://www.instagram.com/some/very/long/address/that/nobody/types".into(), refused: Some(Refused::Nonsense), focus: 9 }, View { page: 1, ..View::default() }];
        for (n, view) in views.iter().enumerate() {
            for scale in [1.0, 1.5, 1.86, 2.5] {
                let (map, page) = paint(&s, view, scale).unwrap();
                let mut written = map.clone();
                let fits = unsafe {
                    crate::with_labels(&map, scale, &labels(&page), |_, out| {
                        written.data_mut().chunks_exact_mut(4).zip(out.chunks_exact(4)).for_each(|(to, from)| to.copy_from_slice(&[from[2], from[1], from[0], from[3]]));
                    })
                };
                assert!(fits, "a text is too long at {scale}");
                if scale == 1.5 {
                    written.save_png(format!("target/settings-{n}.png")).unwrap();
                }
            }
            let page = page(&s, view);
            for (i, b) in page.buttons.iter().enumerate() {
                let [l, t, r, bottom] = b.area;
                assert_eq!(button_at(&page, (l + r) / 2.0, (t + bottom) / 2.0), Some(i), "{b:?}");
                assert!(l >= 16.0 && r <= WIDTH - 16.0 && t > 0.0 && bottom < HEIGHT, "{b:?}");
                // Every one of them changes something, one way or the other.
                let changes = [true, false].iter().any(|&up| {
                    let mut v = View { focus: i, ..view.clone() };
                    let before = (v.page, v.above, v.refused, v.typed.clone());
                    press(&s, &mut v, i, Some(up)).is_some() || (v.page, v.above, v.refused, v.typed) != before
                });
                assert!(changes || b.action == Action::Page(view.page) || b.action == Action::Scroll(false) && view.above == 0, "{b:?}");
            }
            assert_eq!(button_at(&page, 2.0, 2.0), None);
        }
        assert_eq!(page(&s, &View::default()).buttons.len(), 2 + 7 + 5 + 2 * 6);
    }

    #[test]
    fn typing_adds_and_the_cross_removes() {
        let mut view = View { page: 1, typed: "reddit.com".into(), ..View::default() };
        let find = |s: &Settings, v: &View, a: Action| page(s, v).buttons.iter().position(|b| b.action == a).unwrap();
        let empty = Settings::default();
        let s = press(&empty, &mut view, find(&empty, &View { page: 1, ..View::default() }, Action::Add), None).unwrap();
        assert_eq!((s.own.len(), view.typed.as_str()), (1, ""));
        view.typed = "firefox.exe".into();
        let add = find(&s, &view, Action::Add);
        assert_eq!(press(&s, &mut view, add, None), None);
        assert_eq!((view.refused, view.typed.as_str()), (Some(Refused::Needed), "firefox.exe"));
        let cross = find(&s, &view, Action::Change(Item::Remove(GROUPS.len()), None));
        assert_eq!(press(&s, &mut view, cross, None), Some(empty));
        // The list follows when it gets shorter.
        let mut s = example();
        view.above = 2;
        while !s.own.is_empty() {
            let cross = find(&s, &view, Action::Change(Item::Remove(GROUPS.len() + view.above), None));
            s = press(&s, &mut view, cross, None).unwrap();
            assert!(view.above + ROWS <= s.own.len().max(ROWS));
        }
    }
}
