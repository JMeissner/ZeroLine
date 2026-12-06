# Sounds

The weapons, blasts, collapses, whistles, engines, drone and firefight are recordings, cut by `recordings.py`. The rest (radio, UI, tones, siren, jet, wind) are placeholders made by `generate.py` from noise, tones and filters. `content/sounds.json` maps what happens in the game onto them. Nothing in the code names a file.

## Recordings

The source files are MP3s in `raw sounds/sfx/` (not in git). `recordings.py` lists every output in `CUTS`: which recording, which seconds of it, and how it ends.

```
python tools/sounds/recordings.py                       # every recorded sound, into content/sounds/
python tools/sounds/recordings.py --only shots/mg       # only outputs starting with these
```

Each cut is made mono at 44.1 kHz, cleaned of rumble below 30 Hz, trimmed to its first transient and faded out. Then it is brought to **−16 LUFS** (the loudest 400 ms) and kept under −1 dBFS by a fast look-ahead limiter. So every recorded file is equally loud, and only `gain` in the JSON sets its level. The gains were set so the mix matches the placeholders' (which were peak-normalized and so ranged from −8 to −22 LUFS). Loops are crossfaded at the seam. The firefight loop is built from the shot cuts (filtered for distance and scattered), and a run writes the same files each time.

`generate.py` skips every sound `recordings.py` makes. Name one (`generate.py rifle`) to bring its placeholder back, and delete any leftover variants: a pattern plays every match.

Notes on the sources:
- `rifle_singles_01` is two shots, each repeated four times, and `autocannon_01` is one burst twice. So rifle and carbine have two variants each, and the pitch spread supplies the rest.
- Six explosions serve five sounds (shell, bomb, mine, vehicle, demolition). The game also pitches each blast by its radius.
- Not used: `heavy_mg_01` and `mini_gun_01` (no weapon fits) and `engine_03` (a lighter idle than the diesel in `engine_01`/`02`).

```
pip install numpy scipy soundfile
python tools/sounds/generate.py            # every sound, into content/sounds/
python tools/sounds/generate.py shell mg   # only these recipes
```

A run writes the same files each time (each recipe is seeded by its name). The files are OGG Vorbis, mono at 44.1 kHz except the music, which is stereo. They are normalized to −1 dBFS, and the levels in the game come from `gain` in the JSON.

## Swapping a sound

- **Same name:** replace `content/sounds/shots/rifle-2.ogg` with a recording. Nothing else changes.
- **More variants:** a sound whose `files` is a pattern (`"shots/rifle-*.ogg"`) uses every match, so `rifle-5.ogg` dropped in is played at once.
- **Another file:** point the sound's `files` at it in `content/sounds.json`.

Trim a recording close to its start (the mixer counts voices by the file's length), keep it mono unless it's music, and leave a little headroom. Loops must loop without a click.

## Giving something new a sound

Cue keys run from the most specific to the least, and the first one in `cues` plays. A missing key, or `null`, is silent:

| What | Keys, most specific first |
|---|---|
| A shot | `shot:<weapon id>:<own\|enemy>`, `shot:<weapon id>`, `shot:<own\|enemy>`, `shot` |
| A blast | `explosion:<ability id>`, `explosion:ability`, `explosion`; or `explosion:mine`, `explosion:demolition` |
| A death, a squad breaking, rallying, destroyed | `killed:<unit id>:<own\|enemy>`, `killed:<unit id>`, `killed:<own\|enemy>`, `killed` (and the same for `squadBroke` and the others) |
| A strike called | `strikeCalled:<ability id>:<own\|enemy>`, `strikeCalled:<ability id>`, … A sound with `lead` starts that many seconds before the first impact. |
| The commander's radio | `intel:<report>` (`intel:massing:armor` first when tanks are coming) |
| A sector taken, the mission's end | `sectorTaken:<own\|enemy>`, `missionResolved:<won\|lost>` |
| The player's orders | `command:<order kind>` (`command:deploy`, `command:useAbility`) |
| The interface | `ui:click`, `ui:arm`, `ui:speed`, `ui:pause`, `ui:resume` |
| A hum where something is | loops `unit:<unit id>`, `strike:<ability id>`, `effect:<kind>`; `ambient:*` plays under every battle |

So a new weapon needs one line in `cues` (`"shot:flamethrower": "flame"`) and a sound. `client/src/audio/bank.test.ts` fails if a weapon or a striking ability has none.

## The placeholders left, and which to record first

Shots, blasts, collapses, whistles, engines, the drone and the firefight loop are recorded. Of the generated sounds left, these are furthest from real recordings:

| Priority | Sound | Files | Why |
|---|---|---|---|
| 1 | Radio voices | `radio/broke-*`, `radio/intel-*`, `radio/confirm-*`, `radio/wired` | Garbled formant noise reads as "radio" but not as speech. Recorded voice lines ("falling back", "charges set") carry the meaning. |
| 1 | More rifle variants | `shots/rifle-*`, `shots/carbine-*` | Only two of each, and they are heard all the time. |
| 2 | Jet | `cues/jet-*` | Filtered noise with a Doppler sweep. A real flyby is far more convincing. |
| 3 | A recorded distant firefight | `loops/firefight` | Today's loop is built from the shot cuts. A real one would add depth. |
| — | Music | `music/vhs-boot-*` | The VHS pack plays (see `content/sounds/CREDITS.md`). Each slot in `music.slots` picks among its files at random. A new track goes in `music/` and in a slot's list. `music/menu` and `music/battle` are the generated drones, kept as fallbacks. |
| — | UI, tones, siren, wind | `ui/*`, `cues/*`, `loops/wind` | Synthesized sounds suit these. Keep them unless the style changes. |

Sources with licenses that suit a shipped game: [Kenney](https://kenney.nl/assets) (CC0), [Sonniss GDC bundles](https://sonniss.com/gameaudiogdc) (royalty-free), and [freesound.org](https://freesound.org) (check each file: CC0 or CC-BY with credit). Keep their credits in `content/sounds/CREDITS.md`.
