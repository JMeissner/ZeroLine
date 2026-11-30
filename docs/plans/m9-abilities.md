# M9: Abilities and command points — detailed plan

## Context

M8 is built: *Steamroller* commands the attack, every push is telegraphed (`Massing` → `Attacking`, an arrow on the map, the radio line), and on the two-axis map a defense that reads the reports holds both sectors in 10 of 20 seeds against 1 for one that doesn't ([plans/m8-enemy-commander.md](m8-enemy-commander.md)). But once the assault starts, the player can only watch and move squads. The third verb of the slice, **intervene**, doesn't exist yet: nothing the player does in the assault costs anything, and nothing lands from the sky. The enemy is just as limited. Its push has a place for a pre-bombardment (M8 Decision 9), but there's no artillery to fire.

**M9 is done when** barrage, recon drone and air strike work from content alone, with telegraphs and costs, and the enemy's artillery uses the same code path. `npm run check` passes.

M9 builds the ability system (design-research §B.6, architecture §4.6):

- **command points:** each side earns them during the assault, at a rate the mission sets, up to a cap. They are separate from the prep budget
- `content/abilities.json`: an ability is a cost, a cooldown, a target shape and a list of **steps** built from four primitives (`delay`, `repeat`, `impact`, `reveal`). At load, the steps become a timeline
- `abilities/`: the runner. It turns a `Cast` into a **strike** that plays its timeline. Impacts are M4's explosions. A reveal is an **effect** with a lifetime, which vision reads
- `useAbility`, a new order for both sides, checked like every other order: phase, ownership, cooldown, command points, target
- **telegraphs:** every strike in flight is in every view's snapshot from the moment it's cast, so the client draws a warning circle (or a corridor) in the caster's color with a ring that closes until the first impact
- the three player abilities as content, and the same artillery barrage for the attacker. *Steamroller* fires it at defenders it sees in its target while a push gathers (the pre-bombardment) and while the push goes in
- per-viewer event filtering (promised by M4 and M5 for M9): a death in the fog is no longer reported to a side that can't see it
- snapshot v8, catalog and harness support, and the client: the ability bar, the targeting tool and the strike layer

**Not in M9:**
- **Smoke**, including the enemy's smoke before the assault (M8 moved it here). It needs sight and line of fire to read effects, plus a doctrine rule for when to use it. *Steamroller* already telegraphs three ways (the gathering, the radio, the barrage). Moved to the implementation plan's dropped list. It's one `EffectKind` and one step later.
- **Buying reinforcements in the assault** (M6 and M7 deferred it here). The slice's command points buy the three abilities. A reserve deploy needs its own spawn rules and competes with them. Moved to the dropped list.
- **Things the slice has no use for yet:** `RevealSource` and counter-battery (there are no batteries on the map), squads dodging warning circles, artillery registered in prep, abilities damaging buildings or bridges (demolition belongs to M10's engineers), enemy air strikes or drones, ability unlocks, and command points from sectors or kills.
- **A player tool for `advance` and `assault`** (M8 left it for M9 or M10). It goes to M10, which builds a squad tool for the engineers anyway.
- **Abilities that hit morale directly** (M5). An impact's suppression pins and its deaths cost morale. That's the M9 answer, with no separate morale primitive.
- **Audio** (M12).

## Status: built (2026-11-30); the question is answered on the two-axis map; River town not yet played by hand

Built as planned, all fourteen steps, except the hands-on playtest of the order of work's step 6 (below). Rust tests: 424 in `sim` (content and timelines, setup, command points, `useAbility`, the runner, reveals, snapshot v8 and per-viewer events, `bombard`, the nine ability scenarios; three tuning reports ignored), 2 River town ability tests, every M3–M8 test unchanged, 34 in `harness`. Vitest: 128. The e2e tests add *Abilities* on web and Electron: at 4x, with 3 command points, `1` and a click on the east bank cast a barrage, the points drop, the canvas draws a strike and shells land; and the radio line says `Enemy artillery on …`. That test buys a rifle squad at every crossing in prep (`expectPrep(page, { lines: true })`): with M6's one squad at Town bridge, the commander pushed where it saw nobody and, rightly, never fired. Clippy (native and wasm32), rustfmt, eslint and depcruise are clean. `test:determinism` matches native and WASM on four runs, among them River town with both sides' abilities and the abilities log (barrage, drone, air strike).

Measured:

| What | Result | Budget |
|---|---|---|
| Native `abilities/run`: a barrage, a drone and an air strike in flight, a shell and a bomb due | 98 ns | — |
| Native tick at the river-crossing contact tick (2,845 agents) | 2.40 ms | ≤ 5 ms |
| The same tick with the defender's barrage landing on the attacker's columns | 2.40 ms | ≤ 5 ms |
| WASM step, river-crossing (3,000 agents), mean | 3.0 ms | ≤ 12 ms |

**Test 9, the milestone's question: yes, on the two-axis map.** M8's test 5 (waves of 3 rifle and 1 assault squad × 5, 600 s, seeds 1–20, both west sectors held throughout): (a) *spread* holds 1, (b) *reads* 10, (c) *reads and shells* (the barrage at the `Massing` staging point whenever it's ready and paid for while the push gathers, 8–11 casts a battle) **20**. Test 8: *Steamroller* shells its first target while the push gathers in 20 of 20 seeds, never within `clear` × radius of its own soldiers, with no `CommanderRejected`.

**Step 11, River town** (`harness battle`, seeds 1–20, 900 s; D wins / A wins / draws, mean sectors lost, soldiers left, strikes per battle):

| Defense | Enemy artillery | Player | Result | Sectors lost | Left D / A | Strikes D / A |
|---|---|---|---|---|---|---|
| spread (`river-town.defense.json`) | off (`--without-abilities attacker`) | none | 0 / 3 / 17 | 2.5 | 16% / 37% | 0 / 0 |
| spread | on | none | 0 / 11 / 9 | 3.4 | 7% / 56% | 0 / 4.8 |
| reads (`defense-reserve` + `respond`) | on | none | 0 / 8 / 12 | 3.2 | 3% / 56% | 0 / 4.8 |
| reads + barrage (`respond-shells`) | on | a barrage at each `Massing` | 0 / 7 / 13 | 2.5 | 5% / 35% | 4.7 / 5.0 |

- The enemy's artillery costs a static defense a lot (3 → 11 attacker wins), without turning into 20.
- Reading and shelling beats reading alone on every measure here: fewer sectors lost (2.5 vs 3.2), one fewer attacker win, and a third fewer attackers left. With the plan's attacker income (a point every 20 s) the first two rows came out about the same, but *reads + barrage* lost a battle more than *reads* (13 vs 12); the slower income (30 s) is shipped.
- No `CommanderRejected` in any run. The harness doesn't check where each enemy strike lands; test 8 (never near its own soldiers) and the first River town test (the first strike in the first push's target) do.
- The defender's points sit at the cap for most of these runs: the respond file casts one barrage per `Massing` (14 of about 60 points). A player who also flies the drone and calls air strikes will spend more; whether they leave points at the cap is a playtest question.

Where the implementation differs from the plan:
- **The barrage is deadlier than the first guess:** 16 shells, 0.4 s apart, radius 8 m, damage 50 (plan: 12, 0.5 s, 5 m, 80). Scenario test 1 asks a lone rifle squad in the open to lose soldiers and be pinned in 18 of 20 seeds; with 80 damage two shells kill, and on a 25 m circle a 5 m shell hits a given soldier with a chance of 4 %, so the squad lost no one in about half the seeds. The tuned barrage kills about a third of a squad standing in the open and pins the rest. Explosions still ignore cover, so a garrison under a barrage suffers as much as a squad in the open: a candidate for M11.
- **The air strike drops 16 bombs, 0.1 s apart, radius 8 m** (plan: 8, 0.15 s, 7 m). Eight bombs on 100 m fall 12.5 m apart, so a vehicle on the line took one bomb (250 < 400) in every seed. At 6.25 m apart every point within 5 m of the line is within 8 m of two bombs.
- **The attacker earns a point every 30 s** on River town (plan: 20 s), above.
- **The steps after a `repeat`** start `count × interval` after its first repetition (the plan left it open). A `scatter` impact on a line target lands anywhere in the corridor.
- **`squadDestroyed` carries the squad's side**, so per-viewer filtering can send it to that side after the squad is gone.
- **`strikeCalled.at`** is the target point, or the line's middle (the radio names the sector under it).
- **The reasons** add `no such ability: 7` for an index the catalog doesn't have.
- **The harness** gains `river-town.respond-shells.json` (the respond file plus `"barrage": "artillery_barrage"`) instead of changing `river-town.respond.json`, so both defenses stay runnable. The barrage goes to each `Massing`'s staging point once, as soon as the defender can pay and it's ready.
- **The e2e checks** read the canvas's `data-strikes` and `data-blasts` and the bar's `data-points`; the enemy's strike is checked through the radio line (the e2e tests can't read the snapshot).
- **Not done: the hands-on playtest** of the order of work's step 6 (River town at 1x and 2x: is the enemy's barrage readable, is there time to aim at a gathering, does the drone find *South woods*, are points left at the cap, is an air strike worth 5 points). It needs a person at the game.

