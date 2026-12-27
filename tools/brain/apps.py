"""Writes training examples for programs and websites: how they describe themselves. Usage: python apps.py
Lines after a * are only used for measuring."""
import json, pathlib

TEXTS = {
    "learn": """Visual Studio Code Microsoft code editor|IntelliJ IDEA JetBrains|PyCharm JetBrains Python IDE|Android Studio|Wireshark network protocol analyzer|Burp Suite Professional PortSwigger|Ghidra reverse engineering
        |IDA Pro Hex-Rays disassembler|Oracle VirtualBox virtual machine manager|VMware Workstation|Docker Desktop|Windows Terminal|PuTTY SSH client|Postman API platform|Git GUI|GitHub Desktop|DBeaver database tool|MATLAB MathWorks
        |RStudio|Jupyter Notebook|Anaconda Navigator|Arduino IDE|KiCad electronics design|AutoCAD Autodesk|Blender 3D|Obsidian notes|Notion workspace|Zotero research assistant|Anki flashcards|LibreOffice Writer|Microsoft Word document
        |Microsoft Excel spreadsheet|Adobe Acrobat Reader PDF|Xournal++ notes|Claude Anthropic assistant|ChatGPT|GitHub pull request|Stack Overflow question python error|GitLab merge request|MDN Web Docs JavaScript reference|Microsoft Learn documentation
        |Hack The Box labs|TryHackMe room|PortSwigger Web Security Academy|Coursera course|Udemy course lecture|Khan Academy exercise|Moodle Universität Kurs|Moodle курс університет завдання|arXiv paper abstract|Google Scholar article
        |Wikipedia the free encyclopedia algorithm|Вікіпедія стаття криптографія|LeetCode problem|Codeforces contest|CVE vulnerability database NVD|Exploit Database|OWASP Foundation|Лекция курс университет задания|Vorlesung Übungsblatt Abgabe
        |shell launcher MinGW terminal|GUI launcher JetBrains IDE|Python launcher|Java Platform launcher development kit|SQL Server Management Studio|Cisco Packet Tracer|OBS Studio recording|Figma design tool|Node.js runtime|PowerShell console|CMake build tool|TeX LaTeX editor|*Eclipse IDE for Java developers|*Nmap Zenmap security scanner|*QGIS geographic information system|*edX online course|*DeepL translator|*Read the Docs documentation|*Prometheus Навчальний курс онлайн|*JetBrains Rider .NET IDE|*Logisim circuit simulator""",
    "plain": """Windows Explorer Microsoft Windows Operating System|Settings Microsoft Corporation|Task Manager|Calculator|Notepad|Paint|Snipping Tool screenshot|7-Zip File Manager|WinRAR archiver|Google Drive files|Dropbox|OneDrive
        |Proton VPN|NordVPN|Bitwarden password manager|KeePass password safe|Avast antivirus|Malwarebytes|Intel Graphics Command Center|NVIDIA Control Panel|Realtek Audio Console|HP Smart printer|Epson scan|Logitech Options|Razer Synapse
        |Gmail inbox|Outlook mail calendar|Thunderbird email|Zoom Meetings|Microsoft Teams|Telegram Desktop messenger|WhatsApp messenger|Signal private messenger|Google Maps directions|Booking.com hotel|Deutsche Bahn Fahrplan Tickets
        |PayPal account|Online Banking Sparkasse Konto|ПриватБанк платежі|Дія державні послуги|Nova Poshta доставка|Amazon shopping cart|eBay listing|Rozetka купити ноутбук|OLX оголошення|Weather forecast|Wetter Vorhersage|Погода прогноз
        |Bundesregierung Aufenthaltserlaubnis Antrag|Tagesschau Nachrichten|BBC News|Українська правда новини|Doctor appointment booking|LinkedIn jobs|Indeed Stellenangebote|CV Lebenslauf editor|Google Search|DuckDuckGo search|New tab
        |phone connect file transfer|app launcher tray utility|keyboard mouse settings software|Bluetooth device manager|update launcher service|Microsoft Store|Photos viewer|Firefox browser|Google Chrome browser|driver installer setup|*Microsoft Edge Update|*Kaspersky Security|*Canon printer utility|*Google Calendar|*Monobank рахунок|*DHL Sendungsverfolgung Paket|*Airbnb rental|*CCleaner|*Tax return Elster Steuer""",
    "fun": """Steam game client Valve|Epic Games Launcher|Battle.net Blizzard Entertainment|Hearthstone Blizzard Entertainment|EA app Electronic Arts games|Ubisoft Connect|GOG Galaxy|Riot Client League of Legends|VALORANT Riot Games
        |Roblox player|Minecraft launcher Mojang|Counter-Strike 2|Dota 2|World of Tanks Wargaming|War Thunder Gaijin|Genshin Impact HoYoverse|Fortnite Epic Games|Grand Theft Auto V Rockstar Games|The Witcher 3 CD Projekt Red|Cyberpunk 2077
        |Xbox gaming app|PlayStation Remote Play|RetroArch emulator|Spotify music streaming|VLC media player movie|Netflix watch movies series|Disney+ streaming|Twitch live stream gaming|Kick live streams|TikTok videos for you|Instagram reels stories
        |Facebook feed|X Twitter home timeline|Reddit funny memes|9GAG memes|Pinterest|Tumblr|Snapchat|Discord chat gaming voice|VK новости лента|Одноклассники|Pikabu пикабу приколы|Tinder dating|Bumble dating app|Crunchyroll watch anime
        |AniLibria смотреть аниме онлайн|дивитися фільм онлайн безкоштовно|смотреть сериал онлайн бесплатно|Film kostenlos streamen|manga read online|webtoon comics|browser games play free online|безкоштовні ігри онлайн|casino slots bet|ставки на спорт
        |poker online|Chess blitz play online|fan fiction archive|celebrity gossip news|Kinopoisk кино|SoundCloud music|YouTube Music
        |*Overwatch 2 Blizzard Entertainment|*Elden Ring FromSoftware|*Rockstar Games Launcher|*HBO Max watch series|*Bilibili videos anime|*Imgur funny pictures|*онлайн кінотеатр серіали|*Spiele kostenlos online spielen|*Paradox Launcher games|*Threads social feed""",
}
out = pathlib.Path(__file__).parent / "data" / "apps.jsonl"
with out.open("w", encoding="utf-8", newline="\n") as f:
    for label, texts in TEXTS.items():
        for text in (t.strip() for t in texts.split("|")):
            f.write(json.dumps({"label": label, "topic": "apps and pages: " + label, "test": text.startswith("*"), "title": text.lstrip("*"), "channel": ""}, ensure_ascii=False) + "\n")
