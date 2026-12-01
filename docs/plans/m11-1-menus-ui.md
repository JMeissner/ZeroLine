# M11.1: Menus and UI — detailed plan

## Context

M10 is built: both objectives play start to finish, Retry is back in prep in under a second, and the debrief explains the loss ([plans/m10-objectives-flow.md](m10-objectives-flow.md)). But the client still looks like a debug build. The app opens on a bare mission list. The panels are dark boxes in whatever corner was free. The debug panel is always on. There's no title screen, no settings, no pause, and no way back from the battle except Restart. The only way to reach a debug mission is the URL.

The visual direction is settled: **V1 · desktop** in the design canvas *ZeroLine M11 visual direction* (page `desk`). It has a bright UI over the map: white panels, dark ink, Barlow and Barlow Condensed, blue for the defender, red for the attacker, and amber for "armed". It has five screens: Start, Missions, Prep, Assault and Debrief. The assault screen uses **Idea 1**: the radio is a handset in the lower right, and the minimap moves to the upper right.

**M11.1 is done when** a player can start the game, pick River town, play it, and return to the menu without touching the URL or a dev tool. Every screen is reachable and none dead-ends (implementation plan, M11.1). `npm run check` passes.

M11.1 builds:

- **a title screen** over a backdrop image that can be swapped by replacing one file
- **a missions screen**: one card per mission, with a map thumbnail, the objective, the brief, length, budget, the enemy and the best medal
- **settings**: volume (stored for M11.4), key hints on/off, render quality
- **pause**: Esc or the Menu button. The sim stops while the menu is open. Quit to title keeps the battle so that **Continue** can resume it
- **the battle HUD in its final shape**:
  - a top bar
  - top left: the objective panel (assault) or the build panel (prep)
  - top right: the minimap, **in prep and in the assault**
  - bottom right: the radio handset (assault) or the **Intel** panel (prep)
  - bottom left: the selected-squad panel
  - bottom center: the ability bar (assault) or the hint bar (prep)
- **the enemy's approaches in prep and the briefing:** one solid red arrow per entry road the first wave uses, with no white outline
- **the debrief page**: a header, the time-held meter, the actions, the frozen field in a frame, *What broke*, the momentum chart, stats, the medal row and a timeline
- **a key map** in one place, with every action on a key and the keys shown as hints
- **persistence**: settings and the best medal per mission, in `localStorage`

