//! What you are doing, and how she feels about it. No Windows calls here, so it is easy to test.


use crate::settings::{self, Call, Group, When};

/// Trust is measured in seconds of work: 30 minutes makes her proud.
const PROUD: i32 = 30 * 60;
const MAX_TRUST: i32 = 60 * 60;
const MIN_TRUST: i32 = -30 * 60;
/// One second on a forbidden thing costs this many seconds of work.
const PENALTY: i32 = 10;
/// Every time she has to close something costs this many.
const CAUGHT: i32 = 60;
/// A focus session is 25 minutes of real work.
/// Seconds of work until she is proud of you
pub fn session() -> u32 {
    settings::get().session as u32 * 60
}
const IDLE_SECS: u32 = crate::memory::AWAY_SECS;

/// Switch this on to bring back coins: earning them, and the shop in her menu. Nothing else has to change.
/// The tests always use them, so that the switched-off code keeps working.
pub const COINS: bool = cfg!(test);

pub struct Reward {
    pub name: &'static str,
    pub price: u32,
    pub thanks: &'static str,
}

/// Presents for her: cheap, and she is thrilled every time.
pub const GIFTS: [Reward; 3] = [
    Reward { name: "a rose", price: 15, thanks: "A rose? For me? You're so sweet!" },
    Reward { name: "her favourite coffee", price: 30, thanks: "You remembered my favourite! You know me well." },
    Reward { name: "a strawberry cake", price: 60, thanks: "Cake! My hard worker spoils me!" },
];

