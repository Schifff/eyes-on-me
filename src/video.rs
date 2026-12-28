//! Finds out what a YouTube video is about: reads its address from the browser, then its category,
//! tags and description from YouTube. All of it is slow, so it happens on a thread of its own.

use crate::{brain::{Guess, Lessons}, mood};
use serde_json::Value;
use std::{collections::HashMap, ptr::{null, null_mut}, sync::{mpsc::{channel, Receiver, Sender}, Arc}, time::{Duration, Instant}};
use windows::Win32::{
    Foundation::HWND,
    System::{Com::{CoCreateInstance, CoInitializeEx, CLSCTX_ALL, COINIT_MULTITHREADED}, Variant::VARIANT},
    UI::Accessibility::{CUIAutomation, IUIAutomation, IUIAutomationValuePattern, TreeScope_Descendants, UIA_AutomationIdPropertyId, UIA_ClassNamePropertyId, UIA_ValuePatternId},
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
    let id = match host.trim_start_matches("www.").trim_start_matches("m.") {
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
    read_page(&download("www.youtube.com", &format!("/watch?v={id}"), MAX_PAGE)?)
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
    let page = download(host, "/", 1 << 20)?;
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
fn download(host: &str, path: &str, limit: usize) -> Option<String> {
    let wide = |s: &str| s.encode_utf16().chain([0]).collect::<Vec<u16>>();
    unsafe {
        let session = Handle(WinHttpOpen(w!("Mozilla/5.0"), WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY, null(), null(), 0));
        if session.0.is_null() {
            return None;
        }
        WinHttpSetTimeouts(session.0, 4_000, 4_000, 4_000, 6_000);
        let unpack = WINHTTP_DECOMPRESSION_FLAG_GZIP | WINHTTP_DECOMPRESSION_FLAG_DEFLATE;
        WinHttpSetOption(session.0, WINHTTP_OPTION_DECOMPRESSION, &unpack as *const _ as _, 4);
        let server = Handle(WinHttpConnect(session.0, wide(host).as_ptr(), INTERNET_DEFAULT_HTTPS_PORT, 0));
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
            if got == 0 || page.len() > limit {
                return Some(String::from_utf8_lossy(&page).into_owned());
            }
            page.extend_from_slice(&part[..got as usize]);
        }
    }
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
const CLEARLY_FUN: f32 = 0.6;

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

/// What the page in front was found to be. Firefox shows the title of a new tab a moment before its address, so
/// the first answer may still be about the tab before. It is only certain once it was the same twice.
pub struct Seen {
    pub window: isize,
    pub title: String,
    pub page: Page,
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
        let same = before.filter(|b| b.window == answer.window && b.title == answer.title);
        let first = same.as_ref().map_or(now, |b| b.first);
        let since = same.filter(|b| b.page.is_same_place(&answer.page)).map_or(now, |b| b.since);
        Seen { window: answer.window, title: answer.title, page: answer.page, first, since, when: now }
    }

    pub fn is_about(&self, window: isize, title: &str) -> bool {
        self.window == window && self.title == title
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
        now - self.when < JUST_NOW_MS && self.when - self.since >= CONFIRMED_MS
    }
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
        Some(about) => title >= DOUBT && about >= 0.7 && title + about >= 1.6,
        None => title >= 0.93,
    }
}

/// Places that sell courses have a basket too, but you learn there.
pub fn is_a_shop(about: &About, lessons: &Lessons) -> bool {
    about.shop && lessons.read(&about.words).learn < 0.5
}

/// Pages whose title is this likely to be entertainment are looked at more closely.
pub const DOUBT: f32 = 0.6;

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

/// Works through questions one by one, in the background.
pub struct Scout {
    ask: Sender<Question>,
    pub answers: Receiver<Answer>,
}

impl Scout {
    pub fn start() -> Scout {
        let (ask, questions) = channel::<Question>();
        let (reply, answers) = channel();
        std::thread::spawn(move || {
            let tools: Option<IUIAutomation> = unsafe {
                let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
                CoCreateInstance(&CUIAutomation, None, CLSCTX_ALL).ok()
            };
            // What was found out before, so that nobody is asked twice. Failures are tried again after a minute.
            let mut videos: HashMap<String, (Option<Arc<Video>>, Instant)> = HashMap::new();
            let mut sites: HashMap<String, (Option<About>, Instant)> = HashMap::new();
            const AGAIN: Duration = Duration::from_secs(60);
            while let Ok(mut question) = questions.recv() {
                // Only the newest page matters.
                while let Ok(newer) = questions.try_recv() {
                    question = newer;
                }
                let address = tools.as_ref().and_then(|t| address(t, question.window)).unwrap_or_default();
                // You may have gone to another page meanwhile. Then this address belongs to that one.
                if mood::page_title(&window_title(question.window)) != mood::page_title(&question.title) {
                    continue;
                }
                let page = match (place(&address), video_id(&address)) {
                    (Place::Local, _) => Page::Local,
                    (_, Some(id)) => {
                        if videos.get(id).is_none_or(|(v, when)| v.is_none() && when.elapsed() > AGAIN) {
                            videos.insert(id.to_string(), (fetch(id).map(Arc::new), Instant::now()));
                        }
                        videos[id].0.clone().map_or(Page::Unknown, Page::Video)
                    }
                    (Place::Site(host), None) => {
                        if question.ask_site && mood::known_site(host).is_none() && sites.get(host).is_none_or(|(a, when)| a.is_none() && when.elapsed() > AGAIN) {
                            sites.insert(host.to_string(), (about(host), Instant::now()));
                        }
                        Page::Site(host.to_string(), sites.get(host).and_then(|s| s.0.clone()))
                    }
                    (Place::Nowhere, None) => Page::Unknown,
                };
                if reply.send(Answer { window: question.window, title: question.title, page }).is_err() {
                    return;
                }
            }
        });
        Scout { ask, answers }
    }

    pub fn ask(&self, question: Question) {
        let _ = self.ask.send(question);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Reads every 250 ms. The first answers may be about the tab before.
    fn hear_all(pages: &[Page]) -> Vec<(Seen, u64)> {
        let (mut out, mut now): (Vec<(Seen, u64)>, _) = (Vec::new(), 10_000);
        for page in pages {
            let copy = out.last().map(|(s, _)| Seen { window: s.window, title: s.title.clone(), page: s.page.clone(), ..*s });
            out.push((Seen::hear(copy, Answer { window: 1, title: "(4) Startseite / X".into(), page: page.clone() }, now), now));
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
        assert!(!hear_all(&[site("x.com"), Page::Local, Page::Local]).iter().any(|(s, now)| s.is_certain(*now) && matches!(s.page, Page::Site(..))));
        // Later it is read less often, and an old answer is not enough to close anything.
        let (last, now) = hear_all(&vec![site("x.com"); 12]).pop().unwrap();
        assert!(last.is_fresh(now + 1_900) && !last.is_fresh(now + 2_100) && !last.is_certain(now + 800));
        // Another title or window starts from the beginning.
        let (last, now) = hear_all(&vec![site("x.com"); 5]).pop().unwrap();
        let other = Seen::hear(Some(last), Answer { window: 1, title: "Mail".into(), page: site("x.com") }, now + 10);
        assert!(!other.is_certain(now + 10) && other.is_about(1, "Mail") && !other.is_about(2, "Mail"));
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
        assert!(is_fun(0.75, Some(0.9)) && !is_fun(0.7, Some(0.75)) && !is_fun(0.99, Some(0.2)) && !is_fun(0.5, Some(1.0)) && !is_fun(0.9, None) && is_fun(0.95, None));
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
