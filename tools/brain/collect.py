"""Collects real video titles for training: one search page per topic, slowly. Usage: python collect.py
Classes: learn = studying and technology, plain = useful or neutral, fun = entertainment.
Topics marked with * are never trained on. They only measure how well the model handles new topics."""
import json, pathlib, re, time, urllib.parse, urllib.request

TOPICS = {
    "learn": """python tutorial for beginners|уроки python українською|linux command line course|networking basics tcp ip lecture|компьютерные сети лекция|ethical hacking course
        |кібербезпека навчання|ctf writeup walkthrough|hack the box machine walkthrough|burp suite tutorial|wireshark tutorial deutsch|reverse engineering ghidra|malware analysis|криптография лекция
        |cryptography rsa explained|algorithms and data structures lecture|алгоритми та структури даних|linear algebra lecture mit|математический анализ лекция|дискретна математика
        |analysis 1 vorlesung mathematik|informatik vorlesung|rust programming tutorial|javascript full course|sql database tutorial|git and github tutorial|docker kubernetes explained
        |machine learning course|нейронные сети простыми словами|operating systems lecture|computer architecture cpu how it works|arduino project tutorial|electronics basics circuit
        |физика лекция университет|statistics probability course|active directory pentesting|sql injection explained|aws cloud tutorial|soc analyst training|conference talk defcon security
        |*osint tutorial|*квантова механіка лекція|*assembly language programming|*datenbanken vorlesung|*web application security owasp top 10|*теория вероятностей урок|*embedded systems stm32 tutorial|*bash scripting tutorial
        |програмування для початківців українською|C++ уроки для начинающих|java kurs deutsch anfänger|elektrotechnik grundlagen|комп'ютерні мережі українською|фізика лекція українською|penetration testing methodology|digital forensics tutorial
        |tcp handshake explained|regex tutorial|vim tutorial|how compilers work|quantum computing explained|roboter bauen raspberry pi projekt|signal processing fourier transform|llm transformer explained|програмування arduino українською|theoretische informatik automaten""",
    "plain": """easy dinner recipe|рецепт борщу|рецепт пирога|news today|новини сьогодні|новости сегодня|tagesschau nachrichten|morning stretching exercises|home workout no equipment|how to fix a leaking tap
        |ремонт квартири своїми руками|car maintenance oil change|travel guide lisbon|подорож карпатами|gardening tips tomatoes|personal finance budgeting|how to tie a tie|meditation breathing
        |history documentary world war|nature documentary ocean|learn german vocabulary|english speaking practice|smartphone review|weather forecast|пенсія та соціальні виплати|house tour interior design
        |*bread baking sourdough|*bike repair|*фінансова грамотність|*steuererklärung machen|*first aid training|*yoga for back pain
        |credit score explained money|how to save money tips|ETF investieren für anfänger|кредит чи депозит поради|як відкрити фоп податки|налоги для самозанятых|krankenversicherung erklärt|mietvertrag rechte mieter|job interview tips|resume writing advice
        |hair cutting at home|sewing for beginners clothes|knitting tutorial|painting walls tutorial|как посадить картофель|пчеловодство|dog training basics|baby care tips parents|cpr emergency what to do|physiotherapie schulter übungen
        |психологія стосунків поради|як схуднути поради дієтолога|camping survival skills|motorcycle repair|laundry cleaning hacks|politics debate analysis|church sermon|real estate buying tips""",
    "fun": """minecraft lets play|прохождение игры часть 1|проходження гри українською|cs2 highlights|dota 2 best moments|gta 5 funny moments|try not to laugh|funny cats compilation|приколы 2026|смішні відео
        |stand up comedy special|стендап українською|official music video|нова українська музика|русские песни хиты|lofi hip hop beats|asmr sleep|vlog day in my life|влог мой день|mukbang eating|prank on friends
        |celebrity gossip|movie trailer 2026|anime best fights|аніме українською|аниме моменты|football highlights goals|ufc knockouts|reaction video|реакция на видео|drama story time|tiktok compilation|memes compilation
        |roblox funny|let's play deutsch gronkh|comedy sketch deutsch|blitz chess streamer|unboxing toys|mrbeast challenge|vtuber clips|speedrun world record
        |*elden ring boss fight|*фейлы подборка|*kpop dance practice|*league of legends montage|*podcast celebrity interview funny|*мультфільми для дітей|*basketball dunks|*makeup get ready with me
        |dance cover choreography|танцы хореография|outfit haul fashion|makeup tutorial glam|k-pop music video|hardstyle mix|rap battle|dashcam crashes|scary stories horror|conspiracy theories mystery|true crime podcast|wwe wrestling
        |car drifting burnouts|satisfying videos slime|кліпи дітям пісеньки|детские песни мультики|streamer drama|gta rp|poker highlights|бокс нокауты|розіграш друзів|twitch highlights deutsch""",
}

def titles(query):
    url = "https://www.youtube.com/results?" + urllib.parse.urlencode({"search_query": query, "sp": "EgIQAQ=="})  # videos only
    request = urllib.request.Request(url, headers={"Cookie": "SOCS=CAI", "User-Agent": "Mozilla/5.0"})
    page = urllib.request.urlopen(request, timeout=20).read().decode("utf-8")
    data = json.loads(re.search(r"var ytInitialData = (\{.*?\});</script>", page, re.S)[1])
    found, todo = [], [data]
    while todo:
        node = todo.pop()
        if isinstance(node, dict):
            if "videoRenderer" in node:
                v = node["videoRenderer"]
                found.append((v["videoId"], "".join(r["text"] for r in v["title"]["runs"]), v.get("ownerText", {}).get("runs", [{"text": ""}])[0]["text"]))
            todo += node.values()
        elif isinstance(node, list):
            todo += node
    return found

out = pathlib.Path("data/videos.jsonl")
done = {json.loads(l)["topic"] for l in out.read_text(encoding="utf-8").splitlines()} if out.exists() else set()
with out.open("a", encoding="utf-8", newline="\n") as f:
    for label, topics in TOPICS.items():
        for topic in (t.strip() for t in topics.split("|")):
            held_out, topic = topic.startswith("*"), topic.lstrip("*")
            if topic in done:
                continue
            try:
                rows = titles(topic)
            except Exception as e:
                print("skipped", ascii(topic), type(e).__name__)
                continue
            for video, title, channel in rows:
                f.write(json.dumps({"label": label, "topic": topic, "test": held_out, "id": video, "title": title, "channel": channel}, ensure_ascii=False) + "\n")
            f.flush()
            time.sleep(1)
print("done")
