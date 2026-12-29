//! Finds out what a YouTube video is about: reads its address from the browser, then its category,
//! tags and description from YouTube. All of it is slow, so it happens on a thread of its own.

use crate::{brain::{Guess, Lessons}, mood};
use serde_json::Value;
use std::{collections::{HashMap, VecDeque}, ptr::{null, null_mut}, sync::{mpsc::{channel, Receiver, RecvTimeoutError, Sender, TryRecvError}, Arc, LazyLock}, time::{Duration, Instant}};
use windows::Win32::{
    Foundation::HWND,
    System::{Com::{CoCreateInstance, CoInitializeEx, CLSCTX_ALL, COINIT_MULTITHREADED}, Variant::VARIANT},
    UI::Accessibility::{CUIAutomation, IUIAutomation, IUIAutomationCondition, IUIAutomationElement, IUIAutomationInvokePattern, IUIAutomationSelectionItemPattern, IUIAutomationValuePattern, PropertyConditionFlags_MatchSubstring, TreeScope_Descendants, UIA_AutomationIdPropertyId, UIA_ClassNamePropertyId, UIA_ControlTypePropertyId, UIA_DocumentControlTypeId, UIA_InvokePatternId, UIA_IsOffscreenPropertyId, UIA_SelectionItemIsSelectedPropertyId, UIA_SelectionItemPatternId, UIA_TabItemControlTypeId, UIA_ValuePatternId},
};
use windows_sys::{core::w, Win32::Networking::WinHttp::*};

/// A video page is about 1.5 MB. Anything much larger is not one.
const MAX_PAGE: usize = 8 << 20;

#[derive(Debug, Default, PartialEq)]
pub struct Video {
    pub title: String,
    pub channel: String,
    pub category: String,
    pub tags: Vec<String>,
    pub description: String,
}

impl Video {
    /// The words that say most about it.
    pub fn words(&self) -> String {
        format!("{} {}", self.title, self.channel)
    }

    pub fn hashtags(&self) -> Vec<&str> {
        let text = [self.title.as_str(), self.description.as_str()];
        text.into_iter().flat_map(|t| t.split_whitespace()).filter(|w| w.len() > 1 && w.starts_with('#')).take(20).collect()
    }

    /// What it is about, from its words and from the category its author chose.
    pub fn guess(&self, lessons: &Lessons) -> Guess {
        let start: String = self.description.chars().take(300).collect();
        let title = lessons.read(&self.words());
        let more = format!("{} {} {}", self.tags.join(" "), self.hashtags().join(" "), start);
        let log = |g: Guess| [g.learn, g.plain, g.fun].map(|p| p.max(1e-4).ln());
        let mut evidence = category_evidence(&self.category);
        if more.trim().chars().count() > 20 {
            // The rest says less than the title: descriptions are full of links and advertising.
            for (e, more) in evidence.iter_mut().zip(log(lessons.read(&more))) {
                *e += more * 0.6;
            }
        }
        title.with(evidence)
    }
}

/// How much a category speaks for studying, neutral things and entertainment.
fn category_evidence(category: &str) -> [f32; 3] {
    match category {
        "Education" => [1.8, 0.6, -0.8],
        "Science & Technology" => [1.8, 0.6, -0.8],
        "Howto & Style" => [0.0, 0.9, 0.0],
        "News & Politics" | "Nonprofits & Activism" | "Autos & Vehicles" | "Travel & Events" | "Pets & Animals" => [-1.2, 1.2, 0.3],
        "Music" | "Gaming" | "Comedy" | "Entertainment" | "Sports" | "Film & Animation" => [-1.5, 0.0, 1.5],
        _ => [0.0; 3], // People & Blogs is what you get without choosing
    }
}

