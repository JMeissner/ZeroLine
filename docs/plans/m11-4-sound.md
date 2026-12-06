# M11.4: Sound effects

Written after the build, from the code, so the next change starts from what is there. The last sections, *Extending it* and *Open ends*, are the ones to read before adding a sound.

## Context

The battle had no sound. The design asks for a battlefield the player hears as well as watches. That means:
- every enemy strike is telegraphed (a whistle before the shells)
- morale news reaches the player over the radio
- thousands of soldiers firing must not turn into noise.

What the code gave us:
- **Events:** the sim already tells the client what happened, as `PresentationEvent`s (`crates/sim/src/output/events.rs`), batched per tick in each snapshot message. Shots carry their weapon and side, blasts their radius and source, and strikes their ability. `Intel` carries the enemy commander's reports.
- **Snapshot:** squads (unit, centroid), strikes in flight (`firstInTicks`, `endInTicks`) and effects.
- **Catalog:** each ability's `warning`, the seconds from the cast to its first impact. A whistle can be timed to land with the first shell.
- **Store:** the camera's view in meters (`camera`), the screen, the tool, the clock and the settings. `settings.volume` existed since M11.1, with a "Sound comes in a later build" note.
- **Layers:** `render`, `ui` and `tools` are leaf layers wired by `app`, and dependency-cruiser enforces it.
- **The title's battle:** the menus run in front of a battle. While nothing in it fights, the title shows a still picture of it.

## Decisions

1. **Audio is a fourth leaf layer, `client/src/audio/`.** It reads events, the snapshot and the camera. It never imports `render`, `ui` or `tools`, and it sends nothing to the sim. `app/sound.ts` wires it.
2. **A pure core and a thin output.** `Mixer.frame(input) → Frame` decides everything: which voices start, each loop's level, the music track and the ducking. It runs in node tests. `AudioOut` only plays a `Frame` through Web Audio and chooses nothing.
3. **Everything that sounds is data.** `content/sounds.json` maps cue keys to sounds and sounds to files. A new weapon, unit or ability needs a JSON line, not code.
4. **Cue keys run from specific to general.** An event asks for, say, `killed:apc:enemy`, `killed:apc`, `killed:enemy`, `killed`, and the first key the JSON has wins. `null` is a deliberate silence and ends the search. So the JSON can give one unit its own sound and everything else one shared sound or silence. `own`/`enemy` is relative to the player's side (`catalog.mission.player`).
5. **No sound per shot.** Each frame, shots are grouped by weapon, side and a cell of a grid laid over the view. The loudest few groups play as single reports. Every shot feeds the level of a looping background firefight.
6. **Limits count real time.** Cooldowns and the voices playing are measured in wall-clock ms, so 4x speed doesn't mean four times the sounds. The firefight's level is in shots per *sim* second, so 4x sounds as busy as 1x.
7. **Voices are capped by priority.** Each category has a priority, a cap on voices playing at once, and a cooldown before the same sound starts again. There is also a cap over all voices (`maxVoices`). Candidates are sorted by priority, then loudness. The order is warning > strike (impacts, demolitions) > explosion (mines, vehicles) > radio > shot > ui.
8. **Strike warnings are scheduled in sim ticks.** A sound with `lead` waits until `impactTick − lead`. A restart (the tick goes back) or a new battle drops the warnings still waiting.
9. **Space comes from the camera.** Pan follows the place across the screen. Gain falls toward the edge and offscreen, down to a floor, so distant fighting stays faintly audible. Zooming out quiets and muffles everything. With no camera yet, a sound is flat.
10. **No clipping.** A gentle compressor, then a hard limiter just under 0 dB, sit on the master output.
11. **Menus muffle the battle behind them.** Each category says what it does in menus: `muffled` (the world bus goes through a low-pass), `silent` (not started) or `clear` (the interface, on its own bus).
12. **Music has four slots:** `menu` (title and mission list), `prep` (briefing and prep), `assault` (also while paused) and `debrief` (once the battle is decided). Each lists tracks: one plays at random, then another (never the same twice running), and they crossfade. A track may sit in several slots, and a `ducks` category (warnings) pulls the music and the loops down while it plays. The slots play tracks from juanjo_sound's *VHS - Nostalgic Rhythms* pack (`content/sounds/CREDITS.md`). The generated drones stay in `music/` as fallbacks.
13. **Settings:** Master (the existing `volume`), Effects, Music (0–100, squared into gain) and Sound `'on' | 'off'`, all persisted. Off silences the master and keeps the volumes.
14. **Audio starts on the first click or key** (browser autoplay). The files load then. A file that hasn't decoded yet is skipped, not waited for.
15. **The sound effects are generated, not downloaded.** `tools/sounds/generate.py` (numpy, scipy, soundfile) synthesizes them as OGG Vorbis, seeded per recipe, so a run is repeatable. They are the project's own work, so they can ship. `tools/sounds/README.md` ranks which to replace with recordings first. Third-party files are credited in `content/sounds/CREDITS.md`.

