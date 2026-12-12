# ZeroLine — Implementation Plan: Vertical Slice

> Status: 2026-12-04. Step 4.
> Inputs: [design-research.md](design-research.md) (§F starter content, §G MVP scope) and [architecture.md](architecture.md).
> Each milestone below gets its own detailed plan before work on it starts. This document only fixes **order, scope and the definition of done**.

---

## Goal of the slice

Prove that **prep → watch → intervene** is fun against an enemy that shoots back, using dots.

**The slice is a success when** playtesters lose, understand *why* from the visuals alone, and want to retry with a different plan.

## Slice content

| Area | Content |
|---|---|
| Maps | *River town*: 3 bridges, 1 ford, about 8 sectors; the small map and the tutorial's (M12). Two large maps with many more troops on both sides (M13) |
| Player units (4) | rifle squad, MG team, AT team, engineers |
| Structures (3) | sandbag position, minefield, roadblock (plus garrisonable buildings from the map) |
| Abilities (3) | artillery barrage, recon drone, air strike, paid with command points |
| Enemy units (3) | rifle squad, assault squad, light armor |
| Enemy doctrine (1) | *Steamroller*, with telegraphing |
| Objectives | *Hold the line* (timer), *Delay/demolish* (blow the bridge) |
| Flow | skirmish: briefing → prep → assault → debrief; speed controls 0.5x–4x (no pause as a tactic: the pause menu, M11.1, stops the clock but gives no orders); score tiers; quick restart |
| Scale | 1,000–3,000 agents |

**Not in the slice:** co-op, civilians, campaign, map generator, in-game editor, intel/recon forecast in prep, mission modifiers.

---

## Milestones

Each milestone ends in something runnable or testable. `npm run check` passes at the end of every milestone.

### M0: Project skeleton
Set up the Rust workspace (`sim`, `sim-wasm`, `harness`), the client (Vite, React, PixiJS), the Electron shell, the WASM build with generated TypeScript types, and the npm scripts.
**Done when:** a blank game screen loads in the browser and in Electron, and it shows a value computed by `sim.wasm` in a worker.
**Plan:** [plans/m0-skeleton.md](plans/m0-skeleton.md)

### M1: Simulation core and dots on screen
Build the core building blocks (IDs, math, rng, clock, events, grid, spatial hash), plus `World`, `pipeline`, the `Sim` API, snapshot packing, the worker tick loop, speed control, and an agent layer that interpolates between snapshots.
**Done when:** 3,000 dots wander at 60 FPS in the browser, speed control works, and the native-vs-WASM determinism test passes.
**Plan:** [plans/m1-sim-core.md](plans/m1-sim-core.md)

### M2: Map import and terrain
Build the Tiled importer (`harness import-map`) with validation, `MapDef`, the terrain grid, the sector graph, destructibles, the terrain layer, and the camera (pan/zoom). Make a blockout of *River town*.
**Done when:** River town is drawn in Tiled, imported, and rendered. A deliberately broken map gives readable importer errors.
**Plan:** [plans/m2-map-terrain.md](plans/m2-map-terrain.md)

### M3: Content and movement
Load and validate content (unit definitions first). Add squads, movement classes, cached flow fields, steering and separation, and a debug "move squad" command. Blowing a bridge (debug command) updates the map and rebuilds the affected flow fields.
**Done when:** squads of different movement classes path across River town through bridges and the ford, and they reroute after a bridge is blown.
**Plan:** [plans/m3-content-movement.md](plans/m3-content-movement.md)

### M4: Vision and combat
Add line of sight on the grid, fog per side, target selection, fire resolution, suppression, hits and deaths. Render tracers, impacts and the fog layer.
**Done when:** two forces placed by a test setup fight across the river. Results look plausible and are deterministic. Buildings and forest block sight. Scenario tests cover basic matchups (for example MG vs. rifle squad).
**Plan:** [plans/m4-vision-combat.md](plans/m4-vision-combat.md)

### M5: Squad behavior and morale
Build the squad state machine (hold, advance, in contact, assault, fall back, routed), agent tactics (cover, firing, fleeing), morale with breaking and routing cascades, and garrisoning buildings. Suppressed and routing dots get distinct visuals.
**Done when:** squads take cover, get pinned, break and stream back visibly. A scenario test shows a suppressed squad losing a fight it would otherwise win.
**Plan:** [plans/m5-behavior-morale.md](plans/m5-behavior-morale.md)