/// The 11 characters that identify a video, from any kind of YouTube address.
pub fn video_id(address: &str) -> Option<&str> {
    let rest = address.trim_start_matches("https://").trim_start_matches("http://");
    let (host, path) = rest.split_once('/')?;
    let id = match host.trim_end_matches('.').trim_start_matches("www.").trim_start_matches("m.") {
        "youtube.com" => match path.split_once('?') {
            Some((page, query)) if page.trim_end_matches('/') == "watch" => query.split('&').find_map(|p| p.strip_prefix("v="))?,
            _ => ["shorts/", "live/", "embed/"].iter().find_map(|p| path.strip_prefix(p))?,
        },
        "youtu.be" => path,
        _ => return None,
    };
    let id = id.split(['?', '&', '#', '/']).next()?;
    (id.len() == 11 && id.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')).then_some(id)
}

/// Reads the facts about a video out of its page.
pub fn read_page(page: &str) -> Option<Video> {
    let start = page.find("ytInitialPlayerResponse = {")? + "ytInitialPlayerResponse = ".len();
    let data = serde_json::Deserializer::from_str(&page[start..]).into_iter::<Value>().next()?.ok()?;
    let details = &data["videoDetails"];
    let text = |v: &Value| v.as_str().unwrap_or_default().to_string();
    let video = Video {
        title: text(&details["title"]),
        channel: text(&details["author"]),
        category: text(&data["microformat"]["playerMicroformatRenderer"]["category"]),
        tags: details["keywords"].as_array().map_or(Vec::new(), |t| t.iter().filter_map(|t| t.as_str().map(String::from)).take(30).collect()),
        description: text(&details["shortDescription"]),
    };
    (!video.title.is_empty()).then_some(video)
}

/// Closes an internet handle when it goes out of scope.
struct Handle(*mut core::ffi::c_void);

impl Drop for Handle {
    fn drop(&mut self) {
        if !self.0.is_null() {
            unsafe { WinHttpCloseHandle(self.0) };
        }
    }
}

/// Asks YouTube about a video.
pub fn fetch(id: &str) -> Option<Video> {
    let mut looked = 0;
    read_page(&download("www.youtube.com", &format!("/watch?v={id}"), MAX_PAGE, |page| has_video(page, &mut looked))?)
}

/// Whether everything about the video has arrived. That is a good half of the page, and she does not wait for the rest.
/// `looked` is how far this has been searched already.
fn has_video(page: &[u8], looked: &mut usize) -> bool {
    const START: &[u8] = b"ytInitialPlayerResponse = {";
    let find = |from: usize, what: &[u8]| page[from.min(page.len())..].windows(what.len()).position(|w| w == what).map(|at| from + at);
    let Some(start) = find(*looked, START) else {
        *looked = page.len().saturating_sub(START.len());
        return false;
    };
    *looked = start;
    // It ends where the script goes on.
    find(start, b"};var ").or_else(|| find(start, b"};</script>")).is_some()
}

/// How a site describes itself on its start page.
#[derive(Clone, Debug)]
pub struct About {
    pub words: String,
    /// You can buy things there.
    pub shop: bool,
}

/// Signs of a shop: what it calls itself, and links to a basket. In the languages that are used here.
fn is_shop(page: &str, words: &str) -> bool {
    let (page, words) = (page.to_lowercase(), words.to_lowercase());
    let calls_itself = ["магазин", "маркетплейс", "маркетплейз", "online shop", "onlineshop", "online-shop", "online store", "marketplace", "shop online", "online shopping", "online kaufen", "buy online", "купити онлайн", "купить онлайн", "free shipping", "versandkostenfrei", "оголошен", "объявлен", "kleinanzeigen"].iter().any(|w| words.contains(w));
    let basket = ["/cart", "/basket", "/warenkorb", "/checkout", "/korzina", "/koszyk", "add-to-cart", "addtocart", "minicart", "cdn.shopify", "woocommerce", "schema.org/product", "\"product\""].iter().filter(|w| page.contains(*w)).count();
    calls_itself || basket >= 2
}

pub fn about(host: &str) -> Option<About> {
    let page = download(host, "/", 1 << 20, |_| false)?;
    let words = describe(&page);
    // Sites that check for robots first say nothing about themselves.
    if words.starts_with("Just a moment") || words.starts_with("Access denied") || words.starts_with("Attention Required") {
        return None;
    }
    (words.chars().filter(|c| c.is_alphabetic()).count() >= 8).then(|| About { shop: is_shop(&page, &words), words })
}

/// The title and the description that a page has for search engines.
pub fn describe(page: &str) -> String {
    let lower = page.to_ascii_lowercase(); // keeps every position as it is
    let title = lower.find("<title").and_then(|a| {
        let start = a + lower[a..].find('>')? + 1;
        Some(&page[start..start + lower[start..].find("</title")?])
    });
    let mut found: Vec<&str> = title.into_iter().collect();
    let mut from = 0;
    while let Some(at) = lower[from..].find("<meta") {
        let start = from + at;
        let Some(end) = lower[start..].find('>').map(|e| start + e) else { break };
        let tag = &lower[start..end];
        if ["description\"", "description'", "keywords\"", "og:site_name"].iter().any(|k| tag.contains(k)) {
            let content = tag.find("content=").and_then(|c| {
                let open = start + c + "content=".len();
                let quote = page[open..].chars().next().filter(|q| *q == '"' || *q == '\'')?;
                let text = &page[open + 1..];
                Some(&text[..text.find(quote)?])
            });
            found.extend(content);
        }
        from = end;
    }
    found.dedup();
    let text = found.join(" ").replace("&amp;", "&").replace("&#39;", "'").replace("&quot;", "\"");
    text.split_whitespace().collect::<Vec<_>>().join(" ").chars().take(500).collect()
}

/// Downloads a page. Your browser cookies are not used, so it is not linked to your accounts.
/// Stops early once there is `enough`.
fn download(host: &str, path: &str, limit: usize, mut enough: impl FnMut(&[u8]) -> bool) -> Option<String> {
    let wide = |s: &str| s.encode_utf16().chain([0]).collect::<Vec<u16>>();
    unsafe {
        // One for the whole time, so that the connection to YouTube stays open.
        static SESSION: LazyLock<usize> = LazyLock::new(|| unsafe {
            let session = WinHttpOpen(w!("Mozilla/5.0"), WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY, null(), null(), 0);
            if !session.is_null() {
                WinHttpSetTimeouts(session, 4_000, 4_000, 4_000, 6_000);
                let unpack = WINHTTP_DECOMPRESSION_FLAG_GZIP | WINHTTP_DECOMPRESSION_FLAG_DEFLATE;
                WinHttpSetOption(session, WINHTTP_OPTION_DECOMPRESSION, &unpack as *const _ as _, 4);
            }
            session as usize
        });
        let session = *SESSION as *mut core::ffi::c_void;
        if session.is_null() {
            return None;
        }
        let server = Handle(WinHttpConnect(session, wide(host).as_ptr(), INTERNET_DEFAULT_HTTPS_PORT, 0));
        if server.0.is_null() {
            return None;
        }
        let path = wide(path);
        let request = Handle(WinHttpOpenRequest(server.0, w!("GET"), path.as_ptr(), null(), null(), null(), WINHTTP_FLAG_SECURE));
        // SOCS=CAI declines optional cookies. Without it Europeans get a question instead of the page.
        let headers = w!("Cookie: SOCS=CAI\r\nAccept-Language: en\r\n");
        if request.0.is_null() || WinHttpSendRequest(request.0, headers, u32::MAX, null(), 0, 0, 0) == 0 || WinHttpReceiveResponse(request.0, null_mut()) == 0 {
            return None;
        }
        let mut page = Vec::new();
        let mut part = vec![0u8; 64 << 10];
        loop {
            let mut got = 0;
            if WinHttpReadData(request.0, part.as_mut_ptr() as _, part.len() as u32, &mut got) == 0 || page.len() > MAX_PAGE {
                return None;
            }
            // The beginning of a page is enough to see how it describes itself.
            if got == 0 || page.len() > limit || enough(&page) {
                return Some(String::from_utf8_lossy(&page).into_owned());
            }
            page.extend_from_slice(&part[..got as usize]);
        }
    }
}

/// The page that a browser window shows.
struct Shown {
    name: String,
    address: String,
    /// You can see it. False if other windows cover all of it.
    visible: bool,
}

/// The address comes from the page itself. The address bar may already belong to another tab, or you are typing there.
#[cfg(test)]
fn shown_page(tools: &IUIAutomation, window: isize) -> Option<Shown> {
    find_page(tools, window).map(|(shown, _)| shown)
}

fn read_shown(page: &IUIAutomationElement, visible: bool) -> Option<(Shown, IUIAutomationElement)> {
    unsafe {
        let value: IUIAutomationValuePattern = page.GetCurrentPatternAs(UIA_ValuePatternId).ok()?;
        Some((Shown { name: page.CurrentName().ok()?.to_string(), address: value.CurrentValue().ok()?.to_string(), visible }, page.clone()))
    }
}

/// Searches the whole window. That is work for the browser too, so `Work::page` avoids it when nothing has changed.
fn find_page(tools: &IUIAutomation, window: isize) -> Option<(Shown, IUIAutomationElement)> {
    unsafe {
        let root = tools.ElementFromHandle(HWND(window as _)).ok()?;
        let page = tools.CreatePropertyCondition(UIA_ControlTypePropertyId, &VARIANT::from(UIA_DocumentControlTypeId.0)).ok()?;
        let on_screen = tools.CreatePropertyCondition(UIA_IsOffscreenPropertyId, &VARIANT::from(false)).ok()?;
        let read = |page: &IUIAutomationElement, visible| read_shown(page, visible);
        if let Ok(shown) = root.FindFirst(TreeScope_Descendants, &tools.CreateAndCondition(&page, &on_screen).ok()?) {
            return read(&shown, true);
        }
        // Covered by other windows. The pages of the other tabs have no size.
        let all = root.FindAll(TreeScope_Descendants, &page).ok()?;
        (0..all.Length().ok()?).filter_map(|i| all.GetElement(i).ok()).find(|p| p.CurrentBoundingRectangle().is_ok_and(|r| r.right - r.left > 100 && r.bottom - r.top > 100)).and_then(|p| read(&p, false))
    }
}

/// Whether two addresses are the same video or the same site. An address often grows while a page loads.
pub fn is_same_spot(a: &str, b: &str) -> bool {
    match (video_id(a), video_id(b)) {
        (Some(a), Some(b)) => a == b,
        (None, None) => place(a) == place(b) && matches!(place(a), Place::Site(_)),
        _ => false,
    }
}

#[derive(Clone, Copy, PartialEq, Debug)]
enum Closing {
    Done,
    /// You see something else now, so there is nothing to close.
    Gone,
    /// The browser is just changing tabs. For a moment page, tab and window can belong to different pages.
    NotYet,
}

/// Whether a window with this title can be showing this page. A page that is still loading has no name yet, or
/// its address instead.
fn fits(page: &Shown, title: &str) -> bool {
    let name = page.name.trim();
    let bare = |a: &str| ["https://", "http://", "www."].iter().fold(a.to_string(), |a, start| a.strip_prefix(start).map(String::from).unwrap_or(a));
    name.is_empty() || mood::is_title_of(title, name) || name.contains('.') && bare(&page.address).starts_with(bare(name).trim_end_matches('/'))
}

/// Presses the close button of the tab that shows this spot. That needs no keyboard. The page, the selected tab and
/// the title of the window must agree, or it would hit another tab.
fn close_shown_tab(tools: &IUIAutomation, window: isize, spot: &str, page: impl FnOnce() -> Option<Shown>) -> Closing {
    let find = || unsafe {
        let root = tools.ElementFromHandle(HWND(window as _)).ok()?;
        // Tabs can have more classes, for example those in a container like the one for Facebook and Instagram.
        let class = |name: &str| tools.CreatePropertyConditionEx(UIA_ClassNamePropertyId, &VARIANT::from(name), PropertyConditionFlags_MatchSubstring).ok();
        let selected = tools.CreatePropertyCondition(UIA_SelectionItemIsSelectedPropertyId, &VARIANT::from(true)).ok()?;
        let tab = root.FindFirst(TreeScope_Descendants, &tools.CreateAndCondition(&class("tabbrowser-tab")?, &selected).ok()?).ok()?;
        let button = tab.FindFirst(TreeScope_Descendants, &class("tab-close-button")?).ok()?;
        Some((tab, button.GetCurrentPatternAs::<IUIAutomationInvokePattern>(UIA_InvokePatternId).ok()?))
    };
    // First the button, then the last look: in between you could have changed to another tab.
    let found = find();
    let Some(page) = page().filter(|p| p.visible) else { return Closing::NotYet };
    let title = window_title(window);
    if !fits(&page, &title) {
        crate::journal::trace(|| format!("    not pressed: page {:?} in window {title:?}", page.name));
        return Closing::NotYet;
    }
    if !is_same_spot(&page.address, spot) {
        return Closing::Gone;
    }
    let Some((tab, button)) = found else {
        crate::journal::trace(|| "    not pressed: no selected tab with a button".into());
        return Closing::NotYet;
    };
    unsafe {
        let still_selected = tab.GetCurrentPropertyValue(UIA_SelectionItemIsSelectedPropertyId).is_ok_and(|v| bool::try_from(&v).unwrap_or(false));
        let name = tab.CurrentName().map(|n| n.to_string()).unwrap_or_default();
        // A counter may have changed since. While a page loads, its tab is called something else.
        let same_tab = mood::page_title(&name) == mood::page_title(&page.name) || mood::is_title_of(&title, &name) || page.name.is_empty();
        let pressed = still_selected && same_tab && button.Invoke().is_ok();
        if !pressed {
            crate::journal::trace(|| format!("    not pressed: selected {still_selected}, same tab {same_tab} ({name:?} for {:?})", page.name));
            return Closing::NotYet;
        }
    }
    Closing::Done
}

/// All tabs of a window whose page is known for certain, as name and address. A tab only says its name, so tabs and
/// pages are matched by that. If there is any doubt whose page it is, the tab is left out.
fn match_tabs(tabs: &[String], pages: &[(String, String)]) -> Vec<Option<String>> {
    let pages: Vec<(String, &String)> = pages.iter().map(|(name, address)| (mood::page_title(name), address)).collect();
    let names: Vec<String> = tabs.iter().map(|t| mood::page_title(t)).collect();
    let find = |name: &String| {
        let same: Vec<&String> = pages.iter().filter(|(n, _)| n == name).map(|(_, a)| *a).collect();
        // A tab that has not been loaded yet has no page. Then there are more tabs than pages with this name.
        let sure = !name.is_empty() && same.len() == names.iter().filter(|n| *n == name).count() && same.iter().all(|a| *a == same[0] || is_same_spot(a, same[0]));
        sure.then(|| same[0].clone())
    };
    names.iter().map(find).collect()
}

/// The tabs of a window, each with its address if that is certain.
fn all_tabs(tools: &IUIAutomation, window: isize) -> Option<Vec<(IUIAutomationElement, String, String)>> {
    unsafe {
        let root = tools.ElementFromHandle(HWND(window as _)).ok()?;
        let all = |condition: &IUIAutomationCondition| {
            let found = root.FindAll(TreeScope_Descendants, condition).ok()?;
            Some((0..found.Length().ok()?).filter_map(|i| found.GetElement(i).ok()).collect::<Vec<_>>())
        };
        let kind = |id: i32| tools.CreatePropertyCondition(UIA_ControlTypePropertyId, &VARIANT::from(id)).ok();
        let class = tools.CreatePropertyConditionEx(UIA_ClassNamePropertyId, &VARIANT::from("tabbrowser-tab"), PropertyConditionFlags_MatchSubstring).ok()?;
        let tabs: Vec<_> = all(&tools.CreateAndCondition(&kind(UIA_TabItemControlTypeId.0)?, &class).ok()?)?.into_iter().filter_map(|t| Some((t.CurrentName().ok()?.to_string(), t))).collect();
        let address = |p: &IUIAutomationElement| Some(p.GetCurrentPatternAs::<IUIAutomationValuePattern>(UIA_ValuePatternId).ok()?.CurrentValue().ok()?.to_string());
        let pages: Vec<_> = all(&kind(UIA_DocumentControlTypeId.0)?)?.iter().filter_map(|p| Some((p.CurrentName().ok()?.to_string(), address(p).unwrap_or_default()))).collect();
        let names: Vec<String> = tabs.iter().map(|t| t.0.clone()).collect();
        let matched = match_tabs(&names, &pages);
        Some(tabs.into_iter().zip(matched).filter_map(|((name, tab), address)| Some((tab, name, address?))).collect())
    }
}

/// You have not touched anything for so long, so changing tabs for a moment does not disturb you.
const HANDS_OFF_MS: u32 = 3_000;

/// You are using this window at the moment.
fn is_in_use(window: isize) -> bool {
    use windows_sys::Win32::{System::SystemInformation::GetTickCount, UI::{Input::KeyboardAndMouse::{GetLastInputInfo, LASTINPUTINFO}, WindowsAndMessaging::GetForegroundWindow}};
    unsafe {
        let mut last = LASTINPUTINFO { cbSize: std::mem::size_of::<LASTINPUTINFO>() as u32, dwTime: 0 };
        GetForegroundWindow() as isize == window && (GetLastInputInfo(&mut last) == 0 || GetTickCount().wrapping_sub(last.dwTime) < HANDS_OFF_MS)
    }
}

/// Presses the close button of a tab that you do not see. Everything is matched again just before. Narrow tabs only
/// have a button while they are selected, so then this tab is selected for a moment, and yours again after that.
fn close_hidden_tab(tools: &IUIAutomation, window: isize, name: &str, spot: &str) -> Closing {
    let class = |name: &str| unsafe { tools.CreatePropertyConditionEx(UIA_ClassNamePropertyId, &VARIANT::from(name), PropertyConditionFlags_MatchSubstring).ok() };
    let button = |tab: &IUIAutomationElement| unsafe { tab.FindFirst(TreeScope_Descendants, &class("tab-close-button")?).ok()?.GetCurrentPatternAs::<IUIAutomationInvokePattern>(UIA_InvokePatternId).ok() };
    let is_selected = |tab: &IUIAutomationElement| unsafe { tab.GetCurrentPropertyValue(UIA_SelectionItemIsSelectedPropertyId).is_ok_and(|v| bool::try_from(&v).unwrap_or(false)) };
    let select = |tab: &IUIAutomationElement| unsafe { tab.GetCurrentPatternAs::<IUIAutomationSelectionItemPattern>(UIA_SelectionItemPatternId).is_ok_and(|p| p.Select().is_ok()) };
    let Some(tabs) = all_tabs(tools, window) else { return Closing::NotYet };
    let Some((tab, ..)) = tabs.into_iter().find(|(_, n, a)| mood::page_title(n) == mood::page_title(name) && is_same_spot(a, spot)) else { return Closing::Gone };
    let how_many = || unsafe { tools.ElementFromHandle(HWND(window as _)).ok()?.FindAll(TreeScope_Descendants, &class("tabbrowser-tab")?).ok()?.Length().ok() };
    let before = how_many();
    // Firefox closes the tab a moment later. It only counts, and yours is only selected again, once the tab is gone.
    let press = |button: IUIAutomationInvokePattern| {
        let pressed = unsafe { button.Invoke() }.is_ok();
        let gone = pressed && (0..25).any(|_| {
            std::thread::sleep(Duration::from_millis(20));
            how_many() < before // None once the whole window is gone
        });
        if gone { Closing::Done } else { Closing::NotYet }
    };
    if let Some(button) = button(&tab) {
        return press(button);
    }
    if is_in_use(window) {
        return Closing::NotYet;
    }
    let yours = || unsafe {
        let selected = tools.CreatePropertyCondition(UIA_SelectionItemIsSelectedPropertyId, &VARIANT::from(true)).ok()?;
        tools.ElementFromHandle(HWND(window as _)).ok()?.FindFirst(TreeScope_Descendants, &tools.CreateAndCondition(&class("tabbrowser-tab")?, &selected).ok()?).ok()
    };
    // Without knowing where to go back to, nothing is changed.
    let Some(yours) = yours().filter(|_| select(&tab)) else { return Closing::NotYet };
    let mut done = Closing::NotYet;
    for _ in 0..20 {
        std::thread::sleep(Duration::from_millis(15));
        if let Some(button) = button(&tab).filter(|_| is_selected(&tab)) {
            done = press(button);
            break;
        }
    }
    // Closing a tab, Firefox goes to one beside it, and on a slow PC it does so a moment later. So yours is only back
    // once it has stayed for a while. If you touch something meanwhile, you decide.
    let mut stayed = 0;
    for _ in 0..60 {
        if is_selected(&yours) {
            stayed += 1;
        } else {
            stayed = 0;
            select(&yours);
        }
        if stayed >= 8 || is_in_use(window) {
            break;
        }
        std::thread::sleep(Duration::from_millis(25));
    }
    done
}

/// The address in the address bar of a browser window.
fn address(tools: &IUIAutomation, window: isize) -> Option<String> {
    unsafe {
        let root = tools.ElementFromHandle(HWND(window as _)).ok()?;
        // Firefox, then Edge and its relatives
        let bars = [(UIA_AutomationIdPropertyId, "urlbar-input"), (UIA_ClassNamePropertyId, "OmniboxViewViews")];
        let field = bars.into_iter().find_map(|(property, name)| {
            let bar = tools.CreatePropertyCondition(property, &VARIANT::from(name)).ok()?;
            root.FindFirst(TreeScope_Descendants, &bar).ok()
        })?;
        let value: IUIAutomationValuePattern = field.GetCurrentPatternAs(UIA_ValuePatternId).ok()?;
        Some(value.CurrentValue().ok()?.to_string())
    }
}

/// She keeps a video when it is at least this likely to be about studying.
const KEEP: f32 = 0.4;
/// With only the title to go by, she closes it when it is this likely to be entertainment.
const CLEARLY_FUN: f32 = 0.8;

/// A page to look at. The title makes sure the answer still fits when it arrives.
pub struct Question {
    pub window: isize,
    pub title: String,
    /// The title does not say enough, so the site itself should be asked as well.
    pub ask_site: bool,
}

/// What she found out about a page.
#[derive(Clone)]
pub enum Page {
    /// Your own machines and files. She never touches those.
    Local,
    Video(Arc<Video>),
    /// Any other page: the name of its site, and how it describes itself if that was asked.
    Site(String, Option<About>),
    /// In full screen, or no address: only the title is known.
    Unknown,
}

pub struct Answer {
    pub window: isize,
    pub title: String,
    pub page: Page,
    /// The whole address, to close exactly this one.
    pub address: String,
    /// You can see it, even if another window is in front.
    pub visible: bool,
    /// It was read from the page itself.
    pub certain: bool,
}

pub enum Reply {
    Page(Answer),
    /// All tabs of a window whose page is certain: the window, and name, address and page of each.
    Tabs(isize, Vec<(String, String, Page)>),
    /// Whether a hidden tab with this name was closed. If not, it can be tried again.
    Hidden(isize, String, bool),
    /// The tab could not be closed without the keyboard.
    NotClosed(isize),
}

impl Page {
    /// Whether both are the same place, whatever else is known about it.
    fn is_same_place(&self, other: &Page) -> bool {
        match (self, other) {
            (Page::Local, Page::Local) | (Page::Unknown, Page::Unknown) => true,
            (Page::Video(a), Page::Video(b)) => Arc::ptr_eq(a, b) || a.title == b.title && a.channel == b.channel,
            (Page::Site(a, _), Page::Site(b, _)) => a == b,
            _ => false,
        }
    }
}

/// What a page was found to be. If only the address bar could be read, the first answer may still be about the tab
/// before, because the title of a new tab comes first. Then it is only certain once it was the same twice.
pub struct Seen {
    pub answer: Answer,
    /// When this title was heard of first, when this place was, and when it was confirmed last.
    first: u64,
    since: u64,
    when: u64,
}

/// Two equal answers this far apart are enough.
const CONFIRMED_MS: u64 = 200;
/// How long an answer is good for, and how long while the page is new.
const FRESH_MS: u64 = 2_000;
const NEW_FRESH_MS: u64 = 250;
const NEW_MS: u64 = 1_500;
/// Closing needs an address that was read this recently.
const JUST_NOW_MS: u64 = 700;

impl Seen {
    pub fn hear(before: Option<Seen>, answer: Answer, now: u64) -> Seen {
        let same = before.filter(|b| b.is_about(answer.window, &answer.title));
        let first = same.as_ref().map_or(now, |b| b.first);
        let since = same.filter(|b| b.answer.page.is_same_place(&answer.page)).map_or(now, |b| b.since);
        Seen { answer, first, since, when: now }
    }

    pub fn is_about(&self, window: isize, title: &str) -> bool {
        self.answer.window == window && self.answer.title == title
    }

    /// Does not have to be read again yet.
    pub fn is_fresh(&self, now: u64) -> bool {
        now - self.when < if self.is_new(now) { NEW_FRESH_MS } else { FRESH_MS }
    }

    pub fn is_new(&self, now: u64) -> bool {
        now - self.first < NEW_MS
    }

    /// Good enough to close something.
    pub fn is_certain(&self, now: u64) -> bool {
        now - self.when < JUST_NOW_MS && (self.answer.certain || self.when - self.since >= CONFIRMED_MS)
    }
}

/// A song, not a video about one. Its author has said so.
pub fn is_song(page: &Page) -> bool {
    matches!(page, Page::Video(v) if v.category == "Music")
}

/// Whether a video may stay. `title` is used if nothing else is known.
pub fn may_stay(page: &Page, title: &str, lessons: &Lessons) -> bool {
    match page {
        Page::Video(v) => v.guess(lessons).learn >= KEEP,
        _ => lessons.read(title).fun < CLEARLY_FUN,
    }
}

/// Whether a page is entertainment, from its title and from how its site describes itself.
/// One article with a funny title is not enough: closing the wrong page is worse than missing one.
pub fn is_fun(title: f32, about: Option<f32>) -> bool {
    match about {
        Some(about) => title >= 0.85 && about >= 0.85,
        None => false, // a site that says nothing about itself is not judged by one title
    }
}

/// Places that sell courses have a basket too, but you learn there.
pub fn is_a_shop(about: &About, lessons: &Lessons) -> bool {
    about.shop && lessons.read(&about.words).learn < 0.5
}

/// Pages whose title is this likely to be entertainment are looked at more closely.
#[cfg(test)]
const DOUBT: f32 = 0.6;

/// Where an address leads.
#[derive(PartialEq, Debug)]
pub enum Place<'a> {
    Local,
    Site(&'a str),
    /// Something is being typed there at the moment.
    Nowhere,
}

pub fn place(address: &str) -> Place<'_> {
    let address = address.trim();
    let is = |start: &str| address.get(..start.len()).is_some_and(|a| a.eq_ignore_ascii_case(start));
    if ["file:", "about:", "moz-extension:", "view-source:", "data:", "blob:", "["].into_iter().any(is) {
        return Place::Local;
    }
    let rest = ["https://", "http://"].into_iter().find(|s| is(s)).map_or(address, |s| &address[s.len()..]);
    let server = rest.split(['/', '?', '#']).next().unwrap_or_default();
    // user:password@server is possible too
    let server = server.rsplit('@').next().unwrap_or_default();
    if server.starts_with('[') {
        return Place::Local;
    }
    let (host, port) = server.split_once(':').map_or((server, None), |(h, p)| (h, Some(p)));
    let host = host.strip_suffix('.').unwrap_or(host); // "x.com." is the same site
    let numbers = host.split('.').count() == 4 && host.split('.').all(|n| n.parse::<u8>().is_ok());
    let ending = host.rsplit('.').next().unwrap_or_default().to_ascii_lowercase();
    let inside = ["localhost", "local", "test", "lan", "internal", "home", "arpa", "example", "invalid"].contains(&ending.as_str());
    let named = !host.is_empty() && !host.contains(' ');
    if named && (numbers || inside || port.is_some_and(|p| p.parse::<u16>().is_ok()) && !host.contains('.')) {
        return Place::Local;
    }
    let host = host.strip_prefix("www.").unwrap_or(host);
    let public = named && host.contains('.') && ending.len() >= 2 && ending.chars().all(char::is_alphabetic);
    if public { Place::Site(host) } else { Place::Nowhere }
}