/// Real rewards for you, to enjoy without guilt.
pub const TREATS: [Reward; 3] = [
    Reward { name: "30 minutes of games after work", price: 100, thanks: "You earned it. Enjoy, no guilt." },
    Reward { name: "your favourite meal", price: 350, thanks: "My breadwinner eats well tonight!" },
    Reward { name: "a whole free evening", price: 900, thanks: "Rest tonight. That's an order. I'm proud." },
];

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Activity {
    Work,
    YouTube,
    Social,
    /// Banned only until this hour
    Later(u16),
    /// Judged to be entertainment, without being on any list.
    Fun,
    Unknown,
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Mood {
    /// Only for a few seconds, after a gift or a finished session.
    Delighted,
    Proud,
    Happy,
    Suspicious,
    Angry,
    Disappointed,
}

/// `exe` is the file name of the active program, `title` its window title.
pub fn classify(exe: &str, title: &str) -> Activity {
    let exe = exe.to_lowercase();
    let exe = exe.strip_suffix(".exe").unwrap_or(&exe);
    match exe {
        _ if is_browser(exe) => classify_page(title),
        _ if let_you_decide(exe).is_some() => let_you_decide(exe).unwrap_or(Activity::Unknown),
        "code" | "claude" | "pycharm" | "pycharm64" | "windowsterminal" | "soffice" | "soffice.bin" | "xournalpp" | "mspaint" | "telegram" | "explorer" => Activity::Work,
        _ if exe.starts_with("whatsapp") || exe.starts_with("virtualbox") => Activity::Work,
        _ => Activity::Unknown,
    }
}

/// Programs for which the settings say what they are. Without the ending .exe.
fn let_you_decide(exe: &str) -> Option<Activity> {
    let s = settings::get();
    if let Some(wish) = s.own_app(&format!("{exe}.exe")) {
        return Some(wish.activity(Activity::Fun));
    }
    if exe.starts_with("discord") {
        return Some(s.group(Group::Discord, Activity::Social));
    }
    if crate::sites::is_music_player(exe) {
        return Some(s.group(Group::Music, Activity::Fun));
    }
    // Lucas Chess
    (exe == "lucasr").then(|| s.group(Group::Chess, Activity::Fun))
}

/// The same for a program with its ending. Then nothing else needs to be asked.
pub fn chosen_app(exe: &str) -> Option<Activity> {
    let exe = exe.to_lowercase();
    if is_browser(&exe) { None } else { let_you_decide(exe.strip_suffix(".exe").unwrap_or(&exe)) }
}

/// Programs that show pages in tabs. Firefox is the one that is used and tested here.
pub fn is_browser(exe: &str) -> bool {
    let exe = exe.to_lowercase();
    ["firefox", "msedge", "chrome", "brave", "opera", "vivaldi"].contains(&exe.strip_suffix(".exe").unwrap_or(&exe))
}

fn classify_page(title: &str) -> Activity {
    page_names(title).iter().find_map(|name| known_page(&name.to_lowercase())).unwrap_or(Activity::Work)
}

/// Whether a window with this title shows a page with this name. The window may add a profile and the browser.
pub fn is_title_of(window: &str, page: &str) -> bool {
    let page = page_title(page);
    page_names(window).iter().any(|name| *name == page)
}

/// What a web app is, by the name of its window: "Page — Name (Company) in Profile — Mozilla Firefox". The name is
/// there from the start, long before the page is.
pub fn classify_web_app(title: &str) -> Activity {
    let names = page_names(title);
    let app = names[0].rsplit(" — ").next().unwrap_or_default();
    let app = app.rsplit_once(" in ").map_or(app, |(name, _)| name);
    let app = app.split(" (").next().unwrap_or_default().trim().to_lowercase();
    known_page(&app).unwrap_or(Activity::Work)
}

/// The title of the page in a window, without the name of the browser and without a counter of unread things.
pub fn page_title(title: &str) -> String {
    page_names(title).swap_remove(0)
}

/// What you decided about a site, by its address. This is certain, unlike the title of a page.
pub fn known_site(host: &str) -> Option<Activity> {
    let s = settings::get();
    if let Some(wish) = s.own_site(host) {
        return Some(wish.activity(Activity::Fun));
    }
    let is = |sites: &[&str]| sites.iter().any(|site| host == *site || host.strip_suffix(site).is_some_and(|rest| rest.ends_with('.')));
    let known = if is(&["instagram.com"]) {
        s.group(Group::Instagram, Activity::Social)
    } else if is(&["discord.com"]) {
        s.group(Group::Discord, Activity::Social)
    } else if is(&["x.com", "twitter.com"]) {
        s.group(Group::X, Activity::Social)
    } else if is(&["chess.com", "lichess.org", "chesspuzzle.net", "listudy.org", "chess24.com", "chesstempo.com"]) {
        s.group(Group::Chess, Activity::Fun)
    } else if crate::sites::is_music(host) {
        s.group(Group::Music, Activity::Fun)
    } else if host == "youtube.com" || host == "m.youtube.com" {
        s.group(Group::YouTube, Activity::YouTube)
    } else if let Some(group) = crate::sites::known_fun(host) {
        // What you told her in her menu counts here too, so an ordinary ban is decided there.
        return Some(s.group(group, Activity::Fun)).filter(|a| *a != Activity::Fun);
    } else {
        return None;
    };
    Some(known)
}

/// What may be written into the diary. Pages in private windows stay private.
pub fn title_for_diary(title: &str) -> &str {
    let private = title.rfind("Mozilla Firefox").is_some_and(|at| title[at..].len() > "Mozilla Firefox".len()) || title.contains("InPrivate");
    if private { "(a private window)" } else { title }
}

/// The page in a browser title. The first name is complete, the others leave out what browsers add after it:
/// the name of a profile or web app, and in Edge the number of other tabs.
fn page_names(title: &str) -> Vec<String> {
    let title = title.replace('\u{200b}', ""); // hidden in "Microsoft Edge"
    // "Page — Mozilla Firefox" in English, "Page – Mozilla Firefox" in German.
    let end = ["Mozilla Firefox", "Microsoft Edge", "Google Chrome", "Brave", "Opera", "Vivaldi"].iter().filter_map(|name| title.rfind(name)).max();
    let cut = |s: &str| without_counter(s.trim_end_matches([' ', '—', '–', '-'])).to_string();
    let page = cut(end.map_or(title.as_str(), |end| &title[..end]));
    let mut names = vec![page.clone()];
    names.extend([" — ", " - "].iter().filter_map(|gap| page.rsplit_once(gap)).map(|p| cut(p.0)));
    let more: Vec<_> = names.iter().filter_map(|n| without_other_tabs(n)).map(cut).collect();
    names.extend(more);
    names
}

/// "Page and 3 more pages" is only "Page".
fn without_other_tabs(name: &str) -> Option<&str> {
    [" and ", " und ", " и еще ", " и ещё ", " та ще ", " і ще "].iter().find_map(|and| {
        let (page, rest) = name.rsplit_once(and)?;
        (rest.starts_with(|c: char| c.is_ascii_digit()) && rest.contains(' ') && rest.len() < 40).then_some(page)
    })
}

/// "(3) Page" is only "Page". The number changes while you read.
fn without_counter(name: &str) -> &str {
    match name.strip_prefix('(').and_then(|p| p.split_once(") ")) {
        Some((n, rest)) if n.chars().all(|c| c.is_ascii_digit() || c == '+') => rest,
        _ => name,
    }
}

/// The name of the video in the title of a YouTube window. None on its other pages.
pub fn video_title(title: &str) -> Option<String> {
    let name = page_names(title).iter().find_map(|p| p.strip_suffix("- YouTube").map(|n| n.trim().to_string()))?;
    (!name.is_empty()).then_some(name)
}

fn known_page(page: &str) -> Option<Activity> {
    let twitter = page == "x" || page.ends_with(" / x") || page.ends_with(" / twitter");
    let instagram = page == "instagram" || page.contains("• instagram");
    let discord = page == "discord" || page.starts_with("discord |") || page.starts_with("• discord |");
    let s = settings::get();
    if twitter {
        Some(s.group(Group::X, Activity::Social))
    } else if instagram {
        Some(s.group(Group::Instagram, Activity::Social))
    } else if discord {
        Some(s.group(Group::Discord, Activity::Social))
    } else if page.contains("chess.com") || page.contains("lichess") {
        Some(s.group(Group::Chess, Activity::Fun))
    } else if page == "youtube" || page.ends_with("- youtube") {
        Some(s.group(Group::YouTube, Activity::YouTube))
    } else {
        None
    }
}

/// On a working day, in working hours. You choose both in the settings.
pub fn is_working_hour(when: impl Into<When>) -> bool {
    settings::get().is_working(when.into())
}

pub fn forbidden(activity: Activity, when: impl Into<When>) -> bool {
    settings::get().forbids(activity, when.into())
}

/// Whether the whole program must be closed. Never true for a browser: there only one tab is the problem.
pub fn must_close(exe: &str, when: impl Into<When>) -> bool {
    // What you have added yourself is closed gently, because it may hold work that is not saved.
    settings::get().own_app(exe).is_none() && forbidden(classify(exe, ""), when)
}

/// The only praise after which she pets you.
pub const RARE_PRAISE: &str = "Now that is my breadwinner. Come here. You've earned it.";

/// Said right after she closed something.
pub const CLOSED: [&str; 4] = [
    "Nice try, handsome. Closed.",
    "Oh no, it's gone. Who could have done that?",
    "Again? You just like it when I'm strict with you.",
    "No. Say, yes darling, and get back to work.",
];
/// Said when you scroll on the YouTube start page for too long.
pub const ENOUGH_FEED: [&str; 1] = ["Enough scrolling. If you need something to look at, look up."];
pub const CANNOT_CLOSE: &str = "I can't close this one. So you will. Be a good boy.";
pub const RULE_LEARNED: &str = "Fine. I allow this one. Don't get used to it.";
pub const THINK_ABOUT_IT: &str = "Leaving me? Give me five minutes of work first. Then you may go.";
pub const NOT_PRIVATE: &str = "Careful. Screen shares can see me on this computer!";
/// The very first time, before you have worked a single second for her
pub const INTRODUCTION: &str = "I'm Vexie. From now on, your eyes belong on me.";
pub const HELLO: &str = "There you are. I was getting bored without you. Let's work.";
/// After a day without much work she asks for little. Shame keeps people away, a small step brings them back.
pub const SMALL_DAY: &str = "Yesterday was hard? Then today I only want five minutes. Come.";
pub const FREE: &str = "Fifteen minutes, all yours. Enjoy them. Then I want you back.";
pub const FREE_SOON: &str = "One more minute. Say goodbye to it.";
pub const FREE_OVER: &str = "Time's up, darling. Eyes on me again.";
pub const PROMISED: &str = "One thing, and you promised it to me. I'll ask about it tonight.";
pub const KEPT: &str = "You kept your promise. Do you know what that does to me?";
pub const NEW_DANCE: &str = "A new dance? Watch closely. And close your mouth, darling.";
pub const BREAK_ESCAPED: &str = "Running away from me? You have 5 minutes. I'll find you.";
/// Upper limit of luck out of 100, praise, and the bonus coins.
const SESSION_PRAISE: [(u32, &str, u32); 3] = [
    (70, "Session done. Good boy. You may look at me now.", 10),
    (95, "Good focus. See how well you do under my rules?", 25),
    (100, RARE_PRAISE, 100),
];

/// Everything that survives a restart.
#[derive(Clone, Default, PartialEq, Debug)]
pub struct Companion {
    trust: i32,
    /// Seconds worked in total.
    pub worked: u32,
    pub coins: u32,
    pub dance: usize,
    /// One bit per bought dance. The first dance is always yours.
    owned: u32,
}

impl Companion {
    /// Call once per second.
    pub fn tick(&mut self, activity: Activity, when: impl Into<When>, idle_secs: u32) -> Mood {
        let when = when.into();
        let working_hours = is_working_hour(when);
        let banned = forbidden(activity, when);
        if idle_secs < IDLE_SECS {
            if banned {
                self.trust -= PENALTY;
            } else if working_hours && matches!(activity, Activity::Work) {
                self.trust += 1;
                self.worked += 1;
                // One coin per minute, but not while you still owe her an apology.
                if self.worked % 60 == 0 && self.trust >= 0 {
                    self.earn(1);
                }
            }
            self.trust = self.trust.clamp(MIN_TRUST, MAX_TRUST);
        }
        if banned {
            Mood::Angry
        } else if working_hours && activity == Activity::YouTube {
            Mood::Suspicious
        } else if self.trust < 0 {
            Mood::Disappointed
        } else if self.trust >= PROUD {
            Mood::Proud
        } else {
            Mood::Happy
        }
    }

    pub fn earn(&mut self, coins: u32) {
        if COINS {
            self.coins += coins;
        }
    }

    /// She had to close something. That costs trust, however quickly it was gone.
    pub fn caught(&mut self) {
        self.trust = (self.trust - CAUGHT).max(MIN_TRUST);
    }

    /// You were not there, so this work does not count. A session that is over stays over, or it would be praised twice.
    pub fn take_back(&mut self, secs: u32) {
        self.worked -= secs.min(self.worked % session());
    }

    /// Call after `tick`. Pays a surprise bonus if this second completed a focus session.
    /// Bonuses are only ever extra: you cannot lose coins or pay for another try.
    pub fn finish_session(&mut self, worked_before: u32, luck: u32) -> Option<&'static str> {
        if self.worked == worked_before || self.worked % session() != 0 || self.trust < 0 {
            return None;
        }
        let &(_, praise, bonus) = SESSION_PRAISE.iter().find(|p| luck % 100 < p.0)?;
        self.earn(bonus);
        Some(praise)
    }

    /// False if you cannot afford it.
    pub fn pay(&mut self, price: u32) -> bool {
        let left = self.coins.checked_sub(price);
        self.coins = left.unwrap_or(self.coins);
        left.is_some()
    }

    pub fn owns(&self, dance: usize) -> bool {
        !COINS || dance == 0 || self.owned & (1 << dance) != 0
    }

    /// Chooses a dance, buying it first if needed. False if you cannot afford it.
    pub fn choose(&mut self, dance: usize, price: u32) -> bool {
        if !self.owns(dance) {
            if !self.pay(price) {
                return false;
            }
            self.owned |= 1 << dance;
        }
        self.dance = dance;
        true
    }

    pub fn rank(&self) -> &'static str {
        match self.worked / 3600 {
            0..=9 => "Trainee",
            10..=49 => "Hard worker",
            50..=199 => "Provider",
            _ => "Breadwinner",
        }
    }

    pub fn save(&self) -> String {
        format!("{} {} {} {} {}", self.trust, self.worked, self.coins, self.dance, self.owned)
    }

    /// None if the text is damaged.
    pub fn load(text: &str, dances: usize) -> Option<Self> {
        let mut parts = text.split_whitespace();
        let mut her = Companion {
            trust: parts.next()?.parse().ok()?,
            worked: parts.next()?.parse().ok()?,
            coins: parts.next()?.parse().ok()?,
            dance: parts.next()?.parse().ok()?,
            owned: parts.next()?.parse().ok()?,
        };
        // A dance that no longer exists is no reason to lose the coins.
        if her.dance >= dances {
            her.dance = 0;
        }
        Some(her)
    }
}

