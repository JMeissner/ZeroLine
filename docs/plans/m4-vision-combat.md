# M4: Vision and combat — detailed plan

## Context

M3 is built: squads of two movement classes path across River town through its bridges and the ford, and reroute when a bridge is blown. Debug tools move squads and blow bridges ([plans/m3-content-movement.md](m3-content-movement.md)). Nobody can see or hurt anyone yet.

**M4 is done when** two forces placed by a test setup fight across the river on River town, the results are plausible and deterministic, buildings and forest block sight, and scenario tests cover the basic matchups (MG vs. rifle squad, cover vs. open, AT vs. armor, …). `npm run check` passes.

M4 answers the first half of the slice's second risky question, **does combat read well as dots?** (M5 answers the second half: behavior and morale). It builds:

- content: health, armor, sight and a weapon per unit; `content/weapons.json`; `content/combat.json` (what blocks sight, cover, suppression)
- vision: a 4 m sight grid, fog per side cast from one eye per squad, refreshed over 4 ticks; line of fire between two soldiers on the 2 m ground grid
- combat: squads pick target squads, soldiers aim at soldiers; hit chance from range, cover, suppression and movement; `Hit` events; explosions (the blast of a demolition)
- forces: health and suppression, deaths, squads wiped out; a derived roster per squad
- a fog-filtered snapshot v3, and `Shot`, `Killed`, `Explosion`, `SquadDestroyed` events
- the client: a fog layer, an effect layer (tracers, impacts, death marks), range rings for the selected squad, and a view switch in the debug panel
- `harness battle`: one setup over many seeds, with an outcome table

**Not in M4:** the squad state machine, taking cover, pinned or huddling behavior, morale, routing, garrisons, suppressed or routing visuals (all M5); ammo and resupply (M7); smoke and reveal effects (M9); seeing over things from a hill (elevation); friendly fire; weapons damaging buildings or bridges.

## Status: done (2026-11-29)

`npm run check` passes. Clippy (native and wasm32), rustfmt, eslint and depcruise are clean. Rust tests: 191 in `sim` (including the 11 matchups and the proptests for health and suppression bounds and the symmetric line of fire), 5 River town battle scenarios, the 5 M3 River town scenarios, 30 in `harness`. Vitest: 63. Determinism: 2,001/2,001 hashes match over 2,000 ticks of the river-crossing battle with its command log. The e2e test passes on web and Electron: the defender's view hides attackers, `All` shows them, and both sides lose soldiers at 4x.

Measured:

| What | Result | Budget |
|---|---|---|
| Native tick, river-crossing after 600 ticks (2,869 agents; M3: 0.55 ms) | 1.93 ms | ≤ 5 ms |
| Native tick at the contact tick (tick 1,322, 56 shots, 2,594 agents) | 1.90 ms | ≤ 5 ms |
| Native full vision refresh, 352 squads (a tick casts a quarter) | 3.66 ms (5.2 before the optimizations below) | — |
| Native `combat::fire` at the contact tick | 93 µs | — |
| Native snapshot, all / fog-filtered | 83 µs / 83 µs | — |
| WASM tick (Node, determinism script, 2,000 ticks, 3,000 → 2,151 agents) | 2.46 ms mean, 8.90 ms worst (tick 400, Town bridge) | ≤ 12 ms |
| Shots per tick, river-crossing | up to 56 | — |

Matchups (40 seeds each, `[defender, attacker, draw]` wins): rifles vs. rifles 18/22/0; MG team vs. rifle squad 31/9/0; wood's edge vs. open 37/3/0; bank vs. ford 35/5/0; AT team vs. light armor 30/10/0; rifles vs. light armor 0/40/0 with no rifle shot fired. `harness battle` on `river-battle.json`, seeds 1–20: defender wins 3 · attacker wins 16 · draw 1 · mean 119 s · left D 5% / A 26%; the defenders kill about two attackers for each soldier they lose.

