"""Collects titles of ordinary web pages through public interfaces, and adds entertainment pages written by hand.
Used to train and, above all, to measure how often a harmless page would be closed. Usage: python pages.py"""
import gzip, json, pathlib, re, time, urllib.error, urllib.parse, urllib.request

def get(url):
    request = urllib.request.Request(url, headers={"User-Agent": "focus-companion-training/1.0", "Accept-Encoding": "gzip"})
    try:
        raw = urllib.request.urlopen(request, timeout=20).read()
    except urllib.error.HTTPError as e:
        if e.code != 429:
            raise
        # Asked to slow down: wait as long as they say, then try once more.
        time.sleep(min(int(e.headers.get("Retry-After") or 30), 90) + 1)
        raw = urllib.request.urlopen(request, timeout=20).read()
    time.sleep(0.6)
    return json.loads(gzip.decompress(raw) if raw[:2] == b"\x1f\x8b" else raw)

rows = []
def add(label, topic, title, test=False):
    rows.append({"label": label, "topic": topic, "test": test, "title": title, "channel": ""})

WIKI = {"en": "Wikipedia", "uk": "Вікіпедія", "ru": "Википедия", "de": "Wikipedia"}
for language, name in WIKI.items():
    try:
        found = get(f"https://{language}.wikipedia.org/w/api.php?action=query&list=random&rnnamespace=0&rnlimit=250&format=json")["query"]["random"]
    except urllib.error.HTTPError as e:
        print("skipped", language, e.code)
        continue
    time.sleep(8)
    for i, page in enumerate(found):
        add("plain", "wiki " + language, f"{page['title']} — {name}" if language in ("uk", "ru") else f"{page['title']} – {name}", i % 5 >= 3)

SITES = {"learn": ["stackoverflow", "superuser", "security", "unix", "math", "*serverfault", "*electronics", "*cs"],
         "plain": ["cooking", "travel", "money", "diy", "law", "*workplace", "*gardening", "*pets"]}
for label, sites in SITES.items():
    for site in sites:
        test, site = site.startswith("*"), site.lstrip("*")
        reply = get("https://api.stackexchange.com/2.3/questions?" + urllib.parse.urlencode({"order": "desc", "sort": "votes", "site": site, "pagesize": 60}))
        for q in reply["items"]:
            add(label, "questions " + site, f"{q['title']} - {site.capitalize()} Stack Exchange", test)

# Articles that people in technology read. The newest are only for measuring, the best of the last days for training.
newest = set(get("https://hacker-news.firebaseio.com/v0/topstories.json")[:120])
for number in [n for n in get("https://hacker-news.firebaseio.com/v0/beststories.json") if n not in newest][:180]:
    item = get(f"https://hacker-news.firebaseio.com/v0/item/{number}.json") or {}
    if item.get("title"):
        site = urllib.parse.urlparse(item.get("url", "")).hostname or "Hacker News"
        add("plain", "articles", f"{item['title']} | {site.removeprefix('www.')}")

# Not used for training: only to see what happens with a colourful mix of real pages.
for number in get("https://hacker-news.firebaseio.com/v0/topstories.json")[:120]:
    item = get(f"https://hacker-news.firebaseio.com/v0/item/{number}.json") or {}
    if item.get("title"):
        site = urllib.parse.urlparse(item.get("url", "")).hostname or "Hacker News"
        add("plain", "hacker news", f"{item['title']} | {site.removeprefix('www.')}", True)