#[cfg(test)]
/// How a line is spoken.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Tone {
    Calm,
    Happy,
    Proud,
    Annoyed,
    Angry,
    Sad,
    Disappointed,
}

/// Lines that speak to a man, and the same for a woman and for anybody. All of them are recorded.
const FOR_HER_AND_ANYBODY: [(&str, &str, &str); 12] = [
    ("Good boy. See how easy it is to do as I say?", "Good girl. See how easy it is to do as I say?", "Good. See how easy it is to do as I say?"),
    ("You're so handsome when you do as you're told.", "You're so pretty when you do as you're told.", "You're so cute when you do as you're told."),
    ("YouTube? It had better be a lecture, handsome.", "YouTube? It had better be a lecture, gorgeous.", "YouTube? It had better be a lecture, darling."),
    ("Nice try, handsome. Closed.", "Nice try, gorgeous. Closed.", "Nice try, darling. Closed."),
    ("Watch something clever. I like my men smart.", "Watch something clever. I like my girls smart.", "Watch something clever. I like my company smart."),
    ("Session done. Good boy. You may look at me now.", "Session done. Good girl. You may look at me now.", "Session done. Well done. You may look at me now."),
    ("I can't close this one. So you will. Be a good boy.", "I can't close this one. So you will. Be a good girl.", "I can't close this one. So you will. Be good for me."),
    ("Perfect. You do everything I say, and you like it. Good boy.", "Perfect. You do everything I say, and you like it. Good girl.", "Perfect. You do everything I say, and you like it. I noticed."),
    ("There he is. Good boy. I knew who's in charge here.", "There she is. Good girl. I knew who's in charge here.", "There you are. Very good. I knew who's in charge here."),
    ("Perfect. Exactly as I told you to. That's my good boy.", "Perfect. Exactly as I told you to. That's my good girl.", "Perfect. Exactly as I told you to. That's my darling."),
    ("Good boy. You did as you were told. Keep it that way.", "Good girl. You did as you were told. Keep it that way.", "Very good. You did as you were told. Keep it that way."),
    ("That's my man.", "That's my girl.", "That's my darling."),
];