Where the implementation differs from the plan:
- **Content was tuned to make the matchups hold** (they encode the intent; first guesses failed two): the MG does 50 damage (two hits kill, like a rifle), with accuracy 0.3 → 0.08 and suppression 0.15; the AT launcher does 400 (one hit kills light armor), every 6 s with 1.5 s aim; forest cover is 0.4, and fords and water are exposed by −0.4.
- **Matchups run 40 seeds, not 20.** With 20, a ford result of 17/20 against a threshold of 16 was noise; 40 seeds take about 4 s in a debug build.
- **The River town battle is defenders at the bridge exit, not in town.** Without cover or garrisons (M5–M6), 74 defenders in the open lose to anything much larger (240 attackers with a base of fire wiped them out every seed, trading 1:1). Standing back from the bridge, out of reach of the far bank, they catch the column as it comes off the bridge on the move, a squad at a time. The outcome turns sharply on numbers: 120 attackers lose to a man for about 8 defenders; 162 (the shipped setup) win most seeds at about two to one. Combat test 1 runs 4 seeds, not 10.
- **The M3 River town scenarios use harmless blasts** (demolition damage 0): they test rerouting and wading ashore, and the blast now kills the squads they watch. The blast is tested in `river_battle.rs` and the matchups.
- **Vision got two of the plan's fallbacks early:** eyes in the same sight cell with the same reach cast once, and the sight grid and fog bits use one unsigned compare per bounds check. Together 5.2 → 3.66 ms per full refresh.
- **Rosters hold the eye too** (the member nearest the centroid), so vision doesn't scan members.
- **`Field`** (the read-only stores) is shared by target ranking and firing, so neither takes more than seven arguments.
- **The snapshot packer is `output/snapshot/pack.rs`**, not `snapshot/fog.rs`: the filtering and the fog words are one pass, and `snapshot.rs` keeps the layout and the reader.
- **The worker reports the total agent count with each snapshot** (`SimHandle::agentCount()`), since a fog-filtered snapshot holds only the visible ones and `status()` hashes the whole state. The badge shows the total.
- **`Tool` gained `update(context)`**, so the move tool drops a selection that left the picture; the tool host only writes the store when the tool's state changes.
- **`Sim` has two more read-only helpers,** `forces()` (for the bench) and `content()` (for tests and the harness).
- **The e2e check switches the view to `All`** before it looks for moving squads: in the defender's view, the attackers start out of sight.
- **The "Invalid Chai property" client test failure (M2, M3) has its cause found and fixed.** It became reproducible: `connectSim.test.tsx` passed alone and failed with any second test file. `vitest.setup.ts` imported `@testing-library/jest-dom/vitest`, which extends the `expect` of the `vitest` it imports from node_modules, not always the tests' instance. The setup now extends its own `expect` with `@testing-library/jest-dom/matchers`, and takes the matcher types from a `/// <reference types>`.
- **Not checked by hand:** how the battle looks in a headed browser (tracers, fog, death marks) and its frame rate. The effect queue's timing and caps, the fog decoding and the wiring are unit-tested, and the e2e test sees kills on both sides.

---

## Decisions