### M6: Prep phase and player orders
Add the `Phase` enum, the command pipeline with validation and rejection feedback, and the prep budget. Add the player units and structures from content. Add tools (deploy a squad to a zone, draw a zone, place a structure) and the React prep UI (palette, budget, start-assault button).
**Done when:** the player can build a full defense of River town with the budget and start the assault, and invalid placements are rejected with a reason.
**Plan:** [plans/m6-prep-orders.md](plans/m6-prep-orders.md)

### M7: Territory and momentum
Add sector control, forward rally points, supply, and the momentum meter. Render the territory wash over the map.
**Done when:** a sector that falls visibly changes color, enemy reinforcements arrive from it faster, and momentum speeds up the next wave. A scenario test shows a sector retaken early stopping the snowball.
**Plan:** [plans/m7-territory-momentum.md](plans/m7-territory-momentum.md)

### M8: Enemy commander
Add the `Doctrine` trait, `CommanderView`, shared sector scoring, and *Steamroller* (waves, axis choice, reserve commitment). Add telegraphing: visible staging and radio-chatter events in the UI (the pre-bombardment moved to M9). Give the three enemy unit types (built in M3–M4) their role in the attack.
**Done when:** the AI attacks River town in waves that the player can see coming. A scripted defense that read the doctrine wins more often than one that didn't, across seeds.
**Plan:** [plans/m8-enemy-commander.md](plans/m8-enemy-commander.md)

### M9: Abilities and command points
Add command points, which build up during the assault. Add the ability runner with effect primitives, warning circles and cooldowns, the three player abilities as content, the targeting tool and the ability bar. Enemy artillery uses the same system, starting with *Steamroller*'s pre-bombardment of its target while a push gathers (moved here from M8).
**Done when:** barrage, recon drone and air strike work from content alone, with telegraphs and costs. The enemy's artillery uses the same code path.
**Plan:** [plans/m9-abilities.md](plans/m9-abilities.md)

### M10: Objectives, score and mission flow
Add *Hold the line* and *Delay/demolish* (engineers wire the bridge; the player chooses when to blow it), a squad tool for the `advance` and `assault` orders (moved here from M8/M9), win/lose, score tiers (Bronze → Diamond), and the screen flow: briefing → prep → assault → debrief. The debrief shows what broke and where. Restart takes one click.
**Done when:** both objectives can be played start to finish. Restarting takes under 3 seconds, and the debrief explains the loss.
**Plan:** [plans/m10-objectives-flow.md](plans/m10-objectives-flow.md)

### M11: Slice content and balance
Split into four stages, built in order. Each ends with `npm run check` green and can be committed on its own. Plans are written per stage (`plans/m11-1-….md`, …) when the stage starts.

**Done when (all of M11):** the performance budget is met, a full mission takes 10–20 minutes, balance sweeps show both a clear win path and a clear loss path, and the slice looks and sounds like a game rather than a prototype.

#### M11.1: Menus and UI
Add the screens around the mission flow: main menu, mission select, settings (volume, key hints, quality), pause, and the end-of-mission return path. Bring the in-mission UI to its final shape: palette, budget, ability bar, briefing, debrief, rejection messages and UI text, all hand-written and short. Layout and behavior only; final art comes in M11.3.
**Done when:** a player can start the game, pick River town, play it, and return to the menu without touching the URL or a dev tool. Every screen is reachable and none dead-ends.
**Plan:** [plans/m11-1-menus-ui.md](plans/m11-1-menus-ui.md)

#### M11.2: River town and balance
One balance pass over map and numbers together (it merges the former sector-tuning and unit-tuning stages, because each changes what the other should be).
- **Tools:** a per-unit and per-ability ledger in `harness battle`, content overrides and `harness sweep`, and one forced-axis mission per entry road.
- **Rule fixes:** AT teams fight armor (target choice, reach), and the bridge blast spares the engineers who wired it. Both were found in the first playtest and in M10.
- **The map:** finish River town. Roads become Tiled polylines at any angle, the West road sector gets a village, and sectors, rally and staging points, bridges and cover change where the forced-axis sweeps point.
- **Numbers:** tune units, structures, the three player abilities and the enemy's artillery, *Steamroller*, waves and score tiers, all in `content/*.json`.
- **The example defense:** ship it in the first mission (see design-research §A.3).
- **Performance:** check the budget at 3,000 agents (`cargo bench`, WASM) and fix what exceeds it.

