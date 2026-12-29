# Eyes on Me

**Meet Vexie.** She stands in the corner of your screen, watches what you do, and has opinions about it. She keeps you
working, closes what distracts you, and looks after your eyes. This is an app for Windows. She would call it a
relationship.

![Vexie and the letter she writes you every evening](docs/her-and-her-letter.png)

## Who she is

> "I'm Vexie. From now on, your eyes belong on me."

- **Her name** comes from *to vex*: to tease somebody until they give in. You will find out how that works.
- **Strict.** She never warns twice. She does not warn once.
- **Teasing.** She has a line for every excuse, and she says it out loud.
- **Hard to impress.** Praise has to be earned. That is why it works.
- **Secretly caring.** She counts your eye breaks, knows your weak hours, and wants you in bed on time.
- **Likes:** a straight back, finished work, being looked at. **Dislikes:** Instagram, excuses, other girls on Twitch.

She flirts, she commands, she never undresses. No explicit content.

## What she does

- **Closes what tempts you**, at once and without asking: Instagram, Discord, X, streaming, games, and whatever you
  confess to her. Tabs you have hidden behind others as well. What she does not know, she leaves alone.
- **Knows a lecture from a cat video.** YouTube stays open for studying and closes for fun.
- **Never touches** universities, exams, live lectures, your own projects on `localhost`, or shops. Music may play, unless
  you ban it. In a call or an exam
  she disappears by herself.
- **Leads your breaks:** six short exercises for your eyes, and standing up. The screen gets dark, and she gives the
  orders.
- **Learns you:** at which hour you get weak, how long you last, and what tempts you. She steps in shortly before.
- **Knows when to be quiet.** At most one tease or word of praise an hour. Rarely, often or never, if you prefer. Her voice can
  be deep, warm or light.
- **Gives you a way back** instead of a reason to quit: only five minutes with her, or 15 free minutes twice a day.
- **Takes your promise:** one thing for today. She asks about it in the evening.
- **Shows where your day went,** by program and site.
- **Three slips** in ten minutes, and you work ten minutes together with her.
- **Writes you a letter every evening** with what you really did. Praise has to be earned.
- **Leaves when your work is over**, and stays away on free days, except for her letter and your bedtime.
- **Sends you to bed**, and turns the PC off if you ask her to.
- Uses little: about 90 MB and well under 1 % of a laptop processor while she stands there.

![What Vexie wants to know about you](docs/settings.png)

## Get her

1. Download `EyesOnMe-Setup.exe` from the releases and start it.
2. Answer her five pages of questions. Nothing is installed before the last one.
3. Vexie moves in at `%LOCALAPPDATA%\Programs\Eyes on Me`, only for you, without administrator rights.

Windows may warn you, because the file is not signed. "More info" and "Run anyway" lets her in. If you would rather not
trust a file, build her yourself, see below.

You find her beside the clock. A right click opens her menu: the settings, her diary, your dances, and quitting, which in
working hours takes a few minutes of thinking. To remove her, use *Installed apps* in the settings of Windows.

**In an emergency** hold <kbd>Esc</kbd> for 10 seconds to end a break.

### What she needs

Windows 10 or 11, 64 bit. She knows **Firefox** best: she reads the address of the page itself and presses the close
button of exactly that tab. Edge and Chrome work with their titles and the keyboard, which is slower, and hidden tabs
stay open there.

## Privacy

- Her files are in `.eyes-on-me` in your home folder: your settings, her diary, and one line for every day. They never
  leave the PC. Pages in private windows are written down without their names.
- She goes online for two things only. For a YouTube video she loads its public page, and for a site she does not know she
  loads its start page, to find out what it is about. She does so without your cookies. The site sees what it would see
  from any visitor: your IP address, and which video or site was asked for.
- No account, no server of her own, no statistics, no artificial intelligence in the cloud. What she knows about videos is
  a small model in the program.
- Screen shares and screenshots do not show her.

She closes programs and tabs. That is her job, but **what is not saved in a banned program can be lost**. Only
Discord, chess and what is certainly a game are ended at once. Everything else is asked politely to close, so that it can still ask
you to save.

## Build her yourself

You need [Rust](https://rustup.rs) and the Microsoft C++ build tools.

```powershell
cargo run --release                      # starts her, and she asks her questions the first time
powershell -ExecutionPolicy Bypass -File tools\release.ps1   # makes dist\EyesOnMe-Setup.exe
```

### Tests

```powershell
cargo test                               # rules, drawing, words: a few seconds
cargo run -p checkup                     # everything for real, about 12 minutes
cargo run -p checkup -- tabs settings    # only some parts
```

The checkup opens a Firefox with an empty profile, programs that only pretend to be Discord and the like, goes through the
setup, and writes `target/checkup/report.md`. Keep your hands off the mouse meanwhile. It uses a home of its own, so your
diary and your settings stay as they are.

### Where things are

| | |
|---|---|
| `src/main.rs` | Windows, and everything that happens every second |
| `src/mood.rs`, `sites.rs`, `apps.rs`, `video.rs` | what is allowed, and closing it |
| `src/body.rs`, `gpu.rs`, `textures.rs`, `vrm.rs` | how she moves and how she is drawn |
| `src/exercise.rs`, `breaks.rs`, `sprint.rs`, `night.rs` | breaks, working together, bedtime |
| `src/day.rs`, `letter.rs`, `memory.rs` | what she remembers, and her letter |
| `src/settings.rs`, `settings_window.rs`, `install.rs` | your wishes, their window, and the setup |
| `src/brain.rs`, `tools/brain` | the small model that knows videos and pages, and how it is trained |
| `tools/checkup` | the test program |
| `tools/record_voice.ps1` | records new lines in her voice |
| `.github/workflows/test.yml` | tests every push, and makes a release when `Cargo.toml` has a new version and `CHANGELOG.md` says what is new |

After changing something that is prepared beforehand, a test tells you what to run: `pack_shaders`, `pack_textures`,
`pack_resources`, or `tools\record_voice.ps1` for new words.

## Licence and credits

The code is free for everybody under the [MIT licence](LICENSE). That does not cover what others made: the 3D model
(`model/companion.vrm`, `model/textures.bin`) and the training titles (`tools/brain/data`) keep their own terms, see
[CREDITS.md](CREDITS.md).