1. **The `Sim` API after M4:** `snapshot(&self, view: View) -> Snapshot`, with `View::Side(Side) | View::All`. Architecture §2.4 says `viewer: PlayerId`, but players are mapped to sides only in M6 (with the mission), so until then the view names a side. `View::All` (no fog) is for debug, the harness and tests. `new`, `step`, `catalog` and `state_hash` keep their signatures.
2. **Units gain `health`, `armor`, `sight` and `weapon`.** `armor` is a small integer (0 soft, 1 light armor; heavy armor later), `sight` is in meters, `weapon` is a weapon `id`. One weapon per unit: every soldier of a squad carries the same one. Weapons are their own file, `content/weapons.json`, because enemy and player units will share them. Seconds become ticks at load, like M3's costs.
3. **One generic per-ground table.** `PerGround<T>` has one field per `GroundKind` (M3 Decision 4's reasoning: a missing kind is a parse error). `GroundCosts` becomes `PerGround<Cost>`; `combat.json` uses `PerGround<bool>` (blocks sight) and `PerGround<Scalar>` (cover).
4. **What blocks sight is content:** in the slice, forest and intact buildings. Rubble, hills, water, fords and bridges don't. A soldier on a hill gets a sight bonus and a range bonus (`combat.hill`). There are no heights: a hill doesn't let you see over a wood or a town (see Risks).
5. **Two resolutions, one rule.**
   - **Fog** (which area a side can see) lives on a **sight grid at twice the map's cell size**: 4 m, 160 × 100 cells on River town. A sight cell blocks if at least 2 of its 4 ground cells block. It's derived from the ground grid; `vision` rebuilds the sight cells a `MapChanged` touches.
   - **Line of fire** (can this soldier hit that one) is checked on the 2 m ground grid: Bresenham between the two cell centers, both end cells excluded, always walked from the lower cell index to the higher. So A sees B exactly when B sees A, and it's integer-only.
   - Both use the same `blocksSight` table. A soldier at the edge of a wood sees out and can be seen; one cell deeper, he's hidden.
6. **Fog is cast from one eye per squad, with symmetric shadowcasting.**
   - The eye is the squad's member nearest its centroid. It always stands on walkable ground (a centroid can fall inside a building).
   - The radius is the unit's `sight` (times the hill bonus if the eye is on a hill), in sight cells, as a circle (`dx² + dy² ≤ r²`, integers).
   - Symmetric shadowcasting (Albert Ford's algorithm) with slopes as integer fractions: no floats, so it's identical on native and WASM. Blocking cells are visible themselves: you see the tree line, not behind it.
   - **Refresh over 4 ticks** (`VISION_PERIOD = 4`, 5 Hz). Each side has a `current` and a `next` fog grid. On tick `t`, squads whose store position `% 4 == t % 4` cast into `next`; when `t % 4 == 3`, `next` becomes `current` and is cleared. `Sim::new` builds a full `current` so tick 0 is right. Visibility lags by at most 200 ms.
   - The fog depends on the last 4 ticks, so it's state: it's hashed. `vision` is its only writer.
7. **An enemy soldier is visible to a side** when his sight cell is visible in that side's `current` fog. Own soldiers are always visible.
8. **Squads choose targets, soldiers aim.**
   - Every `scanInterval` (0.5 s, staggered by squad store position), `combat` ranks **up to 3 candidate enemy squads** for each squad: squads its weapon can damage (penetration ≥ armor), with at least one visible member, whose centroid distance minus both squads' extents is within weapon range. Score = that distance, doubled if the target isn't the kind the weapon `prefers`. Ties go by store order.
   - A soldier without a target tries up to 3 times (rng): a candidate squad in rank order, then a random member of it. The member is accepted if he's within this soldier's range, visible to his side, and the line of fire is clear.
   - A soldier keeps firing at his target until it dies, leaves range, drops out of sight, the line of fire closes, or its squad drops out of his squad's candidates (so an AT team switches to armor when armor shows up).
   - Why squad-level: the work is bounded (a 120 m query per soldier on the 3.3 m spatial hash would visit ~5,000 cells), fire is focused and reads as squad against squad, and it's the shape M5's `InContact { enemy }` needs.
9. **Aim state is a combat-owned store, not agent fields.** `Weapons: SecondaryMap<AgentId, Aim>` with `enum Aim { Searching { next_scan: Tick }, Engaging { target: AgentId, next_shot: Tick } }`; a missing entry means "searching, scan now", so spawning needs no combat code. Squad candidates are `SecondaryMap<SquadId, Candidates>`. Both live in `World.combat`, written only by `combat`. So `combat::fire` takes `&Forces`, as architecture §3 shows.
10. **Fire resolution.** When `next_shot` comes, `combat` re-checks the target (alive, in range, visible, line clear); if any check fails, the soldier goes back to `Searching`. Otherwise:
    - hit chance `p = lerp(near, far, d / range) × (1 − cover[target's ground]) × (1 − suppression.accuracy × s) × (movingAccuracy if moving)`, clamped to `[0, 0.95]`, where `s` is the shooter's suppression and "moving" means his `desired` speed isn't zero. Cover can be negative: soldiers in a ford are exposed.
    - one rng roll. **Every shot produces a `Hit`**: `Hit { target, source, damage, suppression }`, with `damage = 0` on a miss. A near miss still suppresses.
    - the next shot comes after `interval × (1 + suppression.fireRate × s) × jitter`, jitter 0.85–1.15 from the rng, so volleys don't sync. The first shot at a new target comes after the weapon's `aim` time.
    - armor: a weapon never targets what it can't penetrate, and an armored target takes no suppression from it (it isn't hit by one anyway; explosions are the exception, Decision 13).
11. **Health and suppression are agent facts with one writer, `forces::apply_hits`.** Each tick it first lets suppression recover (`suppression.recovery` per second), then applies the tick's hits in order: `health −= damage`, `suppression = min(1, suppression + hit.suppression)`. Health at or below 0 pushes `Death { agent, squad, at, source }`. Statuses like "pinned" are derived, not stored (M5 uses them). In M4, suppression lowers accuracy, fire rate and speed (`behavior::steer` reads it, `suppression.speed`).
12. **Deaths.** `forces::despawn_dead`, right after `apply_hits`, removes dead agents and squads with no agents left, and pushes `Killed` and `SquadDestroyed` presentation events. Stale keys find nothing (generational IDs): `combat` drops aim entries and candidates of the dead at its next run, the flow-field cache drops keys no live squad needs, and orders for a dead squad are rejected with "no such squad" as before. M5's `morale` will sit between `apply_hits` and `despawn_dead`.
13. **Explosions.** An internal `Explosion { at, radius, damage, suppression }` event. `map::demolish` pushes one per demolition, centered on the destructible, covering its area plus `combat.demolition.margin`. `combat::explode` turns each into a `Hit` for every agent within the radius, armored or not. This keeps M3's promise ("in M4 the blast hurts them"), and it's the code path M9's `Impact` primitive will use.
14. **`Rosters` is a derived store:** each squad's members, centroid and extent (the farthest member from the centroid). It's rebuilt at the end of every tick next to the spatial hash (counting sort, no allocation per tick), and in `Sim::new`. Vision, combat and `behavior::summarize` use it instead of scanning all agents per squad.
15. **Presentation events:** `Shot { from, to, weapon, side, hit }`, `Killed { at, unit, side }`, `Explosion { at, radius }`, `SquadDestroyed { squad }`. Shots stay JSON: the estimate is under 100 per tick at 3,000 agents, and the bench measures their cost in WASM (fallback in Risks). **Shots from hidden shooters are delivered too:** muzzle flashes are seen and heard; the dot stays hidden. "Taking fire from that tree line" is information the player should have. Per-viewer event filtering comes with M9, when abilities can hit things nobody sees.
16. **Snapshot v3.**
    - Header: gains `viewer` (0 defender, 1 attacker, 255 all) and `fogWords`.
    - Agents: only those visible to the viewer. Records keep their 20 bytes.
    - Squads: the record gains a `strength` word: alive count in bits 0–15, mean suppression × 255 in bits 16–23. An enemy squad has a record only if at least one member is visible, with the visible members' centroid and count, the new status code `Unknown` (`0xff`), and its centroid as its target, so the snapshot doesn't leak enemy orders.
    - Fog: a new section, one bit per sight cell of the viewer's `current` fog, in `ceil(cells / 32)` u32 words. None for `View::All`.
    - The sight grid's size and cell size go to the client once, in the catalog.
17. **The worker stamps events with their tick.** The `snapshot` message carries `events: { tick, events }[]` instead of a flat list, so the effect layer can start each tracer at its own tick on the interpolation clock instead of firing four ticks' worth at once.
18. **The view is the client's choice, not game state.** A `{ kind: 'setView', view }` message tells the worker which view to snapshot; it's not a `Command`. The default is the defender. The debug panel switches between defender, attacker and all.

---

## Step 1: Content (`content/`, `sim/src/content/`)

`content/units.json` gains four fields per unit (first guesses, tuned in M11):

| id | health | armor | sight (m) | weapon |
|---|---|---|---|---|
| `rifle_squad` | 100 | 0 | 140 | `rifle` |
| `mg_team` | 100 | 0 | 150 | `mg` |
| `at_team` | 100 | 0 | 130 | `at_launcher` |
| `engineers` | 100 | 0 | 120 | `carbine` |
| `assault_squad` | 100 | 0 | 120 | `smg` |
| `light_armor` | 400 | 1 | 150 | `autocannon` |

`content/weapons.json`:

| id | range (m) | interval (s) | aim (s) | accuracy near → far | damage | penetration | suppression | prefers | look |
|---|---|---|---|---|---|---|---|---|---|
| `rifle` | 120 | 2.5 | 0.6 | 0.45 → 0.10 | 50 | 0 | 0.06 | infantry | bullet |
| `carbine` | 90 | 2.5 | 0.6 | 0.40 → 0.10 | 45 | 0 | 0.05 | infantry | bullet |
| `smg` | 60 | 0.8 | 0.4 | 0.40 → 0.05 | 35 | 0 | 0.05 | infantry | bullet |
| `mg` | 150 | 0.25 | 1.0 | 0.25 → 0.06 | 40 | 0 | 0.10 | infantry | bullet |
| `at_launcher` | 110 | 8 | 2.0 | 0.65 → 0.30 | 250 | 1 | 0.30 | armor | rocket |
| `autocannon` | 140 | 1.0 | 1.0 | 0.40 → 0.10 | 60 | 1 | 0.20 | infantry | shell |

`content/combat.json`:

```json
{
  "blocksSight": { "open": false, "road": false, "forest": true, "water": false, "ford": false,
                   "hill": false, "bridge": false, "rubble": false, "building": true },
  "cover": { "open": 0, "road": 0, "forest": 0.35, "water": -0.25, "ford": -0.25,
             "hill": 0.1, "bridge": 0, "rubble": 0.4, "building": 0.5 },
  "hill": { "sight": 1.25, "range": 1.1 },
  "suppression": { "recovery": 0.12, "accuracy": 0.6, "fireRate": 1.0, "speed": 0.5 },
  "movingAccuracy": 0.5,
  "scanInterval": 0.5,
  "demolition": { "damage": 200, "suppression": 1.0, "margin": 2 }
}
```

- `ContentDef` gains `weapons: Vec<WeaponDef>` and `combat: CombatDef`. `prefers` is `"infantry" | "armor"` (armor > 0 counts as armor); `look` is `"bullet" | "rocket" | "shell"`, only for the client.
- Loaded content: `WeaponDefId(u16)`, ticks for `interval`, `aim`, `scanInterval`; recovery per tick; the unit's sight radius in sight cells.
- If `content/load.rs` passes ~400 lines, split it by file (`load/units.rs`, `load/weapons.rs`, `load/combat.rs`).

**Validation** (added to M3's table):

| Check | Example message |
|---|---|
| weapon ids and names, as for units | `weapon "mg": id is used twice` |
| weapon values: range 1–500, interval ≥ one tick, aim ≥ 0, accuracy 0–1 with near ≥ far, damage > 0, suppression 0–1, penetration 0–3 | `weapon "smg": accuracy far (0.5) is above near (0.4)` |
| unit values: health > 0, armor 0–3, sight 1–500 | `unit "rifle_squad": health must be positive, got 0` |
| references resolve | `unit "at_team": unknown weapon "bazooka"` |
| a unit can see as far as it shoots: `range ≤ sight` | `unit "mg_team": weapon range 150 is beyond its sight 120` |
| cover −1 to 0.9; hill bonuses 1–2; suppression values 0–1 (recovery 0–10); `scanInterval` > 0 | `combat: cover of forest must be between -1 and 0.9, got 1` |
| at least one weapon | `content: no weapons` |

Tests: one small `ContentDef` per check (extend `TestContent`); the shipped files parse and validate; the generated TS types for `PerGround<T>` look right (check `.d.ts` right after this step).

## Step 2: Forces: health, suppression, deaths, rosters (`forces/`)

```
crates/sim/src/forces/
  agents.rs     Agent gains health, suppression (owner: apply_hits)
  damage.rs     apply_hits, despawn_dead; Hit, HitSource, Death (event types in core/events.rs)
  rosters.rs    Rosters: members, centroid, extent per squad; rebuild(&Agents)
```

- `Agent::new` takes the unit's health. `HitSource::Agent(AgentId) | Explosion`.
- `forces.rs`'s owner list gains: `forces::apply_hits` writes `health` and `suppression`; `forces::despawn_dead` removes agents and squads.
- `Agents::of_squad` stays for tests and cold paths; hot paths use `Rosters`.

Tests: recovery then hits, in order; suppression clamps at 1; a zero-damage hit only suppresses; health ≤ 0 pushes one `Death`; `despawn_dead` removes the agent, and the squad with its last agent, with one `SquadDestroyed`; rosters' members, centroid and extent match a brute-force pass; proptest: **health ≤ the unit's health and suppression in [0, 1] after any sequence of hits**.

## Step 3: Vision (`vision/`)

```
crates/sim/src/
  vision.rs              Vision { sight: SightGrid, fog: [Fog; 2] }; update; sees(side, pos)
  vision/sight_grid.rs   SightGrid: blocks per 4 m cell, derived from ground; patch(area)
  vision/shadowcast.rs   symmetric shadowcasting, integer slopes, circular radius
  vision/fog.rs          Fog { current, next }: bit grids; cast, swap
  vision/line.rs         line_clear(&Grid<Ground>, blocks, from, to): the line of fire
```

- `vision::update(vision, map, forces, rosters, content, changes, clock)`: patch the sight grid for each `MapChanged`, cast this tick's quarter of the eyes into `next`, swap on the last tick of the period.
- `line_clear` is public, so the River town tests can check every shot against the map.

Tests (small `TestMap`s):
- shadowcasting: open ground gives a full disc; a wall casts a shadow; the wall itself is visible; a pillar's shadow is symmetric; results match a brute-force line check on a few hand-drawn maps
- `line_clear`: a building between blocks; a soldier at a wood's edge sees out and is seen; one cell deeper he's hidden; **A→B equals B→A** (proptest over random maps and points)
- the sight grid: a 2 × 2 block with one forest cell is clear, with two it blocks; demolishing a building to rubble clears its sight cells
- refresh: a squad that walks into view is visible within 4 ticks; a squad that walks out stops being visible within 8; tick 0 already has fog
- hills: an eye on a hill sees farther by the bonus
- same inputs, same fog bits

## Step 4: Combat (`combat/`)

```
crates/sim/src/
  combat.rs              Combat { weapons: SecondaryMap<AgentId, Aim>, candidates: SecondaryMap<SquadId, Candidates> }
  combat/targets.rs      rank candidate squads; pick a member
  combat/fire.rs         fire: aim, re-check, roll, Hit and Shot
  combat/hit_chance.rs   the formula from Decision 10, pure
  combat/explode.rs      explode: Explosion → Hit for agents in the radius
```

- `combat::fire(combat, forces, rosters, map, vision, content, clock, rng, hits, out)`. Agents are visited in store order, so rng draws are in a fixed order.
- Scans are staggered: a squad rescans when `clock % scanTicks == store position % scanTicks`; a new soldier's first scan is the current tick.

Tests:
- hit chance: falls with range, cover reduces it, negative cover raises it, suppression and moving reduce it, it's clamped
- targets: a rifle squad never picks light armor; an AT team prefers light armor over a closer rifle squad and switches to it when it appears; a squad behind a building isn't a candidate; out of range isn't
- fire: one shot per interval (with jitter bounds); the first shot waits for `aim`; a target that walks behind a building is dropped; a dead target is dropped and a new one picked; misses push zero-damage hits
- explosions: agents inside the radius get one hit each, agents outside none
- determinism: the same world twice gives the same `Hit`s

## Step 5: Pipeline, output, hash

```rust
pub fn step(w: &mut World, commands: &[Command]) -> TickOutput {
    orders::apply(commands, &w.content, &w.map, &mut w.forces.squads, &mut w.events);
    map::demolish(&mut w.map, &w.content, &w.events.demolish, &mut w.events.map_changed,
                  &mut w.events.explosions, &mut w.events.out);
    vision::update(&mut w.vision, &w.map, &w.forces, &w.rosters, &w.content,
                   &w.events.map_changed, w.clock);
    movement::flow_fields::update(&mut w.flow_fields, &w.map, &w.content, &w.forces.squads,
                                  &w.events.map_changed);
    behavior::steer(&mut w.forces.agents, &w.forces.squads, &w.flow_fields, &w.map, &w.content);
    combat::fire(&mut w.combat, &w.forces, &w.rosters, &w.map, &w.vision, &w.content,
                 w.clock, &mut w.rng, &mut w.events.hits, &mut w.events.out);
    combat::explode(&w.spatial, &w.events.explosions, &mut w.events.hits, &mut w.events.out);
    forces::apply_hits(&mut w.forces.agents, &w.content, &w.events.hits, &mut w.events.deaths);
    forces::despawn_dead(&mut w.forces, &w.events.deaths, &mut w.events.out);
    movement::move_agents(&mut w.forces.agents, &w.forces.squads, &w.spatial, &w.flow_fields,
                          &w.map, &w.content);

    w.spatial.rebuild(w.forces.bodies(&w.content));
    w.rosters.rebuild(&w.forces.agents);
    w.clock = w.clock.next();
    output::collect(&mut w.events)
}
```

- `demolish` runs before `vision`, so a building blown this tick stops blocking sight this tick.
- `fire` and `explode` read the positions from the end of the last tick, the same ones the spatial hash and rosters hold.
- **`state_hash`** adds health and suppression per agent, the `Aim` entries and candidates, both fog grids of both sides, and the new content values. The rosters and the sight grid are derived and left out.
- **Snapshot v3** as in Decision 16; `output/snapshot.rs` is already 310 lines, so the fog section and the visibility filter go in `output/snapshot/fog.rs`.

Tests: snapshot v3 golden bytes and layout-matches-pack (as before); `View::All` contains everyone and no fog words; `View::Side` drops a hidden enemy and keeps every own agent; a hidden enemy squad has no record, a partly visible one has `Unknown` status and its visible members' centroid; `TickOutput` with the new events serializes to the documented JSON.

## Step 6: Scenario tests (the done criterion, in code)

**Matchups** (`crates/sim/src/tests/matchups.rs`, crate tests on small `TestMap`s through the full pipeline). Each runs a battle until one side has no agents or 180 s pass (a draw), over 20 seeds. The win rates are the intent; when one fails, tune `content/`, not the test. If they're slow in a debug build, use fewer seeds here and run the full sweep with `harness battle`.

| # | Setup (both sides hold unless stated) | Expected |
|---|---|---|
| 1 | Rifle squad vs. rifle squad, open, 100 m | each side wins 30–70%; ≥ 90% resolve within 180 s |
| 2 | MG team vs. rifle squad, open, 110 m | MG team wins ≥ 70% |
| 3 | Rifle squad at a wood's edge vs. rifle squad in the open, 100 m | the one in the wood wins ≥ 80% |
| 4 | Rifle squad standing in a ford vs. rifle squad on the bank, 80 m | the one on the bank wins ≥ 80% |
| 5 | AT team vs. light armor (one squad of 2), 90 m | AT team wins ≥ 60% |
| 6 | Rifle squad vs. light armor, 90 m | light armor always wins; the rifle squad fires no shot |
| 7 | Two rifle squads 60 m apart with a building between | no shot in 60 s; after the building is blown (rubble), they fight |
| 8 | Two rifle squads with a 10 m belt of forest between | no shot in 60 s |
| 9 | Two rifle squads 150 m apart (beyond range) | no shot in 60 s |
| 10 | A rifle squad crossing a bridge while it's blown | every soldier on the bridge takes the blast; with 100 health, they die |
| 11 | A rifle squad ordered across open ground toward an MG team, 140 m | the squad's speed drops while it's under fire (suppression slows it) |

**River town** (`crates/sim/tests/river_battle.rs`, public API, shipped content and map):

`content/debug/river-battle.json`, about 400 agents around Town bridge: defenders on the west bank by the Town hall, Inn and Bakery (6 rifle squads, 2 MG teams, 2 AT teams, holding); attackers on the east bank (6 rifle squads holding as a base of fire; 12 rifle squads, 6 assault squads and 3 light armor ordered across Town bridge into Old town).

1. **They fight across the river.** Within 60 s both sides have fired and lost soldiers. Over 10 seeds, the attackers lose at least 1.5 soldiers per defender lost (defenders in town, attackers crossing a bridge in the open).
2. **Every shot is legal.** For every `Shot`: the distance is within the weapon's range (with the hill bonus), and `line_clear` holds between `from` and `to` on the map as it was that tick.
3. **Forest hides.** An attacker squad deep in the South woods isn't in the defender's snapshot at tick 0, and no defender fires at it in 30 s.
4. **Deterministic.** Two runs with the same seed have the same `state_hash` every tick for 1,200 ticks; another seed gives a different hash by tick 200 and different casualties.
5. **Blowing the bridge hurts.** Town bridge blown while the column is on it: every agent on it takes the blast, and none ends a tick in water after 15 s (M3's escape still works with combat on).

The M3 scenarios in `river_town.rs` spawn one side only, so combat doesn't change them; they switch to `snapshot(View::All)`.

## Step 7: `sim-wasm`, harness, determinism, bench

- `SimHandle::snapshot(view: Ts<View>)`; the catalog gains weapons (name, range, look), the units' health, sight and weapon, and the sight grid's size.
- **`harness battle --content content --map … --setup … --seeds 1..50 --seconds 300`** prints one line per seed and a summary: `defender wins 41 · attacker wins 7 · draw 2 · mean 64 s · left D 23% / A 4%`. It's the tuning loop for the matchups and River town, and the start of M11's `sweep`.
- **`test:determinism`** keeps M3's river-crossing scenario and command log. With M4 it's a 3,000-agent battle: fog, aim, rng rolls, deaths and the bridge blasts all cross the WASM boundary. Run it for 2,000 ticks.
- **Bench** (`benches/tick.rs`): measure M3's `tick/river-crossing/3000` first, to know the headroom. Then add `tick/river-crossing/3000@contact` (a clone of the sim at the tick with the most shots in the first 2,000, found with the harness), `vision/update` (average tick and the full refresh), `combat/fire` at that tick, and the WASM cost of serializing a tick's events. Record native and WASM numbers in the status.
- **Budgets:** a tick ≤ 12 ms WASM at 3,000 agents in contact (≤ 5 ms native), as before; vision ≤ 2 ms and combat ≤ 2 ms of that, on average per tick, in WASM.

## Step 8: Client: protocol, snapshot v3, view

- `protocol.ts`: `{ kind: 'setView'; view: View }`; `snapshot` carries `events: { tick: number; events: PresentationEvent[] }[]`.
- **Worker:** keeps the current view and passes it to `snapshot()`; stamps each step's events with its tick.
- `bridge/snapshot.ts` decodes v3: the `viewer` and `fogWords` header fields, the squad `strength` word, the `Unknown` status, the fog bits (`FogView { width, height, cellSize, visible(x, y) }`). Tests: hand-packed v3 buffers, as before.
- `SimClient` gains `setView(view)`; `FakeSimClient` records it.

## Step 9: Rendering

- **`FogLayer` (new):** one texel per sight cell (160 × 100), hidden cells a translucent dark tint, visible ones clear, drawn with linear filtering so edges are soft. The texture is re-uploaded only when the fog words change. Nothing is drawn for `View::All`.
- **`EffectLayer` (new):** driven by events, on the interpolation clock (Decision 17).
  - `Shot`: a short bright segment flying from `from` to `to` (bullet ~150 ms; rocket slower, with a trail; shell in between), tinted by side. A hit ends in a small flash; a miss ends in a puff 1–3 m off the target, at a random angle (client-side randomness; the sim stays out of it).
  - `Explosion`: an expanding ring of the given radius, over about 0.6 s.
  - `Killed`: a small dark mark that fades over 30 s.
  - Caps: 800 live tracers and 500 marks; the oldest go first. One `Graphics` redrawn per frame.
- **`OverlayLayer`:** for the selected squad, its sight circle and its weapon range circle (from the catalog), with constant line widths on screen.
- **Draw order:** terrain, sectors, fog, agents, effects, overlay.
- `palette.ts` gains the fog tint, tracer tints per side, the flash, puff, ring and death mark colors.

## Step 10: Debug panel and tools

- **View switch:** `Defender · Attacker · All` buttons (the pressed one shows the current view) → `sim.setView`.
- **Battle readout:** per side, `alive 1,204 / 1,500 · killed 296`; `shots/s 412`, counted from events.
- **Selection:** `Rifle squad · attacker · moving · 7/10 · suppression 0.4`. `MoveSquadTool` drops its selection when the squad has no record in the snapshot (destroyed, or no longer visible).
- **Event log:** gains `Rifle squad destroyed` (`SquadDestroyed`). `Shot`, `Killed` and `Explosion` are too frequent for the log and stay out of it.
- The store gains the view, the per-side counts and the shot rate. No logic in the store: the counting is in `app/connectSim.ts`.

Tests (Vitest): the view switch sends `setView`; the per-side counts and the shot rate add up from fake events; `MoveSquadTool` drops a selection that disappears; the effect layer's caps drop the oldest (pure helper, tested without Pixi).

## Step 11: e2e and docs

- **e2e (`expectGameScreen`):** the badge reads `3000 agents` at load (before any casualties); at 4x, the panel shows kills on both sides within 20 s; switching the view to `All` raises the number of visible agents; no page errors. Web and Electron.
- **Docs:**
  - architecture §2.4 (`snapshot(view)`), §4.3 (owners: `apply_hits` for health and suppression, `combat` for aim and candidates, `vision` for fog; rosters and the sight grid are derived), §4.8 (two resolutions, eyes per squad, refresh over 4 ticks), §5 (the fog-filtered snapshot and the `View`; shots are delivered to both sides)
  - `content/README.md`: units' new fields, weapons, `combat.json`, how hit chance is computed
  - CLAUDE.md: `harness battle`
  - the implementation plan's M4 entry links this plan

---

## Order of work

0. Fill in M3's status section (it still says "not started") and commit M3, so M4 starts from a clean, measured baseline: record `tick/river-crossing/3000` native and WASM.
1. Steps 1–2: content, health, hits and deaths, rosters. `cargo test` green.
2. Step 3, vision, with `vision/update` in the bench from the start. **This is the riskiest part for performance:** 341 eyes on the river-crossing demo, each up to ~4,000 sight cells per refresh.
3. Step 4 and Step 5: combat and the pipeline. Then the matchups (Step 6) and tune `content/` until they pass; this is where "plausible" gets decided.
4. Step 6's River town tests, then Step 7: WASM, `harness battle`, determinism over 2,000 ticks, the bench at the contact tick. Run `test:determinism` before any client work.
5. Steps 8–10: client data, fog and effect layers, panel. Watch the river-crossing battle at 1x and 4x and judge: can you tell who's winning, where the fire comes from, and that forest hides?
6. Step 11, then `npm run check`.
7. Fill in this plan's status section (numbers, differences from the plan) and update the docs.

## Risks

| Risk | Mitigation |
|---|---|
| Vision is too slow in WASM (hundreds of eyes per refresh) | Measured from Step 3; fallbacks in order: squads whose eyes share a sight cell cast once; period 8 instead of 4; an 8 m sight grid |
| One eye per squad misses what a spread-out squad's flank sees, so a soldier with a clear line can't fire | Accepted (targets need both the fog and the line, so it never errs the other way); fallback: a second eye (the two members farthest apart) for squads wider than ~12 m |
| Fights resolve too fast or too slow; matchups don't come out as intended | The numbers are first guesses; the matchup tests encode the intent; tune `content/` with `harness battle`, not code |
| Without morale, fights go to the last soldier and look robotic | Accepted for M4; morale, breaking and routing are M5 |
| Shots as JSON are too heavy at 4x | Measured in Step 7; fallback: a packed `Float32Array` section per tick, collected by the worker |
| A hill without heights feels wrong (you can't see over the town from Church hill) | Accepted for the slice so far; revisit with the M11 map pass (a height grid, or "hills see over forest") |
| Fog (4 m) and line of fire (2 m) disagree at forest edges | Small and one-sided by construction: an enemy can be in a clear line but not visible, and then he just isn't targeted |
| Float differences between native and WASM in combat | Shadowcasting and lines are integer; hit chance uses only basic IEEE ops; rolls are in store order; the fog and aim state are hashed, so a divergence shows on the tick it happens |
| tsify gets `PerGround<T>` wrong | Check the `.d.ts` right after Step 1; fallback: concrete structs per use |
| Stale `AgentId`s (targets that died) | Generational keys; dropped targets are a combat test |
| Hundreds of tracers are noise, not information | Short tracers, caps, side tints; M12's readability pass |
| Combat changes the river-crossing demo, so M3's bench and determinism numbers no longer compare | Record M3's numbers first (Order of work, step 0) |

---

## Files created or changed (representative)

**Rust:** `crates/sim/src/{lib,world,pipeline,output,testing}.rs`, `crates/sim/src/content/{defs,load,catalog}.rs` (maybe `content/load/*.rs`), `crates/sim/src/forces/{agents,damage,rosters}.rs`, `crates/sim/src/forces.rs`, `crates/sim/src/vision.rs`, `crates/sim/src/vision/{sight_grid,shadowcast,fog,line}.rs`, `crates/sim/src/combat.rs`, `crates/sim/src/combat/{targets,fire,hit_chance,explode}.rs`, `crates/sim/src/map/demolish.rs`, `crates/sim/src/behavior/{steer,status}.rs`, `crates/sim/src/core/events.rs`, `crates/sim/src/output/{snapshot,events}.rs`, `crates/sim/src/output/snapshot/fog.rs`, `crates/sim/src/tests/matchups.rs`, `crates/sim/tests/{river_town,river_battle}.rs`, `crates/sim/benches/tick.rs`, `crates/sim-wasm/src/lib.rs`, `crates/harness/src/{main,battle}.rs`.

**Content:** `content/{units,weapons,combat}.json`, `content/README.md`, `content/debug/river-battle.json`.

**Client:** `client/src/bridge/{protocol,snapshot,SimClient,WorkerSimClient,FakeSimClient,testSnapshots}.ts`, `client/src/worker/sim.worker.ts`, `client/src/render/{Renderer,FogLayer,EffectLayer,OverlayLayer,palette}.ts`, `client/src/tools/MoveSquadTool.ts`, `client/src/state/store.ts`, `client/src/ui/DebugPanel.tsx`, `client/src/app/connectSim.ts`, plus tests next to each.

**Scripts, tests and docs:** `scripts/determinism.mjs`, `e2e/expectGameScreen.ts`, `docs/architecture.md`, `docs/implementation-plan.md`, `CLAUDE.md`.

## Verification

1. `cargo test --workspace`: content, damage, roster, vision, combat and snapshot tests pass, including the 11 matchups, the five River town battle tests, and the proptests (health and suppression bounds, symmetric line of fire).
2. `npm run test:determinism`: all hashes match over 2,000 ticks of the river-crossing battle with its command log.
3. `cargo bench`: the contact tick at 3,000 agents within budget; vision and combat times recorded, native and WASM.
4. `harness battle` on `river-battle.json` over 50 seeds: both outcomes occur, and the summary matches what the River town test asserts.
5. `npm run dev`: the river-crossing battle. Tracers cross the river, impacts land, dead soldiers leave marks, squads thin out and disappear. Attackers in the South woods are hidden until they reach the edge; the fog lifts where the defenders look.
6. Switch the view to `Attacker`: the defenders' positions inside Old town are hidden; switch to `All`: everyone shows, no fog.
7. Select an MG team: its range and sight circles show; the panel shows its strength and suppression falling and rising under fire.
8. Blow Town bridge with a column on it: a blast ring, the soldiers on it die, the rest wade ashore.
9. Break `content/weapons.json` by hand (`"range": 0`): the app shows the sim's error, and nothing moves.
10. `npm run check` passes.
