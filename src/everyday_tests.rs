//! Ordinary programs and sites that she must leave alone. Whenever she closes something that she should not, it gets a
//! line here. `|` separates the path of a program from how it describes itself, and a site from its title and from how
//! it describes itself on its start page.

use crate::{apps::{self, Verdict}, brain::Lessons, mood, video};

const PROGRAMS: &str = r"c:\users\a\appdata\local\soundcloud\soundcloud.exe|SoundCloud SoundCloud Hear the world's sounds
c:\users\a\appdata\roaming\spotify\spotify.exe|Spotify Spotify Spotify AB
c:\program files\windowsapps\deezer\deezer.exe|Deezer Deezer Music Player
c:\users\a\appdata\local\tidal\tidal.exe|TIDAL TIDAL Music AS
c:\program files\itunes\itunes.exe|iTunes iTunes Apple Inc.
c:\program files\windowsapps\applemusic\applemusic.exe|AppleMusic Apple Music Apple Inc.
c:\program files\videolan\vlc\vlc.exe|vlc VLC media player VideoLAN
c:\program files\foobar2000\foobar2000.exe|foobar2000 foobar2000 music player
c:\program files\winamp\winamp.exe|winamp Winamp Winamp SA
c:\program files\obs-studio\bin\64bit\obs64.exe|obs64 OBS Studio OBS
d:\steam\steamapps\common\obs studio\bin\64bit\obs64.exe|obs64 OBS Studio OBS
d:\steam\steamapps\common\wallpaper_engine\wallpaper64.exe|wallpaper64 Wallpaper Engine Wallpaper Engine Team
d:\steam\steamapps\common\aseprite\aseprite.exe|Aseprite Aseprite Animated sprite editor Igara Studio
d:\steam\steamapps\common\krita\bin\krita.exe|krita Krita Krita Foundation
d:\steam\steamapps\common\soundpad\soundpad.exe|Soundpad Soundpad Leppsoft
c:\program files\audacity\audacity.exe|Audacity Audacity Cross-Platform Sound Editor Audacity Team
c:\programdata\ableton\live 12\program\ableton live 12.exe|Ableton Live 12 Ableton Live Ableton AG
c:\program files\image-line\fl studio\fl64.exe|FL64 FL Studio Image-Line
c:\program files\adobe\photoshop.exe|Photoshop Adobe Photoshop Adobe
c:\program files\adobe\premiere.exe|Adobe Premiere Pro Adobe Premiere Pro Adobe
c:\program files\davinci\resolve.exe|Resolve DaVinci Resolve Blackmagic Design
c:\program files\gimp\gimp-2.10.exe|gimp-2.10 GNU Image Manipulation Program Spencer Kimball, Peter Mattis and the GIMP Development Team
c:\users\a\appdata\local\figma\figma.exe|Figma Figma Desktop Figma, Inc.
c:\users\a\appdata\local\programs\canva\canva.exe|Canva Canva Canva Pty Ltd
c:\users\a\appdata\local\capcut\capcut.exe|CapCut CapCut Bytedance Pte. Ltd.
c:\users\a\appdata\local\programs\notion\notion.exe|Notion Notion Notion Labs, Inc
c:\users\a\appdata\local\obsidian\obsidian.exe|Obsidian Obsidian Obsidian
c:\program files\anki\anki.exe|anki Anki
c:\users\a\appdata\local\slack\slack.exe|slack Slack Slack Technologies Inc.
c:\users\a\appdata\roaming\zoom\bin\zoom.exe|Zoom Zoom Meetings Zoom Video Communications, Inc.
c:\users\a\appdata\local\signal\signal.exe|Signal Signal Signal Messenger, LLC
c:\users\a\appdata\local\viber\viber.exe|Viber Rakuten Viber Viber Media
c:\program files\windowsapps\whatsapp\whatsapp.exe|WhatsApp WhatsApp WhatsApp LLC
c:\program files\mozilla thunderbird\thunderbird.exe|thunderbird Thunderbird Mozilla Corporation
c:\program files\7-zip\7zfm.exe|7zFM 7-Zip File Manager 7-Zip Igor Pavlov
c:\program files\winrar\winrar.exe|WinRAR WinRAR archiver WinRAR Alexander Roshal
c:\program files\qbittorrent\qbittorrent.exe|qbittorrent qBittorrent - A Bittorrent Client The qBittorrent Project
c:\program files\bitwarden\bitwarden.exe|Bitwarden Bitwarden Bitwarden Inc.
c:\program files\keepassxc\keepassxc.exe|KeePassXC KeePassXC KeePassXC Team
c:\program files\proton\vpn\protonvpn.exe|ProtonVPN Proton VPN Proton AG
c:\program files\nordvpn\nordvpn.exe|NordVPN NordVPN nordvpn S.A.
c:\program files\nvidia corporation\nvidia app\nvidia app.exe|NVIDIA App NVIDIA App NVIDIA Corporation
c:\program files\nvidia corporation\geforce experience\nvidia geforce experience.exe|NVIDIA GeForce Experience NVIDIA GeForce Experience NVIDIA Corporation
c:\program files\amd\cnext\radeonsoftware.exe|RadeonSoftware AMD Software: Adrenalin Edition Advanced Micro Devices, Inc.
c:\program files\logitech\lghub\lghub.exe|lghub Logitech G HUB Logitech, Inc.
c:\program files\razer\synapse\razer synapse 3.exe|Razer Synapse 3 Razer Synapse 3 Razer Inc.
c:\program files\corsair\icue.exe|iCUE iCUE Corsair Memory, Inc.
c:\program files\msi afterburner\msiafterburner.exe|MSIAfterburner MSI Afterburner MSI
c:\program files\elgato\streamdeck\streamdeck.exe|StreamDeck Stream Deck Corsair Memory, Inc.
c:\program files\voicemod\voicemod.exe|Voicemod Voicemod Voicemod Sociedad Limitada
c:\program files\sharex\sharex.exe|ShareX ShareX ShareX Team
c:\program files\everything\everything.exe|Everything Everything voidtools
c:\program files\powertoys\powertoys.exe|PowerToys PowerToys Runner Microsoft Corporation
c:\users\a\appdata\local\microsoft\onedrive\onedrive.exe|OneDrive Microsoft OneDrive Microsoft Corporation
c:\program files\windowsapps\microsoft.windowscalculator\calculatorapp.exe|CalculatorApp Calculator Microsoft Corporation
c:\program files\windowsapps\microsoft.windows.photos\photos.exe|Photos Microsoft Photos Microsoft Corporation
c:\program files\windowsapps\microsoft.zunemusic\microsoft.media.player.exe|Microsoft.Media.Player Media Player Microsoft Corporation
c:\program files\microsoft office\winword.exe|WINWORD Microsoft Word Microsoft Office Microsoft Corporation
c:\program files\microsoft office\powerpnt.exe|POWERPNT Microsoft PowerPoint Microsoft Office Microsoft Corporation
c:\program files\microsoft office\outlook.exe|OUTLOOK Microsoft Outlook Microsoft Corporation
c:\program files\adobe\acrobat.exe|Acrobat Adobe Acrobat Adobe Systems Incorporated
c:\program files\calibre2\calibre.exe|calibre calibre The main calibre program calibre-ebook.com
c:\users\a\appdata\local\amazon\kindle\kindle.exe|Kindle Amazon Kindle Amazon.com
c:\program files\audible\audible.exe|Audible Audible Audible, Inc.
c:\program files\blender foundation\blender.exe|blender Blender Blender Foundation
c:\program files\unity\hub\unity hub.exe|Unity Hub Unity Hub Unity Technologies Inc.
c:\program files\unity\editor\unity.exe|Unity Unity Editor Unity Technologies ApS
c:\program files\epic games\ue_5.4\engine\binaries\win64\unrealeditor.exe|UnrealEditor UnrealEditor Unreal Engine Epic Games, Inc.
c:\tools\godot.exe|godot Godot Engine Godot Engine
c:\program files\vroidstudio\vroidstudio.exe|VRoidStudio VRoidStudio pixiv Inc.
c:\users\a\appdata\local\programs\cursor\cursor.exe|Cursor Cursor Anysphere, Inc.
c:\users\a\appdata\local\programs\ollama\ollama app.exe|ollama app Ollama Ollama
c:\users\a\appdata\local\programs\chatgpt\chatgpt.exe|ChatGPT ChatGPT OpenAI
c:\program files\docker\docker desktop.exe|Docker Desktop Docker Desktop Docker Inc.
c:\program files\cpuid\cpu-z\cpuz.exe|cpuz CPU-Z Application CPUID
c:\program files\handbrake\handbrake.exe|HandBrake HandBrake HandBrake Team
c:\program files\deepl\deepl.exe|DeepL DeepL DeepL SE
c:\program files\todoist\todoist.exe|Todoist Todoist Doist
c:\program files\teamviewer\teamviewer.exe|TeamViewer TeamViewer TeamViewer Germany GmbH
c:\program files\anydesk\anydesk.exe|AnyDesk AnyDesk AnyDesk Software GmbH
c:\program files\hp\hp smart.exe|HP.Smart HP Smart HP Inc.
c:\program files\realtek\rtkuwp.exe|RtkUWP Realtek Audio Console Realtek Semiconductor
c:\program files\dts\dts.exe|DTSSoundUnbound DTS Sound Unbound DTS, Inc.
c:\program files\garmin\express.exe|express Garmin Express Garmin Ltd or its subsidiaries";

