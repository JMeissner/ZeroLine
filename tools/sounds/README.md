# Sounds

The game's sounds are placeholders made by `generate.py` from noise, tones and filters. They are the project's own work (no third-party samples), so they can ship. `content/sounds.json` maps what happens in the game onto them. Nothing in the code names a file.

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

## The placeholders, and which to record first

The generated sounds that are furthest from real recordings come first. Replacing these gives the biggest gain:

| Priority | Sound | Files | Why |
|---|---|---|---|
| 1 | Radio voices | `radio/broke-*`, `radio/intel-*`, `radio/confirm-*`, `radio/wired` | Garbled formant noise reads as "radio" but not as speech. Recorded voice lines ("falling back", "charges set") carry the meaning. |
| 1 | Rifle and MG | `shots/rifle-*`, `shots/mg-*` | Heard all the time. Synthesized cracks sound thin next to recordings. |
| 2 | Jet | `cues/jet-*` | Filtered noise with a Doppler sweep. A real flyby is far more convincing. |
| 2 | Collapses | `blasts/bridge-collapse`, `blasts/building-collapse-*` | Debris and splashes are hard to synthesize. |
| 2 | Firefight loop | `loops/firefight` | Sits under every battle. A recorded distant firefight adds depth. |
| 3 | Explosions | `blasts/shell-*`, `blasts/bomb-*`, `blasts/mine-*`, `blasts/demolition-*` | These are decent already. Recordings would add weight. |
| 3 | Engines | `loops/engine`, `cues/engines` | A diesel idle is easy to find. |
| 3 | Music | `music/menu`, `music/battle` | Drones that only stand in for tracks. |
| — | UI, tones, siren, whistle, drone, wind | `ui/*`, `cues/*`, `loops/wind`, `loops/drone` | Synthesized sounds suit these. Keep them unless the style changes. |

Sources with licenses that suit a shipped game: [Kenney](https://kenney.nl/assets) (CC0), [Sonniss GDC bundles](https://sonniss.com/gameaudiogdc) (royalty-free), and [freesound.org](https://freesound.org) (check each file: CC0 or CC-BY with credit). If you use CC-BY files, keep their credits in a `content/sounds/CREDITS.md`.