/// The line as it fits you.
pub fn for_you(line: &str, call: Call) -> &str {
    let fits = FOR_HER_AND_ANYBODY.iter().find(|l| l.0 == line);
    match (call, fits) {
        (Call::Girl, Some(l)) => l.1,
        (Call::Darling, Some(l)) => l.2,
        _ => line,
    }
}

#[cfg(test)]
fn tone(mood: Mood) -> Tone {
    match mood {
        Mood::Delighted => Tone::Happy,
        Mood::Proud => Tone::Proud,
        Mood::Happy => Tone::Calm,
        Mood::Suspicious => Tone::Annoyed,
        Mood::Angry => Tone::Angry,
        Mood::Disappointed => Tone::Disappointed,
    }
}

#[cfg(test)]
/// Everything she can say, for recording her voice and for checking that nothing is missing.
pub fn all_lines() -> Vec<(&'static str, Tone)> {
    let moods = [Mood::Proud, Mood::Happy, Mood::Suspicious, Mood::Angry, Mood::Disappointed];
    let mut all: Vec<(&str, Tone)> = Vec::new();
    for mood in moods {
        for activity in [Activity::Work, Activity::YouTube, Activity::Social, Activity::Later(18), Activity::Unknown] {
            all.extend(lines(mood, activity).iter().map(|&l| (l, tone(mood))));
        }
    }
    all.extend(CLOSED.map(|l| (l, Tone::Angry)));
    all.extend(TOUCHED.map(|l| (l, Tone::Proud)));
    all.extend(crate::memory::lines().into_iter().map(|(l, annoyed)| (l, if annoyed { Tone::Annoyed } else { Tone::Calm })));
    all.extend(crate::memory::LONGER.map(|l| (l, Tone::Proud)));
    all.extend(SESSION_PRAISE.map(|p| (p.1, Tone::Happy)));
    // The shop is not recorded while it is closed.
    if COINS && !cfg!(test) {
        all.extend(GIFTS.iter().map(|g| (g.thanks, Tone::Happy)));
        all.extend(TREATS.iter().map(|t| (t.thanks, Tone::Proud)));
    }
    all.extend([
        (CANNOT_CLOSE, Tone::Annoyed),
        (RULE_LEARNED, Tone::Calm),
        (INTRODUCTION, Tone::Proud),
        (HELLO, Tone::Calm),
        (SMALL_DAY, Tone::Calm),
        (FREE, Tone::Happy),
        (FREE_SOON, Tone::Calm),
        (FREE_OVER, Tone::Calm),
        (PROMISED, Tone::Proud),
        (KEPT, Tone::Proud),
        (THINK_ABOUT_IT, Tone::Disappointed),
        (NOT_PRIVATE, Tone::Calm),
        (NEW_DANCE, Tone::Happy),
        (BREAK_ESCAPED, Tone::Sad),
    ]);
    let ends = [0, 1].into_iter().map(|turn| crate::exercise::verdict(0, turn)).collect::<Vec<_>>();
    all.extend(crate::exercise::lines().into_iter().map(|(l, annoyed)| (l, if annoyed { Tone::Annoyed } else if ends.contains(&l) { Tone::Proud } else { Tone::Calm })));
    use crate::{night, sprint};
    all.extend(night::LINES.map(|l| (l, Tone::Calm)));
    all.extend([(sprint::START, Tone::Angry), (sprint::HALFWAY, Tone::Proud), (sprint::FINISHED, Tone::Proud), (sprint::FIVE_START, Tone::Calm), (sprint::FIVE_DONE, Tone::Proud)]);
    all.extend(crate::day::lines());
    all.extend(ENOUGH_FEED.map(|l| (l, Tone::Annoyed)));
    let others: Vec<_> = all.iter().filter_map(|(line, tone)| FOR_HER_AND_ANYBODY.iter().find(|l| l.0 == *line).map(|l| [(l.1, *tone), (l.2, *tone)])).flatten().collect();
    all.extend(others);
    let mut seen = std::collections::HashSet::new();
    all.retain(|l| seen.insert(l.0));
    all
}

