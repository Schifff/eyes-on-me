//! One test for every site and every program that matters: at every hour, and in every way an address can be written.
//! The checkup lists them by name, so it is easy to see what she knows.

use crate::{judge_hidden, mood, rules::Rules, brain::Lessons, sites, video::{self, Page, Place}};

#[derive(Clone, Copy, PartialEq)]
enum Ban {
    /// In all working hours
    Work,
    /// Only until 18:00
    Chess,
    Never,
}

impl Ban {
    fn at(self, hour: u16) -> bool {
        match self {
            Ban::Work => (8..20).contains(&hour),
            Ban::Chess => (8..18).contains(&hour),
            Ban::Never => false,
        }
    }
}

/// What she does with a tab in the background, only from its address.
fn goes(address: &str, hour: u16) -> bool {
    let Place::Site(host) = video::place(address) else { return false };
    let page = Page::Site(host.to_string(), None);
    mood::forbidden(judge_hidden(&page, "Home", &Rules::default(), &Lessons::default()), hour)
}

fn try_site(host: &str, ban: Ban) {
    let addresses = [
        format!("https://{host}"), format!("https://{host}/"), format!("https://www.{host}/some/page?id=1#top"), format!("http://{host}/a/b"), format!("https://{host}:443/"), format!("https://{host}./"), format!("https://www.{host}./home"),
    ];
    for hour in 0..24 {
        for address in &addresses {
            assert_eq!(goes(address, hour), ban.at(hour), "{address} at {hour}:00");
        }
        // Somebody else's site with a similar name, and this name inside of another address
        for other in [format!("https://{host}.example.org/"), format!("https://my-own-{host}/"), format!("https://example.org/{host}"), format!("https://example.org/?to=https://{host}/"), format!("http://localhost:3000/{host}"), format!("file:///C:/{host}/index.html")] {
            assert!(!goes(&other, hour), "{other} at {hour}:00 is not {host}");
        }
    }
}

fn try_program(exe: &str, ban: Ban) {
    for hour in 0..24 {
        for name in [exe.to_string(), exe.to_lowercase(), exe.to_uppercase()] {
            assert_eq!(mood::must_close(&name, hour), ban.at(hour), "{name} at {hour}:00");
        }
    }
}