**Done when:**
- Every sector can be the enemy's main axis and is defensible.
- The example defense wins at Bronze or better on most seeds, and doing nothing loses.
- Sweeps show a clear win path and a clear loss path, and the debrief names a different cause of loss on at least two different axes.
- No unit or ability is dominant or useless.
- A full mission takes 10–20 minutes.
- The tick stays within 12 ms at 3,000 agents in WASM.

**Plan:** [plans/m11-2-balance.md](plans/m11-2-balance.md)

#### M11.3a: Vector maps and map editor
Replace Tiled with a custom editor and draw maps as vectors. Maps are authored as smooth roads, terrain polygons, hills and rectangles for houses and bridges (`maps-src/*.map.json`), compiled by `crates/map-source` into the simulation's grids and a display list, and drawn in the MapTiler Basic look with contour lines on hills. The editor (`npm run editor`) has a game-accurate preview, and Claude can author maps through the same file format and `harness map` (`new`, `check`, `preview`, `describe`). River town moves over with its bridges, ford and points unchanged. It comes before the art pass because the art pass restyles the map this stage redraws.
**Done when:** River town is built from the new format and passes its river, slow and balance tests; nothing on the battlefield, minimap or mission cards is pixelated; a new map can be made in the editor and played; Claude can make one from the CLI; Tiled and its importer are gone.
**Plan:** [plans/m11-3a-map-editor.md](plans/m11-3a-map-editor.md)

#### M11.3b: Map and mission editor
Make the editor a complete author tool:
- tracing images
- your own maps opened and saved, with the shipped ones protected
- bridges where a road crosses water
- missions for any map, made in the editor and through `harness mission`
- Save as, rename and delete
- resize
- crash recovery
- box select, copy and paste, rotate and scale
- sight, route and vehicle views
- gameplay warnings
- help
- an e2e test per flow

**Done when:** a new map can be traced from an image and given a mission in the editor or from the CLI, then played from the game's menu; River town can't be opened or saved there; and `npm run check` passes.
**Plan:** [plans/m11-3b-editor-missions.md](plans/m11-3b-editor-missions.md)

#### M11.3c: Unit markers, vehicle sprites and the massing marker
Make the battlefield readable before the art pass:
- **Infantry markers:** foot troops stay dots. The client picks a look by unit id. The rifle squad is the plain default. The MG team, the AT team, the assault squad and the engineers each get a small silhouette above the dot: a machine gun on a bipod, a launcher tube, a submachine gun or a spade. Any unit the client doesn't know is a plain dot.
- **Vehicle sprites:** vehicles turn at their movement class's own rate. Heading and bearing go into the snapshot. The bearing is derived when the snapshot is packed: toward the aimed target, else the heading. Each vehicle type is drawn as a hull sprite with a turret that snaps to its target, ready for an APC texture.
- **The massing marker:** the massing and attack arrows are redrawn in screen pixels, with a military assembly-area outline instead of the broad, pulsing arrow.

**Done when:**
- Every infantry type but the plain rifle squad is told apart by its marker.
- The light armor faces where it drives, and its turret points at its target.
- The massing marker keeps its size at every zoom.
- Both River town missions still meet their targets.
- `npm run check` passes.

**Plan:** [plans/m11-3c-unit-looks.md](plans/m11-3c-unit-looks.md)
**Status:** done, 2026-12-03.

#### M11.3d: Own ground, the APC, zones that follow, map symbols and strike visuals
Finish readability before the art pass:
- **Own ground:** sectors the player holds get no wash in play. The editor keeps its washes.
- **The APC:** the light armor with the autocannon becomes the APC (`apc`).
- **Zones that follow:** zones show in the battle again. A squad ordered from its zone to open ground takes the zone with it, unless the point is in a building or another zone.
- **Map symbols:** zoomed out, squads show as NATO symbols, one per unit type, stacked per zone. Clicking a symbol selects its squad.
- **Strike visuals:** artillery shells come down onto their impacts, a plane flies the air strike, and the recon drone flies in, circles and flies out.