fn window_title(window: isize) -> String {
    use windows_sys::Win32::UI::WindowsAndMessaging::GetWindowTextW;
    let mut text = [0u16; 1024];
    let len = unsafe { GetWindowTextW(window as _, text.as_mut_ptr(), text.len() as i32) };
    String::from_utf16_lossy(&text[..len.max(0) as usize])
}

enum Order {
    Look(Question),
    Close { window: isize, address: String },
    /// Which tabs there are, also those you do not see.
    Sweep(isize),
    CloseHidden { window: isize, name: String, address: String },
    /// Something that was looked up on the internet has arrived.
    Video(String, Option<Video>),
    Site(String, Option<About>),
}

/// Reads and closes pages in the background, because browsers sometimes answer slowly.
pub struct Scout {
    orders: Sender<Order>,
    pub replies: Receiver<Reply>,
}

/// What was found out before, so that nobody is asked twice. None while it is being looked up.
struct Known<T> {
    found: HashMap<String, Option<(Option<T>, Instant)>>,
}

impl<T: Clone> Known<T> {
    /// What is known, or None if it is being looked up. Failures are tried again after a minute.
    fn get(&mut self, name: &str, look_up: impl FnOnce()) -> Option<Option<T>> {
        const AGAIN: Duration = Duration::from_secs(60);
        match self.found.get(name) {
            Some(None) => return None,
            Some(Some((found, when))) if found.is_some() || when.elapsed() < AGAIN => return Some(found.clone()),
            _ => {}
        }
        self.found.insert(name.to_string(), None);
        look_up();
        None
    }
}

