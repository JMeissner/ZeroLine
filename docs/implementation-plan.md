# ZeroLine — Implementation Plan: Vertical Slice

> Status: 2026-11-29. Step 4.
> Inputs: [design-research.md](design-research.md) (§F starter content, §G MVP scope) and [architecture.md](architecture.md).
> Each milestone below gets its own detailed plan before work on it starts. This document only fixes **order, scope and the definition of done**.

---

## Goal of the slice

Prove that **prep → watch → intervene** is fun against an enemy that shoots back, using dots.

**The slice is a success when** playtesters lose, understand *why* from the visuals alone, and want to retry with a different plan.

## Slice content

| Area | Content |
|---|---|
| Map | *River town*: 3 bridges, 1 ford, about 8 sectors |
| Player units (4) | rifle squad, MG team, AT team, engineers |
| Structures (3) | sandbag position, minefield, roadblock (plus garrisonable buildings from the map) |
| Abilities (3) | artillery barrage, recon drone, air strike, paid with command points |
| Enemy units (3) | rifle squad, assault squad, light armor |
| Enemy doctrine (1) | *Steamroller*, with telegraphing |
| Objectives | *Hold the line* (timer), *Delay/demolish* (blow the bridge) |
| Flow | skirmish: briefing → prep → assault → debrief; speed controls 0.5x–4x (no pause); score tiers; quick restart |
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
Finish River town (art pass, sector tuning). Tune units, structures, abilities and the doctrine through `harness sweep`. Make sure the performance budget holds at 3,000 agents. Ship an **example defense** in the first mission (see design-research §A.3).
**Done when:** the performance budget is met, a full mission takes 10–20 minutes, and balance sweeps show both a clear win path and a clear loss path.

### M12: Playtest and polish
Run playtests with 3–5 people. Collect what was unclear. Fix readability issues (visual states, telegraphs, UI text) and add audio basics.
**Done when:** the success criterion of the slice is met, or the playtest findings are written down with a decision on what to change.

---

## Order and dependencies

```
M0 → M1 → M2 → M3 → M4 → M5 → M6 → M7 → M8 → M9 → M10 → M11 → M12
                          │                   ▲
                          └── M6 (prep UI) can start in parallel with M5
```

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
**Revisit:** after M12's playtest, if fights drag on or defenses never wear down.

### Smoke
A `Smoke { radius, seconds }` step: an effect that blocks sight and line of fire where it lies. The player can use it to screen a withdrawal. *Steamroller* lays it on the target before a push launches (design-research §B.5's "smoke screen before the assault").
**Why dropped:** M4, M5 and M8 left it for M9. M9 ([plans/m9-abilities.md](plans/m9-abilities.md)) builds only the slice's three abilities. Smoke needs fog and `line_clear` to read effects, plus a doctrine rule for when to use it, and *Steamroller* is already telegraphed three ways (the gathering, the radio, the barrage).
**Revisit:** in M11 if River town's attacker can't cross a defended bridge, or after M12's playtest. It's one `EffectKind` and one step on M9's runner.

### Reinforcements in the assault
Spending command points on a fresh squad during the assault: a reserve deploy at an own rally point (design-research §B.6, *Reserve deploy*).
**Why dropped:** M6 and M7 left it for M9. M9's command points buy the slice's three abilities. A deploy needs its own rules (where a squad may arrive, what it costs next to a barrage) and competes with them for the same points.
**Revisit:** after M12's playtest, if defenses run dry before the last wave. It's a `spawnSquad` step or a `deploy` order in the assault.