---

## Decisions

1. **Command points are per side, earned during the assault, at the mission's rate.** The mission says what each side may use and how fast it can pay for it. Difficulty belongs to the mission (design-research §B.5), and the enemy's income is a lever like its waves:
   ```json
   "abilities": {
     "defender": { "use": ["artillery_barrage", "recon_drone", "air_strike"],
                   "commandPoints": { "start": 3, "every": 15, "max": 10 } },
     "attacker": { "use": ["artillery_barrage"],
                   "commandPoints": { "start": 0, "every": 20, "max": 6 } }
   }
   ```
   - A side has `start` points from the beginning. It earns one more every `every` seconds of the assault, up to `max`. Nothing accrues in prep, and nothing can be used there. At `max` the income stops, so hoarding wastes points and the player is nudged to intervene.
   - The income is flat: not per sector held, not per kill. It's legible (`next point in 0:07`), and it doesn't add to the snowball: a defender losing ground already loses rally points and supply. A per-sector income is a knob for M11 if the attacker's artillery needs to grow with its gains.
   - Points are whole numbers. `Economy` becomes `{ budget, command: PerSide<CommandPoints> }`, with `CommandPoints { points: u32, toward: Duration }`. `toward` is how far the side is toward its next point, which is a stored fact, as with the wave clock's progress. `economy::accrue` is the only writer of the income. `orders` spends through `Economy::spend_points(side, cost)`, as it spends the budget.
   - The setup field defaults to none, so the debug missions have no abilities and no points.

2. **Momentum shortens the attacker's cooldowns** (M7's promise). When the attacker casts, the cooldown is `cooldown / (1 + momentum × abilitySpeedup)`, with `abilitySpeedup` in `territory.json`'s momentum entry (first guess 1.0). It's fixed at the cast, so `ready in 0:32` never jumps.