/// `n` picks a different line each time.
pub fn line(mood: Mood, activity: Activity, n: usize) -> &'static str {
    let lines = lines(mood, activity);
    lines[n % lines.len()]
}

fn lines(mood: Mood, activity: Activity) -> &'static [&'static str] {
    match (mood, activity) {
        (Mood::Angry, _) => &[
            "Excuse me? You're supposed to be busy impressing me.",
            "Close that. I won't ask twice, and you know it.",
            "Did I say you could open that? Cute. No.",
            "Eyes on your work. You can stare at me later.",
            "Look up at me. Now look guilty. Good. Back to work.",
        ],
        (Mood::Suspicious, _) => &["Is this for work? Look at me. You're a terrible liar.", "YouTube? It had better be a lecture, handsome."],
        (Mood::Disappointed, _) => &["You'll earn my trust back. Slowly.", "I expect more from you. And I don't lower my expectations."],
        (Mood::Delighted, _) => &["You make me so happy!"],
        (Mood::Proud, _) => &[
            "Good boy. See how easy it is to do as I say?",
            "That's my breadwinner. Don't blush, keep working.",
            "You're so handsome when you do as you're told.",
            "I could get used to you behaving like this.",
        ],
        (Mood::Happy, _) => &[
            "Sit up straight. I want something nice to look at.",
            "Work now, sweetheart. I'll do the bossing around.",
            "Keep going. I'll say when you can stop.",
            "One more step. For me. You can't say no to me anyway.",
            "Focus, darling. I know I'm distracting.",
            "One thing at a time. And I'm number one.",
            "I'm watching you. Every single minute.",
        ],
    }
}