/// Site, title, and what the start page says
const SITES: &str = "soundcloud.com|Discover the top streamed music and songs online on Soundcloud|Stream and listen to music online for free with SoundCloud
open.spotify.com|Spotify – Web Player|Spotify is a digital music service that gives you access to millions of songs.
music.youtube.com|YouTube Music|With the YouTube Music app, enjoy over 100 million songs at your fingertips, plus albums, playlists, remixes, music videos, live performances
music.apple.com|Apple Music – Web Player|Listen to millions of songs, watch music videos, and experience live performances all on Apple Music.
deezer.com|Deezer - Listen to music | Online music streaming platform|Discover more than 120 million tracks, create your own playlists, and share your favourite tracks with your friends.
bandcamp.com|Bandcamp|Discover amazing music and directly support the artists who make it.
last.fm|Last.fm | Play music, find songs, and discover artists|The world's largest online music service. Listen online, find out more about your favourite artists
genius.com|Genius | Song Lyrics & Knowledge|Genius is the world's biggest collection of song lyrics and musical knowledge.
bbc.com|BBC Home - Breaking News, World News, US News, Sports, Business, Innovation, Climate, Culture, Travel, Video & Audio|Visit BBC for trusted reporting on the latest world and US news, sports, business, climate, innovation, culture and much more.
nytimes.com|The New York Times - Breaking News, US News, World News and Videos|Live news, investigations, opinion, photos and video by the journalists of The New York Times
spiegel.de|DER SPIEGEL | Online-Nachrichten|Deutschlands führende Nachrichtenseite. Alles Wichtige aus Politik, Wirtschaft, Sport, Kultur, Wissenschaft, Technik und mehr.
pravda.com.ua|Українська правда|Українська правда - останні новини та аналітика
linkedin.com|LinkedIn: Log In or Sign Up|1 billion members | Manage your professional identity. Build and engage with your professional network.
quora.com|Quora - A place to share knowledge and better understand the world|Quora is a place to gain and share knowledge.
medium.com|Medium – Where good ideas find you.|Medium is an open platform where readers find dynamic thinking
imdb.com|IMDb: Ratings, Reviews, and Where to Watch the Best Movies & TV Shows|IMDb is the world's most popular and authoritative source for movie, TV and celebrity content.
vimeo.com|Vimeo Interactive Video Experience Platform|Join the web's most supportive community of creators and get high-quality tools for hosting, sharing, and streaming videos in gorgeous HD with no ads.
canva.com|Canva: Visual Suite for Everyone|Canva is a free-to-use online graphic design tool.
behance.net|Behance :: Search|Behance is the world's largest creative network for showcasing and discovering creative work
dribbble.com|Dribbble - Discover the World's Top Designers & Creative Professionals|Find Top Designers & Creative Professionals on Dribbble.
deviantart.com|DeviantArt - The Largest Online Art Gallery and Community|DeviantArt is where art and community thrive. Explore over 350 million pieces of art
hub.vroid.com|VRoid Hub|VRoid Hub is a platform where you can post and share 3D character models
unity.com|Unity Real-Time Development Platform | 3D, 2D, VR & AR Engine|Create and grow real-time 3D games, apps, and experiences for entertainment, film, automotive
developer.valvesoftware.com|Valve Developer Community|The Valve Developer Community is a wiki about making games and mods
booking.com|Booking.com | Official site | The best hotels, flights, car rentals & accommodations|Whether you’re looking for hotels, homes, or vacation rentals, you’ll always find the guaranteed best price.
airbnb.com|Airbnb | Vacation rentals, cabins, beach houses, & more|Get an Airbnb for every kind of trip
google.com|Google Maps|Find local businesses, view maps and get driving directions in Google Maps.
lieferando.de|Essen bestellen und liefern lassen | Lieferando.de|Bestelle Essen online bei Lieferando
chefkoch.de|Chefkoch: Kochrezepte & mehr|Die beliebteste Kochseite Europas
goodreads.com|Goodreads | Meet your next favorite book|Find and read more books you'll love, and keep track of the books you want to read.
strava.com|Strava | Running, Cycling & Hiking App|Designed by athletes, for athletes, Strava's mobile app and website connect millions of runners and cyclists
transfermarkt.de|Fußball Transfers, Gerüchte, Marktwerte und News|Transfergerüchte, Marktwerte und News
patreon.com|Patreon|Patreon is empowering a new generation of creators.
kickstarter.com|Kickstarter|Kickstarter exists to help bring creative projects to life.
eventbrite.com|Eventbrite - Discover the Best Local Events & Things to Do|Discover the best local events, concerts, festivals and things to do
ticketmaster.de|Tickets für Konzerte, Musicals, Sport, Shows | Ticketmaster|Tickets für Konzerte, Festivals, Sport, Musicals und mehr
kinopolis.de|Kinoprogramm Kinopolis Bochum|Aktuelles Kinoprogramm, Filme, Tickets und Trailer
telegram.org|Telegram Web|Telegram is a cloud-based mobile and desktop messaging app
web.whatsapp.com|WhatsApp|WhatsApp Web
chatgpt.com|ChatGPT|ChatGPT helps you get answers, find inspiration and be more productive.
pinterest.com|Pinterest|Discover recipes, home ideas, style inspiration and other ideas to try.
reddit.com|How do I fix this error? : r/learnprogramming|Reddit is a network of communities where people can dive into their interests, hobbies and passions.
monkeytype.com|Monkeytype | A minimalistic, customizable typing test|The most customizable typing test website with a minimalistic design and a ton of features.
duolingo.com|Duolingo - The world's best way to learn a language|Learn languages by playing a game. It's 100% free, fun, and scientifically proven to work.
kahoot.com|Kahoot! | Learning games | Make learning awesome!|Kahoot! is a game-based learning platform that brings engagement and fun to school, work and home
overthewire.org|OverTheWire: Wargames|The wargames offered by the OverTheWire community can help you to learn and practice security concepts in the form of fun-filled games.
picoctf.org|picoCTF - CMU Cybersecurity Competition|picoCTF is a free computer security game for middle and high school students.
pixabay.com|4.8 million+ Stunning Free Images to Use Anywhere - Pixabay|Pixabay is a vibrant community of creatives, sharing royalty-free images, videos, audio
coverr.co|Free Stock Video Footage|Beautiful free stock video footage
noisli.com|Noisli - Improve Focus and Boost Productivity with Background Noise|Background sounds to help you focus and relax
mynoise.net|myNoise - Background Noises & Relaxing Soundscape Generator|Background noises and relaxing interactive soundscapes
tradingview.com|TradingView — Track All Markets|Where the world charts, chats and trades markets.
weather.com|National and Local Weather Radar, Daily Forecast, Hurricane and information from The Weather Channel|The Weather Channel
horoscope.com|Free Daily Horoscopes|Get your free horoscope
letterboxd.com|Letterboxd • Social film discovery.|Letterboxd is a social platform for sharing your taste in film.";

