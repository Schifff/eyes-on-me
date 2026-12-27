//! Finds out what a YouTube video is about: reads its address from the browser, then its category,
//! tags and description from YouTube. All of it is slow, so it happens on a thread of its own.

use crate::{brain::{Guess, Lessons}, mood};
use serde_json::Value;
use std::{ptr::{null, null_mut}, sync::mpsc::{channel, Receiver, Sender}};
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
pub fn about(host: &str) -> Option<String> {
    let page = download(host, "/", 1 << 20)?;
    let words = describe(&page);
    // Sites that check for robots first say nothing about themselves.
    if words.starts_with("Just a moment") || words.starts_with("Access denied") || words.starts_with("Attention Required") {
        return None;
    }
    (words.chars().filter(|c| c.is_alphabetic()).count() >= 8).then_some(words)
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
    /// The title sounds like entertainment, so the site itself should be asked as well.
    pub doubtful: bool,
}

/// What she found out about a page.
pub enum Page {
    Video(Box<Video>),
    /// Any other page, with the name of its site, and how the site describes itself if that was asked.
    Site(String, Option<String>),
    /// Offline, in full screen, or no address: only the title is known.
    Unknown,
}

pub struct Answer {
    pub title: String,
    pub page: Page,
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

/// Pages whose title is this likely to be entertainment are looked at more closely.
pub const DOUBT: f32 = 0.6;

/// The name of the site in an address.
pub fn host(address: &str) -> Option<&str> {
    let rest = address.trim_start_matches("https://").trim_start_matches("http://");
    let host = rest.split(['/', '?', '#', ':']).next()?.trim_start_matches("www.");
    // Not for addresses inside a network, like 192.168.0.1 or printer.local
    let ending = host.rsplit('.').next()?;
    let public = host.contains('.') && !host.contains(' ') && ending.len() >= 2 && ending.chars().all(char::is_alphabetic) && !["local", "lan", "internal", "home"].contains(&ending);
    public.then_some(host)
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
            while let Ok(mut question) = questions.recv() {
                // Only the newest page matters.
                while let Ok(newer) = questions.try_recv() {
                    question = newer;
                }
                let address = tools.as_ref().and_then(|t| address(t, question.window));
                // You may have gone to another page meanwhile. Then this address belongs to that one.
                if mood::page_title(&window_title(question.window)) != mood::page_title(&question.title) {
                    continue;
                }
                let page = match address.as_deref() {
                    None => Page::Unknown,
                    Some(a) => match (video_id(a), host(a)) {
                        (Some(id), _) => fetch(id).map_or(Page::Unknown, |v| Page::Video(Box::new(v))),
                        (None, Some(host)) => Page::Site(host.to_string(), if question.doubtful { about(host) } else { None }),
                        (None, None) => Page::Unknown,
                    },
                };
                if reply.send(Answer { title: question.title, page }).is_err() {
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
        let video = |title: &str, category: &str| may_stay(&Page::Video(Box::new(Video { title: title.into(), category: category.into(), channel: "C".into(), ..Video::default() })), "", &lessons);
        assert!(video("Linux networking tutorial for beginners", "Education"));
        assert!(video("Лекція: алгоритми та структури даних", "People & Blogs"));
        assert!(!video("Funny cats compilation, try not to laugh", "Entertainment"));
        assert!(!video("Official Music Video", "Music"));
        // Only the title
        assert!(may_stay(&Page::Unknown, "Python tutorial: functions", &lessons));
        assert!(!may_stay(&Page::Unknown, "Minecraft funny moments compilation", &lessons));
        assert!(may_stay(&Page::Unknown, "", &lessons), "knowing nothing is no reason to close");
        assert_eq!((host("https://www.netflix.com/browse?x"), host("uni-x.de"), host("about:config"), host("python tutorial"), host("192.168.0.1/admin"), host("nas.local"), host("")), (Some("netflix.com"), Some("uni-x.de"), None, None, None, None, None));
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

    /// The whole judgement on real sites: they are asked how they describe themselves.
    #[test]
    #[ignore = "asks about 60 sites"]
    fn judges_real_sites() {
        let fun = "netflix.com|Home - Netflix;tiktok.com|For You | TikTok;twitch.tv|Just Chatting - Twitch;9gag.com|9GAG - Go Fun The World;reddit.com|r/memes - Reddit;pinterest.com|Pinterest;facebook.com|Facebook;disneyplus.com|Disney+ Stream movies;crunchyroll.com|Watch anime online - Crunchyroll;poki.com|Free Online Games on Poki;crazygames.com|Free games online;roblox.com|Roblox;store.steampowered.com|Welcome to Steam;spotify.com|Spotify – Web Player;vk.com|Новости;pikabu.ru|Горячее – Пикабу;megogo.net|Фільми онлайн;sweet.tv|Дивитися кіно онлайн;tinder.com|Tinder Match Chat Date;tmz.com|Celebrity gossip - TMZ;webtoons.com|WEBTOON read comics;kick.com|Watch live streams - Kick;joyn.de|Serien streamen - Joyn;fandom.com|Characters - anime Wiki - Fandom;soundcloud.com|SoundCloud Hear the world's sounds";
        let lessons = Lessons::default();
        let check = |host: &str, title: &str| {
            let t = lessons.read(title).fun;
            let a = if t >= DOUBT { about(host).map(|a| (lessons.read(&a).fun, a)) } else { None };
            (is_fun(t, a.as_ref().map(|a| a.0)), t, a)
        };
        let text = std::fs::read_to_string("tools/brain/data/pages.jsonl").unwrap();
        let mut jobs: Vec<(bool, String, String)> = fun.split(';').filter_map(|f| f.split_once('|')).map(|(h, t)| (true, h.to_string(), t.to_string())).collect();
        for v in text.lines().map(|l| serde_json::from_str::<Value>(l).unwrap()).filter(|v| v["topic"] == "hacker news") {
            let (title, host) = v["title"].as_str().unwrap().rsplit_once(" | ").unwrap();
            if lessons.read(title).fun >= DOUBT && super::host(host).is_some() {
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