macro_rules! sites { ($($name:ident $host:literal $ban:ident,)*) => { mod site { use super::*; $(#[test] fn $name() { try_site($host, Ban::$ban); })* } } }
macro_rules! programs { ($($name:ident $exe:literal $ban:ident,)*) => { mod program { use super::*; $(#[test] fn $name() { try_program($exe, Ban::$ban); })* } } }

sites! {
    x "x.com" Work,
    twitter "twitter.com" Work,
    instagram "instagram.com" Work,
    discord "discord.com" Work,
    twitch "twitch.tv" Work,
    netflix "netflix.com" Work,
    tiktok "tiktok.com" Work,
    disney "disneyplus.com" Work,
    prime_video "primevideo.com" Work,
    crunchyroll "crunchyroll.com" Work,
    roblox "roblox.com" Work,
    nine_gag "9gag.com" Work,
    kick "kick.com" Work,
    hulu "hulu.com" Work,
    hbo "hbomax.com" Work,
    megogo "megogo.net" Work,
    sweet_tv "sweet.tv" Work,
    joyn "joyn.de" Work,
    webtoons "webtoons.com" Work,
    soundcloud "soundcloud.com" Never,
    spotify_site "open.spotify.com" Never,
    youtube_music "music.youtube.com" Never,
    apple_music "music.apple.com" Never,
    deezer "deezer.com" Never,
    bandcamp "bandcamp.com" Never,
    reddit "reddit.com" Work,
    pinterest "pinterest.com" Work,
    pinterest_german "pinterest.de" Work,
    pikabu "pikabu.ru" Work,
    linkedin "linkedin.com" Never,
    chess_com "chess.com" Chess,
    lichess "lichess.org" Chess,
    chess_puzzle "chesspuzzle.net" Chess,
    listudy "listudy.org" Chess,
    chess24 "chess24.com" Chess,
    chesstempo "chesstempo.com" Chess,
    youtube_start_page "youtube.com" Never,
    wikipedia "en.wikipedia.org" Never,
    wikipedia_ukrainian "uk.wikipedia.org" Never,
    ruhr_uni "ruhr-uni-bochum.de" Never,
    moodle_rub "moodle.ruhr-uni-bochum.de" Never,
    rub "rub.de" Never,
    kpi "kpi.ua" Never,
    kpi_moodle "do.ipo.kpi.ua" Never,
    classroom "classroom.google.com" Never,
    gradescope "gradescope.com" Never,
    mit "mit.edu" Never,
    cambridge "cam.ac.uk" Never,
    archive "archive.org" Never,
    github "github.com" Never,
    gitlab "gitlab.com" Never,
    stackoverflow "stackoverflow.com" Never,
    rust_docs "doc.rust-lang.org" Never,
    python_docs "docs.python.org" Never,
    arxiv "arxiv.org" Never,
    hackthebox "hackthebox.com" Never,
    tryhackme "tryhackme.com" Never,
    portswigger "portswigger.net" Never,
    cve "cve.org" Never,
    owasp "owasp.org" Never,
    google "google.com" Never,
    google_docs "docs.google.com" Never,
    google_mail "mail.google.com" Never,
    google_drive "drive.google.com" Never,
    google_meet "meet.google.com" Never,
    zoom "zoom.us" Never,
    teams "teams.microsoft.com" Never,
    overleaf "overleaf.com" Never,
    notion "notion.so" Never,
    deepl "deepl.com" Never,
    claude "claude.ai" Never,
    duckduckgo "duckduckgo.com" Never,
    amazon "amazon.de" Never,
    amazon_cloud "aws.amazon.com" Never,
    rozetka "rozetka.com.ua" Never,
    bank "sparkasse.de" Never,
    state "bund.de" Never,
    diia "diia.gov.ua" Never,
    railway "bahn.de" Never,
    weather "dwd.de" Never,
}

programs! {
    discord "Discord.exe" Work,
    discord_ptb "DiscordPTB.exe" Work,
    discord_canary "DiscordCanary.exe" Work,
    lucas_chess "LucasR.exe" Chess,
    spotify "Spotify.exe" Never,
    soundcloud "SoundCloud.exe" Never,
    itunes "iTunes.exe" Never,
    vlc "vlc.exe" Never,
    obs "obs64.exe" Never,
    stream_deck "StreamDeck.exe" Never,
    firefox "firefox.exe" Never,
    edge "msedge.exe" Never,
    chrome "chrome.exe" Never,
    vs_code "Code.exe" Never,
    pycharm "pycharm64.exe" Never,
    terminal "WindowsTerminal.exe" Never,
    office "soffice.bin" Never,
    telegram "Telegram.exe" Never,
    whatsapp "WhatsApp.exe" Never,
    virtualbox "VirtualBoxVM.exe" Never,
    explorer "explorer.exe" Never,
    claude "claude.exe" Never,
    zoom "Zoom.exe" Never,
    teams "ms-teams.exe" Never,
    wireshark "Wireshark.exe" Never,
    burp "BurpSuiteCommunity.exe" Never,
    she_herself "eyes-on-me.exe" Never,
    nothing "" Never,
}

/// Titles as Firefox shows them, in the languages that are used here, with and without a profile and a counter
#[test]
fn window_titles_in_every_dress() {
    use mood::Activity::*;
    let pages = [
        ("Home / X", Social), ("Startseite / X", Social), ("Instagram", Social), ("Discord | #general", Social), ("Chess.com", Later(18)), ("lichess.org", Later(18)),
        ("Lecture 1 - YouTube", YouTube), ("YouTube", YouTube), ("Лекція 3: Криптографія - YouTube", YouTube),
        ("Why Instagram is bad for you", Work), ("Discord webhooks explained", Work), ("Kurs: Kryptographie", Work), ("Домашнє завдання", Work), ("Mail", Work), ("X-Ray physics", Work), ("How chess engines work", Work),
    ];
    for (page, expected) in pages {
        for counter in ["", "(1) ", "(27) "] {
            for profile in ["", " — Originalprofil", " — main"] {
                for browser in [" — Mozilla Firefox", " – Mozilla Firefox", " — Mozilla Firefox Privater Modus"] {
                    let title = format!("{counter}{page}{profile}{browser}");
                    assert_eq!(mood::classify("firefox.exe", &title), expected, "{title}");
                }
            }
        }
    }
}

/// What you allowed or forbade yourself counts more than what she thinks.
#[test]
fn your_word_counts() {
    let judge = |host: &str, rules: &Rules| mood::forbidden(judge_hidden(&Page::Site(host.into(), None), "Home", rules, &Lessons::default()), 12);
    let none = Rules::default();
    let yours = Rules::read("+site:twitch.tv\tlectures\n-site:example.org\tfun\n+site:x.com\tno\n");
    assert!(judge("twitch.tv", &none) && !judge("twitch.tv", &yours));
    assert!(!judge("example.org", &none) && judge("example.org", &yours));
    assert!(judge("x.com", &yours), "what is banned for good stays banned");
}

/// An exam or a live lecture must never be covered, whatever the address looks like around it.
#[test]
fn exams_in_many_forms() {
    for host in ["exam.uni.de", "exams.kpi.ua", "online-exam.rub.de", "klausur.hs-bochum.de", "klausuren.uni-bochum.de", "proctor.example.com", "assessment.example.org", "bbb.rub.de", "bbb12.kpi.ua", "meet.google.com", "teams.microsoft.com", "teams.live.com", "company.webex.com", "meet.jit.si"] {
        assert!(sites::is_serious(host, ""), "{host}");
    }
    for title in ["Online Exam 2", "E-Klausur Kryptographie", "Testversuch 1 (Seite 2 von 5)", "Quiz attempt", "Онлайн-іспит", "Спроба тесту 1", "BigBlueButton - Lecture"] {
        assert!(sites::is_serious("moodle.example.de", title), "{title}");
    }
    for host in ["example.com", "x.com", "instagram.com", "netflix.com", "examples.org", "hexam.net", "bbbank.de", ""] {
        assert!(!sites::is_serious(host, "Home"), "{host}");
    }
}

/// Every way to write the address of a video leads to the same video.
#[test]
fn videos_in_every_dress() {
    for address in ["https://www.youtube.com/watch?v=dQw4w9WgXcQ", "https://youtube.com/watch?v=dQw4w9WgXcQ&t=10s", "https://m.youtube.com/watch?v=dQw4w9WgXcQ", "https://youtu.be/dQw4w9WgXcQ", "https://youtu.be/dQw4w9WgXcQ?t=4", "http://www.youtube.com/watch?v=dQw4w9WgXcQ", "https://www.youtube.com./watch?v=dQw4w9WgXcQ"] {
        assert_eq!(video::video_id(address), Some("dQw4w9WgXcQ"), "{address}");
    }
    for address in ["https://www.youtube.com/", "https://www.youtube.com/feed/subscriptions", "https://example.org/watch?v=dQw4w9WgXcQ", "", "https://"] {
        assert_eq!(video::video_id(address), None, "{address}");
    }
}

/// Nonsense must never close anything, and never crash her.
#[test]
fn nonsense_does_no_harm() {
    let long = "x".repeat(5_000);
    let odd = ["", " ", "://", "https://", "https:///", "http://?", "https://#", "x", "https://..", "https://.com", "\u{0}", "🦀", "https://🦀.com/x.com", "about:blank", "about:config", "chrome://settings", "javascript:alert(1)", "data:text/html,x.com", "https://user:x.com@example.org/", long.as_str()];
    for text in odd {
        for hour in [0, 8, 12, 19, 23, 24, 99] {
            assert!(!goes(text, hour), "{text:.40}");
            assert!(!mood::must_close(text, hour), "{text:.40}");
            mood::forbidden(mood::classify("firefox.exe", text), hour);
        }
        let _ = (mood::page_title(text), mood::video_title(text), mood::classify_web_app(text), video::is_same_spot(text, text));
    }
}

/// Music may play while you work, wherever it comes from, unless you ban it.
#[test]
fn music_is_your_choice() {
    use crate::settings::{self, Group, Item, Settings};
    let song = Page::Video(std::sync::Arc::new(video::Video { title: "Official Music Video".into(), category: "Music".into(), ..Default::default() }));
    let joke = Page::Video(std::sync::Arc::new(video::Video { title: "Funny cats compilation".into(), category: "Comedy".into(), ..Default::default() }));
    let judge = |page: &Page| mood::forbidden(judge_hidden(page, "", &Rules::default(), &Lessons::default()), 12);
    assert!(!judge(&song) && judge(&joke));
    // Whoever had her before music was a matter of its own gets the same.
    assert_eq!(Settings::read("other = banned").group(Group::Music, mood::Activity::Fun), mood::Activity::Unknown);
    let strict = Settings::default().change(Item::Wish(Group::Music as usize), true).change(Item::Wish(Group::Music as usize), true);
    assert_eq!(strict.wish(Group::Music as usize), Some(settings::Wish::Banned));
    assert_eq!(strict.group(Group::Music, mood::Activity::Fun), mood::Activity::Fun);
}