/// Everything the scout needs for its work.
struct Work {
    tools: Option<IUIAutomation>,
    orders: Sender<Order>,
    videos: Known<Arc<Video>>,
    sites: Known<About>,
    /// Questions that wait for something from the internet.
    waiting: Vec<Question>,
    /// What did not work because the browser was just changing something, and how often it was tried.
    again: Vec<(Order, u32)>,
    /// Hidden tabs to close: window, name and address. What you see comes first, so this is done one by one in between.
    hidden: VecDeque<(isize, String, String)>,
    /// The page and the row of tabs found last in each window, and which tabs were there when all of them were checked.
    pages: HashMap<isize, IUIAutomationElement>,
    strips: HashMap<isize, IUIAutomationElement>,
    checked: HashMap<isize, Checked>,
    /// Windows in which no page was found: their title, how often, and when last.
    empty: HashMap<isize, (String, u32, Instant)>,
    /// How long the browser needed for the last search.
    last_search: Duration,
}

/// Windows without a page are searched again after this.
const EMPTY_AGAIN: Duration = Duration::from_secs(3);
/// So many tries are as quick as possible. After that a busy browser gets as much time to itself as it needed.
const QUICK_TRIES: u32 = 3;

/// A look at all tabs of a window: their names, and how many of them had a certain address.
struct Checked {
    names: Vec<String>,
    found: usize,
    /// The look before found the same. Just after the start Firefox only knows a few of the addresses.
    settled: bool,
    when: Instant,
}

impl Checked {
    fn after(before: Option<&Checked>, names: Vec<String>, found: usize) -> Checked {
        let settled = before.is_some_and(|b| b.names == names && b.found == found);
        Checked { names, found, settled, when: Instant::now() }
    }

    /// With these names there is no need to look again.
    fn is_enough(&self, names: &[String]) -> bool {
        self.settled && self.names == names && self.when.elapsed() < CHECK_ANYWAY
    }
}

/// Tabs whose names stay the same are still checked this often. A page can change without changing its name.
const CHECK_ANYWAY: Duration = Duration::from_secs(60);

/// How long to wait before trying again, and how often.
const AGAIN_AFTER: Duration = Duration::from_millis(25);
const TRIES: u32 = 24;