---

## Step 1: The bank (`audio/bank.ts`)

- **`parseSounds(json, available)`** checks `content/sounds.json` against the files under `content/sounds/` and throws a `SoundsError` naming the field (`cues.x: no sound "nope"`). `$comment` keys are skipped.
- **Sections:**
  - `categories`: priority, voices, cooldownMs, gain, inMenus, spatial, ducks
  - `sounds`: category, files, gain, pitch, rate, spatial, lead, delayMs
  - `cues`
  - `loops`: category, file, gain, fadeSeconds
  - `music`: fadeSeconds, duck, tracks
  - `space`, `firefight`, `explosions`, `menu`
- **`files`** is a list or one pattern with `*`, expanded in number order (`rifle-2` before `rifle-10`), so a recording dropped in as `rifle-5.ogg` is used without a JSON change.
- **`resolveCue(bank, keys)`:** the first known key's sounds; `[]` for `null` or nothing.
- **`bankFiles(bank)`:** every file to load.

## Step 2: Cues (`audio/cues.ts`)

- **`eventCue(event, tick, ctx, explosions)`** is one exhaustive `switch` over `PresentationEvent['kind']`, so a new event kind fails to compile until it's handled. It returns the keys, the world position (if any), a rate (blasts: `(radius₀ / r)^exponent`, clamped) and, for `strikeCalled`, the impact tick.
- **`ladder(kind, id?, rel?)`** builds `kind:id:rel, kind:id, kind:rel, kind`.
- **Shots return no cue here.** The mixer groups them (Step 4).
- **`commandCue(command)`** gives `command:<order kind>`, then `command`. **`uiCue(name)`** gives `ui:<name>`.
- **`CueContext`** (built by `app/sound.ts` from the catalog and the map) has the player's side, ticks per second, and the ids of weapons, units and abilities by catalog index. It also has each ability's warning, and each destructible's kind and center in meters.

| Event | Keys | Placed at |
|---|---|---|
| `explosion` | `explosion:<ability id>`, `explosion:ability`, `explosion`; or `explosion:mine`, `explosion:demolition`, `explosion` | the blast |
| `killed`, `squadBroke`, `squadDestroyed` | ladder with unit id and own/enemy | the event's `at` |
| `squadRallied` | ladder with own/enemy | flat |
| `garrisoned`, `wired` | ladder with own/enemy | the building or bridge |
| `demolished` | `demolished:<bridge\|building>`, `demolished` | the destructible |
| `strikeCalled` | ladder with ability id and own/enemy; carries the impact tick | the target |
| `intel` | `intel:massing:armor` (massing with armor), `intel:<report kind>`, `intel` | flat |
| `sectorTaken` | ladder with own/enemy (who took it) | flat |
| `missionResolved` | `missionResolved:<won\|lost>`, `missionResolved` | flat |
| the rest | the kind itself | flat |

## Step 3: Space (`audio/space.ts`)

- **`place(at, view, space) → { gain, pan, cutoffHz }`.**
  - `r` is the distance from the screen's middle in half-screens (the larger of x and y), so `r = 1` is the edge.
  - On screen, gain is `1 → edgeGain`. Offscreen it is `edgeGain · e^(−(r−1)/offscreenFalloff)`, never below `offscreenFloor`.
  - Pan is `dx · pan`.
  - Muffling is `zoomMuffle · zoomOut + distanceMuffle · (r−1)`. The cutoff runs from `clearHz` to `muffledHz` on a log scale.