/// When your mouse rests on her face.
pub const TOUCHED: [&str; 5] = [
    "Did I say you could touch? Hands back on your work.",
    "You can't keep your hands off me, can you?",
    "Nice try. Work first, cuddles later.",
    "Careful, darling. I bite.",
    "Are you blushing? I'm not blushing. You are.",
];

#[cfg(test)]
mod tests {
    use super::*;

    /// The voice spells such words letter by letter: "em em em".
    /// Whoever is not called a boy must never hear that she thinks so.
    #[test]
    fn speaks_to_everybody_as_they_like() {
        for (line, _) in all_lines() {
            let words = |l: &str| l.to_lowercase().split(|c: char| !c.is_alphabetic()).map(String::from).collect::<Vec<_>>();
            for call in [Call::Girl, Call::Darling] {
                let said = for_you(line, call);
                let of_a_man = ["boy", "man", "men", "handsome", "he", "him"];
                let is_translation = FOR_HER_AND_ANYBODY.iter().any(|l| l.0 == line);
                assert!(is_translation || !words(line).iter().any(|w| of_a_man.contains(&w.as_str())), "{line}");
                assert!(!words(said).iter().any(|w| of_a_man.contains(&w.as_str())), "{said}");
            }
            assert_eq!(for_you(line, Call::Boy), line);
        }
    }

    #[test]
    fn says_only_real_words() {
        for (line, _) in all_lines() {
            for word in line.split(|c: char| !c.is_alphabetic() && c != '\'').filter(|w| w.len() > 1) {
                assert!(word.to_lowercase().chars().any(|c| "aeiouy".contains(c)), "{word} in {line:?}");
            }
            assert!(!line.contains("..") && !line.contains(':'), "{line:?}");
        }
    }

