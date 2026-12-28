# Later, not urgent

## Sleep report from the smart ring (Zepp app)
Idea: before work she asks for a sleep report, and adapts to it: an earlier shutdown after a bad night, a softer tone,
more breaks. **It must stay gentle:** some nights are not recorded, or the ring is empty. No report is never punished.

What a first search found (28 Dec 2026, none of it tried yet):
- No official public Zepp interface for sleep data turned up.
- Zepp can write its data, sleep included, to Android's Health Connect (Zepp: profile, third-party account linking).
  A small phone app or an export from Health Connect could bring it to the PC.
- Zepp may offer an export of your own data as a file under its privacy settings. Unconfirmed: check in the app.
- Gadgetbridge (open source) reads sleep directly from Zepp OS devices, but it would replace the Zepp app.

Simplest first version: she asks "How did you sleep?", you pick good, so-so or bad. Import can come later.

## Coins
Switched off by `COINS` in src/mood.rs. The shop, the gifts and earning still exist and are tested.

## Turning the PC off at 1:30
Switched off by `POWER_OFF` in src/night.rs while the program is still being developed. Never tried for real:
everything up to the moment of turning off is tested. Bring it back later.
