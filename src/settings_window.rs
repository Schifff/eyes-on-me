//! The window with the settings, painted in the colours of her cards. Mouse and keyboard both work:
//! Tab goes on, Space presses, the arrows change a number, Esc closes.

use crate::{
    draw::{Align, Font, Label},
    journal,
    settings::{self, Item, Settings, DAYS},
};
use std::{cell::Cell, ptr::{null, null_mut}};
use tiny_skia::{Color, FillRule, Paint, Path, PathBuilder, Pixmap, Stroke, Transform};
use windows_sys::{
    core::w,
    Win32::{
        Foundation::*,
        Graphics::Gdi::*,
        System::LibraryLoader::GetModuleHandleW,
        UI::{HiDpi::{AdjustWindowRectExForDpi, GetDpiForSystem, GetDpiForWindow}, Input::KeyboardAndMouse::*, WindowsAndMessaging::*},
    },
};

const WIDTH: f32 = 440.0;
const HEIGHT: f32 = 600.0;
const BACK: u32 = 0x1e1626;
const PANEL: u32 = 0x2b2036;
const QUIET: u32 = 0x4a3a58;
const RED: u32 = 0xe0526a;
const TEXT: u32 = 0xf4e9f0;
const SOFT: u32 = 0xb5a3bf;

/// Something you can press. A number has two of them: one for less and one for more.
#[derive(Clone, Copy, PartialEq, Debug)]
struct Button {
    item: Item,
    /// None for a switch
    up: Option<bool>,
    /// Left, top, right, bottom
    area: [f32; 4],
}

#[derive(Default)]
struct Page {
    buttons: Vec<Button>,
    texts: Vec<(String, [f32; 4], f32, u32, Align)>,
    panels: Vec<[f32; 4]>,
}

thread_local! {
    static WINDOW: Cell<HWND> = const { Cell::new(null_mut()) };
    /// Which button the keyboard is on
    static FOCUS: Cell<usize> = const { Cell::new(0) };
}

