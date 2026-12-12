# M12: Tutorial

## Context

The slice has no tutorial. A new player gets the briefing, the example defense and the hint bar (M11.1). Design-research §A.3 lists "steep learning curve, no tutorial" among the top complaints about games like this, tied with controls. M12 adds a guided first mission on River town in *Hold the line* (implementation-plan M12). It teaches one thing at a time, in the order the player meets it, and it changes nothing in the simulation.

What the code gives us:
- **The clock is the worker's.** `TickSchedule` runs at `SPEEDS` (0.5–4x) and can be paused, and `Flow` is the only one that pauses it (`clockRuns(screen)`). Snapshots stop while it's paused, and commands wait for the next step the worker runs.
- **Every command goes through one place.** `ToolHost.send` and the UI's actions in `start.ts` (`startAssault`, `blow`) call `sim.send`. The sim says no with a `commandRejected` event that carries the command.
- **The facts a lesson waits for are already in the picture:**
  - each own squad's `status` (moving, holding, pinned, routing …) and `suppression`, in `SquadView`
  - the enemy commander's reports (`intel`: `massing`, `attacking`)
  - `sectorTaken`, `waveArrived`, `strikeCalled`, `explosion`, `squadBroke`, `missionResolved`
  - the phase, the budget, the command points and the abilities' readiness, in the store
- **The camera can be steered** (`Renderer.lookAt`). The store has the camera's view in meters (`camera: WorldRect`), so a world area can be turned into a screen rectangle.
- **Missions are data,** checked by `harness mission check --all`, and the client bundles them by id in `start.ts`. The menu's copy is `content/menu.json`, checked by `parseMenu`.
- **The e2e tests drive the real game** through `data-*` attributes on the canvas and the HUD (`e2e/web.spec.ts`).

## Decisions

1. **The tutorial is its own mission on River town:** `content/missions/river-town-tutorial.json`, *Hold the line* with a smaller attack. River town's real mission is too long and too hard to teach on. The tutorial's mission is gentle and short:
   - one push at a time, from one road at a time
   - one sector meant to fall, so the player sees it happen and can take it back
   - enough command points at the start to cast all three abilities

   It isn't in the mission list. The title gets a **Tutorial** entry.