impl Work {
    /// The page of a window. The one from last time is simply asked again, as long as it is still the one you see.
    fn page(&mut self, window: isize) -> Option<Shown> {
        let title = window_title(window);
        if let Some(page) = self.pages.get(&window) {
            let same = unsafe { page.CurrentIsOffscreen() }.is_ok_and(|hidden| !hidden.as_bool());
            if let Some((shown, _)) = read_shown(page, true).filter(|(shown, _)| same && !shown.name.is_empty() && fits(shown, &title)) {
                return Some(shown);
            }
        }
        self.pages.remove(&window);
        if self.empty.get(&window).is_some_and(|(before, times, when)| *before == title && *times >= 3 && when.elapsed() < EMPTY_AGAIN) {
            return None; // a small window without any page
        }
        let began = Instant::now();
        let found = find_page(self.tools.as_ref()?, window);
        self.last_search = began.elapsed();
        let Some((shown, page)) = found else {
            let times = self.empty.get(&window).filter(|(before, ..)| *before == title).map_or(0, |e| e.1);
            self.empty.insert(window, (title, times + 1, Instant::now()));
            return None;
        };
        self.empty.remove(&window);
        if shown.visible {
            self.pages.insert(window, page);
        }
        Some(shown)
    }

    /// All tabs of a window, but only if there is something new about them.
    fn new_tabs(&mut self, window: isize) -> Vec<(IUIAutomationElement, String, String)> {
        let Some(tools) = &self.tools else { return Vec::new() };
        let names = || unsafe {
            let strip = match self.strips.get(&window) {
                Some(strip) => strip.clone(),
                None => {
                    let list = tools.CreatePropertyCondition(UIA_AutomationIdPropertyId, &VARIANT::from("tabbrowser-tabs")).ok()?;
                    tools.ElementFromHandle(HWND(window as _)).ok()?.FindFirst(TreeScope_Descendants, &list).ok()?
                }
            };
            let tab = tools.CreatePropertyConditionEx(UIA_ClassNamePropertyId, &VARIANT::from("tabbrowser-tab"), PropertyConditionFlags_MatchSubstring).ok()?;
            let tabs = strip.FindAll(TreeScope_Descendants, &tab).ok()?;
            let names: Vec<String> = (0..tabs.Length().ok()?).filter_map(|i| Some(tabs.GetElement(i).ok()?.CurrentName().ok()?.to_string())).collect();
            Some((strip, names))
        };
        match names().filter(|(_, names)| !names.is_empty()) {
            Some((strip, names)) => {
                self.strips.insert(window, strip);
                if self.checked.get(&window).is_some_and(|c| c.is_enough(&names)) {
                    return Vec::new();
                }
                let tabs = all_tabs(tools, window).unwrap_or_default();
                let checked = Checked::after(self.checked.get(&window), names, tabs.len());
                self.checked.insert(window, checked);
                tabs
            }
            // Another browser, or the strip has changed: the long way.
            None => {
                self.strips.remove(&window);
                self.checked.remove(&window);
                all_tabs(tools, window).unwrap_or_default()
            }
        }
    }

    /// What a tab in the background shows, if that is known without asking its site.
    fn hidden_page(&mut self, address: &str) -> Option<Page> {
        if let Some(id) = video_id(address) {
            let (orders, name) = (self.orders.clone(), id.to_string());
            let known = self.videos.get(id, move || {
                std::thread::spawn(move || {
                    let video = fetch(&name);
                    orders.send(Order::Video(name, video))
                });
            });
            return known.flatten().map(Page::Video);
        }
        match place(address) {
            Place::Site(host) => Some(Page::Site(host.to_string(), None)),
            _ => None,
        }
    }

    /// None if the answer has to wait.
    fn look(&mut self, question: Question, tried: u32) -> Option<Answer> {
        crate::journal::trace(|| format!("  begins to read window {:x}", question.window));
        let began = Instant::now();
        let page = self.page(question.window);
        crate::journal::trace(|| format!("  page of {:x} took {} ms", question.window, began.elapsed().as_millis()));
        let whole = window_title(question.window);
        let title = mood::page_title(&whole);
        let certain = page.as_ref().is_some_and(|p| fits(p, &whole));
        // A new tab is called differently in the title for as long as it is open.
        let tries = if page.as_ref().is_some_and(|p| p.address.starts_with("about:")) { 4 } else { TRIES };
        if page.is_some() && !certain && tried < tries {
            crate::journal::trace(|| format!("  window {:x} is changing: page {:?} in {title:?}", question.window, page.as_ref().map(|p| &p.name)));
            self.again.push((Order::Look(question), tried + 1));
            return None;
        }
        crate::journal::trace(|| format!("  read window {:x}: {:?} seen {} | title {}", question.window, page.as_ref().map(|p| p.address.chars().take(40).collect::<String>()), page.as_ref().is_some_and(|p| p.visible), question.title));
        let page = page.or_else(|| {
            let address = self.tools.as_ref().and_then(|t| address(t, question.window))?;
            Some(Shown { name: String::new(), address, visible: true })
        });
        let Shown { address, visible, .. } = page.unwrap_or(Shown { name: String::new(), address: String::new(), visible: true });
        // You may have gone to another page meanwhile. Then only an address from the page itself is worth something.
        if title != question.title && !certain {
            return None;
        }
        let page = match (place(&address), video_id(&address)) {
            (Place::Local, _) => Page::Local,
            (_, Some(id)) => {
                let (orders, name) = (self.orders.clone(), id.to_string());
                let known = self.videos.get(id, move || {
                    std::thread::spawn(move || {
                        let video = fetch(&name);
                        orders.send(Order::Video(name, video))
                    });
                });
                match known {
                    Some(video) => video.map_or(Page::Unknown, Page::Video),
                    None => {
                        self.waiting.push(question);
                        return None;
                    }
                }
            }
            (Place::Site(host), None) => {
                let decided = mood::known_site(host).is_some() || crate::sites::is_decided(host);
                let mut about_it = self.sites.found.get(host).and_then(|s| s.as_ref()).and_then(|s| s.0.clone());
                if question.ask_site && !decided && about_it.is_none() {
                    let (orders, name) = (self.orders.clone(), host.to_string());
                    let known = self.sites.get(host, move || {
                        std::thread::spawn(move || {
                            let site = about(&name);
                            orders.send(Order::Site(name, site))
                        });
                    });
                    match known {
                        Some(found) => about_it = found,
                        None => {
                            self.waiting.push(question);
                            return None;
                        }
                    }
                }
                Page::Site(host.to_string(), about_it)
            }
            (Place::Nowhere, None) => Page::Unknown,
        };
        Some(Answer { window: question.window, title, page, address, visible, certain })
    }
}

