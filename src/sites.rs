//! What is certain about a site from its address alone.

use crate::settings::Group;

/// Whether a host is this site or a part of it.
fn is(host: &str, site: &str) -> bool {
    host == site || host.strip_suffix(site).is_some_and(|rest| rest.ends_with('.'))
}

/// Universities, schools, authorities and the like. She never closes them, whatever their titles say.
pub fn is_institution(host: &str) -> bool {
    let part = |p: &str| host.split('.').any(|label| label == p);
    ["edu", "gov", "ac", "mil"].into_iter().any(part)
        || ["uni-", "hochschule", "moodle", "ecampus", "classroom."].iter().any(|w| host.contains(w))
        || ["rub.de", "kpi.ua", "bund.de", "europa.eu", "wikipedia.org", "archive.org", "prometheus.org.ua", "gradescope.eu", "gradescope.com", "turnitin.com"].iter().any(|s| is(host, s))
}

/// Exams and live lectures. Nothing may cover the screen there, so she disappears as in a call.
pub fn is_serious(host: &str, title: &str) -> bool {
    let title = title.to_lowercase();
    let label = |w: &str| host.split('.').any(|l| l.trim_end_matches(|c: char| c.is_ascii_digit()) == w);
    // Whole words only: example.com is no exam.
    let word = |w: &str| host.split(['.', '-']).any(|part| part == w);
    ["exam", "exams", "klausur", "klausuren", "proctor", "assessment"].into_iter().any(word)
        || label("bbb")
        || ["meet.google.com", "teams.microsoft.com", "teams.live.com", "webex.com", "meet.jit.si"].iter().any(|s| is(host, s))
        || is(host, "zoom.us") && (title.contains("meeting") || title.contains("webinar"))
        || ["online exam", "online-klausur", "e-klausur", "quiz attempt", "attempt quiz", "testversuch", "спроба тесту", "онлайн-іспит", "bigbluebutton"].iter().any(|w| title.contains(w))
}

/// Entertainment that needs no closer look, and which row of the settings it belongs to. What you allowed yourself still
/// counts more.
pub fn known_fun(host: &str) -> Option<Group> {
    let any = |sites: &[&str]| sites.iter().any(|s| is(host, s));
    if any(&["twitch.tv", "netflix.com", "tiktok.com", "disneyplus.com", "primevideo.com", "crunchyroll.com", "roblox.com", "9gag.com", "kick.com", "hulu.com", "hbomax.com", "megogo.net", "sweet.tv", "joyn.de", "webtoons.com"]) {
        return Some(Group::Shows);
    }
    any(&["reddit.com", "redd.it", "pinterest.com", "pinterest.de", "pinterest.co.uk", "pinterest.at", "pinterest.ch", "pinterest.fr", "pin.it", "pikabu.ru"]).then_some(Group::Other)
}

/// Music goes on in the background while you work, so it is a matter of its own.
pub fn is_music(host: &str) -> bool {
    ["soundcloud.com", "spotify.com", "music.youtube.com", "music.apple.com", "music.amazon.com", "music.amazon.de", "deezer.com", "tidal.com", "bandcamp.com", "mixcloud.com", "last.fm"].iter().any(|s| is(host, s))
}

/// The same for programs, by their name without the ending. Its name is also the title if it is a Store app.
pub fn is_music_player(exe: &str) -> bool {
    ["spotify", "soundcloud", "deezer", "tidal", "applemusic", "apple music", "itunes", "amazon music", "youtube music", "foobar2000", "winamp", "aimp", "musicbee"].contains(&exe)
}

/// Store apps are all shown by one program, so only the title says what they are.
pub fn is_fun_app(title: &str) -> bool {
    let name = title.rsplit(" - ").next().unwrap_or_default().trim().to_lowercase();
    ["netflix", "disney+", "tiktok", "prime video", "prime video for windows", "xbox", "solitaire & casual games", "microsoft solitaire collection", "candy crush saga", "minecraft"].contains(&name.as_str())
}