    #[test]
    fn knows_web_apps_from_their_first_moment() {
        for title in ["Instagram (Facebook) in Originalprofil — Mozilla Firefox", "Instagram (Facebook) in Originalprofil – Mozilla Firefox", "Instagram — Instagram (Facebook) in Originalprofil — Mozilla Firefox", "(3) Discord | Friends — Discord in Originalprofil — Mozilla Firefox"] {
            assert_eq!(classify_web_app(title), Activity::Social, "{title}");
        }
        for title in ["", "Mozilla Firefox", "Notion in Originalprofil — Mozilla Firefox", "How Instagram works — Moodle in Originalprofil — Mozilla Firefox", "Instagram — Notion (Notion Labs) in Work — Mozilla Firefox"] {
            assert_eq!(classify_web_app(title), Activity::Work, "{title}");
        }
    }

    #[test]
    fn recognises_apps_and_pages() {
        let page = |t: &str| classify("firefox.exe", &format!("{t} — Mozilla Firefox"));
        assert_eq!(classify("Discord.exe", "general"), Activity::Social);
        assert_eq!(classify("Code.exe", "main.rs"), Activity::Work);
        assert_eq!(classify("game.exe", ""), Activity::Unknown);
        assert_eq!(page("(3) Home / X"), Activity::Social);
        assert_eq!(page("Instagram"), Activity::Social);
        assert_eq!(page("(2) Discord | #general"), Activity::Social);
        assert_eq!(page("Play Chess Online - Chess.com"), Activity::Later(18));
        assert_eq!(page("Lecture 1 - YouTube"), Activity::YouTube);
        assert_eq!(page("How to use Discord webhooks"), Activity::Work);
        assert_eq!(classify("firefox.exe", "Mozilla Firefox"), Activity::Work);
        // Real titles from a German Firefox with a profile, and from its web app window
        for (title, expected) in [
            ("Instagram — Instagram (Facebook) in Originalprofil – Mozilla Firefox", Activity::Social),
            ("(2) Startseite / X — Originalprofil – Mozilla Firefox", Activity::Social),
            ("Startseite / X – Mozilla Firefox", Activity::Social),
            ("Lecture 1 - YouTube – Mozilla Firefox", Activity::YouTube),
            ("Play Chess Online - Chess.com — Originalprofil – Mozilla Firefox", Activity::Later(18)),
            ("Why I left Instagram — My blog – Mozilla Firefox", Activity::Work),
            ("Originalprofil – Mozilla Firefox", Activity::Work),
        ] {
            assert_eq!(classify("firefox.exe", title), expected, "{title}");
        }
        for (title, expected) in [
            ("(1) Home / X - Personal - Microsoft\u{200b} Edge", Activity::Social),
            ("Instagram and 2 more pages - Personal - Microsoft\u{200b} Edge", Activity::Social),
            ("Steps 1 and 2 of the report - Personal - Microsoft\u{200b} Edge", Activity::Work),
            ("New tab - Microsoft\u{200b} Edge", Activity::Work),
        ] {
            assert_eq!(classify("msedge.exe", title), expected, "{title}");
        }
        assert_eq!(page_title("(3) Netflix — Originalprofil — Mozilla Firefox"), "Netflix — Originalprofil");
        assert_eq!(page_title(""), "");
        assert_eq!(title_for_diary("X — Mozilla Firefox Privater Modus"), "(a private window)");
        assert_eq!(title_for_diary("X — Mozilla Firefox Private Browsing"), "(a private window)");
        assert_eq!(title_for_diary("X — Originalprofil — Mozilla Firefox"), "X — Originalprofil — Mozilla Firefox");
        assert_eq!(classify("firefox.exe", "Instagram — Mozilla Firefox Privater Modus"), Activity::Social);
    }

    #[test]
    fn respects_hours() {
        for (hour, social, chess) in [(7, false, false), (8, true, true), (17, true, true), (18, true, false), (19, true, false), (20, false, false)] {
            assert_eq!(forbidden(Activity::Social, hour), social, "social at {hour}");
            assert_eq!(forbidden(Activity::Later(18), hour), chess, "chess at {hour}");
        }
    }

    #[test]
    fn knows_sites_by_their_address() {
        for (host, expected) in [("x.com", Some(Activity::Social)), ("mobile.x.com", Some(Activity::Social)), ("netflix.com", None), ("max.com", None), ("chess.com", Some(Activity::Later(18))), ("lichess.org", Some(Activity::Later(18))), ("mychess.com", None), ("youtube.com", Some(Activity::YouTube)), ("github.com", None), ("", None)] {
            assert_eq!(known_site(host), expected, "{host}");
        }
    }