2. **The script is content:** `content/tutorial.json` holds the mission id, the seed, the mission it leads to (`river-town`) and the steps, in order. The text is hand-written and short, like the rest of the UI. `app/tutorial/script.ts` parses it and checks every name in it (units, structures, abilities, sectors, bridges, UI anchors) against the catalog, the map and the anchors the UI declares, as `parseMenu` does.
3. **A step is a card, an optional action, and an optional wait:**
   ```ts
   type Step = {
     id: string;
     text: string;
     show: Target;                 // what's highlighted, and where the camera goes
     when?: Fact;                  // skipped unless this holds (a sector was lost, a squad is alive)
     act: { kind: 'read' }         // a Next button
        | { kind: 'do'; order: OrderMatch; hint: string };
     then?: { until: Fact; max: number; watch: number };  // fast-forward, then watch
   };
   ```
   - `Target`: `{ kind: 'none' } | { kind: 'ui'; anchor } | { kind: 'sector'; sector } | { kind: 'bridge'; bridge } | { kind: 'point'; at } | { kind: 'squad'; unit } | { kind: 'massing' }` (the last massing report's point).
   - `OrderMatch`: an order kind, plus the unit, structure or ability, plus the sector its place or target lies in, where the step needs one (`{ kind: 'deploy', unit: 'mg_team', in: 'Old town' }`).
   - `Fact`: `{ kind: 'report'; report } | { kind: 'sectorTaken'; by; sector? } | { kind: 'squadStatus'; status } | { kind: 'impacts' }` (the step's own cast has landed) `| { kind: 'arrived' }` (the squad the step ordered holds) `| { kind: 'sectorLost' } | { kind: 'ownSquads'; unit? } | { kind: 'resolved' }`.
   - `max` (game seconds) ends the fast-forward even if `until` never comes. `watch` is how many game seconds run at 1x after it, before the next card stops the clock.
4. **The step runner is a pure state machine** in `app/tutorial/run.ts`:
   ```ts
   type TutorialState =
     | { kind: 'card'; step: number }                         // clock stopped, card up
     | { kind: 'sent'; step: number; command: Command }       // the order is on its way
     | { kind: 'fastForward'; step: number; since: number }   // until `until` or `max`
     | { kind: 'watching'; step: number; until: number }      // 1x, card down
     | { kind: 'done' };
   ```
   Its inputs are the facts from each snapshot and its events, the commands the player sends, Next and Leave. Its outputs are what the clock should do (stopped, 1x, fast) and the card to show. It holds no game state, and it never sends a command itself.
5. **The clock stays the client's, and `Flow` stays its only writer.** `Flow.hold(held)` stops the clock while a card is up. `clockRuns` becomes `clockRuns(screen) && !held`. Fast-forward is a new worker speed, `FAST_FORWARD = 8`, that isn't in `SPEEDS`, so the player can't pick it. While the tutorial runs fast or holds the clock, the speed keys and buttons do nothing. Pausing with a card up is a teaching aid, not a tactic, and only the tutorial has it.
6. **An order is done when the sim takes it.** A `do` step lets through only the commands that match its `OrderMatch`. A command that doesn't match is dropped before it reaches the sim, and the card shows the step's `hint`. A matching command starts the clock. If the first snapshot after it carries a `commandRejected` for that command, the card comes back with the sim's reason. Otherwise the step moves on. The commands are compared as JSON, since the event carries the command as it was sent.
7. **Locked means the dim and the gate.** In a `do` step, a dim layer covers the screen but for the target's hole and the card, and it eats the clicks outside the hole. The command gate (Decision 6) catches what the dim can't, such as a hotkey. The camera still pans and zooms. A `read` step dims but doesn't lock: the player may look around before Next.
8. **No step dead-ends.** Every wait has a `max`. A step that needs something the battle may not have (a lost sector to retake, a squad left alive) has a `when` and is skipped without it. Every step after the prep steps works with whatever defense the player has, because the prep steps are locked: the core of the defense is always the one the script asked for. The tutorial's mission gives enough command points for all three abilities.
9. **Highlights come from `app`.** The runner names a `Target`. `app/tutorial/` turns it into a screen rectangle:
   - a UI anchor from the element with that `data-tutorial` attribute
   - a sector, a bridge, a point or a squad from the map or the snapshot, through the store's camera
   
   It moves the camera there when the card opens and updates the rectangle when the camera moves. `ui/tutorial/` draws the dim, the hole and the card from the store. `render` gets nothing new.
10. **Leaving, restarting and the end:**
    - The card has **Leave tutorial**. Esc opens the pause menu as in any battle. Its quits discard the tutorial: there's no Continue for it.
    - **Restart** starts the tutorial again from the first step.
    - After `missionResolved`, the last cards sit over the debrief: the tier, why a sector fell, then **Play Hold the line**, which is `Flow.choose('river-town')`.
    - Finishing it is saved (`progress`). Until then, the title marks Tutorial as the place to start.
11. **The e2e test reads the cards.** The overlay carries `data-tutorial-step`, `data-tutorial-act` and the hole's rectangle. The test answers each step by its id. `?tutorial=fast` (test-only, like `?capture`) runs every `watch` at fast-forward too, so the test fits in a few minutes.

## The steps (first draft; written properly in Step 8)

The mission (Step 1) has three pushes:
- Main road onto Old town, with an APC
- North road onto North crossing, meant to fall
- a small one on the Forest track

Prep (every `do` but the last is locked):

| id | act | shows | teaches |
|---|---|---|---|
| `welcome` | read | none | River town, the enemy east of the river |
| `sectors` | read | West road, Church hill | sectors and own ground; keep these two |
| `objective` | read | ui `objective` | the objective and the timer |
| `budget` | read | ui `budget` | the budget; everything costs |
| `rifle` | do `deploy rifle_squad in Old town` | Old town | drag a zone; a squad holds it |
| `mg` | do `deploy mg_team in Old town` | the zone | the MG pins infantry; click a zone to add to it |
| `at` | do `deploy at_team in Old town` | Old town | the AT team stops armor; the APC comes down Main road |
| `garrison` | do `deploy rifle_squad` to a building | a building on Church hill | buildings protect who's inside |
| `engineers` | do `wire` North bridge | North bridge | engineers wire bridges, you blow them |
| `sandbags` | do `build sandbags in Old town` | the main bridge | structures; minefield and roadblock in one line |
| `free` | do `startAssault` | ui `start` | spend the rest, then start (unlocked: any prep command passes) |

The assault:

| id | act | then | teaches |
|---|---|---|---|
| `massing` | read, shows `massing` | until `report massing`, max 60 | the marker and the radio say where they'll push |
| `fire` | read, shows a squad | until `squadStatus pinned`, max 90 | suppression, pinned, routing |
| `points` | read, shows ui `abilities` | — | command points and what they buy |
| `barrage` | do `useAbility artillery_barrage` | until `impacts`, max 20, watch 5 | the barrage: wait, then shells |
| `drone` | do `useAbility recon_drone` | until `impacts`, max 15, watch 5 | the drone shows what's hidden |
| `airStrike` | do `useAbility air_strike` | until `impacts`, max 15, watch 5 | the air strike flies a line |
| `blow` | do `blow` North bridge, when `report attacking North crossing` | watch 5 | blowing a wired bridge |
| `fall` | read, when `sectorLost`, shows the sector | until `sectorTaken attacker`, max 120, watch 10 | a sector falling, and why |
| `retake` | do `assault` into the lost sector, when `sectorLost` and `ownSquads` | until `sectorTaken defender`, max 90 | ordering an assault; retaking |
| `advance` | do `advance`, when not `sectorLost` | until `arrived`, max 30 | ordering a squad |
| `speed` | read, shows ui `speed` | until `resolved` | speed; the rest is yours |

The debrief: `tier` (ui `medal`), `why` (ui `timeline`), `next` (ui `next`: **Play Hold the line**).

That's 25 cards. At about 20 s each plus five minutes of battle, the tutorial takes 12–15 minutes.

---

## Step 1: The tutorial's mission (content)

- **`content/missions/river-town-tutorial.json`:** *Hold the line*, keeping West road and Church hill, for 300 s.
  - A budget of about 1,200. All four units and three structures. The deploy sectors as in River town.
  - Three waves, as in the table above. Interval and sizes are set by the sweeps below.
  - Defender command points: start at the three abilities' cost together, and refill slowly.
  - The attacker keeps its artillery, so the enemy's telegraph shows up once.
  - Score tiers from `harness battle`, set low: a first-timer who follows the cards gets Bronze or Silver.
- **The scripted defense and its commands:** `content/missions/river-town-tutorial.defense.json` (what the locked prep steps place) and `river-town-tutorial.commands.json` (start, the three casts and the retake, at the ticks a player would roughly send them).
- **Tuning** with `harness battle --defense … --commands … --seeds 1..20 --ledger`:
  - A sector falls on most seeds, and North crossing is the one most often.
  - The player wins on most seeds. With only the locked defense and nothing in the assault, the player still reaches the debrief, win or lose.
  - The first massing report comes within 60 s of the start.
- **River test (`crates/sim/tests/river_tutorial.rs`):** at the script's seed with the scripted defense and commands:
  - a massing report before 60 s
  - a defender squad pinned before 120 s
  - a defender sector taken before 200 s
  - the mission resolved by the objective's end
- **Run:** `check:missions`, `test:fast`, `test:river`.

## Step 2: The script and its checks (`content/tutorial.json`, `app/tutorial/script.ts`)

- The types from Decision 3, as discriminated unions.
- `parseTutorial(json, { catalog, map, missions, anchors })` returns the script or the first problem, naming the step and the field.
  - Every unit, structure, ability, sector and bridge exists.
  - The mission and `next` are bundled missions.
  - Every `ui` anchor is one of `TUTORIAL_ANCHORS`.
  - Every `do` step in prep has its unit or structure in the mission's palette.
  - The mission's starting command points cover every `useAbility` step before the first refill.
- `TUTORIAL_ANCHORS` is a list in `state/` (shared by `ui` and `app`, like `state/keys.ts`).
- **Tests (`script.test.ts`):** the shipped script parses, and each check fails on a bad file with its message.
- **Run:** `test:fast`.

## Step 3: The runner (`app/tutorial/run.ts`, `app/tutorial/facts.ts`)

- **`facts.ts`:** `TutorialFacts` from a snapshot, the catalog and the events since the last one:
  - the phase and assault seconds
  - own squads with unit id, status and centroid
  - the sector holders, and the sectors the defender has lost since the start
  - the events the facts need: reports, `sectorTaken`, `explosion`, `commandRejected`, `missionResolved`
  
  `holds(fact, facts, step)` is pure.
- **`run.ts`:** the state machine from Decision 4.
  - `next()` and `leave()`.
  - `sent(command)` returns whether the gate lets it through (Decision 6).
  - `observe(facts)` moves states and returns `{ clock: 'held' | 'normal' | 'fast', card: TutorialCard | undefined }`.
  - Skipping by `when` happens when a step is reached, so the facts are those of that moment.
- **Tests (`run.test.ts`):**
  - A `read` step waits for Next.
  - A `do` step drops what doesn't match and shows the hint.
  - A matching command runs the clock, a rejection brings the card back with the reason, and no rejection moves on.
  - A wait ends at `until` or at `max`, then watches at 1x for `watch` seconds.
  - A step with an unmet `when` is skipped.
  - The shipped script runs to `done` on facts where nothing it waits for ever happens: every wait ends at its `max` and every conditional step is skipped.
- **Run:** `test:fast`.

## Step 4: Holding the clock and fast-forward (`app/flow.ts`, `bridge/protocol.ts`, `worker/`)

- **`protocol.ts`:** `FAST_FORWARD = 8`. The worker's `setSpeed` takes `Speed | typeof FAST_FORWARD`. `SPEEDS` doesn't change.
- **`Flow`:**
  - `hold(held)`: `clockRuns(screen) && !held` decides the pause.
  - `startTutorial()`: begins the tutorial's mission with the script's seed (not `deps.seed()`), straight to the battle without the briefing.
  - The quits from a tutorial don't suspend it (Decision 10).
  - `Screen`'s battle gets `mode: 'mission' | 'tutorial'`, so the pause menu and the debrief know which one they're over.
- **Speed:** `start.ts`'s `slower`/`faster` and the top bar's speed control do nothing while the tutorial holds or fast-forwards the clock. The top bar shows "Fast-forward" while it runs at 8x.
- **Performance:** measure the tutorial's mission at 8x in WASM. If the worker can't keep up, `MAX_CATCH_UP` already makes it slow down rather than stutter. Lower `FAST_FORWARD` if it reads badly.
- **Tests:** `flow.test.ts` (hold stops the clock, a menu over a held tutorial keeps it stopped, `startTutorial` skips the briefing, its quits don't suspend), `tickSchedule.test.ts` (8x).
- **Run:** `test:fast`.

## Step 5: The gate and the facts, wired (`app/tutorial/wire.ts`, `start.ts`, `connectSim.ts`)

- `start.ts` hands `ToolHost` and the UI's `send` a gated sim: `send(commands)` asks the running tutorial about each command, and forwards the ones it lets through. Without a tutorial it forwards everything.
- `connectSim` gains `onEvents(events)`. With the snapshot callback, `app/tutorial/wire.ts` builds the facts and calls `observe`. It carries out the result: `flow.hold`, `sim.setSpeed`, `view.setTutorial`.
- Keys: in a locked step, `perform` ignores actions other than `menu`, `cancel` and the expected one's palette slot or ability slot.
- **Tests:** `connectSim.test.tsx` gets the events callback. `tutorial/wire.test.ts`, with `FakeSimClient`: a dropped command never reaches the sim, and a card holds the clock.
- **Run:** `test:fast`, `test:e2e`.

## Step 6: Highlights and the card (`ui/tutorial/`, `app/tutorial/targets.ts`)

- **Anchors:** `data-tutorial="…"` on the elements the script names:
  - the objective panel, the budget, the palette's items (`palette.<id>`)
  - the start button, the command points, the ability bar's slots (`ability.<id>`)
  - the speed control, the radio handset
  - the debrief's medal, its timeline and its **Play Hold the line** button
- **`targets.ts`** (pure): `screenRect(target, facts, map, camera, viewport)`:
  - a sector's or bridge's bounding box
  - a point with a fixed radius
  - a squad's centroid
  - the massing point
  
  `cameraFor(target)` gives the point to look at. UI anchors are measured in the DOM by `wire.ts` after each render.
- **Store:** `tutorial: { kind: 'off' } | { kind: 'card'; card: TutorialCard; hole: Rect | undefined; locked: boolean } | { kind: 'running'; fast: boolean }`. Data and setters only.
- **`ui/tutorial/TutorialLayer.tsx`:**
  - the dim, with the hole cut out (`box-shadow` spread or an SVG mask), and a pulsing outline around the hole
  - the card, placed beside the hole so it never covers it: its text, *step n of m*, **Next** or the hint, and **Leave tutorial**
  - the `data-tutorial-*` attributes for the e2e test
  - while running fast, a small "Fast-forward" tag and no dim
- **Styles:** `ui/styles/tutorial.css` from the tokens. The card reuses the kit's `Panel` and `Button`.
- **Tests:** `targets.test.ts` (each target at two zooms and at the map's edge), `ui/tutorial/tutorial.test.tsx` (jsdom: the card, the hole, Next and Leave call their actions, the hint shows on a dropped command).
- **Run:** `test:fast`.

## Step 7: Menu, leaving and the end (`ui/menu/`, `ui/debrief/`, `app/progress.ts`, `state/keys.ts`)

- **Title:** a **Tutorial** entry above Missions, key `T`. Until the tutorial is finished, it's the first entry and is marked "Start here".
- **Pause menu over a tutorial:** Resume, Restart tutorial, Quit to title. No Continue afterwards.
- **Debrief over a tutorial:** the cards point at the medal and the timeline, then the last card points at **Play Hold the line**, which replaces Try again and Change the defense. It runs `Flow.choose('river-town')`, the briefing first as usual.
- **Progress:** `progress.ts` keeps `tutorial: 'done'` (persisted next to the medals) once the last card is reached.
- **Tests:** `menus.test.tsx` (the entry, its mark, the key), `debrief.test.tsx` (the button over a tutorial only), `progress` (done persists), `keys.test.ts`.
- **Run:** `test:fast`, `test:e2e`.

## Step 8: Writing the steps

- Write every card's text by hand, short: one idea, two sentences at most, and words the HUD uses (squad, zone, sector, command points).
- Play it through at least five times with different defenses and mistakes. Tune `max` and `watch` so nothing drags and nothing is missed. Check that the skipped steps read well without the ones they replace.
- Time it: 10–15 minutes for a first-timer who reads every card.
- **Run:** `test:fast`, `test:e2e`.

## Step 9: e2e test and a first playtest

- **`e2e/web.spec.ts`:** *The tutorial from the title to Play Hold the line*, at `?tutorial=fast`.
  - For each card, the test reads `data-tutorial-step` and `data-tutorial-act`.
  - On `read` it clicks Next.
  - On `do` it carries out the step by its id, in the hole's rectangle: a palette click and a drag, a building click, an ability click and a map click, or the start button.
  - It ends when **Play Hold the line** opens River town's briefing.
- A second test leaves at a step in prep and one in the assault, and checks that the title has no Continue.
- **Playtest:** one or two people who have never played go through it without help. Afterwards each one explains prep, the enemy's telegraphs, abilities and why a sector fell. What was unclear goes into `ideas.md`'s playtest findings, and anything that blocks gets fixed now.
- **Run:** `test:e2e`, then `npm run check`.

## Step 10: Docs

- `docs/architecture.md`, as-built notes: `app/tutorial/` (script, facts, runner, gate, targets), `Flow.hold` and `FAST_FORWARD`, the store's `tutorial`, `ui/tutorial/`, and the rule that the tutorial never sends a command itself.
- `content/README.md`: `tutorial.json`'s format, step by step.
- `CLAUDE.md`: the tutorial's river test in the test groups, and `?tutorial=fast`.
- `docs/implementation-plan.md`: mark M12 done.

---

## Order of work

Steps 1, 2 and 3 can be built side by side: the mission is content, and the script and runner are pure. Step 4 comes before 5, and 5 before 6. Step 8 needs 1–7. Step 9 needs 8.

## Risks

- **The commander doesn't go where the script hopes.** Steamroller picks its target from the defense. Locked prep makes the defense mostly the same each time, and `when`/`max` cover the rest. If North crossing rarely falls, make it weaker in the tutorial's mission (fewer deploy sectors near it, a bigger North road push), not by special cases in code.
- **Fast-forward is too fast to follow, or too slow to matter.** 8x is a guess. Each `watch` brings it back to 1x for the moment itself.
- **Prep commands wait for a step.** With the clock stopped, a deploy is applied only when the clock runs again. The runner runs it right after a matching command (Decision 6), so the zone appears at once.
- **The card hides what it's about.** The card is placed beside the hole and moves when the camera does. The layout test at three viewports (as in M11.1) covers it.
- **Tutorial text in content goes stale** when a unit or an anchor is renamed. `parseTutorial` fails the client tests if it does.

## Not in this milestone

- Tutorials for *Delay/demolish* or the large maps (M13). The bridges mission teaches blowing as it is.
- Hints in normal missions, such as a first-time tip on a squad breaking.
- Voice-over and sound cues for the cards (M11.4 brings the sound itself).
- Translations.
- Any change to the simulation: no tutorial commands, flags or events.

## Done when

- **Tutorial** on the title starts it. It can be left at any step, Restart starts it over, and it ends with **Play Hold the line**, which opens River town's mission.
- Each step from the list in implementation-plan M12 has a card, and the tutorial takes about 10–15 minutes.
- The runner's test plays the shipped script to the end on facts where nothing it waits for happens. No step dead-ends.
- The river test shows the tutorial's mission gives its lessons on cue with the scripted defense.
- Someone who has never played finishes it without help, and then explains prep, the enemy's telegraphs, abilities and why a sector fell.
- The e2e test plays it from the title to Hold the line.
- `npm run check` passes.

---

## As built (2026-12-04)

Steps 1–8 and 10 are built, and Step 9's e2e tests pass. The first-timer playtest (Step 9) is still to do. What changed from the draft above:

- **The mission:** the North road push comes first (6 rifle squads, 2 assault squads), then the Main road with the APC, then two rifle squads on the Forest track, 70 s apart. The commander's first target at 0 s depends on the seed only, not on the defense (checked with two defenses over seeds 1–12), so the script's seed decides it: the first push masses on North crossing at once and takes it at about 3:20. The seed is 26 (it was 4 until soldiers out of contact began to steer less often, which moved seed 4's fall to 4:53); of the seeds tried, 26 keeps the fall on time most often when the casts come earlier or later than scripted. Over seeds 1–20 with the scripted defense and commands, every seed is won, and a sector falls on 14 (North crossing on 8). Tiers: Silver 2,000, Gold 2,400, Platinum 2,700, Diamond 2,950. The scripted defense and commands, with 690 of the budget unspent, score 2,290–3,020 (Silver to Diamond, mostly Gold). Each point of budget spent is a point less, so a first-timer who spends it all should land near Bronze or Silver; the playtest will tell.
- **The casts come before the push:** aimed at the push on the bridge, the air strike broke it and North crossing held. On the gathering 70–90 s in, they teach the same thing and the push still goes in. So the ability cards come right after `massing` and `points`, and `contact` (pinned) comes after them.
- **28 cards, not 25:** `intel` was added; the objective and its timer are one card (`keep`); the engineers are two cards (`engineers` deploys them, `wire` sends them to the bridge, since a squad must exist before it's ordered); the garrison is the Town hall in Old town, where the fighting is. `front` waits for the fall, `fall` explains it, and `blow` comes after the fall (when the bridge is wired), so blowing it doesn't cut the push before it falls. `speed` comes before `retake`, and the retake and advance waits run at the player's pace: the battle often ends during them, and the debrief's cards come then.
- **Script format:** `show` is a list of targets (a palette item and a place on the map are two holes). Targets add `bridge`, `building`, `sectors` (a list), `squad` by unit or status, and `lost`. Facts add `wired`, `not` and `all`. Acts add `end` (the last card) and `others: drop | pass` (the free spend, the retake and the advance pass other commands). `then` adds `pace: fast | player`, and `until` is optional (a fixed wait).
- **The clock in prep:** a card in prep doesn't hold the clock, so a deploy shows at once and the order's "sent" state resolves on the next snapshot.
- **Locked means the gate and a click filter:** the dim takes no pointer events. A capture-phase listener refuses left clicks outside a locked card's holes, so the camera pans and zooms everywhere.
- **Small additions found in play:** each new card puts the armed tool away (an armed Engineers tool turned the click on the squad into another deploy); an `advance` or `assault` step also takes `relocate` (how a squad holding a zone moves); Enter on a card to read is Next; the holes are measured again when the selection or tool changes (the squad panel grows).
- **River town only:** the tutorial is offered on River town (the title hides it on another map).