/// It is clear what this is without asking the site.
pub fn is_decided(host: &str) -> bool {
    is_institution(host) || is_known_shop(host) || known_fun(host).is_some() || is_music(host)
}

/// Shops that do not answer programs, so they cannot be asked what they are.
pub fn is_known_shop(host: &str) -> bool {
    let shops = ["amazon", "rozetka", "zalando", "etsy", "aboutyou", "decathlon", "comfy", "foxtrot", "temu", "shein", "ebay", "otto", "ikea", "aliexpress", "notebooksbilliger", "mediamarkt", "saturn", "cropp", "dm", "netto-online"];
    // The name of the shop is the label before the ending: amazon.de, rozetka.com.ua
    let labels: Vec<&str> = host.split('.').collect();
    let hard = labels.iter().rposition(|l| !["com", "co", "net", "org"].contains(l) && l.len() > 1 && Some(l) != labels.last().as_ref().map(|l| *l));
    // aws.amazon.com and the like are tools, not the shop
    !host.starts_with("aws.") && !host.contains("developer") && !host.contains("docs.") && hard.is_some_and(|i| shops.contains(&labels[i]))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn knows_what_must_not_be_touched() {
        for host in ["moodle.ruhr-uni-bochum.de", "cloud.fsr.rub.de", "do.ipo.kpi.ua", "my.diia.gov.ua", "id.bund.de", "mit.edu", "cam.ac.uk", "classroom.google.com", "gradescope.eu", "uk.wikipedia.org"] {
            assert!(is_institution(host), "{host}");
        }
        for host in ["education-games.com", "twitch.tv", "grub.de", "community.com", "universe.com", "netflix.com"] {
            assert!(!is_institution(host), "{host}");
        }
    }

    #[test]
    fn disappears_in_exams_and_live_lectures() {
        for (host, title) in [("online-exam.ruhr-uni-bochum.de", "Test"), ("bbb02.kpi.ua", "Лекція"), ("bbb.kpi.ua", ""), ("us05web.zoom.us", "Zoom Meeting"), ("meet.google.com", "Meet"), ("moodle.uni.de", "Testversuch 1 (Seite 2 von 5)")] {
            assert!(is_serious(host, title), "{host}");
        }
        for (host, title) in [("moodle.ruhr-uni-bochum.de", "Kurs: Kryptographie"), ("zoom.us", "Pricing"), ("example.com", "Exam tips"), ("youtube.com", "How to pass")] {
            assert!(!is_serious(host, title), "{host}");
        }
    }

    #[test]
    fn knows_entertainment() {
        assert!(["twitch.tv", "m.twitch.tv", "vm.tiktok.com", "netflix.com", "old.reddit.com", "de.pinterest.com"].into_iter().all(|h| known_fun(h).is_some()));
        assert!(!["nottwitch.tv", "netflix.com.example.org", "github.com", "notreddit.com", ""].into_iter().any(|h| known_fun(h).is_some()));
    }

    #[test]
    fn knows_store_apps_by_their_name() {
        assert!(["Netflix", "Solitaire & Casual Games", "Some film - Netflix"].into_iter().all(is_fun_app));
        assert!(!["", "Calculator", "Netflix notes - Sticky Notes", "SoundCloud", "Mail - Inbox"].into_iter().any(is_fun_app));
    }

    #[test]
    fn knows_shops_but_not_their_tools() {
        for host in ["amazon.de", "smile.amazon.co.uk", "rozetka.com.ua", "bt.rozetka.com.ua", "zalando.de", "cropp.com", "dm.de"] {
            assert!(is_known_shop(host), "{host}");
        }
        for host in ["aws.amazon.com", "docs.aws.amazon.com", "developer.ebay.com", "github.com", "saturn-project.org", "x.com", "de", ""] {
            assert!(!is_known_shop(host), "{host}");
        }
    }
}