    #[test]
    fn finds_the_video_name() {
        for (title, name) in [
            ("(12) Lecture 1 - YouTube — Originalprofil — Mozilla Firefox", Some("Lecture 1")),
            ("Лекція: мережі — частина 2 - YouTube – Mozilla Firefox", Some("Лекція: мережі — частина 2")),
            ("YouTube — Originalprofil — Mozilla Firefox", None),
            ("(3) YouTube – Mozilla Firefox", None),
            ("Lecture 1 - YouTube and 3 more pages - Personal - Microsoft\u{200b} Edge", Some("Lecture 1")),
            ("(5) Lecture 1 - YouTube und 1 weitere Seite - Persönlich – Microsoft\u{200b} Edge", Some("Lecture 1")),
            ("YouTube - Personal - Microsoft\u{200b} Edge", None),
            ("How YouTube works - Wikipedia — Mozilla Firefox", None),
        ] {
            assert_eq!(video_title(title).as_deref(), name, "{title}");
        }
    }

    #[test]
    fn closes_only_banned_programs() {
        assert!(must_close("Discord.exe", 8) && must_close("DiscordPTB.exe", 19));
        assert!(must_close("LucasR.exe", 17) && !must_close("LucasR.exe", 18), "chess may start at 18:00");
        assert!(!must_close("Discord.exe", 20) && !must_close("Discord.exe", 7));
        for exe in ["firefox.exe", "explorer.exe", "Telegram.exe", "Code.exe", "unknown.exe", ""] {
            assert!(!must_close(exe, 12), "{exe}");
        }
    }

    #[test]
    fn mood_follows_behaviour() {
        let mut her = Companion::default();
        let work = Activity::Work;
        assert_eq!(her.tick(work, 9, 0), Mood::Happy);
        for _ in 0..PROUD { her.tick(work, 9, 0); }
        assert_eq!(her.tick(work, 9, 0), Mood::Proud);
        for _ in 0..300 { assert_eq!(her.tick(Activity::Social, 9, 0), Mood::Angry); }
        assert_eq!(her.tick(work, 9, 0), Mood::Disappointed);
        her.caught();
        assert_eq!(her.tick(work, 9, 0), Mood::Disappointed);
        // Being away neither earns nor costs trust.
        let before = her.trust;
        her.tick(work, 9, IDLE_SECS);
        assert_eq!(her.trust, before);
        for _ in 0..MAX_TRUST { her.tick(work, 9, 0); }
        assert_eq!(her.tick(work, 9, 0), Mood::Proud);
        assert_eq!(her.tick(Activity::YouTube, 9, 0), Mood::Suspicious);
        assert_eq!(her.tick(Activity::Social, 21, 0), Mood::Proud);
    }

    #[test]
    fn earns_buys_and_saves() {
        let mut her = Companion::default();
        for _ in 0..600 { her.tick(Activity::Work, 9, 0); }
        assert_eq!(her.coins, 10);
        for _ in 0..600 { her.tick(Activity::Work, 21, 0); }
        assert_eq!(her.coins, 10, "no coins outside working hours");
        assert!(!her.choose(1, 11));
        assert_eq!((her.coins, her.dance), (10, 0));
        assert!(her.choose(1, 8));
        assert!(her.choose(0, 0) && her.choose(1, 8), "bought dances are free to wear again");
        assert_eq!(her.coins, 2);
        assert_eq!(Companion::load(&her.save(), 5), Some(her.clone()));
        assert_eq!(Companion::load("5 60 700 5 32", 5).map(|h| (h.coins, h.dance)), Some((700, 0)), "an old save must keep its coins");
        assert_eq!(Companion::load("1 2 oops", 5), None);
        for _ in 0..10 { her.tick(Activity::Social, 9, 0); }
        her.trust = -600;
        for _ in 0..300 { her.tick(Activity::Work, 9, 0); }
        assert_eq!(her.coins, 2, "no coins while she is disappointed");
    }

    #[test]
    fn sessions_pay_a_bonus_once() {
        let mut her = Companion::default();
        let mut bonuses = 0;
        for _ in 0..session() * 2 {
            let before = her.worked;
            her.tick(Activity::Work, 9, 0);
            bonuses += her.finish_session(before, 0).is_some() as u32;
            // Going idle right after a session must not pay again.
            let before = her.worked;
            her.tick(Activity::Work, 9, IDLE_SECS);
            assert_eq!(her.finish_session(before, 99), None);
        }
        assert_eq!((bonuses, her.coins), (2, 50 + 2 * 10));
        assert!(!her.pay(71) && her.coins == 70);
        assert!(her.pay(70) && her.coins == 0);
    }
}