impl Scout {
    /// `wake` is called after every reply.
    pub fn start(wake: impl Fn() + Send + 'static) -> Scout {
        let (orders, todo) = channel::<Order>();
        let (reply, replies) = channel();
        let own = orders.clone();
        std::thread::spawn(move || {
            let tools: Option<IUIAutomation> = unsafe {
                let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
                CoCreateInstance(&CUIAutomation, None, CLSCTX_ALL).ok()
            };
            let mut work = Work { tools, orders: own, videos: Known { found: HashMap::new() }, sites: Known { found: HashMap::new() }, waiting: Vec::new(), again: Vec::new(), hidden: VecDeque::new(), pages: HashMap::new(), strips: HashMap::new(), checked: HashMap::new(), empty: HashMap::new(), last_search: Duration::ZERO };
            loop {
                let mut todo_now: Vec<(Order, u32)> = std::mem::take(&mut work.again);
                let first = if !work.hidden.is_empty() { todo.try_recv().map_err(|e| if e == TryRecvError::Empty { RecvTimeoutError::Timeout } else { RecvTimeoutError::Disconnected }) } else if todo_now.is_empty() { todo.recv().map_err(|_| RecvTimeoutError::Disconnected) } else { todo.recv_timeout(if todo_now.iter().all(|(_, tried)| *tried > QUICK_TRIES) { AGAIN_AFTER.max(work.last_search.min(Duration::from_millis(250))) } else { AGAIN_AFTER }) };
                match first {
                    Ok(order) => todo_now.push((order, 0)),
                    Err(RecvTimeoutError::Timeout) => {}
                    Err(RecvTimeoutError::Disconnected) => return,
                }
                todo_now.extend(todo.try_iter().map(|order| (order, 0)));
                let mut looks: Vec<(Question, u32)> = Vec::new();
                let mut closes: Vec<(isize, String, u32)> = Vec::new();
                for (order, tried) in todo_now {
                    match order {
                        // Only the newest question about a window matters. It goes on counting, or it could go on forever.
                        Order::Look(question) => {
                            let before = looks.iter().position(|(q, _)| q.window == question.window).map(|i| looks.remove(i));
                            let tried = before.filter(|(q, _)| q.title == question.title).map_or(tried, |(_, t)| t.max(tried));
                            looks.push((question, tried));
                        }
                        // One at a time for each window. The newest address counts, and the tries go on.
                        Order::Close { window, address } => {
                            let before = closes.iter().position(|c| c.0 == window).map(|i| closes.remove(i));
                            let tried = before.filter(|c| is_same_spot(&c.1, &address)).map_or(tried, |c| c.2.max(tried));
                            closes.push((window, address, tried));
                        }
                        Order::Sweep(window) => {
                            let began = Instant::now();
                            let tabs = work.new_tabs(window);
                            crate::journal::trace(|| format!("  swept window {window:x}: {} tabs in {} ms", tabs.len(), began.elapsed().as_millis()));
                            // A video that is still unknown is looked up now and judged in the next round.
                            let mut unknown = false;
                            let known: Vec<_> = tabs.into_iter().filter_map(|(_, name, address)| {
                                let page = work.hidden_page(&address);
                                unknown |= page.is_none() && video_id(&address).is_some();
                                Some((name, address, page?))
                            }).collect();
                            if unknown {
                                work.checked.remove(&window);
                            }
                            if !known.is_empty() {
                                let _ = reply.send(Reply::Tabs(window, known));
                                wake();
                            }
                        }
                        Order::CloseHidden { window, name, address } => {
                            work.checked.remove(&window); // to see whether it is gone
                            work.hidden.push_back((window, name, address));
                        }
                        Order::Video(id, video) => {
                            work.videos.found.insert(id, Some((video.map(Arc::new), Instant::now())));
                            looks.extend(work.waiting.drain(..).map(|q| (q, 0)));
                        }
                        Order::Site(host, site) => {
                            work.sites.found.insert(host, Some((site, Instant::now())));
                            looks.extend(work.waiting.drain(..).map(|q| (q, 0)));
                        }
                    }
                }
                for (window, address, tried) in closes {
                    let done = work.tools.clone().map_or(Closing::NotYet, |t| close_shown_tab(&t, window, &address, || work.page(window)));
                    crate::journal::trace(|| format!("  closing in window {window:x}: {done:?}, try {tried}"));
                    if done == Closing::NotYet && tried < TRIES {
                        work.again.push((Order::Close { window, address }, tried + 1));
                    } else if done == Closing::NotYet {
                        let _ = reply.send(Reply::NotClosed(window));
                        wake();
                    }
                }
                for (question, tried) in looks {
                    if let Some(answer) = work.look(question, tried) {
                        if reply.send(Reply::Page(answer)).is_err() {
                            return;
                        }
                        wake();
                    }
                }
                if let Some((window, name, address)) = work.hidden.pop_front() {
                    let done = work.tools.as_ref().map_or(Closing::NotYet, |t| close_hidden_tab(t, window, &name, &address));
                    crate::journal::trace(|| format!("  hidden tab in window {window:x}: {done:?}"));
                    if done == Closing::NotYet {
                        work.checked.remove(&window); // it is still there, so look again in the next round
                    }
                    if done != Closing::Gone {
                        let _ = reply.send(Reply::Hidden(window, name, done == Closing::Done));
                        wake();
                    }
                }
                work.waiting.sort_by_key(|q| q.window);
                work.waiting.dedup_by_key(|q| q.window);
            }
        });
        Scout { orders, replies }
    }

    pub fn ask(&self, question: Question) {
        let _ = self.orders.send(Order::Look(question));
    }

    /// Asks for all tabs of a window.
    pub fn sweep(&self, window: isize) {
        let _ = self.orders.send(Order::Sweep(window));
    }

    pub fn close_hidden(&self, window: isize, name: String, address: String) {
        let _ = self.orders.send(Order::CloseHidden { window, name, address });
    }