#[test]
fn leaves_ordinary_programs_alone() {
    let lessons = Lessons::default();
    let wrong: Vec<String> = PROGRAMS.lines().filter_map(|l| {
        let (path, words) = l.split_once('|').unwrap();
        // What Unity and Steam put beside a program says nothing about tools made with them.
        let beside: &[&str] = if path.contains("steamapps") { &["steam_api64.dll"] } else if path.contains("vroid") { &["unityplayer.dll"] } else { &[] };
        let verdict = apps::examine(path, false, &beside.iter().map(|s| s.to_string()).collect::<Vec<_>>(), words, &lessons);
        matches!(verdict, Verdict::Fun | Verdict::Game).then(|| format!("{words}: {verdict:?} fun {:.2}", lessons.read(words).fun))
    }).collect();
    assert!(wrong.is_empty(), "{} of {} would be closed:\n{}", wrong.len(), PROGRAMS.lines().count(), wrong.join("\n"));
}

#[test]
fn leaves_ordinary_sites_alone() {
    let lessons = Lessons::default();
    let wrong: Vec<String> = SITES.lines().filter_map(|l| {
        let (host, rest) = l.split_once('|').unwrap();
        let (title, about) = rest.rsplit_once('|').unwrap();
        let (title, about) = (lessons.read(title).fun, lessons.read(about).fun);
        // What is known about a site comes first, as in `judge_page`.
        let closed = mood::known_site(host).map_or(video::is_fun(title, Some(about)), |a| mood::forbidden(a, 12));
        closed.then(|| format!("{host} {title:.2} {about:.2}"))
    }).collect();
    assert!(wrong.is_empty(), "{} of {} would be closed:\n{}", wrong.len(), SITES.lines().count(), wrong.join("\n"));
}