**Done when:**
- Each of the five works in play on River town.
- Both River town missions still meet their targets.
- `npm run check` passes.

**Plan:** [plans/m11-3d-symbols-zones-strikes.md](plans/m11-3d-symbols-zones-strikes.md)
**Status:** done, 2026-12-03.

#### M11.3: Art pass
Replace placeholder visuals: the River town map (terrain, water, bridges, buildings, forest), unit and structure sprites for both sides, the visual states from M5 (suppressed, pinned, routing) and the territory wash. Ability and effect visuals: telegraphs, impacts, smoke, tracers, explosions, bridge blow. Colors and shapes stay readable at 3,000 dots.
**Done when:** the whole mission is played with final art and no placeholders remain. Suppressed and routing dots, telegraphs and fog are still readable at full density, and the frame rate holds.

#### M11.4: Sound effects
Add an audio layer driven by `PresentationEvent`s, with no input into the simulation. Cover fire, impacts, deaths, ability warnings and strikes, bridge blow, radio chatter and staging cues, UI clicks, and phase changes. Add a volume control to settings (M11.1). Music is out of scope beyond placeholder slots.
**Done when:** every `PresentationEvent` that matters to the player has a sound or a deliberate silence. Thousands of simultaneous events stay within a voice limit and don't clip. Muting and volume persist.
**As built:** `client/src/audio/` (a pure `Mixer`, and `AudioOut` over Web Audio), wired by `app/sound.ts`. `content/sounds.json` maps cues (`shot:<weapon>`, `killed:<unit>:<own|enemy>`, `command:<order>`, `ui:<action>`) to sounds, and a cue set to `null` is a deliberate silence. The sound effects are generated placeholders (`tools/sounds/`). The music's `menu`, `prep`, `assault` and `debrief` slots each play a random track from a VHS pack (`content/sounds/CREDITS.md`). Settings have Master, Effects and Music volumes and Sound on/off.
**Plan:** [plans/m11-4-sound.md](plans/m11-4-sound.md) (written after the build; read its *Extending it* section before adding a sound)
**Status:** built 2026-12-06. Not yet tuned by ear or run in e2e, and the music's license is still to check.

### M12: Tutorial
A guided first mission, reached from the main menu, on River town in *Hold the line*. It teaches the fundamentals one at a time, in the order the player meets them:
- reading the map: sectors, own ground, the objective and the timer
- prep: the budget, deploying a squad to a zone, what each of the four units is for, structures, garrisoning a building
- starting the assault and reading it: the massing marker and the radio, suppression, pinned and routing squads, a sector falling
- intervening: command points and the three abilities, ordering a squad to advance or assault, retaking a sector
- the end: win or lose, score tiers and the debrief

Each step runs the same way:
1. **Pause:** the clock stops and the game shows a short, hand-written text.
2. **Highlight:** the game points out what the player can or must do: a UI element, a map area or a squad. The rest of the screen is dimmed and, where the step needs one action, locked.
3. **Act:** the player does it. A step that needs an action waits for the matching `Command`.
4. **Fast-forward:** the game runs at high speed until the effect can be seen (the squad has arrived, the barrage has landed, the sector has fallen), then slows to normal speed so the player watches it happen.

The steps are data (content JSON): text, a highlight target, the action to wait for and the condition that ends the fast-forward. The enemy's waves and seed are fixed, so each lesson's moment comes on cue. Pause and speed are client clock, not game state, so the simulation stays unchanged and deterministic.
**Done when:**
- The tutorial is reached from the main menu, can be left at any step, and ends on a screen that offers *Hold the line* on River town.
- Every step can be completed whatever the player did before. No step dead-ends.
- It covers every item in the list above and takes about 10–15 minutes.
- Someone who has never played finishes it without help and can then explain prep, the enemy's telegraphs, abilities and why a sector fell.
- An e2e test plays it from start to finish.
- `npm run check` passes.