    /// Closes the tab with this address, if it is still the one you see.
    pub fn close(&self, window: isize, address: &str) {
        let _ = self.orders.send(Order::Close { window, address: address.to_string() });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn answer(page: Page, certain: bool) -> Answer {
        Answer { window: 1, title: "Startseite / X".into(), page, address: String::new(), visible: true, certain }
    }

    #[test]
    fn trusts_a_look_at_the_tabs_only_when_it_is_settled() {
        let names = || vec!["Mail".to_string(), "Instagram".to_string()];
        let first = Checked::after(None, names(), 0);
        assert!(!first.is_enough(&names()), "Firefox was still waking up");
        let second = Checked::after(Some(&first), names(), 2);
        assert!(!second.is_enough(&names()), "more addresses than before");
        let third = Checked::after(Some(&second), names(), 2);
        assert!(third.is_enough(&names()) && !third.is_enough(&names()[..1]));
    }

    #[test]
    fn stops_when_the_video_has_arrived() {
        let page = r#"<script>var a = {};var b = 1;</script><script>var ytInitialPlayerResponse = {"videoDetails":{"title":"A"},"microformat":{}};var meta = 1;</script>rest"#.as_bytes();
        let end = page.windows(6).rposition(|w| w == b"};var ").unwrap() + 6;
        // It arrives in small pieces.
        let mut looked = 0;
        let arrived = (0..=page.len()).find(|&n| has_video(&page[..n], &mut looked)).unwrap();
        assert_eq!(arrived, end);
        assert_eq!(read_page(std::str::from_utf8(&page[..arrived]).unwrap()).unwrap().title, "A");
        assert!(!has_video(b"", &mut 0) && !has_video(b"no video here};var ", &mut 0));
    }

    #[test]
    fn hidden_tabs_are_only_matched_without_doubt() {
        let run = |tabs: &[&str], pages: &[(&str, &str)]| match_tabs(&tabs.iter().map(|t| t.to_string()).collect::<Vec<_>>(), &pages.iter().map(|(n, a)| (n.to_string(), a.to_string())).collect::<Vec<_>>());
        let (x, insta, local) = ("https://x.com/home", "https://www.instagram.com/", "http://localhost:8123/Instagram.html");
        assert_eq!(run(&["Mail", "(3) Startseite / X"], &[("Mail", "http://localhost/m"), ("(4) Startseite / X", x)]), [Some("http://localhost/m".into()), Some(x.to_string())]);
        // Two real ones may both go.
        assert_eq!(run(&["Instagram", "Instagram"], &[("Instagram", insta), ("Instagram", "https://www.instagram.com/reels/")]), [Some(insta.to_string()), Some(insta.to_string())]);
        // A project of the same name, loaded or not, protects both.
        assert_eq!(run(&["Instagram", "Instagram"], &[("Instagram", insta), ("Instagram", local)]), [None, None]);
        assert_eq!(run(&["Instagram", "Instagram"], &[("Instagram", insta)]), [None, None]);
        // An advertisement inside a page can have a page of its own.
        assert_eq!(run(&["News"], &[("News", "https://news.example.com"), ("Instagram", insta)]), [Some("https://news.example.com".into())]);
        assert_eq!(run(&["News"], &[("Instagram", insta)]), [None]);
        assert_eq!(run(&["", "New"], &[("", x)]), [None, None]);
    }

    #[test]
    fn page_and_window_must_belong_together() {
        let page = |name: &str, address: &str| Shown { name: name.into(), address: address.into(), visible: true };
        // The window already says X, but the page is still the one before, and the other way round.
        assert!(!fits(&page("Mail", "http://localhost:8123/Mail.html"), "Startseite / X — Originalprofil — Mozilla Firefox"));
        assert!(!fits(&page("Startseite / X", "https://x.com/home"), "Mail — Originalprofil — Mozilla Firefox"));
        for title in ["Startseite / X — Originalprofil — Mozilla Firefox", "(2) Startseite / X – Mozilla Firefox", "Startseite / X — Mozilla Firefox"] {
            assert!(fits(&page("(4) Startseite / X", "https://x.com/home"), title), "{title}");
        }
        // Still loading
        assert!(fits(&page("", "https://x.com/home"), "Originalprofil — Mozilla Firefox") && fits(&page("x.com/home", "https://x.com/home"), "Originalprofil — Mozilla Firefox"));
    }

    #[test]
    fn closes_only_the_same_spot() {
        for (a, b) in [("https://x.com/", "https://x.com/home"), ("https://www.instagram.com", "https://instagram.com/reels/abc/"), ("https://www.youtube.com/watch?v=aircAruvnKk", "https://youtu.be/aircAruvnKk?t=4")] {
            assert!(is_same_spot(a, b), "{a} {b}");
        }
        for (a, b) in [("https://x.com", "https://github.com"), ("http://localhost:1/a", "http://localhost:1/a"), ("https://www.youtube.com/watch?v=aircAruvnKk", "https://www.youtube.com/watch?v=dQw4w9WgXcQ"), ("https://www.youtube.com/", "https://www.youtube.com/watch?v=dQw4w9WgXcQ"), ("about:newtab", "about:newtab"), ("", ""), ("https://x.com", "https://x.com.evil.org")] {
            assert!(!is_same_spot(a, b), "{a} {b}");
        }
    }

    #[test]
    fn nothing_is_looked_up_twice() {
        let mut known: Known<u32> = Known { found: HashMap::new() };
        let mut asked = 0;
        assert!(known.get("a", || asked += 1).is_none() && known.get("a", || asked += 1).is_none());
        known.found.insert("a".into(), Some((Some(7), Instant::now())));
        assert_eq!(known.get("a", || asked += 1), Some(Some(7)));
        // A failure is an answer as well, for a while.
        known.found.insert("a".into(), Some((None, Instant::now())));
        assert_eq!((known.get("a", || asked += 1), asked), (Some(None), 1));
    }

    /// Reads every 250 ms. The first answers may be about the tab before.
    fn hear_all(pages: &[Page]) -> Vec<(Seen, u64)> {
        let (mut out, mut now): (Vec<(Seen, u64)>, _) = (Vec::new(), 10_000);
        for page in pages {
            let copy = out.last().map(|(s, _)| Seen { answer: answer(s.answer.page.clone(), false), ..*s });
            out.push((Seen::hear(copy, answer(page.clone(), false), now), now));
            now += 250;
        }
        out
    }

    #[test]
    fn the_address_of_the_tab_before_is_not_believed() {
        let site = |name: &str| Page::Site(name.into(), None);
        // From localhost to X: the first answer is still localhost.
        let heard = hear_all(&[Page::Local, site("x.com"), site("x.com")]);
        assert_eq!(heard.iter().map(|(s, now)| s.is_certain(*now)).collect::<Vec<_>>(), [false, false, true]);
        assert!(heard.iter().all(|(s, now)| !s.is_fresh(now + 260)), "a new page is read again at once");
        // From X to something harmless: X must never become certain.
        assert!(!hear_all(&[site("x.com"), Page::Local, Page::Local]).iter().any(|(s, now)| s.is_certain(*now) && matches!(s.answer.page, Page::Site(..))));
        // What the page says about itself is certain at once.
        assert!(Seen::hear(None, answer(site("x.com"), true), 5).is_certain(5));
        // Later it is read less often, and an old answer is not enough to close anything.
        let (last, now) = hear_all(&vec![site("x.com"); 12]).pop().unwrap();
        assert!(last.is_fresh(now + 1_900) && !last.is_fresh(now + 2_100) && !last.is_certain(now + 800));
        // Another title or window starts from the beginning.
        let (last, now) = hear_all(&vec![site("x.com"); 5]).pop().unwrap();
        let other = Seen::hear(Some(last), Answer { title: "Mail".into(), ..answer(site("x.com"), false) }, now + 10);
        assert!(!other.is_certain(now + 10) && other.is_about(1, "Mail") && !other.is_about(2, "Mail"));
    }

    /// How long reading takes in the browser windows that are open now. Prints no names or addresses.
    #[test]
    #[ignore = "a measurement, not a check"]
    fn reading_speed() {
        use windows_sys::Win32::UI::WindowsAndMessaging::{FindWindowExW, IsIconic, IsWindowVisible};
        unsafe {
            let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
            let tools: IUIAutomation = CoCreateInstance(&CUIAutomation, None, CLSCTX_ALL).unwrap();
            let mut window = null_mut();
            loop {
                window = FindWindowExW(null_mut(), window, w!("MozillaWindowClass"), null());
                if window.is_null() {
                    break;
                }
                if IsWindowVisible(window) == 0 {
                    continue;
                }
                let time = |f: &dyn Fn() -> bool| { let mut all: Vec<(f32, bool)> = (0..7).map(|_| { let t = Instant::now(); let ok = f(); (t.elapsed().as_secs_f32() * 1000.0, ok) }).collect(); all.sort_by(|a, b| a.0.total_cmp(&b.0)); format!("{:.0} ms, worst {:.0}, found {}", all[3].0, all[6].0, all.iter().all(|a| a.1)) };
                let id = window as isize;
                println!("minimised {}: page {} | address bar {}", IsIconic(window) != 0, time(&|| shown_page(&tools, id).is_some()), time(&|| address(&tools, id).is_some()));
                let same = shown_page(&tools, id).zip(address(&tools, id)).map(|(p, a)| (matches!(place(&p.address), Place::Site(_)), place(&p.address) == place(&a), p.visible));
                println!("   a website, both say the same, visible: {same:?}");
            }
        }
    }

    #[test]
    fn finds_the_video_in_an_address() {
        for good in ["www.youtube.com/watch?v=aircAruvnKk", "https://www.youtube.com/watch?list=PL1&v=aircAruvnKk&t=5s", "https://youtu.be/aircAruvnKk?si=x", "m.youtube.com/shorts/aircAruvnKk", "https://www.youtube.com/live/aircAruvnKk?feature=share"] {
            assert_eq!(video_id(good), Some("aircAruvnKk"), "{good}");
        }
        for bad in ["https://www.youtube.com/", "youtube.com/results?search_query=x", "https://evil.com/watch?v=aircAruvnKk", "https://www.youtube.com/watch?v=short", "https://www.youtube.com/watch?v=aircAruv%2Fk", "youtube.com", ""] {
            assert_eq!(video_id(bad), None, "{bad}");
        }
    }

    #[test]
    fn reads_a_page() {
        let page = r##"<script>var ytInitialPlayerResponse = {"videoDetails":{"title":"Linux \"basics\"","author":"Ann","keywords":["linux","bash"],"shortDescription":"Learn.\n#linux #cli #"},"microformat":{"playerMicroformatRenderer":{"category":"Education"}}};var x = {};</script>"##;
        let v = read_page(page).unwrap();
        assert_eq!((v.title.as_str(), v.channel.as_str(), v.category.as_str(), v.tags.len()), ("Linux \"basics\"", "Ann", "Education", 2));
        assert_eq!(v.hashtags(), ["#linux", "#cli"]);
        assert!(read_page("<html>nothing</html>").is_none());
        assert!(read_page("ytInitialPlayerResponse = {\"videoDetails\":").is_none());
        assert!(read_page("ytInitialPlayerResponse = {}").is_none());
    }

    #[test]
    fn judges_with_whatever_it_knows() {
        let lessons = Lessons::default();
        let video = |title: &str, category: &str| may_stay(&Page::Video(Arc::new(Video { title: title.into(), category: category.into(), channel: "C".into(), ..Video::default() })), "", &lessons);
        assert!(video("Linux networking tutorial for beginners", "Education"));
        assert!(video("Лекція: алгоритми та структури даних", "People & Blogs"));
        assert!(!video("Funny cats compilation, try not to laugh", "Entertainment"));
        assert!(!video("Official Music Video", "Music"));
        // Only the title
        assert!(may_stay(&Page::Unknown, "Python tutorial: functions", &lessons));
        assert!(!may_stay(&Page::Unknown, "Minecraft funny moments compilation", &lessons));
        assert!(may_stay(&Page::Unknown, "", &lessons), "knowing nothing is no reason to close");
        for local in ["localhost:3000/x", "http://localhost", "127.0.0.1:8080", "https://192.168.0.1/admin", "10.10.11.5", "nas.local", "shop.test/cart", "app.localhost:5173", "[::1]:3000", "http://[::1]/", "file:///C:/x.html", "about:config", "kali:8000", "user:pw@localhost:80"] {
            assert_eq!(place(local), Place::Local, "{local}");
        }
        assert_eq!(place("https://www.netflix.com/browse?x"), Place::Site("netflix.com"));
        assert_eq!(place("uni-x.de"), Place::Site("uni-x.de"));
        assert_eq!(place("discord.com:443/app"), Place::Site("discord.com"));
        // A local name inside a real address changes nothing.
        assert_eq!(place("https://instagram.com/localhost:3000"), Place::Site("instagram.com"));
        assert_eq!(place("https://localhost.evil.com/"), Place::Site("localhost.evil.com"));
        assert!(["python tutorial", "", "insta", "http://"].iter().all(|a| place(a) == Place::Nowhere));
    }

    #[test]
    fn reads_how_a_site_describes_itself() {
        let page = "<html><head><TITLE data-x=1>Epoch &amp; AI</TITLE><meta name='description' content='Research on \"trends\" in AI'><meta property=\"og:description\" content=\"Статті про ШІ\"><meta charset=utf-8><meta name=\"description\"></head>";
        assert_eq!(describe(page), "Epoch & AI Research on \"trends\" in AI Статті про ШІ");
        for broken in ["", "<title>", "<title>x", "<meta description\" content=", "<meta name=\"description\" content=\"no end>", "<meta"] {
            describe(broken); // must not panic
        }
        assert!(is_fun(0.9, Some(0.9)) && !is_fun(0.75, Some(0.93)) && !is_fun(0.99, Some(0.2)) && !is_fun(0.5, Some(1.0)) && !is_fun(1.0, None));
    }

    /// Her judgement on the sites in SITES, one per line as {"host", "titles"}. Prints everything that is not plain work.
    #[test]
    #[ignore = "needs a list of sites"]
    fn judges_a_list_of_sites() {
        use crate::sites::{is_institution, is_known_shop, is_serious};
        let text = std::fs::read_to_string(std::env::var("SITES").expect("SITES")).unwrap();
        let rows: Vec<Value> = text.lines().map(|l| serde_json::from_str(l).unwrap()).collect();
        let lessons = Lessons::default();
        let judge = |v: &Value| {
            let (host, title) = (v["host"].as_str().unwrap(), v["titles"][0].as_str().unwrap_or(""));
            if place(host) == Place::Local { return "local".to_string() }
            if is_serious(host, title) { return "SERIOUS".to_string() }
            if let Some(a) = mood::known_site(host) { return format!("{a:?}") }
            if is_institution(host) { return "institution".to_string() }
            if is_known_shop(host) { return "shop".to_string() }
            let g = lessons.read(title);
            let about = if g.learn < 0.6 { about(host) } else { None };
            let words = about.as_ref().map(|a| lessons.read(&a.words).fun);
            if is_fun(g.fun, words) { format!("CLOSE {:.2} {:.2?}", g.fun, words) }
            else if about.is_some_and(|a| is_a_shop(&a, &lessons)) { "shop".into() }
            else if g.fun >= 0.6 { format!("work, doubtful {:.2} {:.2?}", g.fun, words) }
            else { "work".into() }
        };
        let results: Vec<(String, String)> = rows.chunks(16).flat_map(|part| std::thread::scope(|s| {
            let jobs: Vec<_> = part.iter().map(|v| s.spawn(|| (judge(v), v["host"].as_str().unwrap().to_string()))).collect();
            jobs.into_iter().map(|j| j.join().unwrap()).collect::<Vec<_>>()
        })).collect();
        let mut groups: std::collections::BTreeMap<&str, Vec<String>> = Default::default();
        for (verdict, host) in &results {
            let key = verdict.split(' ').next().unwrap();
            groups.entry(if verdict.contains("doubtful") { "work, doubtful" } else { key }).or_default().push(if key == "CLOSE" || verdict.contains("doubtful") { format!("{host} ({})", &verdict[verdict.find(|c: char| c.is_ascii_digit()).unwrap_or(0)..]) } else { host.clone() });
        }
        groups.iter().for_each(|(k, v)| println!("== {k} {}: {}", v.len(), v.join(", ")));
    }

    #[test]
    #[ignore = "asks about 40 sites"]
    fn recognises_real_shops() {
        let shops = "amazon.de rozetka.com.ua ebay.de zalando.de otto.de mediamarkt.de prom.ua aliexpress.com ikea.com thomann.de comfy.ua etsy.com olx.ua kleinanzeigen.de alternate.de notebooksbilliger.de foxtrot.com.ua saturn.de decathlon.de aboutyou.de";
        let others = "github.com stackoverflow.com wikipedia.org docs.python.org hackthebox.com tryhackme.com portswigger.net tagesschau.de tu-berlin.de coursera.org udemy.com deepl.com kali.org owasp.org arxiv.org medium.com notion.so overleaf.com bbc.com cloudflare.com";
        let lessons = Lessons::default();
        let results: Vec<_> = std::thread::scope(|s| {
            let jobs: Vec<_> = shops.split(' ').map(|h| (true, h)).chain(others.split(' ').map(|h| (false, h))).map(|(shop, h)| s.spawn(move || (shop, h, about(h)))).collect();
            jobs.into_iter().map(|j| j.join().unwrap()).collect()
        });
        for (shop, host, a) in results {
            let seen = a.as_ref().map(|a| is_a_shop(a, &lessons));
            if seen != Some(shop) {
                println!("{} {host}: {:?} learn {:.2} | {}", if shop { "SHOP" } else { "other" }, seen, a.as_ref().map_or(0.0, |a| lessons.read(&a.words).learn), a.map_or(String::new(), |a| a.words.chars().take(110).collect()));
            }
        }
    }

    /// The whole judgement on real sites: they are asked how they describe themselves.
    #[test]
    #[ignore = "asks about 60 sites"]
    fn judges_real_sites() {
        let fun = "netflix.com|Home - Netflix;tiktok.com|For You | TikTok;twitch.tv|Just Chatting - Twitch;9gag.com|9GAG - Go Fun The World;reddit.com|r/memes - Reddit;pinterest.com|Pinterest;facebook.com|Facebook;disneyplus.com|Disney+ Stream movies;crunchyroll.com|Watch anime online - Crunchyroll;poki.com|Free Online Games on Poki;crazygames.com|Free games online;roblox.com|Roblox;store.steampowered.com|Welcome to Steam;spotify.com|Spotify – Web Player;vk.com|Новости;pikabu.ru|Горячее – Пикабу;megogo.net|Фільми онлайн;sweet.tv|Дивитися кіно онлайн;tinder.com|Tinder Match Chat Date;tmz.com|Celebrity gossip - TMZ;webtoons.com|WEBTOON read comics;kick.com|Watch live streams - Kick;joyn.de|Serien streamen - Joyn;fandom.com|Characters - anime Wiki - Fandom;soundcloud.com|SoundCloud Hear the world's sounds";
        let lessons = Lessons::default();
        let check = |host: &str, title: &str| {
            let t = lessons.read(title).fun;
            let a = if t >= DOUBT { about(host).map(|a| (lessons.read(&a.words).fun, a.words)) } else { None };
            (is_fun(t, a.as_ref().map(|a| a.0)), t, a)
        };
        let text = std::fs::read_to_string("tools/brain/data/pages.jsonl").unwrap();
        let mut jobs: Vec<(bool, String, String)> = fun.split(';').filter_map(|f| f.split_once('|')).map(|(h, t)| (true, h.to_string(), t.to_string())).collect();
        for v in text.lines().map(|l| serde_json::from_str::<Value>(l).unwrap()).filter(|v| v["topic"] == "hacker news") {
            let (title, host) = v["title"].as_str().unwrap().rsplit_once(" | ").unwrap();
            if lessons.read(title).fun >= DOUBT && matches!(place(host), Place::Site(_)) {
                jobs.push((false, host.to_string(), title.to_string()));
            }
        }
        let results: Vec<_> = std::thread::scope(|s| {
            let running: Vec<_> = jobs.iter().map(|(fun, host, title)| s.spawn(move || (*fun, host, title, check(host, title)))).collect();
            running.into_iter().map(|j| j.join().unwrap()).collect()
        });
        let mut table = [[0; 2]; 2];
        for (fun, host, title, (closed, t, a)) in results {
            table[fun as usize][closed as usize] += 1;
            if closed != fun {
                println!("{} {host} | {title} | title {t:.2} site {}", if fun { "MISSED" } else { "WRONG" }, a.map_or("?".into(), |a| format!("{:.2} {}", a.0, a.1.chars().take(110).collect::<String>())));
            }
        }
        println!("harmless but doubtful [kept, closed] {:?}, entertainment [missed, closed] {:?}", table[0], table[1]);
    }

    #[test]
    #[ignore = "asks YouTube"]
    fn asks_youtube() {
        for (id, category) in [("aircAruvnKk", "Education"), ("dQw4w9WgXcQ", "Music")] {
            let start = std::time::Instant::now();
            let v = fetch(id).expect("a page");
            println!("{} | {} | {} | {} tags | {:?} | {:.0?}", v.title, v.channel, v.category, v.tags.len(), v.guess(&Lessons::default()), start.elapsed());
            assert_eq!(v.category, category);
        }
        assert!(fetch("AAAAAAAAAAA").is_none(), "a video that does not exist");
    }

    /// The whole chain on real videos from topics the model was not measured on before.
    /// brain.bin has seen these titles once it is trained on everything, so train without them to be fair.
    #[test]
    #[ignore = "asks YouTube about 60 videos"]
    fn judges_real_videos() {
        let text = std::fs::read_to_string("tools/brain/data/videos.jsonl").unwrap();
        let rows: Vec<Value> = text.lines().map(|l| serde_json::from_str(l).unwrap()).filter(|v: &Value| v["test"] == true && v["id"].is_string()).collect();
        let picked: Vec<_> = rows.iter().step_by((rows.len() / 60).max(1)).cloned().collect();
        let results: Vec<_> = std::thread::scope(|s| {
            let jobs: Vec<_> = picked.chunks(picked.len().div_ceil(4)).map(|part| s.spawn(move || part.iter().map(|r| (r.clone(), fetch(r["id"].as_str().unwrap()))).collect::<Vec<_>>())).collect();
            jobs.into_iter().flat_map(|j| j.join().unwrap()).collect()
        });
        let (mut table, mut missing) = ([[0; 2]; 3], 0);
        for (row, video) in results {
            let Some(v) = video else { missing += 1; continue };
            let g = v.guess(&Lessons::default());
            let label = ["learn", "plain", "fun"].iter().position(|l| row["label"] == *l).unwrap();
            let kept = g.learn >= KEEP;
            table[label][kept as usize] += 1;
            if kept != (label == 0) {
                println!("{} but {} {:.2}/{:.2}/{:.2} | {} | {} | {}", ["learn", "plain", "fun"][label], if kept { "KEPT" } else { "closed" }, g.learn, g.plain, g.fun, v.category, v.title, v.channel);
            }
        }
        println!("closed/kept: learn {:?}, plain {:?}, fun {:?}, no page {missing}", table[0], table[1], table[2]);
    }
}