3. **Abilities are data, built from four primitives.** `content/abilities.json` (the tenth content file), tagged by `kind` like a structure's `effect`:
   ```json
   { "id": "artillery_barrage", "name": "Artillery barrage", "cost": 3, "cooldown": 45,
     "target": { "kind": "area", "radius": 25 },
     "look": "shells",
     "steps": [
       { "kind": "delay", "seconds": 8 },
       { "kind": "repeat", "count": 12, "interval": 0.5,
         "step": { "kind": "impact", "place": "scatter", "radius": 5, "damage": 80, "suppression": 0.8 } }
     ] }
   ```
   - **Primitives:**
     - `delay { seconds }`
     - `repeat { count, interval, step }`
     - `impact { place, radius, damage, suppression }`, where `place` is `scatter` (uniform over the target disc), `along` (evenly along the target line: the *i*-th of the repeat's `count`) or `center`
     - `reveal { radius, seconds }`

     Architecture §4.6 lists more primitives (`Smoke`, `RevealSource`, `SpawnSquad`, `Demolish`, `Resupply`). M9 builds only what the slice's three abilities need, and each later primitive is one variant plus one handler. `LineStrike` becomes `impact` with `place: along` inside a `repeat`, which saves one primitive.
   - **Targets:**
     - `area { radius }`: the player clicks a point.
     - `line { length, width }`: the player drags from a start toward a heading. The length is the ability's, not the drag's, so an air strike always covers the same ground and its bombs keep their spacing.
   - `look` is the client's: `shells`, `bombs` or `drone`.

4. **An ability compiles to a timeline at load, and a strike plays it.** `Content::load` unrolls the steps into `timeline: Vec<Beat { at: Duration, action: Action }>`, sorted by `at`, with `Action::Impact { place, index, of, radius, damage, suppression }` and `Action::Reveal { radius, lasts }`. A cast becomes one `Strike { ability, side, target, cast: Tick, next: u16 }` in the `abilities` store. Each tick, `abilities::run` does every beat with `cast + at ≤ now`, in order. A strike past its last beat is removed.
   - The runner has no state per primitive and no nested state machine. A strike is a temporary thing with a lifetime (rule 3), and "what happens next" is one index into a list fixed at load.
   - There's no nested `repeat` (a validation error), and a timeline lasts at most 120 s.
   - A new primitive is one `StepDef` variant, one `Action` variant and one arm in `abilities::beat`. The compiler lists the rest.

5. **One writer for each new piece of state.**

   | State | Owner (only writer) | Others change it via |
   |---|---|---|
   | Command points | `economy` (`accrue` adds the income) | `orders` spends through `Economy::spend_points` |
   | Strikes in flight, cooldowns (`ready_at` per side and ability) | `abilities::run` | `Cast { side, ability, target }` requests from `orders` |
   | Effects (reveals) | `abilities::run` (creates them from beats, removes them at `ends_at`) | — |

   `orders` checks the cast and spends the points, and `abilities::run` starts the strike and sets the cooldown, as `orders` and `map::build` split a structure. `orders` reads the cooldowns, and it rejects a second cast of the same ability in one tick by looking at the `Cast` queue (as `debugDemolish` does).

6. **The order is the same for both sides.**
   ```rust
   Order::UseAbility { ability: AbilityDefId, target: Target }
   pub enum Target { Point { at: Vec2 }, Line { from: Vec2, toward: Vec2 } }   // tagged by kind
   ```
   The checks run in this order, so the reason is the one a player expects:

   | Check | Message |
   |---|---|
   | the assault has started | `The assault hasn't started` |
   | the side has the ability | `You don't have Air strike` |
   | the target fits the ability | `Air strike needs a line` / `Artillery barrage needs a point` |
   | the point (a line's `from`) is on the map; a line has a heading | `Outside the map` / `Drag to aim Air strike` |
   | the ability is ready | `Artillery barrage ready in 0:12` |
   | the side has the points | `Not enough command points: needs 3, 1 left` |

   - There's **no sight or range check.** Firing into the fog is allowed: shelling the staging area a report named is the counterplay to the telegraph, and the batteries are off the map. A line may run off the map, and impacts past the edge hit nobody.
   - A rejected cast of the commander's is a `CommanderRejected`, like its other commands (M8 Decision 4).

7. **Impacts are M4's explosions.** An `impact` beat pushes `Explosion { at, radius, damage, suppression }`, and `combat::explode` turns it into hits on everyone within the radius: friend or foe, armored or not. That's the code path M4 Decision 13 reserved for M9.
   - Friendly fire is real. The warning circle shows the risk.
   - Scatter is uniform over the target disc (`√u` through `core/math.rs`), drawn from `World.rng` in strike order. A strike belongs to the world, not to the commander, so the commander's own rng stream isn't touched.
   - There's no falloff in M9 (full damage inside the radius, as with mines), and impacts don't damage buildings or bridges.

8. **A reveal is an effect with a lifetime.** `World.effects` is a slotmap of `Effect { side, kind: EffectKind::Reveal { at, radius }, ends_at }`. Before each fog swap, `vision::update` sets every sight cell within a side's reveals in that side's `next` grid.
   - There's **no line of sight.** A drone looks down, so it sees into forest. On River town that means the staging point in *South woods*, the axis where the report matters most and which the west bank can't see.
   - The snapshot and `CommanderView` read the fog, so they get reveals with no change. An attacker's drone would feed its commander the same way.
   - Smoke, later, is another `EffectKind` that vision reads.

9. **Telegraphs: strikes are public, reveals are private.**
   - **Strikes.** Every strike in flight is in **every view's** snapshot from its cast until its last beat: its side, its ability, its shape, the ticks until its first impact, and the ticks until it ends.
     - The client draws a warning circle (a corridor for a line) in the caster's side color, with a ring that closes until the first impact.
     - The defender sees the enemy's barrage coming even into the fog, because design-research §B.6 says every enemy ability is telegraphed.
     - The attacker's view gets the player's strikes too. `CommanderView` doesn't expose strikes in M9, and squads don't dodge.
   - **Reveals.** These go to their own side only: you don't learn that the enemy's drone is looking at you.
   - **Event.** A new `strikeCalled { side, ability, at }` goes to both sides, for a flash and the radio line (`Enemy artillery on Old town`, where the client names the sector from the map).
   - **What the warning is for.** It explains; it isn't a way to dodge. A rifle squad covers about 11 m in a barrage's 8 s delay, less than its 25 m radius. What the player reacts to is the `Massing` report that comes before the barrage (Decision 10). The warning makes a loss readable: "my line broke because the artillery hit it."

10. **The enemy uses the same system: *Steamroller* bombards.** The doctrine gains:
    ```json
    "bombard": { "ability": "artillery_barrage", "min": 4, "clear": 1.5 }
    ```
    - `CommanderView` gains `command_points()` and `abilities()` (its side's: the ability, its cost, its target radius, and whether it's ready).
    - At each decision while the push is `Gathering` or `Attacking`, it bombards if its side has the ability, the ability is ready and the side can pay. It picks, from the enemy soldiers it sees now in the target sector, the one with the most seen enemies within the ability's radius (ties: the first in the view's order). If that's at least `min` soldiers, and none of its own soldiers stands within `clear` × radius, it sends `useAbility` at that soldier.
    - So the first barrage lands on the target while the push gathers (a second telegraph, after `Massing`). Later ones land on what it sees there, and never on its own assault troops.
    - **Observation is the fog.** It fires only at what its side sees, so taken ground, which sees farther, makes the artillery reach farther. That covers M7's "the attacker's artillery firing on what a taken sector sees" with no new rule.
    - The ability is named by the doctrine and used only if the mission gives it to the attacker. A mission without enemy artillery is an easier mission, not an error.
    - River town's attacker gets `artillery_barrage`, **the same definition as the player's.** The same definition, the same order and the same runner are the done criterion's "same code path", by construction. Scenario test 6 checks it.
    - There's no new report. The strike is its own telegraph (`strikeCalled`).

11. **Events are filtered per viewer.** M4 and M5 sent every event to both sides "until M9". Now that a barrage can kill what nobody sees, `output::collect` stamps each event with who may get it, using the fog at the end of the tick. `TickOutput::events_for(view)` filters, and `View::All` gets everything.

    | Event | Goes to |
    |---|---|
    | `shot`, `explosion`, `demolished`, `sectorTaken`, `waveArrived`, `intel`, `assaultStarted`, `strikeCalled`, `commanderRejected` | everyone (muzzle flashes and blasts are seen and heard; territory, reports and telegraphs are public) |
    | `killed`, `squadBroke`, `garrisoned` | the soldier's (squad's) side, and the other side if it sees `at` (the centroid, the building) |
    | `squadRallied`, `squadDestroyed` | the squad's side |
    | `commandRejected`, `squadWithdrawn` | the player's side |

    `SimHandle::step` takes the view the worker already keeps (`setView`). The harness uses `View::All`, or the player's side where it reads what the player would.