/// Where everything is and what it says.
fn page(s: &Settings) -> Page {
    let mut p = Page::default();
    let left = 36.0;
    let right = WIDTH - 36.0;
    let text = |p: &mut Page, words: &str, x: f32, y: f32, w: f32, size: f32, rgb: u32, align: Align| p.texts.push((words.to_string(), [x, y, x + w, y + 30.0], size, rgb, align));
    let head = |p: &mut Page, words: &str, y: f32, height: f32| {
        text(p, words, left - 12.0, y - 28.0, 300.0, 13.0, SOFT, Align::Middle);
        if let Some(t) = p.texts.last_mut() {
            t.4 = Align::Left;
        }
        p.panels.push([16.0, y, WIDTH - 16.0, y + height]);
    };
    let switch = |p: &mut Page, item: Item, y: f32| p.buttons.push(Button { item, up: None, area: [right - 46.0, y + 3.0, right, y + 27.0] });
    let number = |p: &mut Page, item: Item, end: f32, y: f32| {
        p.buttons.push(Button { item, up: Some(false), area: [end - 118.0, y + 2.0, end - 92.0, y + 28.0] });
        p.buttons.push(Button { item, up: Some(true), area: [end - 26.0, y + 2.0, end, y + 28.0] });
        text(p, &s.shown(item), end - 92.0, y, 66.0, 15.0, TEXT, Align::Middle);
    };
    let row = |p: &mut Page, words: &str, y: f32| text(p, words, left, y + 5.0, 220.0, 15.0, TEXT, Align::Left);

    head(&mut p, "WORK", 40.0, 184.0);
    let wide = (right - left + 8.0) / 7.0;
    for day in 0..7 {
        let x = left + day as f32 * wide;
        let area = [x, 54.0, x + wide - 8.0, 84.0];
        p.buttons.push(Button { item: Item::Day(day), up: None, area });
        text(&mut p, DAYS[day], x, 54.0, wide - 8.0, 14.0, TEXT, Align::Middle);
    }
    row(&mut p, "You work from", 98.0);
    number(&mut p, Item::WorkFrom, right, 98.0);
    row(&mut p, "until", 138.0);
    number(&mut p, Item::WorkTo, right, 138.0);
    row(&mut p, "Chess is allowed from", 178.0);
    number(&mut p, Item::ChessFrom, right, 178.0);

    head(&mut p, "BREAKS", 264.0, 134.0);
    row(&mut p, "Exercises for your eyes", 276.0);
    switch(&mut p, Item::EyeBreaks, 276.0);
    row(&mut p, "Standing up", 314.0);
    switch(&mut p, Item::LongBreaks, 314.0);
    row(&mut p, "One of them every", 352.0);
    number(&mut p, Item::BreakEvery, right, 352.0);

    head(&mut p, "EVENING", 438.0, 134.0);
    for (words, item, time, y) in [("Her report", Item::Report, Item::ReportAt, 450.0), ("Bedtime reminder", Item::Remind, Item::RemindAt, 488.0), ("Turn the PC off", Item::PowerOff, Item::PowerOffAt, 526.0)] {
        row(&mut p, words, y);
        number(&mut p, time, right - 62.0, y);
        switch(&mut p, item, y);
    }
    p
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

fn paint(s: &Settings, focus: Option<usize>, scale: f32) -> Option<(Pixmap, Page)> {
    let mut map = Pixmap::new((WIDTH * scale) as u32, (HEIGHT * scale) as u32)?;
    let color = |rgb: u32| Color::from_rgba8((rgb >> 16) as u8, (rgb >> 8) as u8, rgb as u8, 255);
    let ink = |rgb: u32| { let mut p = Paint { anti_alias: true, ..Paint::default() }; p.set_color(color(rgb)); p };
    let at = Transform::from_scale(scale, scale);
    map.fill(color(BACK));
    let page = page(s);
    let mut fill = |area: [f32; 4], r: f32, rgb: u32| if let Some(path) = rounded(area, r) { map.fill_path(&path, &ink(rgb), FillRule::Winding, at, None) };
    page.panels.iter().for_each(|&area| fill(area, 14.0, PANEL));
    for b in &page.buttons {
        let [l, t, r, bottom] = b.area;
        let on = s.is_on(b.item);
        match (b.item, on, b.up) {
            (Item::Day(_), Some(on), _) => fill(b.area, 10.0, if on { RED } else { QUIET }),
            (_, Some(on), _) => {
                fill(b.area, 12.0, if on { RED } else { QUIET });
                let x = if on { r - 21.0 } else { l + 3.0 };
                fill([x, t + 3.0, x + 18.0, bottom - 3.0], 9.0, TEXT);
            }
            (_, None, up) => {
                fill(b.area, 9.0, QUIET);
                let (x, y) = ((l + r) / 2.0, (t + bottom) / 2.0);
                fill([x - 6.0, y - 1.0, x + 6.0, y + 1.0], 0.5, TEXT);
                if up == Some(true) {
                    fill([x - 1.0, y - 6.0, x + 1.0, y + 6.0], 0.5, TEXT);
                }
            }
        }
    }
    if let Some(b) = focus.and_then(|f| page.buttons.get(f)) {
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

fn button_at(s: &Settings, x: f32, y: f32) -> Option<usize> {
    page(s).buttons.iter().position(|b| (b.area[0] - 4.0..b.area[2] + 4.0).contains(&x) && (b.area[1] - 3.0..b.area[3] + 3.0).contains(&y))
}

unsafe fn press(window: HWND, which: usize, up: Option<bool>) {
    let before = settings::get();
    let Some(b) = page(&before).buttons.get(which).copied() else { return };
    let after = before.change(b.item, up.or(b.up).unwrap_or(true));
    if after != before {
        settings::set(after);
        let now = after.is_on(b.item).map_or_else(|| after.shown(b.item), |on| if on { "on" } else { "off" }.to_string());
        journal::note(&format!("settings: {:?} is now {now}", b.item));
    }
    FOCUS.set(which);
    InvalidateRect(window, null(), 0);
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
    FOCUS.set(0);
    ShowWindow(window, SW_SHOW);
    SetForegroundWindow(window);
}

unsafe extern "system" fn on_message(window: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    let scale = GetDpiForWindow(window).max(48) as f32 / 96.0;
    match msg {
        WM_PAINT => {
            let mut how = PAINTSTRUCT::default();
            let dc = BeginPaint(window, &mut how);
            if let Some((map, page)) = paint(&settings::get(), Some(FOCUS.get()), scale) {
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
            if let Some(which) = button_at(&settings::get(), x, y) {
                press(window, which, None);
            }
        }
        WM_KEYDOWN => {
            let (now, all) = (FOCUS.get(), page(&settings::get()).buttons.len());
            let back = GetKeyState(VK_SHIFT as i32) < 0;
            match wp as u16 {
                VK_ESCAPE => { DestroyWindow(window); }
                VK_SPACE | VK_RETURN => press(window, now, None),
                VK_LEFT => press(window, now, Some(false)),
                VK_RIGHT => press(window, now, Some(true)),
                VK_TAB if back => FOCUS.set((now + all - 1) % all),
                VK_UP => FOCUS.set((now + all - 1) % all),
                VK_TAB | VK_DOWN => FOCUS.set((now + 1) % all),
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

    /// Saved to target/settings.png, to look at.
    #[test]
    fn everything_fits_and_can_be_pressed() {
        let mut s = Settings::default().change(Item::Day(5), true).change(Item::Day(6), true).change(Item::LongBreaks, true);
        (0..8).for_each(|_| s = s.change(Item::BreakEvery, true));
        for scale in [1.0, 1.5, 1.86, 2.5] {
            let (map, page) = paint(&s, Some(0), scale).unwrap();
            let mut written = map.clone();
            let fits = unsafe {
                crate::with_labels(&map, scale, &labels(&page), |_, out| {
                    written.data_mut().chunks_exact_mut(4).zip(out.chunks_exact(4)).for_each(|(to, from)| to.copy_from_slice(&[from[2], from[1], from[0], from[3]]));
                })
            };
            assert!(fits, "a text is too long at {scale}");
            if scale == 1.5 {
                written.save_png("target/settings.png").unwrap();
            }
        }
        let page = page(&s);
        assert_eq!(page.buttons.len(), 7 + 5 + 2 * 7);
        for (i, b) in page.buttons.iter().enumerate() {
            let [l, t, r, bottom] = b.area;
            assert_eq!(button_at(&s, (l + r) / 2.0, (t + bottom) / 2.0), Some(i), "{b:?}");
            assert!(l >= 16.0 && r <= WIDTH - 16.0 && bottom < HEIGHT);
            // Every one of them changes something, one way or the other.
            assert!([true, false].iter().any(|&up| s.change(b.item, up) != s), "{b:?}");
        }
        assert_eq!(button_at(&s, 2.0, 2.0), None);
    }
}