- **`zoomOut(view)`:** 0 at `nearView` m across, 1 at `farView`, on a log scale. Gain is also scaled by `1 − zoomQuiet · zoomOut`.
- **`flat(space)`:** for radio, UI and anything without a place.

## Step 4: The firefight (`audio/firefight.ts`)

- **`groupShots(shots, view, firefight, space)`** buckets shots by `weapon:side:cellX:cellY`, with `grid` cells across the view (100 m cells without a camera). Each group keeps its count, its first muzzle and its placement, loudest first.
- **`Firefight.add(groups, realSeconds, speed)`** eases a rate of loudness-weighted shots per sim second toward each frame's (time constant `smoothSeconds`, in real time). It returns `gain = rate / (rate + shotsForHalf)`, plus a pan and cutoff weighted by loudness. It is reset at a new battle.

## Step 5: The mixer (`audio/mixer.ts`)

- **Input:** `MixInput` holds
  - `nowMs` (real) and `tick` (newest)
  - `speed` (sim s per real s, 0 when paused)
  - `scene` (`battle` | `menu` | `paused`)
  - `view`
  - `events` (the `TickEvents` since the last frame)
  - `sources` (`{ key, at }`, from the snapshot)
- **Output:** `Frame` = `{ voices, loops, music, duck }`.
  - A `Voice` is `{ sound, file, category, gain, pan, cutoffHz, rate, delayMs }`.
  - `loops` has one level per loop in the JSON.
- **A frame, in order:**
  1. Queued UI and command cues.
  2. Each event's cue, resolved. A sound with `lead` goes to `waiting` until its due tick. Waiting entries that are due join.
  3. The `firefight.individual` loudest shot groups. They use the `shot` ladder, the enemy at `enemyRate`, and are boosted a little by count.
  4. The firefight level.
- **Starting voices (`start`):**
  - Drop what has ended.
  - Sort by category priority, then gain.
  - For each candidate, skip it if:
    - it's quieter than `space.audible`
    - it's in menus and its category is silent there
    - its category is full
    - it's within its sound's cooldown (a start in the *same* frame may stack)
  - Stop at `maxVoices`.
  - Then pick a variant that isn't the one played last, and apply `rate × cue rate × pitch jitter`.
  - A voice ends at `delayMs + duration / rate`. The duration comes from the decoded file, 1.5 s until then.
  - A `ducks` category extends the duck to the voice's end.
- **Loops (`loops`):**
  - the firefight loop (named by `firefight.loop`) follows the firefight level
  - `ambient:*` play at their gain
  - any other loop key is summed over `sources` with that key: √(Σ gain), capped at 1, pan and cutoff weighted
  - all are 0 while paused.
- **Music (`music`):** `app/sound.ts` names the slot (`musicSlot`: screen and phase). The mixer keeps its track until a fade before its end, then picks another decoded file of the slot, not the one playing. `Frame.music` carries an `id`, new per start, so `AudioOut` crossfades even to the same file. A slot without tracks is silent.
- **Randomness** comes from an injected `random` (tests pass `() => 0.5`).

## Step 6: Sources (`audio/sources.ts`)

`loopSources(snapshot, unitIds, abilityIds)` gives:
- `unit:<id>` per living squad, at its centroid
- `strike:<ability id>` per strike in flight, at its target
- `effect:<kind>` per effect.

The JSON decides which of these hum. Today those are `unit:apc` (engine), `strike:recon_drone` and `effect:reveal` (drone).

## Step 7: Output (`audio/AudioOut.ts`)

```
voice ─ low-pass ─ pan ─ gain ─┬─ world ─ menu muffle ─┐
loop  ─ low-pass ─ pan ─ gain ─┘   (ducked loops)       ├─ effects ─┐
interface (inMenus "clear") ────────────────────────────┘           ├─ master ─ compressor ─ limiter ─ out
music track ─ gain ─ music ─ duck ──────────────────────────────────┘
```

- **`unlock()`** creates or resumes the `AudioContext` and loads every `bankFiles` file (fetch and `decodeAudioData`). Each duration is reported to the mixer.
- **`play(frame, scene)`:**
  - starts the voices (a low-pass only if the cutoff is below 95 % of `clearHz`)
  - eases each loop's gain, pan and cutoff (`setTargetAtTime`)
  - sets the menu muffle and the duck
  - crossfades the music.