12. **The pipeline.** One new line for the income and one for the runner. Vision reads the effects:
    ```
    ai::decide                the commander's view also gives its points and abilities
    orders::apply             + useAbility: spends points; Cast requests
    mission::start_assault
    economy::accrue           command points, in the assault
    abilities::run            starts this tick's casts (cooldowns); does every strike's due beats →
                              Explosion, effects; removes ended strikes and effects; StrikeCalled
    mission::reinforce … map::demolish    as in M8
    vision::update            + each side's reveals into its next fog
    … combat::explode         unchanged: impacts are explosions
    output::collect           + who may get each event (Decision 11)
    ```
    A strike cast this tick has its beats at `at = 0` done this tick, so a delay of 0 hits at once.

13. **Snapshot v8.**
    - **Header (76 → 92 bytes).**
      - The viewer's command points: one word, with points in bits 0–7, max in bits 8–15 and progress toward the next point × 255 in bits 16–23. It's 0 for `All`.
      - The ability, strike and effect counts.
    - **Three sections after the sectors, before the fog:**

      | Section | Record | Bytes |
      |---|---|---|
      | ability | the viewer's own, in mission order: def (u32); ticks until ready (u32, 0 when ready) | 8 |
      | strike | every strike, every view: info (u32: side bits 0–7, def 8–23); from x, y; to x, y (f32; a point has `to = from`, a line's end is computed); ticks to the first impact (u32, 0 once landing); ticks to the end (u32) | 28 |
      | effect | the viewer's own: info (u32: kind bits 0–7, 1 reveal; side 8–15); x, y, radius (f32); ticks to the end (u32) | 20 |

    - **New event:** `strikeCalled { side, ability, at }`.
    - **Catalog:**
      - `abilities: [{ id, name, cost, cooldown, target: { kind, radius | length, width }, look, warning }]`, where `warning` is the seconds from the cast to the first impact (for the tool's preview and the bar's tooltip).
      - `mission.abilities: PerSide<{ use: Vec<u16>, commandPoints }>`.

14. **First guesses for the content** (tuned in Step 11):

    | Ability | Cost | Cooldown | Target | Warning | Steps |
    |---|---|---|---|---|---|
    | Artillery barrage | 3 | 45 s | area, r 25 m | 8 s | 12 shells, 0.5 s apart, scattered; r 5 m, damage 80, suppression 0.8 |
    | Air strike | 5 | 90 s | line, 100 × 10 m | 6 s | 8 bombs along the line, 0.15 s apart; r 7 m, damage 250, suppression 1.0 |
    | Recon drone | 2 | 30 s | area, r 60 m | 4 s | reveals r 60 m for 20 s |

    - **What each one is for:**
      - The barrage breaks up a gathering, or pins a line before the push hits it.
      - The air strike kills armor on a road: light armor has 400 health, so two bombs kill it.
      - The drone finds the axis you can't see.
    - **Rates.** The defender (3 to start, one point every 15 s, a cap of 10) can afford a barrage about every 45 s, or an air strike every 75 s. The attacker (0 to start, one every 20 s, a cap of 6) fires its first barrage about a minute into the assault.

---

## Step 1: Content (`content/abilities.json`, `sim/src/content/`)

- `ContentDef` gains `abilities: Vec<AbilityDef>` (`deny_unknown_fields`, generated TS types). `AbilityDef { id, name, cost, cooldown, target: TargetDef, look, steps: Vec<StepDef> }`.
- `Content::load` validates the definitions and compiles each into an `Ability { name, cost, cooldown: Duration, target: TargetShape, timeline: Vec<Beat> }` (Decision 4), with `AbilityDefId(u16)`.
- The tools that assemble the content read the tenth file: client `start.ts`, harness `--content`, `scripts/determinism.mjs`, the River town tests' `content()` and the bench.
- `territory.json`: `momentum.abilitySpeedup` (0–10).
- `doctrines.json`: *Steamroller*'s `bombard` (Decision 10). Validation: the ability exists; `min` is 1–100; `clear` is 0–5.

**Validation** (messages in the style of the other files):

| Check | Example message |
|---|---|
| ids unique, names not empty | `abilities[2]: id "air_strike" is used twice` |
| cost 0–99; cooldown 0–600 s | `ability "air_strike": cost must be between 0 and 99, got 120` |
| area radius 1–200 m; line length 10–400 m, width 1–50 m | `ability "recon_drone": radius must be between 1 and 200, got 0` |
| steps do something (at least one impact or reveal) | `ability "air_strike": steps do nothing` |
| delay 0–60 s; repeat count 1–50, interval 0.05–10 s | `ability "artillery_barrage": steps[1]: count must be between 1 and 50, got 0` |
| no repeat inside a repeat | `ability "air_strike": steps[1]: a repeat can't hold a repeat` |
| impact radius 0.5–50 m, damage 0–1,000, suppression 0–1; `along` only with a line target | `ability "artillery_barrage": steps[1]: "along" needs a line target` |
| reveal radius 1–200 m, seconds 1–120 | `ability "recon_drone": steps[1]: seconds must be between 1 and 120, got 0` |
| the timeline lasts at most 120 s | `ability "artillery_barrage": its steps last 130 s, more than 120` |

Tests: one small `ContentDef` per check; the shipped file parses and validates; the barrage compiles to 12 impact beats at 8.0, 8.5, … 13.5 s; the air strike's beats are `along` with `index` 0–7 of 8; the generated `.d.ts` has `AbilityDef`.

## Step 2: Setup and mission (`setup.rs`, `setup/abilities.rs`, `mission.rs`)

- `MissionSetup` gains `abilities: PerSide<SideAbilitiesDef>` (default: none for either side). `Mission` stores `abilities: PerSide<SideAbilities { use: Vec<AbilityDefId>, points: CommandPointRules }>`, with `every` in ticks.
- **Validation:**

  | Check | Example message |
  |---|---|
  | the ability exists | `setup.abilities.defender.use[2]: no ability "air_strik"` |
  | no duplicates; at most 9 per side (hotkeys 1–9) | `setup.abilities.defender.use[3]: "recon_drone" is listed twice` |
  | `every` 1–600 s; `max` 1–99; `start` ≤ `max` | `setup.abilities.attacker.commandPoints: start (8) is more than max (6)` |

- Migrate `content/missions/river-town.json` (Decision 1's block). The debug missions stay without abilities and don't change.
- `TestWorld`: `.abilities(side, &["artillery_barrage"], points)`.

Tests: each message; the shipped missions validate; a mission without the block has no abilities and no points.

## Step 3: Command points (`economy.rs`)

- `Economy { budget, command: PerSide<CommandPoints> }`; `Economy::new(budget, &mission)` starts each side at its `start`.
- `points(side)`, `progress(side) -> Scalar`, `spend_points(side, cost) -> Result<(), String>` (Decision 6's message), and `accrue(&mut economy, &mission, phase)`: in the assault, each side's `toward` grows by one tick; at `every` it's a point, until `max`, where `toward` stays 0.

Tests: points accrue only in the assault, one per `every`; they stop at `max` and start again after a spend; a failed spend spends nothing; a side without abilities never has points.

## Step 4: Orders (`orders/abilities.rs`)

- `Order::UseAbility { ability, target }` and `Target` (Decision 6). `orders::Reads` gains the abilities store (cooldowns, read-only) and the mission's abilities; `orders::Writes` gains the `Cast` queue.
- `apply` runs Decision 6's checks in order, spends the points, and pushes `Cast { side, ability, target }`.

Tests: each rejection message, in its order (an unready ability the side can't afford says `ready in`, not `Not enough`); nothing is spent on a rejection; two casts of one ability in one tick: the second is rejected; the commander's cast as the attacker spends the attacker's points, never the defender's; the River town defense log is still accepted command for command.

## Step 5: The runner (`abilities.rs`, `abilities/`)

```
crates/sim/src/abilities.rs           Abilities (strikes, cooldowns), Effects; run (the system)
crates/sim/src/abilities/strike.rs    Strike, its target's geometry (the line's end, scatter, along)
crates/sim/src/abilities/beat.rs      one arm per Action: Explosion, or an Effect
crates/sim/src/abilities/tests.rs
```

- `run(&mut abilities, &mut effects, &content, &mission, momentum, clock, &casts, &mut rng, &mut explosions, &mut out)`:
  1. Removes the effects past `ends_at`.
  2. Starts each `Cast` in queue order. It sets `ready_at` (the attacker's shortened by momentum, Decision 2) and pushes `StrikeCalled`.
  3. Does each strike's due beats, in strike slot order.
  4. Removes the finished strikes.
- **Geometry.**
  - `scatter`: a point uniform in the disc (`r = radius × √u`, the angle from `rng.angle()`, trig through `math.rs`).
  - `along`: `from + dir × length × (index + 0.5) / of`.
  - `center`: the point, or the line's middle.

Tests (one rule each, small hand-built stores):
- The first impact comes exactly `warning` after the cast, and one comes every `interval`.
- Every scattered impact lands inside the target disc, over 200 seeds.
- `along` impacts are evenly spaced on the line, and none lands off it.
- A reveal creates one effect that ends `seconds` later and is then removed.
- A strike is removed after its last beat.
- The cooldown is set at the cast, and the attacker's cooldown at momentum 1 with speedup 1 is half as long.
- A delay of 0 hits in the tick of the cast.
- The same seed gives the same impacts.

## Step 6: Vision: reveals (`vision.rs`)

- `vision::update` gains `&Effects`. Before each swap, every reveal of a side sets its sight cells (cell center within the radius) in that side's `next`. Reveals are applied once per period, not per quarter.

Tests:
- A squad deep in a forest is unseen; inside a reveal it's seen for exactly the reveal's lifetime (to within a vision period), and then it's unseen again.
- A reveal shows only its own side.
- The reveal reaches into forest and buildings.

## Step 7: Pipeline, output, hash, events, snapshot

- **Pipeline** as in Decision 12. `World` gains `abilities: Abilities` and `effects: Effects`, and `Events` gains `cast: EventQueue<Cast>`.
- **`state_hash`** adds command points (points, `toward`), strikes (ability, side, target, cast, next), cooldowns and effects.
- **Per-viewer events** (Decision 11): `output::collect(&mut events, &vision, &mission)` stamps each event, and `TickOutput::events_for(view)` filters. Tests:
  - A `killed` in the attacker's fog goes to the attacker, not to the defender.
  - The same death in the defender's sight goes to both.
  - `View::All` gets every event.
  - `strikeCalled` goes to both sides.
- **Snapshot v8** (Decision 13). Tests:
  - Golden bytes, and the layout matches the pack.
  - A strike is in both views; an effect only in its side's.
  - The ability section follows the mission's order and counts down to 0.
  - `All` has no points and no abilities.
- **`catalog()`** gains the abilities and `mission.abilities`.
- **`Sim::command_points(side)` and `Sim::strikes()`** serve the harness and tests.

## Step 8: *Steamroller* bombards (`ai/view.rs`, `ai/steamroller/bombard.rs`)

- `CommanderView::command_points()` and `abilities()` (Decision 10): its own side's, from the economy, the cooldowns and the mission. Nothing of the enemy's.
- `bombard(view, tuning, target) -> Option<Command>`: Decision 10's rule, called from `decide` after the push's transition while `Gathering` or `Attacking`. It finds the densest seen point by brute force over the seen soldiers in the target sector (at most a few hundred, once a second).

Tests (hand-built `TestWorld`s through the view, one rule each):
- No cast without the ability, while it cools down, without the points, with fewer than `min` seen in the target, or when its own soldiers stand within `clear` × radius.
- A cast lands on the densest seen group, not on a hidden one: a garrison behind a building isn't counted.
- `Waiting` never casts.
- Every cast is accepted by `orders` over 2,000 ticks on the two-axis map.

## Step 9: Scenario tests (the done criterion, in code)

**Abilities** (`crates/sim/src/tests/abilities.rs`, small `TestMap`s through the full pipeline, 20 seeds where there's randomness):

| # | Setup | Expected |
|---|---|---|
| 1 | **Barrage.** A rifle squad in the open at the target; another 40 m outside the circle | the first squad loses soldiers and is pinned in ≥ 18 of 20 seeds; the second takes no hit; the first `explosion` comes exactly 8 s after the cast; the strike is in both views' snapshots from the cast to the last shell |
| 2 | **Friendly fire.** The player's own MG team in the circle | it takes hits like an enemy would |
| 3 | **Air strike.** Two light armor squads on a road along the line; one 20 m off it | the two on the line are destroyed in ≥ 18 of 20 seeds; the one off it is untouched |
| 4 | **Drone.** An attacker rifle squad 30 m inside a forest | it's absent from the defender's snapshot; present from the drone's warning to 20 s later; absent again |
| 5 | **Costs.** Cast, cast again, wait, cast | points drop by the cost; the second cast says `ready in`; with the points spent, `Not enough command points`; the cooldown ends on time; at momentum 1 the attacker's ends twice as soon |
| 6 | **Same code path.** The same barrage at the same point and seed: once cast by the player, once by a test doctrine (a fixed command list) for the attacker against mirrored forces | the same impact points in the same ticks; the strike in the store and the snapshot differs only in its side |
| 7 | **From content alone.** A test-only `mortar` (delay 3 s, 6 scattered impacts) and a `flare` (a reveal), defined in the test's `ContentDef`, no code | both validate, cast, telegraph and hit or reveal as their data says |
| 8 | **Pre-bombardment.** The two-axis map, *Steamroller* with the barrage, a defender line in sight of the north staging point | after a `Massing`, an attacker strike lands in the target sector while the push gathers, in ≥ 15 of 20 seeds; no strike within `clear` × radius of its own soldiers; no `CommanderRejected` |
| 9 | **Intervening pays.** M8's test 5 defense (b) *reads*, alone and (c) with the player's barrage cast at each `Massing` staging point as soon as it's affordable | (c) holds both west sectors in more seeds than (b), by at least 3 of 20 |

Test 9 is the milestone's question in code: **does spending command points on what the telegraph shows pay off?** Its numbers are first guesses, tuned with the test (`abilities.json` first, the mission's points second) and written in this plan's status. **If (c) doesn't beat (b), stop and fix the content before building the client** (order of work, step 4).

**River town** (`crates/sim/tests/river_abilities.rs`, public API, shipped content, map and mission):
1. **The enemy bombards.** With the M7 defense log: an attacker strike lands in the first push's target within 90 s of its `Massing`; the defender's snapshot shows it at least 8 s before its first `explosion`.
2. **The commander never errs.** There's no `CommanderRejected` in 6,000 ticks.
3. **Deterministic.** The same seed and log give the same `state_hash` every tick for 6,000 ticks.

M4–M8's scenarios keep passing: their missions have no abilities, so neither side ever casts.

## Step 10: `sim-wasm`, harness, determinism, bench

- **`SimHandle`:** `step(commands, view)` returns the events for that view (Decision 11). The catalog gets Step 7's fields.
- **Harness `battle`:**
  - Each run's line gains each side's points spent and strikes (`CP D 42/14 strikes · A 18/6`).
  - `--respond` files may name `"barrage": "artillery_barrage"`: on each `Massing`, once the defender can pay, the harness casts it at the report's staging point (the player's commands, through the public API).
  - `--without-abilities <side>` drops a side's abilities from the setup before `Sim::new`, for the with-and-without comparison in Step 11.
- **`test:determinism`:** the River town run (6,000 ticks) now has abilities on both sides. Add a log that casts all three player abilities (`river-town.abilities.json`: the defense, then a barrage, a drone and an air strike in the assault).
- **Bench:** `abilities::run` with a barrage, an air strike and a drone in flight, and the River town contact tick during a barrage. The contact tick stays within budget (≤ 5 ms native, ≤ 12 ms WASM).

## Step 11: Tuning pass

`harness battle` on River town, seeds 1–20, 900 s, with the 2,000 budget:

| Defense | Enemy artillery | Player abilities |
|---|---|---|
| spread (`river-town.defense.json`) | off / on | none |
| reads (`river-town.defense-reserve.json` + `--respond`) | on | none |
| reads + barrage (the respond file with `barrage`) | on | barrage at each `Massing` |

Goals:
- **The enemy's artillery costs a static defense something:** spread with artillery loses more sectors than without, without turning into 20 attacker wins.
- **Reading and shelling beats reading alone:** fewer sectors lost, more defender wins or draws. This is test 9 on River town. It's reported, not required, because M8 showed River town's crossings are too close for a reserve to pay (M11 tunes the layout).
- Every enemy strike lands in its push's target sector, and none on its own troops.
- The defender's points are rarely at `max` for long when the respond file casts.

Tune `abilities.json` first, then the missions' points, then `bombard`. Write the table in this plan's status.

## Step 12: Client: protocol, snapshot v8, store

- `bridge/snapshot.ts` decodes v8: points, abilities, strikes, effects. Tests: hand-packed v8 buffers.
- `protocol.ts` takes `AbilityDef`, `Target`, `UseAbility`, `strikeCalled` and the catalog's abilities from the generated types. The worker passes its view to `step`.
- `app/start.ts` bundles `abilities.json`.
- The store gains:
  - `command: { points, max, progress }`
  - `abilities: { index, name, cost, readySeconds }[]` (from the snapshot and the catalog)
  - `strikes` (for the radio line)
- `ToolState` and `ToolChoice` gain `{ kind: 'ability', ability: number }`.

## Step 13: Rendering, tools and UI

**Rendering** (`render/`):
- **`StrikeLayer`** (over the dots, under the effects), from the snapshot's strikes and effects:
  - *Area:* a circle in the caster's side color, dashed while waiting, with a ring that closes from the circle to the center until the first impact; then a faint fill until the strike ends.
  - *Line:* the same as a corridor `width` wide, with an arrow at its end.
  - *Reveal:* a thin circle in the viewer's color while it lasts.
  - The pure geometry (the closing ring's radius at a time, the corridor's polygon, the line's end) lives in `render/strikes.ts`, tested without Pixi.
- Impacts are M4's `explosion` rings in `EffectLayer`, unchanged.
- `palette.ts` gains strike colors (the side colors).

**Tool** (`tools/TargetAbilityTool.ts`):
- *Area:* the preview is a circle of the ability's radius under the pointer, and a click casts.
- *Line:* the press sets the start; dragging sets the heading, with a preview corridor of the ability's fixed length; the release casts.
- The hint (`ok`, `blocked`) comes from the checks the client can make: points, readiness, the map's edge. The sim's refusal is shown for 4 s, as with every tool.
- Escape or a right click puts the tool away. After a cast it goes back to `select`, so a second barrage is a deliberate choice.
- `Shape` gains `{ kind: 'circle', center, radius, hint }` and `{ kind: 'corridor', from, to, width, hint }`, drawn by the existing preview path.

**UI** (`ui/`):
- **`AbilityBar`**, bottom center, in the assault:
  - One button per ability: its name, its cost, a countdown while it cools down, and its hotkey (`1`–`9`, mapped in `ToolHost`).
  - A button is dimmed when the side can't pay, and pressed while its tool is active.
  - Left of the buttons, `CP 4/10` with a thin bar filling toward the next point.
- The **radio line** gains the enemy's strikes (`Enemy artillery on Old town`). The text is in `app/strikeText.ts`, and the sector is the one under `at`.

Tests: the ring's and the corridor's geometry; the tool's commands for a click and a drag, and for a drag with no heading (none); hints for short points and cooling down; the bar's states with React Testing Library; hotkeys; `strikeText`.

## Step 14: e2e and docs

- **e2e** (web and Electron):
  - *Abilities* (the default mission, its defense bought through the UI as in M8, 4x): once `CP` shows at least 3, press `1` and click the east bank. The points drop by 3, a strike circle is drawn (checked through the bar's and the layer's `data-` attributes, not pixels), and an `explosion` follows.
  - *Enemy artillery*: within 120 s of real time after `Start assault`, the snapshot has an attacker strike and the radio line says `Enemy artillery on …`.
  - *Prep*, *Breach*, *Battle* and *Commander*: M8's checks, unchanged.
- **Docs:**
  - architecture:
    - §2.4: the setup's `abilities`
    - §3: the pipeline as built
    - §4.3: owners (command points, strikes, effects)
    - §4.6: abilities as built (primitives, the timeline, targets)
    - §4.7: `bombard`, and the view's points and abilities
    - §5: snapshot v8, per-viewer events, `useAbility`, `strikeCalled`
    - §6: `StrikeLayer`, `AbilityBar`, `TargetAbilityTool`
  - `content/README.md`: `abilities.json` (fields, primitives, targets, how to make a new ability from them), the mission's `abilities`, `bombard`, `abilitySpeedup`
  - the implementation plan: M9's entry links this plan; the dropped list gains smoke and reinforcements in the assault; M10's entry gains the `advance`/`assault` tool (all done when this plan was written)

---

## Order of work

1. Steps 1–4: content, setup, command points, orders. Every mission still runs, and `cargo test` is green.
2. Steps 5–7: the runner, reveals, pipeline, hash, events, snapshot. Then scenario tests 1–7.
3. Step 8 and scenario test 8: *Steamroller* bombards.
4. Scenario test 9. **This is the milestone's question: does shelling what the telegraph shows pay off?** If it doesn't, stop. Check the barrage's numbers, the defender's points and the warning before going on.
5. The River town tests, then Steps 10 and 11: WASM, harness, determinism, bench, tuning. Run `test:determinism` before any client work.
6. Steps 12–13. **Play River town at 1x and 2x.**
   - Do you see the enemy's barrage coming, and know what it was after it lands?
   - Is there time at 2x to aim a barrage at a gathering you've just been told about?
   - Does the drone find the *South woods* push?
   - Do you ever leave points at the cap?
   - Does an air strike on armor feel worth 5 points?
7. Step 14, then `npm run check`.
8. Fill in this plan's status section (numbers, differences from the plan) and update the docs.

## Risks

| Risk | Mitigation |
|---|---|
| Abilities are too strong: a barrage on every gathering wins every mission | Costs, cooldowns and the cap; test 9 asks for "more", and Step 11 checks that spread with artillery still loses; the attack's waves can grow in M11 |
| Abilities are too weak to matter, and the player forgets the bar | Test 9 gates the milestone; the cap makes unused points visible; playtest question in the order of work |
| The enemy's artillery wipes out static defenses at the first push | `min`, the attacker's slower income and higher cooldown; Step 11's "without turning into 20 attacker wins" |
| The enemy shells its own push | `clear` × radius around its own soldiers; test 8 checks it never does |
| The warning comes too late to read at 4x | It's in the snapshot from the cast, not an event to catch; the radio line repeats it; the `Massing` report comes first |
| Determinism breaks with scatter draws or effect expiry order | Draws in strike slot order from `World.rng`; effects in slot order; strikes, cooldowns and effects hashed; the determinism log casts all three |
| Per-viewer filtering hides something the client relied on | The client already logs only its own side's events; the e2e tests run with the player's view |
| Reveals make the fog swap slow | A reveal sets at most about 700 sight cells once per period; benched |
| The commander's bombard check is slow at 3,000 agents | Once a second, over the seen soldiers in one sector; benched with `ai/explain` |

---

## Files created or changed (representative)

**Rust:**
- core and world: `crates/sim/src/{lib,world,pipeline,economy,setup,mission}.rs`, `crates/sim/src/setup/abilities.rs`, `crates/sim/src/core/{ids,events}.rs`
- content: `crates/sim/src/content.rs`, `crates/sim/src/content/{defs,load,catalog}.rs`, `crates/sim/src/content/defs/abilities.rs`, `crates/sim/src/content/load/abilities.rs`, `crates/sim/src/content/load/tests/abilities.rs`
- abilities: `crates/sim/src/abilities.rs`, `crates/sim/src/abilities/{strike,beat,tests}.rs`
- systems: `crates/sim/src/vision.rs`, `crates/sim/src/orders.rs`, `crates/sim/src/orders/abilities.rs`, `crates/sim/src/ai/view.rs`, `crates/sim/src/ai/steamroller.rs`, `crates/sim/src/ai/steamroller/bombard.rs`
- output: `crates/sim/src/output.rs`, `crates/sim/src/output/{events,hash,snapshot}.rs`, `crates/sim/src/output/snapshot/{pack,read}.rs`
- tests and bench: `crates/sim/src/tests/abilities.rs`, `crates/sim/tests/river_abilities.rs`, `crates/sim/benches/tick.rs`
- wasm and harness: `crates/sim-wasm/src/lib.rs`, `crates/harness/src/{main,battle,respond}.rs`

**Content:** `content/abilities.json`, `content/{territory,doctrines}.json`, `content/missions/{river-town,river-town.respond,river-town.abilities}.json`, `content/README.md`.

**Client:**
- bridge: `client/src/bridge/{protocol,snapshot,testSnapshots,FakeSimClient}.ts`
- worker: `client/src/worker/sim.worker.ts`
- app: `client/src/app/{start,connectSim,ToolHost,strikeText}.ts`
- render: `client/src/render/{StrikeLayer,strikes,Renderer,palette}.ts`
- tools: `client/src/tools/{TargetAbilityTool,Tool}.ts`
- state: `client/src/state/store.ts`
- ui: `client/src/ui/{AbilityBar,App,RadioLine}.tsx`
- plus tests next to each

**Scripts, tests and docs:** `scripts/determinism.mjs`, `e2e/{web.spec,electron.spec}.ts`, `docs/architecture.md`, `docs/implementation-plan.md`.

## Verification

1. `cargo test --workspace`: content, setup, economy, orders, runner, vision and bombard tests pass, including the nine ability scenarios, the River town ability tests and every M4–M8 scenario.
2. `npm run test:determinism`: hashes match for river-crossing, River town with its defense and both sides' abilities, the abilities log, and river-breach.
3. `cargo bench`: the contact tick during a barrage stays within budget, native and WASM.
4. `harness battle` on River town (Step 11's table): spread loses more sectors with the enemy's artillery than without, but not every seed; reads + barrage does at least as well as reads; there are no `CommanderRejected`.
5. `npm run dev`: start the assault on River town. `CP` counts up. Press `1`: a circle follows the pointer, and a click on the east bank puts a dashed circle there with a closing ring. 8 s later shells land, and the points have dropped by 3. Pressing `1` again shows `Artillery barrage ready in 0:4…`.
6. Drag an air strike down Main road onto a column of armor: a corridor, then bombs walking along it, and the armor burns.
7. Send the drone over *South woods*: the fog lifts in a circle for 20 s and shows what's gathering there.
8. Wait for a `Massing`: soon after, an enemy circle appears in the named sector, the radio line says `Enemy artillery on …`, and shells land where the defenders were seen, not where they weren't.
9. Switch the view to the attacker (debug): no `killed` marks appear where the attacker can't see.
10. Break `content/abilities.json` by hand (`"count": 0`, or `along` on an area target), or name an unknown ability in the mission: the app shows the sim's error, and nothing moves.
11. `npm run check` passes.