ORDINARY = """Anmelden – Sparkasse|Kontoübersicht - Online-Banking|Posteingang (4) - Gmail|Kalender - Dezember 2026|Google Maps|Übersetzer DeepL|Warenkorb | Amazon.de|Ihre Bestellung wurde versandt|Studierendenportal - Notenübersicht|Stundenplan Wintersemester
|Moodle: Kurs: Netzwerksicherheit|Zoom Meeting starten|GitHub - Where software is developed|Pull request #42 fix login by anna|Приват24 — інтернет-банк|Дія: мої документи|Розклад поїздів Укрзалізниця|Погода в Києві на завтра|Кошик – Rozetka|Нова пошта: відстеження
|Записатися до лікаря онлайн|Госуслуги личный кабинет|Расписание электричек|Рецепт борща с фото пошагово|Как получить визу в Германию|Купить билет на поезд|Перевод с немецкого на русский|Log in to your account|Reset your password|Checkout - Payment
|Flight tickets Berlin to Lisbon|Weather in Munich, hourly|Job offer junior security analyst - LinkedIn|Resume template download|Tax return 2026 online|Doctolib Termin buchen|BVG Fahrplanauskunft|Wohnung mieten Berlin - ImmoScout24|New Tab|Settings
|*Studienbescheinigung herunterladen|*Mein ELSTER - Startseite|*Paket verfolgen | DHL|*Rechnung herunterladen - Telekom|*Комунальні послуги: передати показники|*Обмін валют курс НБУ|*Запись к врачу поликлиника|*Подать документы в университет|*Order confirmation|*Two-factor authentication
|*Course registration - University|*Pharmacy opening hours near me|*How to tie a tie - wikiHow|*Terms of service|*Speedtest by Ookla|*Zimmer in WG gesucht|*Führerschein umschreiben Ausland|*PDF zusammenfügen kostenlos|*Перекладач онлайн|*404 Not Found"""
FUN = """Netflix - Watch TV Shows Online, Watch Movies Online|Home - Netflix|TikTok - Make Your Day|For You | TikTok|Reddit - Dive into anything|r/memes - Reddit|r/funny: Reddit's largest humor depository|9GAG - Go Fun The World|Twitch|xQc - Twitch|Just Chatting - Twitch|Kick: watch live streams
|Facebook|(3) Facebook|Snapchat Web|Pinterest|Tumblr dashboard|Threads|VK | Новости|Моя страница ВКонтакте|Одноклассники: главная|Пикабу – горячее|Дивитись фільми онлайн українською безкоштовно|Серіали українською дивитися онлайн в HD|Смотреть фильмы онлайн бесплатно в хорошем качестве
|Смотреть сериал 3 сезон 5 серия|Аниме онлайн смотреть бесплатно - AnimeGO|Дивитися аніме українською — Anitube|Serien Stream: Serien online ansehen|Filme kostenlos streamen HD|Crunchyroll: Watch Popular Anime & Read Manga Online|Manga read free online chapter 112|Poki - Play Free Online Games
|CrazyGames: play free games online|Friv games|Ігри онлайн грати безкоштовно|Игры на двоих играть онлайн|Spiele jetzt kostenlos online spielen|Online casino bonus free spins|Ставки на спорт букмекер|Poker online play now|Steam Community :: Home|Welcome to Steam|Save on games - Steam sale
|Epic Games Store | Free games|Roblox|Spotify – Web Player|SoundCloud – Hear the world’s sounds|Disney+ | Stream movies and shows|Prime Video: Watch movies|Celebrity news and gossip - TMZ|Fandom: characters wiki anime|Tinder | Match. Chat. Date.|BuzzFeed quizzes: which character are you|Funny videos compilation
|*HBO Max: stream series and movies|*Rutube смотреть видео приколы|*Instagram reels funny|*Boosty стример|*Megogo – фільми та серіали онлайн|*Sweet.tv дивитися кіно онлайн|*r/gaming - Reddit|*r/AskReddit - Reddit|*Jetzt Serien streamen - Joyn|*Miniclip games play free online|*Webtoon - read comics free
|*AO3 fan fiction archive of our own|*Шахматы онлайн играть бесплатно|*Дискотека хиты слушать музыку онлайн бесплатно|*Bilibili anime videos|*Kinogo фильмы онлайн|*Мемы и приколы смотреть|*GTA 6 gameplay trailer leaked|*Minecraft skins download|*OnlyFans"""
for label, text in (("plain", ORDINARY), ("fun", FUN)):
    # A title may contain " | ", so only a bar without spaces separates them.
    seen = text.replace("\n", "").split("|*")
    for title in re.split(r"(?<! )\|(?! )", seen[0]):
        add(label, "pages by hand", title.strip())
    for title in seen[1:]:
        add(label, "pages by hand", title.strip(), True)
out = pathlib.Path(__file__).parent / "data" / "pages.jsonl"
out.write_text("".join(json.dumps(r, ensure_ascii=False) + "\n" for r in rows), encoding="utf-8", newline="\n")
print(len(rows), "pages")