- **Loops** start silent once loaded, at a random offset, and keep running.
- **`setVolumes(volumes)`:** squared gains; `sound: 'off'` sets the master to 0.

## Step 8: Wiring (`app/sound.ts`)

- **`connectSound(sim, map, ui)`** is called in `app/start.ts` once the map is loaded, before the sim starts.
  - If the JSON doesn't parse it logs the error and returns a silent stub, so the game still runs.
  - The files come from `import.meta.glob('content/sounds/**/*.ogg', { query: '?url', eager: true })`.
- **When frames run:** a frame runs on every snapshot message (with its events and sources) and every 100 ms between them (loops, warnings coming due, fades). The latest tick and clock are kept from `ready`, `snapshot` and `clock` messages.
- **The interface's sounds:**
  - a click on any `button` in the UI root gives `ui:click`
  - `storeCues(previous, next)` gives `arm` (an ability tool picked), `pause`/`resume` (the pause overlay) and `speed` (the clock's speed changed)
  - the player's commands, after the tutorial's gate, give `command:<order>` (through the `Sound.commands` hook in `start.ts`).
- **`sceneOf(screen, clock)`:** `menu` off the battle screen (the debrief included); `paused` for the pause or settings overlay or a paused clock; else `battle`.
- **Settings** (`state/views.ts`, `app/settings.ts`, `ui/menu/SettingsPanel.tsx`): three sliders and an On/Off choice. Each volume is read and clamped field by field.

## Step 9: Content and the generator

- **`content/sounds.json`:** about 45 sounds and 60 cues, with the deliberate silences listed as `null` (infantry deaths, the enemy's breaks and rallies, `commanderRejected`, `defense`, the enemy's recon drone). It also holds 5 loops and 4 music slots.
- **`content/sounds/`:** 91 files, 8.2 MB, in the folders `shots/`, `blasts/`, `radio/`, `cues/`, `ui/`, `loops/` and `music/`.
  - 86 are generated, the music drones included.
  - 5 are the VHS pack's tracks (`music/vhs-boot-*.ogg`): the four music slots share them (`content/sounds.json`).
  - `CREDITS.md` names the pack, where the files came from, and what's left to check.
- **`tools/sounds/synth.py`:** the DSP kit (noise, envelopes, filters, gunshot, explosion, radio voice from formant-filtered noise, seamless loops).
- **`tools/sounds/generate.py`:** the recipes (`RECIPES`: name → folder, variants, function).
- **Loops** are seamless: each is made over two periods with the second kept, or crossfaded, or wrapped. The pad voices start at random phases so they don't all wrap on the same sample.
- **libsndfile on Windows** overflows its stack on one long Vorbis write, so files are written in blocks of 4096 frames.

## Step 10: Tests and checks

- **`bank.test.ts`:**
  - the shipped JSON parses and every file exists
  - every event kind has a cue or a silence (`EVENT_KINDS` is a `Record<PresentationEvent['kind'], true>`, so a new kind fails to compile)
  - every weapon has a shot, and every striking ability has an explosion
  - the JSON names only real ids
  - patterns, fallbacks and error messages.
- **`space.test.ts`, `firefight.test.ts`, `mixer.test.ts`:**
  - 40 mines play as 4
  - priority under a full voice budget
  - cooldown in real time
  - enemy shot rate
  - a warning timed to its lead and ducking
  - restart drops warnings
  - menus and pause
  - hum by distance
  - UI flat.

  They run on a small bank (`testBank.ts`), not the shipped tuning.
- **`app/sound.test.ts`** covers `sceneOf` and `storeCues`; **`persist.test.ts`** and **`menus.test.tsx`** cover the settings.
- **Checked by hand in headless Chromium,** before the VHS tracks were added: all 86 files decode, and the 5 loops and the menu track start after the first click. A debug battle (`?mission=river-battle`) started 73 voices in 10 s with no console errors.

---

## Extending it

Most changes are JSON only. In order of how often they come up:

- **A new weapon, unit or ability.** Add its cue (`"shot:flamethrower": "flame"`, `"killed:tank": "vehicle"`, `"explosion:mortar": "shell"`, `"strikeCalled:mortar:enemy": "whistle"`) and, if it's a new sound, a `sounds` entry and files. `bank.test.ts` fails for a weapon or a striking ability with no sound. Units and the rest fall back to their general key.
- **A different or recorded sound.** Replace the file under the same name, add variants matching the pattern, or point `files` elsewhere (see `tools/sounds/README.md`). Trim the start: the mixer counts voices by file length.
- **A hum for something on the map.** Add a loop named `unit:<id>`, `strike:<ability id>` or `effect:<kind>`. For a new kind of source, add it to `sources.ts` under a new prefix.
- **An ambience.** Add a loop named `ambient:<name>`. It plays under every battle and stays muffled under menus.
- **A new category, or a change to how a group of sounds behaves** (priority, caps, cooldown, menus, ducking): JSON only. `AudioOut` routes by `inMenus`.
- **Loudness, panning, distance, zoom, the firefight's density, blast pitch, the menu muffle:** JSON only (`space`, `firefight`, `explosions`, `menu`, and gains).
- **A sound for a player order or a new interface action.** An order needs only a `command:<order kind>` cue. For an interface action, either derive it from the store in `storeCues` (preferred: it catches keys and clicks alike) or call `mixer.cue(uiCue(name))` from `connectSound`, then add `ui:<name>` to the JSON.
- **A new `PresentationEvent` kind.** It fails to compile in `cues.ts` (the `switch`) and in `bank.test.ts` (`EVENT_KINDS`) until handled. Return its keys and place from `eventCue`, then add a cue or a `null` to the JSON.
- **Another track in a slot.** Add any file under `music/` to `music.slots.<slot>.files` (a list or a pattern). Credit third-party music in `content/sounds/CREDITS.md`.
- **More music slots** (tension, per map). Add the name to `MusicSlot` in `mixer.ts`, choose it in `musicSlot` (`app/sound.ts`), and add its tracks to `music.slots`.
- **Recorded voice lines.** They are ordinary sounds in the `radio` category. To vary a line by sector or unit, add a more specific cue key in `eventCue` (e.g. `intel:massing:<sector>`); the ladder keeps the general line as the fallback.
- **A new tunable.** Add it to the type and `parseSounds` in `bank.ts` with its field name in the error, to `testBank.ts` and to the JSON, then use it in the mixer. Don't put tuning numbers in code.

**Rules to keep:**
- `audio/` imports only `bridge/`.
- The mixer stays free of Web Audio, the DOM and `Math.random`, so it stays testable in node.
- `AudioOut` chooses nothing.
- Content ids appear only in JSON. The code names only the key shapes (`shot:`, `unit:`, `ambient:`), the scenes and the two track names.
- Limits count real time; levels of fighting count sim time.

## Open ends

- **Not tuned by ear.** Every gain, cap and cooldown in `sounds.json` is a first guess, and the battle hasn't been listened to with all sounds together. The first pass is a River town mission on headphones at 1x and 4x, zoomed in and out.
- **Placeholders.** Shots, blasts, collapses, whistles, engines, the drone and the firefight loop are now recordings (`tools/sounds/recordings.py`, all at −16 LUFS; their gains were rescaled to keep the placeholders' mix). Left: radio voices, then the jet. The recordings' source and license are not yet in `CREDITS.md`.
- **The music's license is unchecked.** The VHS tracks were cut from the pack's YouTube preview. Before release, check that the itch.io license covers shipping them in a game, and replace them with the pack's own WAV download, which is lossless and loops exactly (`CREDITS.md`). Until then, the drones are the fallback.
- **The shot-group boost is in code** (`1.6`, `0.15` in `Mixer.frame`). It should move to `firefight` in the JSON.
- **Invalid placement** is heard only when the sim rejects the command (`commandRejected`). The tools' own refusals before sending are silent.
- **Not yet run:** `test:e2e` (covers the settings panel and the input wiring), and a check in the Electron build (`app://` serves the files through `fetch`, which its protocol allows, but no one has played it there yet).
- **Not covered by tests:** `AudioOut`, apart from the headless check above.

## Done when

- Every `PresentationEvent` that matters to the player has a sound, or a `null` that says it's silent on purpose.
- Thousands of simultaneous events stay within the voice caps and don't clip.
- Muting and all three volumes persist.
- `test:fast`, `lint` and `test:e2e` pass.
- The battle has been played and tuned by ear.

**Status:** built and tested in code, 2026-12-06. Not yet tuned by ear or run in e2e.