**Plan:** [plans/m12-tutorial.md](plans/m12-tutorial.md)
**Status:** built, 2026-12-04 (see the plan's *As built*); the playtest with someone who has never played is still to do.

### M13: Two large maps
Two large maps, each with its own *Hold the line* mission, so the playtest has River town as the small tutorial map and two large maps with many friendly and enemy troops. They're made with the editor and `harness map` / `harness mission` (the `map-design` and `mission-design` skills).
- **Size and troops:** several times River town's area, more sectors and entry roads, a larger budget and many more squads on both sides, up to the slice's 3,000 agents at the peak.
- **Two characters:** the maps differ in what they test, for example a wide front with several crossings against a dense town with hills. The plan picks them.
- **What large maps need:** fix what a larger map exposes. Likely candidates: the enemy commander picking between many axes and pushing on more than one, camera, minimap and map symbols at a long front, flow-field and line-of-sight costs on a larger grid, and the prep UI with many squads.
- **Balance:** each mission tuned with `harness battle` and `harness sweep` like River town in M11.2.

**Done when:**
- Both maps are in mission select and are played from start to finish.
- `check:maps` passes, with no gameplay warnings on either map.
- `check:missions` passes for both missions.
- Each map's example defense wins at Bronze or better on most seeds, doing nothing loses, and sweeps show more than one way to lose.
- The tick stays within 12 ms in WASM at each mission's peak agent count.
- A full mission takes 15–25 minutes.
- `npm run check` passes.

**Status:** Hochdorf built, 2026-12-05. The map comes from OpenStreetMap ([tools/osm-map](../tools/osm-map/README.md)). Maps can now be up to 1,536 cells a side. The mission is *Hold the line* with a 15,000 budget, 3,820 attackers and about 4,500 agents at the peak. The commander can push on several axes (`axes` in `doctrines.json`; Hochdorf's `broad_front` uses 3). Performance: [performance/m13-hochdorf.md](performance/m13-hochdorf.md). Still to do there: a full mission takes 35 minutes of game time (about 18 at 2×), longer than 15–25.

Linthal built, 2026-12-06, also from OpenStreetMap: the Linth valley from Hätzingen down to Linthal, 2,048 × 1,134 m, turned so the villages run diagonally, with hills drawn on both sides of the valley floor and closing it past Linthal (`valley` in its hand file). The enemy comes down the valley from Glarus; once Betschwanden falls, a second front opens on the Schwettiberg (`attack.fronts`, held waves released at once) and comes over Braunwald. The player keeps Linthal for 21½ minutes (budget 9,000, 22 waves). Its enemy is the second doctrine, *Recon in force* (`recon_in_force`, `"plan": { "kind": "probe" }`): each front probes forward with small groups, then masses everything opposite the spot that resisted least. The push both doctrines run is now shared (`ai/push.rs`). A wave arrives at a forward sector only where the player doesn't see its rally point. The example defense wins 27 of 40 seeds; it loses either to the valley push straight into Linthal or to the flank coming down through Stachelberg and Ennetlinth, between minutes 18 and 21. About 4,000 agents at the peak, 2.9 ms a tick in WASM. Performance: [performance/m13-linthal.md](performance/m13-linthal.md).

### M14: Playtest and polish
Run playtests with 3–5 people on all three maps, starting with the tutorial. Collect what was unclear. Fix readability issues (visual states, telegraphs, UI text) and adjust audio (the basics are in M11.4). Ideas for after the slice go into [ideas.md](ideas.md).
**Done when:** the success criterion of the slice is met, or the playtest findings are written down with a decision on what to change.

### M15: Ability assets
The first iteration of [Abilities come from assets on the map](implemented-ideas.md#abilities-come-from-assets-on-the-map). Each ability comes from a building on the map:
- the artillery barrage from an **Artillery gun**, which has a range, a reload and 5 barrages of ammo;
- the recon drone from a **Drone station**;
- the air strike from an **Air control post**. Its plane flies in from an **air entry** at the map's edge, where AA can stand later.

Both sides follow these rules. The enemy's guns are placed by the mission and hidden by fog. Command points go away: assets, reload and ammo are the limits. Shells fly from their gun on an arc, and enemy shells come out of the fog.
**Done when:**
- The player places the three buildings in prep, and each ability can be cast only from a ready asset: in range and with ammo for the barrage. The ability bar and the targeting preview show which assets are ready, the ammo and the range.
- Destroying a gun, a station or a post takes its casts away, and engineers can rebuild it.
- The air strike's plane comes from the nearest air entry, and its bombs fall when it arrives.
- The enemy's barrage comes from its own guns, within range and ammo.
- Every mission and the tutorial work without command points.
- River town's balance targets hold again.
- `npm run check` passes.

**Plan:** [plans/m15-ability-assets.md](plans/m15-ability-assets.md)
**Status:** implemented, 2026-12-08 (see the plan's *As built*). The user's checks: `npm run check`, `test:slow`, `test:river`, `test:balance`, `test:determinism`, `test:e2e`.

### M16: Mortar team and AT gun
Two new defender units, sold in prep:
- the **Mortar team** ([Mortar team](implemented-ideas.md#mortar-team)): one tube served by a crew of three. It fires by itself, one shell at a time, over cover at enemies its side sees. It has a minimum range, a shell flight time and less range than the artillery barrage;
- the **AT gun** ([AT gun](implemented-ideas.md#at-gun)): placed in prep facing a direction and never moves again. It fires only inside its front arc, and a shield covers it from the front.

**Done when:**
- The player buys both in prep and places the AT gun with a facing.
- The mortar shells what the other squads spot, holds fire inside its minimum range, near its own squads and while it moves, and fires slower as its crew falls.
- The AT gun holds a road against tanks from the front and dies when flanked or shelled.
- `npm run check` passes.

**Plan:** [plans/m16-mortar-at-gun.md](plans/m16-mortar-at-gun.md)
**Status:** implemented, 2026-12-08 (see the plan's *As built*). The user's checks: `npm run check`, `test:slow`, `test:river`, `test:balance`, `test:determinism`, `test:e2e`.

### M17: Enemy commander overhaul
The enemy commander gets doctrines built from data slots (target, timing, method, support, traits), which makes mixing them cheap. A mission lists doctrine phases in order and can end on a pool; from a pool the commander picks by situation. The commander also:
- learns what it saw, by unit type;
- remembers its losses;
- watches the defender's strikes;
- adapts mid-push;
- uses a drone and an air strike;
- picks each wave's entry.

New doctrines: *Hammer and anvil*, *Armored thrust*, *Feint*, *Cooldown hunter*, *Infiltrator*, *Siege* and *Broad front*. Reports stay true. New report kinds and map marks, radio lines with personality, and a debrief section keep it readable. A seeded wave generator is the groundwork for endless mode.

**Done when:**
- *Steamroller* and *Recon in force* play exactly as before (same outcomes over the same seeds).
- Each new doctrine is beatable by a defense that reads its reports.
- An endless test mission stays varied over 20+ waves.
- The tick stays within 12 ms.
- `npm run check` passes.

**Plan:** [plans/m17-commander-overhaul.md](plans/m17-commander-overhaul.md)
**Status:** implemented, 2026-12-10 (see the plan's *As built*). The user's checks: `npm run check`, `test:slow`, `test:river`, `test:determinism`, `test:e2e`.

### M18–M23: Air and anti-air
Six milestones that put aircraft in the simulation and give both sides AA and air abilities. The decisions and the shared model are in [plans/air-and-anti-air.md](plans/air-and-anti-air.md); each milestone gets its own plan when work on it starts.

### M18: Aircraft and the first AA
Aircraft become sim entities with a position, health and a flight (`content/air.json`, a new `air` system). Weapons can reach the air (`targets`, an `air` block with range, ceiling and tracking). The air strike's plane and the recon drone fly as aircraft. New units: **AA team**, **Flak tank**, **SAM carrier** and **AA gun**. A damaged aircraft's bombs scatter; a destroyed one cancels the rest of its strike and crashes.
**Done when:**
- AA shoots down the air strike's plane and the recon drone, which stops the bombs or ends the reveal.
- The Flak tank kills helicopters and drones but struggles against jets; the SAM carrier kills jets.
- Aircraft are drawn from the snapshot, with AA fire, smoke, the fall and a crash wreck.
- `harness battle --ledger` shows sorties, losses and AA kills.
- The tick stays within 12 ms.
- `npm run check` passes.

**Plan:** [plans/m18-aircraft-aa.md](plans/m18-aircraft-aa.md)
**Status:** implemented, 2026-12-11 (see the plan's *As built*). The user's checks: `npm run check`, `test:slow`, `test:river`, `test:determinism`, `test:e2e`.

### M19: Air search radar and SAM battery
The **Air search radar** structure: a side tracks enemy aircraft within its range, gets an early-warning radio line, and its AA in coverage fires farther. The **SAM battery**, an emplaced launcher with full range only while a radar covers it. Coverage rings in prep, and known enemy AA along an air ability's flight path while it's aimed. Crash wrecks look broken: a downed aircraft's wreck is missing pieces, with 2–3 of them scattered around it.
**Done when:** without a radar, enemy aircraft show and are fired on only near own soldiers; with one, from far out. The SAM battery's range follows its radar. A crashed bomber or drone reads as broken apart, not as a whole silhouette. `npm run check` passes.

**Plan:** [plans/m19-radar-sam.md](plans/m19-radar-sam.md)
**Status:** implemented, 2026-12-11 (see the plan's *As built*). The user's checks: `npm run check`, `test:slow`, `test:river`, `test:determinism`, `test:e2e`.

### M20: The strike family
**Rocket strike**, **Dumb bomb**, **Guided bomb** and **Cruise missile**, with a new impact place `largest` (the heaviest vehicle seen, else the densest group).
**Done when:** each can be cast and shot down, the guided bomb finds a vehicle that moved in its zone, and `npm run check` passes.

**Plan:** [plans/m20-strike-family.md](plans/m20-strike-family.md)
**Status:** implemented, 2026-12-12 (see the plan's *As built*). The user's checks: `npm run check`, `test:slow`, `test:river`, `test:determinism`, `test:e2e`.

### M21: Loiter and sensing
**AWACS**, **Armor radar sweep**, **Loitering munition** and **Fighter cover** (fighters that shoot enemy aircraft over an area).
**Done when:** each works as its idea says, the AWACS's reveal ends when it's shot down, fighter cover downs enemy aircraft in its area, and `npm run check` passes.

**Plan:** [plans/m21-loiter-sensing.md](plans/m21-loiter-sensing.md)
**Status:** implemented, 2026-12-12 (see the plan's *As built*). The user's checks: `npm run check`, `test:slow`, `test:river`, `test:determinism`, `test:e2e`.

### M22: Helipad, helicopters and drops
The **Helipad** structure; the **Gunship**, **Airlift** (an own squad flown to a spot, lost with its helicopter) and **Paratroopers** (a real squad on landing).
**Done when:** each can be cast and shot down, airlifted and dropped squads take orders on landing, and `npm run check` passes.

**Plan:** [plans/m22-helicopters-drops.md](plans/m22-helicopters-drops.md)
**Status:** implemented, 2026-12-12 (see the plan's *As built*). The user's checks: `npm run check`, `test:slow`, `test:river`, `test:e2e`.

### M23: The commander's air war and missions
The enemy commander remembers the defender's AA, scores the threat along a flight path, shells AA and radars before an air cast, escorts its pushes with its own AA, and casts the new abilities. The shipped missions that get air and AA are decided with the user and balanced.
**Done when:** the commander loses fewer aircraft to AA it has seen than to AA it hasn't, the chosen missions hold their balance targets, and `npm run check` passes.

**Plan:** [plans/m23-air-war.md](plans/m23-air-war.md)
**Status:** implemented, 2026-12-12 (see the plan's *As built*). The user's checks: `npm run check`, `test:slow`, `test:river`, `test:e2e`.

### M24–M28: Reinforcements, the command post and FOBs
Five milestones that let both sides spend a new currency, **Supplies**, on fresh squads during the assault. Supplies are earned by kills, and unspent prep budget carries over. The decisions and the shared model are in [plans/reinforcements-and-bases.md](plans/reinforcements-and-bases.md); each milestone gets its own plan when work on it starts.

### M24: Supplies and the command post
Command points are removed. Supplies replace them: unspent prep budget carries over, and each enemy killed pays a share of its cost. Every mission places a **command post** in a kept sector, and losing it loses the mission. The player recruits the prep units from it during the assault (a panel, then click a point or drag a zone), with limits and cooldowns.
**Done when:** a squad bought in the assault spawns at the command post and walks to its target; kills raise Supplies; a destroyed command post loses the mission; every mission has one; `npm run check` passes.

**Plan:** [plans/m24-supplies-command-post.md](plans/m24-supplies-command-post.md)
**Status:** implemented, 2026-12-12 (see the plan's *As built*). The user's checks: `npm run check`, `test:slow`, `test:river`, `test:e2e`.

### M25: FOBs
Up to two **FOBs**, placed in prep or built by engineers in the assault for Supplies. A bought squad spawns at the active FOB nearest its destination. A FOB is inactive while the enemy holds its sector. Routed squads rally at FOBs and the command post.
**Done when:** squads spawn at the nearest active FOB by path, not at one in a lost sector; engineers can't build a third; `npm run check` passes.

### M26: Replacements
Refill an understrength squad for Supplies. The new soldiers spawn at the nearest base and join their squad.
**Done when:** a refilled squad keeps its identity, zone and order; vehicles can't be refilled; `npm run check` passes.

### M27: The commander, bases and Supplies
The enemy commander targets seen FOBs and the command post, and it earns Supplies and buys squads at its entries through a `recruit` doctrine slot. This is endless mode's economy.
**Done when:** *Steamroller* and *Recon in force* play as before; the endless debug mission stays varied over 20+ waves within 12 ms; `npm run check` passes.

### M28: Missions and balance
Every mission's bounty, limits and the attacker's buying are tuned, and the tiers are set again. The tutorial teaches recruiting.
**Done when:** the missions hold their balance targets and `npm run check` passes.

---

## Order and dependencies

```
M0 → M1 → M2 → M3 → M4 → M5 → M6 → M7 → M8 → M9 → M10 → M11 ─┬→ M12 ─┬→ M14
                          │                   ▲                 └→ M13 ─┘
                          └── M6 (prep UI) can start in parallel with M5
```

M12 and M13 don't depend on each other and can be built in either order. The playtest (M14) needs both. M15 (ability assets) is the first milestone after the slice; it needs no playtest result.

Air and anti-air: M18 → M19 → M20 / M21 / M22 (in any order) → M23. M18 needs M15's assets and M16's emplaced units; M23 needs M17's commander.

Reinforcements: M24 → M25 → M26 → M27 → M28. M26 needs only M24 and can come before M25. M27 needs M17's commander and M25's bases.

The riskiest questions are answered early:
- simulation performance and determinism (M1)
- whether combat reads well as dots (M4–M5)
- whether territory recreates the snowball of an infection (M7)
- whether the AI is legible (M8)

---

## Dropped, implement later

Features that were planned for a milestone and moved out of the slice. Each one says where it came from and what it needs.

### Ammo & Reloading
Soldiers carry limited ammo: firing uses it, an empty weapon reloads, and a squad out of ammo stops firing. Supply refills ammo in supplied sectors, and a resupply ability (design-research §B.6) refills it in an area. The snapshot shows a squad that's low or out.
**Why dropped:** M4 moved ammo to M7. M7 makes supply work through morale only ([plans/m7-territory-momentum.md](plans/m7-territory-momentum.md)), because a per-soldier resource and a resupply loop aren't needed to show the snowball.
**Revisit:** after M14's playtest, if fights drag on or defenses never wear down.

### Smoke
A `Smoke { radius, seconds }` step: an effect that blocks sight and line of fire where it lies. The player can use it to screen a withdrawal. *Steamroller* lays it on the target before a push launches (design-research §B.5's "smoke screen before the assault").
**Why dropped:** M4, M5 and M8 left it for M9. M9 ([plans/m9-abilities.md](plans/m9-abilities.md)) builds only the slice's three abilities. Smoke needs fog and `line_clear` to read effects, plus a doctrine rule for when to use it, and *Steamroller* is already telegraphed three ways (the gathering, the radio, the barrage).
**Revisit:** in M11 if River town's attacker can't cross a defended bridge, or after M14's playtest. It's one `EffectKind` and one step on M9's runner.

### Reinforcements in the assault
Spending command points on a fresh squad during the assault: a reserve deploy at an own rally point (design-research §B.6, *Reserve deploy*).
**Why dropped:** M6 and M7 left it for M9. M9's command points buy the slice's three abilities. A deploy needs its own rules (where a squad may arrive, what it costs next to a barrage) and competes with them for the same points.
**Revisit:** after M14's playtest, if defenses run dry before the last wave. It's a `spawnSquad` step or a `deploy` order in the assault.