**Not in M11.1:**
- **How the map and the units look.** Terrain, water, buildings, dots, territory washes, telegraphs and effects stay exactly as they are. The canvas's other boards (vector map, pixel map, 3D, large maps) are M11.3 or later. The only new drawing on the battlefield is the prep approach arrows (Decision 9), which the canvas specifies as UI.
- **Sound.** The volume slider is stored and shown. M11.4 reads it.
- **The canvas's extras for maps we don't have:** Cold Ford, Highway 9, the "Two new maps" card, the map editor entry, NATO symbols at low zoom, and big-map panning.
- **Radio Idea 2** (the monitor, the waterfall, hostile bearings, the direction-finding circle on the map).
- **Watch the replay** and a timeline that jumps a replay. The timeline is a static record of the battle.
- **Try next** (the debrief's advice box). Good advice needs facts the record doesn't keep yet, such as which unit types broke and which crossed. It's a candidate for M12, after the playtest says what people miss.
- **The example defense's content.** M11.2 ships it. M11.1 builds **Load example defense** and shows it only when a mission has one.
- **Campaign, unlocks, difficulty, mission modifiers** (not in the slice).

## Status: built (2026-12-01)

The game opens on the title, over a backdrop captured from the game. Missions → a card's Play → the briefing (with the approach arrows) → prep → the assault → the debrief, and back to the title, all through the UI, by mouse or by keys. Pause stops the worker's clock; Quit to title keeps the battle for Continue. Settings and best medals persist. `npm run check` passes: `cargo test`, `npm test` (247 tests), `npm run test:determinism` and the e2e tests on web (12) and Electron (8), which now include the menus, no dead ends, the layout at 1280 × 720 and 1920 × 1080, and the minimap.

**Differences from the plan:**
- **Approach arrows sit over the fog**, not under the zones: the prep fog darkened them to a dull brown. Their road names are ink on a light halo, because the map stays dark until the art pass and plain ink didn't read on it.
- **The backdrop is `river-crossing` at minute 1** (3,000 soldiers), not `river-battle`: at any fixed tick the bridge fight was a few dots. `capture:backdrop` takes the tick as an argument, and the caption in `menu.json` says which minute.
- **The worker also sends a `clock` message** when it pauses, resumes or changes speed. Snapshots stop while paused, so without it the UI wouldn't hear of the pause.
- **The key labels live in `state/keys.ts`**, and `actionFor` in `app/keys.ts` reads them: `ui` can't import `app`, and the hints and the listener must share one table.
- **Quality:** the resolution changes at once; antialiasing is fixed when the canvas is made, so it follows on the next start.
- **Card thumbnails are SVG** (`ui/hud/MapView.tsx`, shared with the minimap), not a `<canvas>`. Both draw from `MapPicture`, which also carries the borders between sectors, so the keep sectors are outlined without the row-run seams.
- **Esc first drops a selection**, as it drops an armed tool, before it opens the menu. A right click puts a palette tool away too, not only an ability.
- **Enter on the title** is Continue with a suspended battle, else Missions (the dark item).
- **Load example defense** reads `content/missions/<id>.example.json`. None exists yet, so the button doesn't show (M11.2).
- **Files:** the styles are eight files, not six (`modals.css` and `assault.css` split off to stay near 400 lines). The debrief's *What broke*, stats and medals are in `DebriefScreen.tsx`; the timeline layout is `ui/debrief/timelineLayout.ts`. The screen view types moved from `store.ts` to `state/views.ts` (re-exported). `app/battleViews.ts` holds the per-snapshot views `connectSim.ts` used to.
- **e2e:** the web project runs at 1920 × 1080, the HUD's design size, so clicks on the map clear the panels. The layout tests set their own sizes. Specs that read the debug panel open with `?debug`.
- **Enemy dead** counts the kills the player's view saw: a death in the fog isn't reported to it.

**Not done here:** the playtest in *Order of work*, step 6 (both missions at 1x and 2x through the menus, and its five questions) needs a person. I played the flow through scripted runs at 4x and checked each screen against the boards at both sizes.

**Open questions for the playtest:**
- The radio now carries `Wave n arrived` for every wave, including the first at 0:00. That may be noise on a four-line screen.
- On River town the minimap shows the whole map at the fitted zoom, so its view rectangle is the whole map until the player zooms in.

---

## Decisions

1. **The look is V1 Desktop, taken as tokens rather than as pages.** The canvas boards are written at 1920 × 1080 with inline styles. The client takes their values as CSS custom properties in `client/src/ui/styles/tokens.css`, and every component uses the tokens, never a raw hex. That way M11.3 can retheme without touching components.

   | Token | Value | Use |
   |---|---|---|
   | `--ink` | `#16201a` | text, primary buttons, pressed toggles |
   | `--ink-2` / `--ink-3` | `#5b665d` / `#7a847b` | secondary text / key hints, axis labels |
   | `--paper` | `#f4f6f1` | full pages (missions, debrief) |
   | `--panel` | `rgb(255 255 255 / 95%)` | HUD panels over the map |
   | `--line` | `rgb(22 32 26 / 12%)` | panel borders, dividers |
   | `--shadow` | `0 1px 3px rgb(28 40 30 / 12%)` | panels |
   | `--def` / `--att` | `#1f5fd1` / `#c8231d` | sides: dots in lists, meters, unit symbols |
   | `--armed` / `--armed-bg` | `#a86f00` / `#fff6dc` | a picked palette item, an aimed ability, a highlighted report |
   | `--cp` | `#d99a1e` | command point pips |
   | `--warn-bg` | `#fbecd2` | the *Pinned* tag |
   | `--report-bg` | `#fbe9e5` | the newest hostile report |
   | medals | Bronze `#b0703a`, Silver `#c3c9d0`, Gold `#e0ad2a`, Platinum `#9ad8d4`, Diamond `#8cc2ff` (each with its darker edge from the canvas) | medal diamonds |
   | type | body 13 px (HUD), 13.5–14 px (pages); controls 26–32 px high; radius 5–6 px (8 px on menu items and the ability bar) | |

   **Fonts:** Barlow (400, 500, 600, 700) and Barlow Condensed (600, 700, 800) come from `@fontsource/*` packages and are bundled. The canvas loads them from Google Fonts, but the Electron build must work offline.

   `styles.css` (590 lines) is split by area: `styles/{tokens,base,menus,hud,debrief,debug}.css`, each under 400 lines.

2. **The title screen's backdrop is one image, named in one file.** `content/menu.json` holds the menu's hand-written copy:
   ```json
   {
     "title": {
       "tagline": "Build a defense, watch thousands of soldiers fight it out, and step in when it cracks.",
       "backdrop": { "src": "backdrops/title.webp", "focus": "70% 50%",
                     "caption": "Behind the menu: River town, minute 6." }
     },
     "missions": [ … Decision 4 … ]
   }
   ```
   - The image is served from `client/public/backdrops/`. **To swap it, drop in a new file and change `src`, or overwrite `title.webp`.** `focus` is the CSS `object-position`, so a new picture can keep its subject clear of the menu column. The caption is optional. Without one, only the build line shows.
   - `ui/menu/Backdrop.tsx` is the only component that knows about it. It draws the image with `object-fit: cover`, then the canvas's left-to-right veil (paper at 97% to 0 px, 95% to 560 px, 60% to 820 px, clear from 1120 px). The veil is its own element, so a darker picture can get a darker veil in CSS alone.
   - **The first image is the game's own battlefield.** `npm run capture:backdrop` (`scripts/capture-backdrop.mjs`, using the Playwright the e2e tests already have) does the following:
     1. opens `?mission=river-battle&capture` at 1920 × 1080, with the view `All` and the UI hidden
     2. runs it at 4x to a fixed tick
     3. saves the canvas as `client/public/backdrops/title.webp`

     The script is reproducible and needs no art. It goes away when a painted backdrop replaces the picture.
   - **Why an image rather than a live battle behind the menu:** a live battle would compete with the battle that **Continue** keeps paused in the worker (Decision 6). It would cost CPU on a menu, and it couldn't be replaced by a picture without code. An image is the cheapest thing to replace, and replacement is what's expected.

3. **The screen flow gains a title screen, overlays and a suspended battle.** The union in the store, still set only by `app/flow.ts`:
   ```ts
   type Overlay = 'none' | 'pause' | 'settings' | 'radioLog';
   type Screen =
     | { kind: 'loading' }
     | { kind: 'title'; overlay: 'none' | 'settings' }
     | { kind: 'missions' }
     | { kind: 'briefing'; mission: MissionId }
     | { kind: 'battle'; mission: MissionId; overlay: Overlay }
     | { kind: 'debrief'; mission: MissionId };
   ```
   - `Flow` also keeps `suspended: MissionId | undefined`: the battle left for the title by **Quit to title** while it was in progress. It stays in the worker, paused. **Continue** shows it again, and choosing any mission discards it.
   - Transitions (each tested against `FakeSimClient`):

     | From | Action | To |
     |---|---|---|
     | loading | sim ready | title (or `?mission=`'s briefing or debug battle, as in M10) |
     | title | Continue (only with `suspended`) | battle (overlay `pause`: the player chooses when it runs again) |
     | title | Missions | missions |
     | title | Settings | title + `settings` |
     | title | Quit (desktop only) | the window closes |
     | missions | Back | title |
     | missions | Play | briefing (the battle is built behind it, as in M10) |
     | briefing | To prep | battle |
     | briefing | Missions | missions |
     | battle | Esc / Menu (no tool armed) | battle + `pause` (the sim pauses) |
     | battle + pause | Resume / Esc | battle (the sim runs) |
     | battle + pause | Restart | battle in prep with the defense (M10's retry) |
     | battle + pause | Settings | battle + `settings` (Back returns to `pause`) |
     | battle + pause | Quit to missions | missions (the battle is discarded) |
     | battle + pause | Quit to title | title, `suspended` = the mission |
     | battle (assault) | Tab | battle + `radioLog` (the sim keeps running) |
     | battle | resolved | debrief (the fog lifts, as in M10) |
     | debrief | Try again | battle in the **assault**: the same defense, assault started at once |
     | debrief | Change the defense | battle in **prep**: the same defense (M10's Retry) |
     | debrief | Missions | missions |
   - In prep, pausing is a menu with no clock behind it. The worker is told to pause anyway, so the pause rule has no special case for prep.
   - A failed sim (`SimView.failed`) shows an error page with the sim's message and **Back to title**. It's not a dead end.

4. **Missions are cards built from the setup and `menu.json`, with no sim needed.** `menu.json`'s `missions` lists the missions shown, in order. It replaces `LISTED` in `app/start.ts`, and each entry carries copy the setup doesn't have:
   ```json
   { "id": "river-town", "question": "Where do you hold the river?", "length": "10–20 minutes",
     "enemy": "Steamroller: masses, then pushes one sector at a time" }
   ```
   - The rest comes from what the client already bundles:
     - the name (`briefing.name`)
     - the objective line (`missionCard`, M10)
     - the brief (`briefing.text`)
     - the budget and the abilities by name (`start.budget`, `abilities.defender.use` → `abilities.json`)
     - the area (`640 × 400 m`, from the map's size)
     - the best medal (Decision 13)
   - **Why not the mission setup:** the setup is validated by the sim (`deny_unknown_fields`), and menu copy isn't the sim's business. A menu-only file keeps M11.1 free of Rust changes.
   - The card's thumbnail is the terrain, one pixel per cell, scaled, with the starting territory washed and the sectors to keep outlined. It's drawn into a small `<canvas>` from `MapPicture` (Decision 8) and shown once the map has loaded, with an empty frame before that.
   - The header reads `Missions` with `‹ Back Esc`, and on the right `3 of 10 medals`.
   - The card for the last mission played has the dark border and the dark **Play** button, as in the canvas.

5. **The briefing is the battlefield with a column on the left,** in the title's style. There's no board for it in V1 Desktop, so it borrows the Start screen's veil and the mission card's fields:
   - the top bar's step line with *Briefing* highlighted (`Briefing › Prep › Assault › Debrief`)
   - in a 440 px column:
     - `Mission 1 · Hold the line`
     - the name in Barlow Condensed 54 px
     - the question
     - the brief
     - the objective in one line
     - Length, Budget, Enemy and Support as a definition list
     - **To prep** (Enter) and **Missions** (Esc)
   - The map behind it shows the sectors to keep and the target bridges (M10's `ObjectiveLayer`) and the approach arrows (Decision 9).

6. **Pause stops the worker's clock, not the sim.** A new message `{ kind: 'setPaused'; paused: boolean }`:
   - `TickSchedule` stops stepping. On resume it rebases its start time, so it doesn't run the missed ticks in one burst.
   - Snapshots stop while paused, and so does interpolation.
   - Commands sent while paused are queued as today and applied in the next step after resume. The menus don't send any.
   - The worker reports its clock in `ready` and `snapshot`, as `clock: { kind: 'running' | 'paused'; speed }` in place of a bare `speed`, and `SimView.running` carries it. The UI never guesses.
   - The slice's "no pause" rule (implementation plan, Slice content) referred to pausing as a tactic. A pause menu has no orders in it, so it doesn't reopen that question. The implementation plan's Flow row gets a note.
   - Determinism is unaffected: the sim sees the same commands at the same ticks.

7. **The battle HUD follows the canvas board for board.** Positions are at 1920 × 1080, 12 px from the edges, and panels sit 48 px from the top under a 36 px top bar:

   | Place | Prep | Assault |
   |---|---|---|
   | top bar, left | `ZeroLine` · map name · mission name | same |
   | top bar, center | steps, *Prep* highlighted | time left (`08:42 left`, or `Assault 04:12` without a clock) · `Wave 2/4 · next 0:37` · one square per sector in its holder's color (contested: striped) and `4 of 8 held` · momentum meter, `46%` and ▲ while rising |
   | top bar, right | budget meter, `740 of 2,000 left` · **Start the assault** Enter · **Menu** Esc | CP pips, `6/10 CP`, `+1 in 0:09` · speed ½× 1× 2× 4× · **Menu** Esc |
   | top left, 256–260 px | **Build panel:** units (NATO symbol, name, soldiers, cost, key), structures (swatch, name, cost, key), dimmed when too dear; *n squads placed · spent*, *n structures placed · spent*; **Load example defense** (only if the mission has one) and **Clear** | **Objective panel:** the objective and its line; per bridge with work on it: `wiring 45%`, `wired` and **Blow**, or `down` |
   | top right | **Minimap** (Decision 8) | **Minimap** |
   | bottom right, 300 px | **Intel** (Decision 9) | **Radio handset** (Decision 10) |
   | bottom left, 300 px | — (prep selections go to the hint bar) | **Squad panel** (Decision 11) |
   | bottom center | **Hint bar** (dark): the tool's hint, the selection's hint, or a refusal in red, with `Right-click or Esc cancels` while a tool is armed | **Ability bar** (Decision 12); a refusal shows as a dark toast above it for 4 s |

   - The CP pips move from the ability bar to the top bar, as in the canvas. `+1 in 0:09` is `(1 − progress) × every`, using the catalog's `commandPoints.every`.
   - `4 of 8 held` and the sector squares come from the snapshot's territory (public in every view), named from the map. They're stored as `sectors: { name, holder, contested }[]`.
   - **Smallest supported window: 1280 × 720.** The panels keep their pixel sizes. Below 1600 px wide, the top bar's center drops the word labels (`Wave`, `Momentum`) and keeps the numbers. An e2e check asserts that no two HUD panels overlap at 1280 × 720 or at 1920 × 1080, in prep and in the assault.
   - The **debug panel** is shown only with `?debug` (the e2e tests and development use it) or when F3 is pressed. Its testids stay the same.

8. **The minimap is an SVG in React, fed by a picture the app builds once per map.** `ui` can't import `render`, so `app/mapPicture.ts` builds `MapPicture { width, height, terrain: string /* data URL */, sectors: string[] /* one SVG path per sector */ }`:
   - The terrain comes from `render/terrainPixels`, put into an offscreen canvas and read back as a data URL.
   - Each sector's path is its cells as merged row runs (pure, tested).
   - `ui/hud/Minimap.tsx` (256 × 160 inside 6 px of padding, as in the canvas) draws, in order:
     - the terrain image
     - each sector path washed in its holder's color (enemy-held at 28%, contested at 14%)
     - the sectors to keep, outlined
     - the camera's view as a dark rectangle
   - **Click or drag on the minimap moves the camera there** (`onLook(point)` → `renderer.lookAt`).
   - **The camera's view reaches the store** through a new `Renderer` callback, `onCamera(rect)`, in world meters and throttled to animation frames. It only writes when the rectangle moved by more than a meter.
   - The same position (top right) and size in prep and in the assault, as the brief asks. The Intel panel takes the radio's place in prep, so nothing else moves between the two phases.

9. **The enemy's approaches in prep: solid red arrows, no outline.** `render/ApproachLayer.ts` (over the territory, under the zones) draws, for each map entry that the **first wave** uses:
   - a broad arrow in the attacker's color at full opacity, with no halo or stroke
   - from the entry toward the nearest cell of the defender's starting ground, stopping 24 m short so that the tip doesn't cover the bank
   - the road's name in small ink text at the tail
   - It shows in the briefing and in prep, and goes when the assault starts (M8's intel arrows take over from there).
   - Geometry: `render/approach.ts` (pure, tested). It reuses `nearestCellOf` and `arrowPolygon` from `render/intel.ts`.
   - Arrows are straight in M11.1. The canvas's curved arrows follow the roads, and road-following is M11.3's call.
   - The data, `Approach { entry, from, to, label }[]`, is worked out in `app/approaches.ts` from the setup's first wave and the map's entries, and handed over with `renderer.setApproaches`.

   **The Intel panel** (bottom right in prep) says the same in words, from the same data (`app/prepIntelText.ts`):
   ```
   Intel
   First wave: 30 squads and 2 armored cars from the east.
   North road      Infantry
   Main road       Infantry and armor     (in red)
   Forest track    Infantry
   ```
   - The compass direction is the side of the map most entries sit on.
   - It shows the first wave only, which is what the player defends against first. Later waves stay a surprise.
   - This is the setup's own content shown to the player who owns the mission. It isn't the recon forecast the slice excludes.

10. **The radio is the handset (Idea 1), bottom right.** `ui/hud/RadioHandset.tsx`, 300 px wide:
    - **Header:** a radio icon, `Radio`, `Ch 2 · 46.200`, and signal bars.
    - **Tuning strip** (280 × 80): CSS-animated bars over a grid, the own net's peak in blue and a hostile peak in red, and a dashed amber line on the tuned channel. It's decorative: a new hostile report makes the red peak jump for a moment. It's still under `prefers-reduced-motion`.
    - **The last four reports**, newest first, each as time · side dot · text. The newest hostile one gets the pink background for `RADIO_HIGHLIGHT_MS`, and the older two are dimmed. `RADIO_LENGTH` goes from 3 to 4.
    - **Footer:** `Tab for all reports`. Tab opens the **radio log** overlay, a scrollable list of every line this battle, and Tab or Esc closes it.
    - **What goes on the radio:**
      - the enemy commander's reports and the enemy's strikes, with a red dot (as in M8 and M9)
      - news of the front, with a blue dot: `North crossing lost`, `Old town retaken`, `Wave 3 arrived`, `Town bridge wired`

      News leaves the old assault bar, which is gone. The radio is the one place the battle talks to the player.
    - It keeps `data-testid="radio"` and `data-intel`. A news line carries `data-testid="news"`.

11. **The squad panel (bottom left, in the assault) describes one selected squad and gives it orders.**
    - **Header:**
      - the unit's NATO symbol in the side's color
      - the name, numbered per unit in the order the squads were bought (`Rifle squad 3`, derived in `app/squadNames.ts` from the squad refs)
      - the sector it stands in (its centroid's cell → sector name)
      - a status tag: `Pinned` (warn), `Routed` (red), `In contact`, `Moving`, `Holding`, `Garrisoned`, … (the M5 statuses)
    - **Soldiers:** ten pips (alive in blue, lost in grey) and `7/10`.
    - **Suppressed:** a meter and `72%`.
    - Below that, **Morale** for own squads, as a meter. It's not in the canvas, but the selection already carries it and it explains routing.
    - **Orders:**
      - **Hold** (H) sends `advance` to where the squad stands, so it halts there. The sim has no separate hold order, and none is added in M11.1.
      - **Advance** and **Assault** arm the next click: click and Shift-click, as in M10. The pressed button shows which one a click will send.
      - There are no letter keys for Advance and Assault, because A and S pan the camera (Decision 14).
    - An enemy squad shows the header and soldiers only.
    - A zone or a structure shows a one-line panel: `Zone · 2 squads`, or `Sandbags`.

12. **The ability bar (bottom center) keeps M9's behavior in the canvas's form.** Each ability is a 76 × 64 tile:
    - the key top left and the CP cost top right in amber
    - an icon (per ability id, inline SVG from the canvas, and a generic icon for unknown ids) and the name
    - while it cools down, a conic veil with the countdown
    - when it's aimed: the amber border and amber background
    - when it's too dear: dimmed

    The CP readout lives in the top bar (Decision 7). Testids and `data-ability`/`data-ready` stay.

13. **Settings and best medals persist through one small interface.** `app/persist.ts` defines `Persist { read(key): string | undefined; write(key, value): void }`, with two implementations: `localStorage` and a `Map` for the tests (code rule 8).
    - `Settings { volume: 0–100; keyHints: 'show' | 'hide'; quality: 'high' | 'low' }`, stored under `zeroline.settings`. Defaults are 80, show, high, and anything unreadable falls back to them.
    - **Volume** is stored and shown with the note `Sound comes in a later build`. M11.4 reads it.
    - **Key hints** set `data-key-hints` on `#ui`. With `hide`, every `<Kbd>` is hidden by CSS, and no component checks the setting itself.
    - **Quality** sets the renderer's resolution: `high` uses the device pixel ratio with antialias, and `low` uses 1 with no antialias. Nothing else changes, so the map looks the same and is only sharper or softer.
    - **Best medal** per mission, under `zeroline.best`: `{ [missionId]: 'bronze' | … | 'diamond' }`. The flow writes it on a win if it's better than the stored one. A loss writes nothing.
    - Settings are a modal panel: one component, opened from the title and from the pause menu.

14. **One key map, in `app/keys.ts`.** It's a pure function, `actionFor(screen, phase, key, toolArmed) → Action | undefined`, tested as a table, with one `keydown` listener in `start.ts`. **WASD and the arrow keys keep panning the camera.** That's why the palette keys differ from the canvas, which put Q W E R and A S D on the palette.

    | Screen | Keys |
    |---|---|
    | title | Enter Continue · M Missions · S Settings · Q Quit (desktop) |
    | missions | Esc Back · Enter plays the highlighted card · ← → move between cards |
    | briefing | Enter To prep · Esc Missions |
    | prep | 1–4 units · 5–7 structures (in palette order) · R turns a structure · Delete sells · Enter Start the assault · Esc puts the tool away, else opens the menu |
    | assault | 1–3 abilities · H Hold · `[` `]` slower / faster · Tab radio log · Esc puts the tool away, else opens the menu |
    | pause | Esc Resume · R Restart |
    | debrief | R Try again · P Change the defense · M Missions |
    | anywhere in a battle | F3 debug panel |

    - The camera listens only while a battle screen has no overlay (`renderer.setInput('on' | 'off')`). On menus, S and Q are menu keys, not pans.
    - Hints use the same table, so a hint can't disagree with the key that works.

15. **The debrief is a page with the field in a frame.** Layout at 1920 × 1080, from the board:
    - **Header:**
      - a tag, `Defeat` (red) or `Victory` (ink), then `River town · Hold the line`
      - the title, `Old town fell at 11:20` or `Held until 10:00`
      - one sentence: the first line of M10's *How it went*
      - the **time-held** meter: `11:20 of 15:00` and `3:40 short`, from `held` and the objective's `seconds`
      - **Try again** R, **Change the defense** P, **Missions**
    - **The field**, 1240 × 775, framed. The canvas stays full-screen behind the page, and the frame is a transparent hole: the page around it is painted by the frame's outer `box-shadow`. A `ResizeObserver` reports the frame's rect, and `renderer.fitInto(rect)` fits the camera to the map inside it. Leaving the debrief calls `fitInto(undefined)`. M10's `DebriefLayer` marks stay as they are.
    - **What broke** (right column): the player's sectors the attacker took, in order and numbered as on the map. Each shows the sector, its time, and one line on why, from the record's moments in that sector before it fell:
      - `2 squads broke, 1 destroyed`
      - `Enemy artillery hit it twice`
      - `Massing reported at 2:10`

      `app/debriefText.ts` grows `breaks(result, map)`, which is pure and tested.
    - **On a win:** the right column starts with the **score card** (M10's terms and total) and the medal earned. *What broke* follows if any sector fell.
    - **Enemy momentum:** a line chart of the attacker's momentum over the assault, red, with dashed rules at each break.
      - `app/momentumHistory.ts` samples it once per game second from the snapshots, in `connectSim`.
      - It's capped at one sample per second for an hour (3,600 values) and reset with the battle.
    - **Stats:** Squads lost (`broke + destroyed / bought`), Enemy dead, Call-ins (own strikes), Sectors lost. All come from `result.counts` and the client's tally.
    - **Medals:** the five tiers. The earned one is filled. Above them: `No medal this time` or `Silver`, and on the right `Best: Silver`.
    - **Timeline** (under the field): the assault's start, each wave, each break (red), each `Massing` report (grey), and the end. Labels are spaced so they don't collide (pure layout function, tested).
    - Testids `debrief`, `debrief-title`, `score-card` and `data-outcome` stay.

16. **Shared bits live in `ui/kit/`:** `Button` (primary, secondary, quiet; with an optional key), `Kbd`, `Panel`, `Meter`, `Pips`, `Medal`, `UnitSymbol`, `Icon`. Every screen is built from these and the tokens. That's the seam M11.3's restyle goes through.

17. **Text stays hand-written and short.** New copy goes in the component, or in `menu.json` when it's per mission. Every new string is listed in Step 9 and reviewed once, in one pass, before the e2e tests pin it.

---

## Step 1: Tokens, fonts, kit (`ui/styles/`, `ui/kit/`)

- Add `@fontsource/barlow` and `@fontsource/barlow-condensed` and import the weights in `main.tsx`.
- Split `styles.css` into `ui/styles/{tokens,base,menus,hud,debrief,debug}.css`, then restyle the debug panel with the tokens so nothing is left on the old dark theme.
- Build `ui/kit/` (Decision 16).

Tests (RTL):
- `Button` renders its key through `Kbd`.
- `Meter` sets `aria-valuenow`.
- `Medal` shows earned and not earned.
- Hidden key hints hide `Kbd` via `data-key-hints`.

## Step 2: Persist, settings, progress (`app/persist.ts`, `app/settings.ts`, `app/progress.ts`)

- Decision 13. The store gains `settings` and `best`, with setters only.
- `start.ts` loads both at boot and applies quality to the renderer and key hints to `#ui`.

Tests:
- Defaults when nothing is stored, or when garbage is stored.
- Round trip.
- A better medal replaces the stored one, and a worse one or a loss doesn't.

## Step 3: Flow, pause and keys (`app/flow.ts`, `app/keys.ts`, `bridge/protocol.ts`, `worker/`)

- Decision 3's union and table, `suspended`, **Try again** (restart with the defense, then `startAssault` once the new battle is ready in prep), and **Load example defense** / **Clear** (both restart in prep, with the example or with no defense).
- Decision 6: `setPaused`, `TickSchedule.pause/resume` with rebasing, and `clock` in `ready` and `snapshot`. `FakeSimClient` records pauses.
- Decision 14: `keys.ts`, and one listener in `start.ts` that replaces `TOOL_KEYS`. `renderer.setInput`.
- `content/menu.json` and its loader. `LISTED` goes.

Tests:
- Every row of Decision 3's table.
- Pause and Settings send `setPaused(true)`, and Resume sends `false`.
- Quit to title keeps the battle, and Continue shows it paused.
- Choosing a mission clears `suspended`.
- Try again sends `restart` with the defense, then `startAssault`.
- `TickSchedule` runs no catch-up burst after a resume.
- `actionFor` as a table.

## Step 4: Title, missions, settings, pause (`ui/menu/`)

- `Backdrop`, `TitleScreen`, `MissionsScreen` (cards, thumbnails, medals), `SettingsPanel`, `PauseMenu`, `ErrorScreen`.
- `scripts/capture-backdrop.mjs` and `npm run capture:backdrop` (Decision 2). Commit its first `title.webp`.
- Electron: **Quit** calls `window.close()` and shows only when the user agent says Electron. The desktop shell's window opens at 1600 × 900 (it's 1280 × 800 today), and its minimum size becomes 1280 × 720.

Tests (RTL, store fixtures):
- The title shows Continue only with a suspended battle.
- Quit shows only on desktop.
- The cards show their medals and best.
- The settings controls write through `onSettings`.
- The pause menu's buttons call their handlers.

## Step 5: Briefing and the prep screen (`ui/Briefing.tsx`, `ui/hud/{TopBar,BuildPanel,IntelPanel,HintBar}.tsx`, `render/ApproachLayer.ts`)

- Decisions 5, 7 (prep column) and 9.
- `app/approaches.ts`, `app/prepIntelText.ts`, `render/approach.ts`, `ApproachLayer`, `renderer.setApproaches`.
- The build panel's summary comes from the snapshot's own squads and structures, priced from the catalog.

Tests:
- The approaches for River town: three entries, the right labels, every tip on the east bank and outside the defender's ground.
- The intel line and rows (`Infantry and armor` for Main road).
- The arrow polygon's tip is 24 m short of the bank.
- The build panel dims what's too dear and hides Load example defense without one.
- The hint bar shows a refusal over a hint.

## Step 6: The minimap (`app/mapPicture.ts`, `ui/hud/Minimap.tsx`, `Renderer`)

- Decision 8: `MapPicture`, sector row-run paths, `onCamera`, `lookAt`.
- The minimap in prep and in the assault.

Tests:
- The row-run paths cover each sector's cells exactly (count area).
- The viewport rectangle follows `camera`.
- A click calls `onLook` with world meters.
- `onCamera` writes only on a move of more than 1 m.

## Step 7: The assault screen (`ui/hud/{TopBar,ObjectivePanel,SquadPanel,AbilityBar,RadioHandset,RadioLog,Toast}.tsx`)

- Decisions 7 (assault column), 10, 11 and 12.
- `connectSim` gains the sectors strip, the news on the radio, `RADIO_LENGTH` 4, and the full radio log (kept per battle, reset with it).
- `app/squadNames.ts` and the squad's sector.
- The old `AssaultBar`, `RadioLine` and `SpeedControl` are folded into `TopBar` and `RadioHandset`. Their pure text helpers (`clockText`, `countdownText`, `wavesText`) move to `ui/format.ts`.

Tests:
- The top bar's time left, waves, `n of m held`, momentum and the ▲ while rising, CP and `+1 in`.
- The radio orders and highlights a hostile report and keeps four lines.
- News lands on the radio with a blue dot.
- The squad panel's numbering is stable across snapshots, and Hold sends `advance` to the centroid.
- The armed ability tile is pressed.

## Step 8: The debrief page (`ui/debrief/`, `app/debriefText.ts`, `app/momentumHistory.ts`)

- Decision 15: `DebriefScreen`, `WhatBroke`, `MomentumChart` (SVG), `Stats`, `MedalRow`, `Timeline`, the frame and `renderer.fitInto`.

Tests:
- `breaks` for M10's breach fixtures (with and without a report, a strike, a squad destroyed).
- Time held and `short`.
- Momentum sampling (one per game second, reset with the battle).
- Timeline labels don't overlap.
- A win shows the card and the medal, and a loss shows `No medal this time`.

## Step 9: Copy pass, e2e, docs

- **Copy:** every new string in one list (title, missions, briefing, HUD labels, hints, radio news, pause, settings, debrief, errors), read through once for length and voice. Changes happen here, before the e2e tests pin any of it.
- **e2e** (web and Electron):
  - *Flow* now starts at the **title**: Missions → the River town card's Play → the briefing → To prep. The rest of M10's flow and its testids are as before.
  - *Menus:* Esc in prep opens the pause menu, and the canvas's tick doesn't advance while it's open. Resume. Quit to title, then Continue: the same tick, still paused. Settings: switch key hints off and the hints disappear. Reload, and they're still off.
  - *No dead ends:* from each screen, the e2e test reaches the title through the UI alone.
  - *Layout:* at 1280 × 720 and 1920 × 1080, in prep and the assault, no two HUD panels' bounding boxes overlap, and each lies inside the window.
  - *Minimap:* a click on its lower left moves the camera there (through `data-camera` on the canvas).
  - *Debrief:* Try again lands in the assault with the same defense. Change the defense lands in prep.
  - The other specs (prep, commander, abilities, breach, wire) go through the title, and use `?debug` where they read the debug panel.
- **Docs:**
  - architecture §6: the screen union as built, the overlays, pause, the key map, `MapPicture` and the minimap, `ApproachLayer`, the debrief frame, the kit and tokens, `menu.json`
  - `content/README.md`: `menu.json`, and how to swap the title backdrop
  - the implementation plan: M11.1 links this plan, and the Flow row notes the pause menu (Decision 6)

---

## Order of work

1. Steps 1–3: tokens, persistence, flow, pause, keys. The old panels still work on the new flow, and `npm test` is green.
2. Step 4: the menus. **Play from the title to a debrief and back, with no URL.**
3. Steps 5–6: the briefing, prep and the minimap. Check them against the Prep board at 1920 × 1080 and 1280 × 720.
4. Step 7: the assault screen. Check it against the Assault board with Idea 1's radio.
5. Step 8: the debrief.
6. **Play both River town missions at 1x and 2x, start to finish, through the menus only.**
   - Can you find every screen without being told?
   - Does the radio get read, or does the eye stay on the map? Is anything missed that the old news line showed?
   - Does the minimap get used on River town, or is it furniture there (the canvas note expects it to matter on big maps)?
   - Do the approach arrows make the prep question obvious: which roads, and where does the armor come?
   - Is the debrief's *What broke* the same story the map tells?
7. Step 9, then `npm run check`.
8. Fill in this plan's status (differences from the plan, open questions) and update the docs.

## Risks

| Risk | Mitigation |
|---|---|
| Bright panels over the current dark map look unfinished until M11.3 | Accepted: M11.1 is layout and behavior. The tokens make the art pass a CSS change, and the panels have their own background, so they read on any map |
| The palette keys differ from the canvas (digits, not Q W E R / A S D) | WASD panning is established and would collide. Decision 14 keeps one table, so changing it later is one edit |
| React re-renders every snapshot (top bar timer, minimap) | Selectors per value. The camera rect is throttled and thresholded. Snapshots are 10–20 Hz and the HUD is a few dozen nodes |
| The debrief's framed field misaligns with the frame on resize | `ResizeObserver` → `fitInto`. The e2e layout check covers the debrief at both sizes |
| Pause leaks: the sim runs behind a menu, or a resume bursts | The worker owns the clock, `TickSchedule` is tested for no catch-up, and the e2e test checks the tick doesn't advance while paused |
| Continue resumes a battle whose store state was reset | Quit to title doesn't reset anything. Only choosing a mission does (`Flow.begin`) |
| The captured backdrop changes with every sim tweak | It's captured once and committed. Re-run the script only when the old one stops looking like the game |
| e2e churn: every spec gains the title step | One helper, `openMission(page, id)`, which goes title → missions → Play → To prep |

---

## Files created or changed (representative)

**Content:** `content/menu.json` (new), `content/README.md`.

**Client:**
- styles and kit: `client/src/ui/styles/{tokens,base,menus,hud,debrief,debug}.css` (replacing `client/src/styles.css`), `client/src/ui/kit/*.tsx`
- menus: `client/src/ui/menu/{Backdrop,TitleScreen,MissionsScreen,SettingsPanel,PauseMenu,ErrorScreen}.tsx`, `client/src/ui/Briefing.tsx`
- HUD: `client/src/ui/hud/{TopBar,BuildPanel,IntelPanel,HintBar,Minimap,ObjectivePanel,SquadPanel,AbilityBar,RadioHandset,RadioLog,Toast,icons}.tsx`, `client/src/ui/format.ts`
- debrief: `client/src/ui/debrief/{DebriefScreen,WhatBroke,MomentumChart,Stats,MedalRow,Timeline}.tsx`
- removed: `client/src/ui/{AssaultBar,RadioLine,SpeedControl,PrepPanel,Screens}.tsx` (folded into the above)
- app: `client/src/app/{flow,keys,persist,settings,progress,mapPicture,approaches,prepIntelText,squadNames,momentumHistory,debriefText,connectSim,start,ToolHost}.ts`
- render: `client/src/render/{ApproachLayer,approach,Renderer,camera}.ts`
- bridge and worker: `client/src/bridge/{protocol,FakeSimClient,WorkerSimClient}.ts`, `client/src/worker/{sim.worker,tickSchedule}.ts`
- state: `client/src/state/store.ts`
- assets: `client/public/backdrops/title.webp`
- plus tests next to each

**Desktop:** `desktop/src/main.ts` (window size and minimum).

**Scripts, tests and docs:** `scripts/capture-backdrop.mjs`, `package.json` (`capture:backdrop`, fonts), `e2e/{web.spec,electron.spec,openMission,expectMenus,expectLayout}.ts` and the existing `expect*.ts`, `docs/architecture.md`, `docs/implementation-plan.md`.

No Rust changes.

## Verification

1. `npm test`: flow, keys, persistence, the text helpers, approaches, map picture and the components pass.
2. `npm run test:e2e` on web and Electron: menus, no dead ends, layout at both sizes, pause, minimap, debrief actions, and every M10 spec through the title.
3. `npm run test:determinism` and `cargo test` are unchanged and green (no sim change).
4. `npm run dev`, with no URL parameters:
   1. The title is over the backdrop. Missions → River town → Play.
   2. The briefing shows the approach arrows, solid red. To prep.
   3. The minimap is top right, Intel bottom right. Build a defense with the digit keys.
   4. Start the assault: the minimap is still top right, and the radio handset is bottom right. Select a squad, Hold it, Shift-click to assault, then call a barrage with 1.
   5. Esc: paused. Quit to title, then Continue: the same moment.
   6. Lose: the debrief shows the field in its frame, *What broke* numbered as on the map, and the momentum chart.
   7. Change the defense: prep with your defense. Try again: the assault at once.
   8. Missions, then Back: the title.
5. Replace `client/public/backdrops/title.webp` with any other picture and reload: the title shows it, and nothing else changes.
6. Settings: set quality to Low, and the battlefield is softer but otherwise the same. Turn key hints off: no key chips anywhere. Reload: both are kept.
7. `npm run check` passes.
