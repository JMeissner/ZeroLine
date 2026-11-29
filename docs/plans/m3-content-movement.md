# M3: Content and movement — detailed plan

## Context

M2 is done. River town is authored in Tiled, imported and validated, and drawn with a camera that pans and zooms. 3,000 dots still wander at random and walk on water ([plans/m2-map-terrain.md](m2-map-terrain.md)).

**M3 is done when** squads of different movement classes path across River town through its bridges and the ford, and reroute after a bridge is blown. `npm run check` passes, including scenario tests that check exactly that on River town.

M3 answers the second big question of the slice: **can thousands of soldiers move across a real map, fast, deterministically, and react to the map changing under them?** It builds:

- content loading and validation (`content/units.json`, `content/movement.json`), with typed IDs and a catalog for the client
- squads, and agents that belong to them; the wander stand-in goes away
- movement classes with a cost per kind of ground, and cached flow fields per (goal, class)
- steering and separation, with a guard that keeps agents off ground their class can't enter
- the first `Command`s (debug "move squad" and "blow up"), `map::demolish`, `MapChanged`, and flow fields rebuilt when the map changes
- `TickOutput` with the first `PresentationEvent`s, including `CommandRejected`
- the client: the `Tool` interface with two debug tools, a debug panel, and snapshot v2 (squads and destructibles)

There is still no combat, no fog, no health. Squads have no state machine yet (M5): they hold, or move to a point.

## Status: done (2026-11-29)

`npm run check` passes. Clippy (native and wasm32), rustfmt, eslint and depcruise are clean. Rust tests: 137 in `sim`, 5 River town scenarios, 27 in `harness`. Vitest: 52. Determinism: 1,001/1,001 hashes match for the river-crossing scenario (3,000 agents) with its command log (a move at tick 200, Town bridge at 400, Mill bridge at 800). The e2e test passes on web and Electron, including blowing Town bridge with the debug tool.

Measured:

| What | Result | Budget |
|---|---|---|
| Native tick, river-crossing after 600 ticks, 3,000 agents (`cargo bench`) | 0.55 ms | ≤ 5 ms |
| Native snapshot packing (with squad statuses) | 89 µs | — |
| Native flow field build across River town, foot / vehicle | 1.69 / 1.78 ms | — |
| Native escape field build, per class | 0.62 ms | — |
| Native tick that blows Town bridge (6 live fields) | 5.5 ms | — |
| WASM tick (Node, determinism script) | 0.79 ms mean, 6.6–7.0 ms worst (the Town bridge tick) | ≤ 12 ms |
| WASM tick that builds one new field (tick 200) | 3.8 ms, so a field is about 3 ms | field ≤ 3 ms |
| River town scenario tests (debug build) | 1.5 s for all five | well under 1 s each |

In the dev client at 4x, the attackers stream to the three bridges and the ford, squeeze across, and fan out into hex formations at their targets. By tick 5,000 every attacking squad shows "arrived". The columns queue at the bridges for a while, which is bridge throughput, not a stall.

Where the implementation differs from the plan:
- **Escape directions are per movement class, not per field** (`movement/escape.rs`). They depend only on the ground and the class, so one per class is enough, and holding squads on a blown bridge wade ashore too (Decision 10 tied them to a field, which a holding squad doesn't have). They prefer orthogonal steps, and a stranded agent may move to any cell no farther from land: with "strictly closer" only, a diagonal way out needed the move to hit the exact cell corner, and agents got stuck at a bridge's corner.
- **Step costs are `round(cost × cellSize × 10)`, not × 100.** A smaller bucket ring made builds about 20 % faster; the diagonal ratio is still within 1 % of √2.
- **Builds are faster than the plan's two-pass design.** A field records each cell's direction while it's integrated (toward the neighbour that last lowered its cost; ties go to the first found in bucket and `DIRECTIONS` order) instead of in a second pass, and runs on a grid padded with an impassable border, one byte of ground kind per cell. Together that took a build from 5.7 to 1.7 ms native.
- **Stale fields are rebuilt two per tick, most-used first** (the plan's fallback). Before that, the Town bridge tick took 15 ms native. New orders still get their field at once. `FlowFields::stale_count` is there for tests.
- **Formation slots** (`behavior/arrival.rs`, new). Squads ordered to the same cell share its flow field, but each gets its own slot: the first at the target, the rest on hex rings one squad width apart. Slots the class can't stand on, or can't reach in a straight line from the target, are skipped. A squad follows the field until it's inside the formation with a clear line to its slot, then walks straight there. Slots are derived from the orders each tick, never stored. Without them, 50 squads sent to one point crushed into a single-file line along the road they came in on, and only one ever arrived. A squad's own arrival radius is still `spacing × √squadSize / 2`, with spacing at least `2 × radius + gap` for wide bodies; `Arrived` means every soldier is within that radius plus one `spacing` of the slot.
- **Separation strength is `max(separationStrength, unit speed)`.** At 2 m/s, a 6 m/s vehicle's pull toward its target beat separation and vehicles stacked on one spot.
- **Steering aims `lookahead` cells ahead along the field** (Decision 11 only had the turn rate), and an agent moves along its heading, slower the further that is from where it wants to go. Content gained `steering.lookahead` (3) and `steering.wadeSpeed` (1.2 m/s, the speed of a stranded agent). The plan's "ford-or-water cost" for wading didn't exist for vehicles, and a cost made the wade from mid-bridge too slow for scenario test 4.
- **Spawning floods breadth-first from `at`** over cells the class can enter (8-connected, no corner cutting, within 200 m) instead of a fixed spiral. A spiral could jump a river. Vehicles also claim the cells around them, so they don't spawn overlapping.
- **The spatial hash stores each body's radius**, and its cell size is `max(2 × largest radius + gap, map cell size)`, so a tiny radius can't make the grid huge.
- **`Map`'s destructibles and ground grid are private**, with accessors (`destructibles()`, `ground()`, `cell_at`, `ground_kind_at`, `cell_center`). Only `map::demolish` writes them.
- **The snapshot can be read back in Rust** (`Snapshot::agents()`, `squads()`, `destroyed()`). The scenario tests use only the public API, so they read what the client reads. A squad record packs unit, side and status into one `info` word; a holding squad's target is its centroid.
- **`SimHandle::step` takes a `CommandBatch`**, a transparent newtype that TypeScript sees as `Command[]`.
- **`Sim` has a few helpers besides the API:** `tick()`, `agent_count()`, `map()`, `flow_field_count()`. `Sim` is `Clone`, for the demolish bench.
- **Client:** `app/ToolHost.ts` holds the active tool and turns clicks into commands; the panel's tool buttons toggle. The store has `ToolChoice`, because `ui/` may not import `tools/`. `FakeSimClient.send` became the `SimClient` method, so its test helper is now `emit`.
- **Scenario tests:** test 3 checks that no agent is ever in water after the first 10 s. Test 4 blows the bridge when the squad's centroid passes the bridge's middle. `run` stops once every squad has arrived or has no route and nobody is in the water.
- **A flaky client test:** `connectSim.test.tsx` sometimes fails with "Invalid Chai property: toHaveTextContent", with identical files; a rerun passes. It isn't the fs module cache (disabling it didn't help) or a duplicate install. It also happened once in M2.
- **Not checked by hand:**
  - 60 fps in a headed browser; headless Chromium ran at 20–30 fps.
  - Verification 8 (a broken `units.json` in the app). The sim's message for it is tested, and so is the client showing a sim error; the two weren't run together.
  - Verifications 6 and 7 in the app. The ford rejection and the all-bridges-blown case are covered by sim tests, scenario test 5 and the client wiring tests.

---

## Decisions

1. **The `Sim` API after M3** is the final shape minus fog:
   - `Sim::new(&ContentDef, &MapDef, &Setup, seed) -> Result<Sim, SetupError>`. `SetupError` gains `Content(Vec<ContentProblem>)`.
   - `step(&mut self, commands: &[Command]) -> TickOutput`. `TickOutput` holds the tick's `PresentationEvent`s.
   - `catalog(&self) -> Catalog`: display data for the client (unit names, sizes), built from the validated content.
   - `snapshot()` and `state_hash()` keep their signatures.
2. **Content is split like the map:** `ContentDef` is the raw JSON (serde, `deny_unknown_fields`, Tsify), and `Content::load(&ContentDef) -> Result<Content, Vec<ContentProblem>>` validates it once into typed, read-only definitions. JSON refers to things by string `id` (`"movement": "foot"`); the loaded content uses index newtypes (`UnitDefId(u16)`, `MovementClassId(u8)`) assigned in file order, like `SectorId`. All problems are collected, as for maps.
3. **Unit definitions grow per milestone.** M3's `UnitDef` holds only what M3 uses: `id`, `name`, `squadSize`, `speed` (m/s on open ground), `movement` (class id) and `radius` (body radius in m). M4 adds weapons and health. Units are side-neutral; the setup says which side a squad is on.
4. **Movement classes are content: a cost per kind of ground.** `GroundKind` is `Ground` without its IDs: `open, road, forest, water, ford, hill, bridge, rubble, building`. A class gives each kind either a cost (seconds per meter, relative to the unit's open-ground speed) or `"impassable"`. The cost table is a struct with one field per kind, not a map, so a missing kind is a parse error and tsify types it as an object (M2 Decision 4). One number drives both the pathing cost and the actual speed on that cell.
5. **Two classes in the slice: `foot` and `vehicle`.** Vehicles can't use the ford, rubble or buildings, are slow in forest and fast on roads. So on River town, foot squads have a fourth crossing (the ford) that vehicles don't. Passability is checked at the agent's center only; a vehicle's body radius affects separation, not which cells it fits through. Clearance-aware paths are out of scope (see Risks).
6. **Agents belong to squads; squads hold only facts.** `Agent` gains `squad: SquadId` and loses `side`, which is derived from its squad (code rule 2). `Squad { unit, side, order }` is a slotmap entry (squads die in M4). Members are not stored on the squad: whoever needs them iterates agents. Squad *status* (holding, moving, arrived, no route) is derived from the order, the agents' positions and the flow field, never stored. The squad state machine arrives in M5.
7. **Orders are written only by `orders::apply`,** from `Command`s or from the setup at spawn. M3 has `SquadOrder::Hold | MoveTo { to: Vec2 }`. A squad keeps its order after arriving; it just stops moving.
8. **Flow fields are cached per `FieldKey { goal: Goal, class: MovementClassId }`.** `Goal::Cell(Cell)` is the only goal in M3; `Goal::Sector(SectorId)` (a multi-cell goal) comes with M7/M8. The cache is a `BTreeMap`, owned by `movement::flow_fields`. Each tick, `flow_fields::update` builds the keys the squads' orders need, drops keys no squad needs, and rebuilds fields whose class's costs changed under a `MapChanged`. Fields are derived, so they aren't hashed and need no single writer outside their module.
9. **Integer path costs, Dial's algorithm.** At load, each class's costs become integer step costs per ground kind (orthogonal step = `round(cost × cellSize × 100)`, diagonal = `round(… × 141.42)`). The integration field is built with a bucket queue (Dial's algorithm): costs are small bounded integers, it runs in near-linear time, and its visiting order is fixed by bucket and insertion order, so it is deterministic without float comparisons. Moves are 8-connected with no corner cutting past an impassable orthogonal neighbour.
10. **A field stores, per cell, a direction (0–7, or "goal", or "no route").** Passable cells point at their cheapest neighbour. Impassable cells point toward the nearest passable cell, from a second breadth-first pass ("escape" directions). That second pass is what gets agents off a bridge that was blown under them: in M3 they wade to the nearest bank; in M4 the blast hurts them.
11. **Steering is `behavior`, integration is `movement`.** `behavior::steer` sets each agent's `heading` and `desired` velocity from its squad's field, its unit's speed and the cost of the cell it stands on, turning at a limited rate so paths look smooth. Within the arrival radius of the target (`spacing × √squadSize / 2`) the agent eases to a stop. `movement::move_agents` adds separation and moves the agent, but **never into a cell its class can't enter**: it tries the move, then the x-only and y-only parts, then stays put. Separation uses each agent's radius (`rA + rB + gap`).
12. **`map::demolish` is the only writer of destructible state.** `orders::apply` turns a debug "blow up" command into a `Demolish { target }` event. `map::demolish` sets the state to `Destroyed`, re-derives the ground grid (a full re-derive is 64,000 cell writes, cheap enough), and pushes `MapChanged { area }` and a `Demolished` presentation event. Destroying something already destroyed is rejected in `orders::apply`.
13. **Commands carry a `PlayerId` from day one** (architecture §8, co-op). `Command { player: PlayerId, order: Order }`, `Order` internally tagged by `kind`. M3 has one player, `PlayerId(0)`, and two orders, both debug: `DebugMoveSquad { squad: SquadRef, to: Vec2 }` and `DebugDemolish { target: DestructibleId }`. Debug orders may target either side's squads. M6's phase rules decide when they're allowed. Every rejection comes back as `CommandRejected { reason, command }`; nothing fails silently.
14. **`SquadRef { index: u32, version: u32 }` is how the client names a squad.** It is the slotmap key split into two `u32`s, so it crosses to JS without a `bigint`. A stale or invented ref is rejected ("no such squad"). Squads spawned by the setup get refs in setup order, so a command log can name "the first squad".
15. **A replay is seed + content + map + setup + command log.** M3 adds the command log format: `[{ "tick": 200, "command": { … } }]`. The harness, the determinism test and the bench all replay the same log. The dev client doesn't play logs yet.
16. **The setup becomes a scenario of squad groups.** `Setup { squads: [{ unit, side, at, count, order }] }`. A group places `count × squadSize` agents on passable cells in a spiral around `at`, squad by squad, with a small seeded jitter. Spatial-hash cell size and separation tuning move to content; the cell size is derived from the largest body radius (code rule 2). The wander tuning is deleted.
17. **Snapshot v2 adds squads and destructibles.** The agent record keeps its 20 bytes, and its style word gains the squad's slot index in bits 16–31 (so the client can highlight a squad). New sections: one record per squad (ref, side, unit, centroid, status, order target) and one state word per destructible. `SnapshotLayout` becomes nested (`header`, `agent`, `squad`, `destructible`), still the client's only source for offsets.
18. **Tools arrive now, with two real implementations** (`MoveSquadTool`, `DemolishTool`), as code rule 8 asks. Left-click belongs to the active tool; right/middle-drag, wheel and keys stay with the camera (M2 Decision 12). Tools turn world-space clicks into `Command`s and never import `render/` or `ui/`.

---

## Step 1: Content (`sim/src/content.rs` and `content/`)

```
crates/sim/src/
  content.rs             Content: the loaded store; Content::load(&ContentDef)
  content/defs.rs        ContentDef, UnitDef, MovementDef, MovementClassDef, GroundCosts, Cost
  content/load.rs        ContentProblem, ContentSubject, validation
  content/catalog.rs     Catalog: display data for the client
```

`content/movement.json`:

```json
{
  "classes": [
    { "id": "foot", "name": "On foot",
      "cost": { "open": 1, "road": 1, "forest": 1.4, "hill": 1.25, "ford": 2.5, "water": "impassable",
                "bridge": 1, "rubble": 1.8, "building": "impassable" } },
    { "id": "vehicle", "name": "Vehicle",
      "cost": { "open": 1, "road": 0.7, "forest": 3, "hill": 1.5, "ford": "impassable", "water": "impassable",
                "bridge": 0.7, "rubble": "impassable", "building": "impassable" } }
  ],
  "steering": { "turnRate": 4.0, "separationGap": 0.3, "separationStrength": 2.0, "spacing": 1.6 }
}
```

`content/units.json` (the six slice units; numbers are first guesses, tuned in M11):

| id | name | squadSize | speed (m/s) | movement | radius (m) |
|---|---|---|---|---|---|
| `rifle_squad` | Rifle squad | 10 | 1.4 | foot | 0.4 |
| `mg_team` | MG team | 4 | 1.2 | foot | 0.4 |
| `at_team` | AT team | 3 | 1.3 | foot | 0.4 |
| `engineers` | Engineers | 6 | 1.3 | foot | 0.4 |
| `assault_squad` | Assault squad | 10 | 1.7 | foot | 0.4 |
| `light_armor` | Light armor | 2 | 6.0 | vehicle | 1.5 |

- `Cost` is `Factor(Scalar) | Impassable`, read from a number or the string `"impassable"`. Check the generated TS type early (`number | "impassable"`); if tsify gets it wrong, write the TS type by hand with `#[tsify(type = …)]`.
- `ContentDef { units: Vec<UnitDef>, movement: MovementDef }`. The harness, the determinism script and the client each assemble it from the two files.

**Validation** (`ContentProblem { subject, problem }`, `ContentSubject::{Unit(id), MovementClass(id), Steering}`, collected, one per line in `Display`):

| Check | Example message |
|---|---|
| ids: non-empty, `snake_case`, unique per file | `unit "rifle_squad": id is used twice` |
| names: non-empty | `unit "mg_team": name is empty` |
| unit values: `squadSize` 1–50, `speed` > 0, `radius` 0.1–5 | `unit "light_armor": speed must be positive, got 0` |
| references resolve | `unit "at_team": unknown movement class "boots"` |
| costs: 0.25–10, or impassable; at least `open` passable | `movement class "vehicle": cost of road must be between 0.25 and 10, got 0` |
| steering values in range | `steering: spacing must be positive, got 0` |
| at least one unit and one class | `content: no units` |

Tests: one small `ContentDef` per check (a `TestContent` builder in `testing.rs`), plus: the shipped `content/*.json` parses with `serde_json` (which, unlike the WASM boundary, rejects unknown fields; see M2 status) and validates.

## Step 2: Squads and the setup (`forces/`)

```
crates/sim/src/
  forces.rs              Forces { agents, squads }; Side; re-exports
  forces/agents.rs       Agent { squad, prev_pos, pos, heading, desired }, Agents (from forces.rs)
  forces/squads.rs       SquadId, Squad { unit, side, order }, Squads, SquadRef
  forces/spawn.rs        spawn_groups(setup, content, map, rng) → squads and agents
  setup.rs               Setup { squads: Vec<SquadGroup> }, validation
```

- `SquadGroup { unit: String, side: Side, at: Vec2, count: u32, order: SquadOrder }`, `order` defaulting to `hold`. `Side` and `SquadOrder` get serde and Tsify.
- **Spawning:** walk the cells around `at` in a fixed spiral, skip cells the unit's class can't enter, place agents one per cell at the cell center plus a seeded jitter of up to a quarter cell. Squads are filled one after another, so a squad's agents are next to each other.
- **Setup validation** (`FieldError` keeps M1's `{ field, problem }`, with an index): unit id known, `at` inside the map and passable for the unit's class, `count` ≥ 1, at most `MAX_AGENTS` in total, a `moveTo` target inside the map. Spawning reports a group whose spiral runs out of passable cells within 200 m.
- The wander module, `WanderTuning` and `Population` are deleted, and `content/debug/wander.json` with them.

**The demo scenario, `content/debug/river-crossing.json`**, is exactly 3,000 agents:

| Side | Where (east/west bank, ~100 m from the river) | Squads | Order |
|---|---|---|---|
| attacker | before North bridge | 50 rifle squads (500) | move to North crossing |
| attacker | before Town bridge | 50 assault squads (500), 15 light armor (30) | move to Old town |
| attacker | in the South woods | 50 rifle squads (500), 10 light armor (20) | move to the meadow by the ford |
| defender | Old town, Mill quarter, Church hill | 100 rifle (1,000), 51 MG (204), 50 AT (150), 16 engineers (96) | hold |

The light armor in the south has to take Mill bridge; the rifle squads next to them can also take the ford.

Tests: a group spawns `count × squadSize` agents, all on passable cells, each squad contiguous; a group next to water never puts agents in it; spawning is identical for the same seed; the first squad of the setup has `SquadRef { index: 1, version: 1 }` (the command log relies on it).

## Step 3: Demolition (`map/demolish.rs`)

- `map::demolish(map: &mut Map, requests: &EventQueue<Demolish>, changes: &mut EventQueue<MapChanged>, out: &mut EventQueue<PresentationEvent>)`.
- For each request in order: `state = Destroyed`, re-derive `map.ground`, push `MapChanged { area }` (the destructible's cells) and `PresentationEvent::Demolished { target }`.
- `Map` gets the one write method it needs, inside the `map` module; nothing outside it writes destructible state.

Tests: blowing a bridge turns its cells to water in `ground` and emits one `MapChanged` with its area; blowing a building turns it to rubble; two requests in one tick are applied in order.

## Step 4: Flow fields (`movement/`)

```
crates/sim/src/movement/
  costs.rs          StepCosts: per class, integer step cost per GroundKind (orthogonal, diagonal); None = impassable
  flow_field.rs     FlowField::build(goal, &Map, &StepCosts) → integration (u32) + directions (u8)
  flow_fields.rs    FlowFields: the cache (BTreeMap<FieldKey, FlowField>) and flow_fields::update
```

- **Build:** Dial's algorithm from the goal cells over the ground grid, 8-connected, no corner cutting. Then one pass for directions: each passable cell with a finite cost points at its cheapest neighbour (ties broken by a fixed neighbour order). Cells with no route get `NO_ROUTE`. Then the escape pass: a breadth-first search from passable cells into impassable ones; each impassable cell points one step closer to passable ground.
- **Memory:** River town is 64,000 cells; a field keeps its directions (64 KB) and its integration costs (256 KB, needed to tell "no route" from "far away" for the squad status). A few dozen live fields are well within budget.
- **`flow_fields::update(fields, map, content, squads, changes)`:** needed keys = `(goal cell of the order's target, the squad unit's class)` for every squad with a `MoveTo` order. Build missing keys, drop unused ones, and for each `MapChanged` rebuild every field whose class's step cost differs between the old and new ground anywhere in the changed area (a blown bridge affects both classes; a building turned to rubble affects only `foot`).
- **Sampling:** `FlowField::direction_at(pos)` and `FlowField::has_route(pos)`.

Tests (small `TestMap`s, from the M2 helper):
- a river with one bridge: the field routes over the bridge; with two bridges, over the cheaper one
- a ford: `foot` crosses it, `vehicle` goes round by the bridge, and with no bridge `vehicle` has no route
- no corner cutting between two diagonal water cells
- roads attract vehicles (lower cost), forest repels them
- the escape pass: every water cell next to land points at land
- the same inputs give byte-identical fields; building twice gives the same field
- after a bridge is blown and the field rebuilt, a cell east of the river routes over the other bridge
- the cache: a key appears when a squad is ordered, disappears when no squad needs it, and is rebuilt (not rebuilt) for a `MapChanged` that does (doesn't) change its class's costs

## Step 5: Steering and moving (`behavior/steer.rs`, `movement.rs`)

- `behavior::steer(agents, squads, fields, map, content)`: per agent, its squad's order → field → direction at its position (or the escape direction on an impassable cell) → desired velocity `= direction × unit.speed / cost(ground here)`. Heading turns toward it by at most `turnRate × tick`. Inside the arrival radius, the agent slows linearly to zero toward the target. With `Hold`, or no route, desired is zero.
- `movement::move_agents(agents, squads, spatial, map, content)`: separation with per-agent radii, then the guarded move (Decision 11). Agents already on impassable ground (a blown bridge) may move, but only toward the escape direction.
- `SquadStatus` (`Holding | Moving | Arrived | NoRoute`) is a derived function in `behavior/` over a squad's order, its agents and the fields. `output` uses it for the snapshot; nothing stores it.
- Remove `Bounds::clamp` from movement: the map edge is just impassable ground outside the grid.

Tests: an agent's speed on road vs. forest matches the class's costs; heading turns at the limited rate; a squad ordered across a TestMap arrives and settles inside the arrival radius; a squad on `Hold` doesn't drift (separation only); proptest: **no agent ever ends a tick on ground its class can't enter, unless it started the tick there**, and an agent that starts in water reaches land within `(distance to land) / (speed / ford-or-water cost) + 2 s`.

## Step 6: Commands, orders and output

```
crates/sim/src/
  orders.rs              orders::apply: the only writer of squad orders; rejections
  orders/command.rs      PlayerId, Command, Order, SquadRef, ScheduledCommand (the command log)
  output.rs              TickOutput, output::collect; state_hash
  output/snapshot.rs     SnapshotLayout v2, pack
  output/events.rs       PresentationEvent: CommandRejected, Demolished
  core/events.rs         + Demolish, MapChanged (internal event types)
```

- **Validation in `orders::apply`,** each failure a `CommandRejected { reason, command }`:
  - `unknown player 3`
  - `no such squad` (stale or invented `SquadRef`)
  - `the target is outside the map`
  - `Light armor can't go there: ford` (target cell impassable for the squad's class)
  - `no such destructible: 17`
  - `North bridge is already destroyed`
- A move order to an unreachable but passable cell is accepted; the squad shows `NoRoute` and the snapshot says so.
- **The pipeline:**

```rust
pub fn step(w: &mut World, commands: &[Command]) -> TickOutput {
    orders::apply(commands, &w.content, &w.map, &mut w.forces.squads, &mut w.events);
    map::demolish(&mut w.map, &w.events.demolish, &mut w.events.map_changed, &mut w.events.out);
    movement::flow_fields::update(&mut w.flow_fields, &w.map, &w.content, &w.forces.squads, &w.events.map_changed);
    behavior::steer(&mut w.forces.agents, &w.forces.squads, &w.flow_fields, &w.map, &w.content);
    movement::move_agents(&mut w.forces.agents, &w.forces.squads, &w.spatial, &w.map, &w.content);

    w.spatial.rebuild(w.forces.agents.positions());
    w.clock = w.clock.next();
    output::collect(&mut w.events)
}
```

- **`state_hash`** adds squads (ref, unit, side, order), each agent's squad, and the content's values (so the tick-0 comparison also catches content that parses differently). Flow fields and statuses are derived and left out.

Tests: each rejection reason; a valid command changes exactly one squad's order; events are cleared every tick; `TickOutput` serializes to the documented JSON; snapshot v2 golden bytes (as in M1) and layout-matches-pack.

## Step 7: Scenario tests on River town (the done criterion, in code)

`crates/sim/tests/river_town.rs`, using the shipped content and map, small setups and a fixed seed. Each runs until every squad has arrived or a time limit passes. Native run time stays well under a second each.

1. **Foot takes the ford.** A rifle squad in the South woods, ordered to the meadow west of the ford, arrives within 150 s, and at least half of its agents stood on ford cells along the way.
2. **Vehicles take a bridge.** Light armor with the same order arrives, never stands on a ford cell, and crosses Mill bridge.
3. **Rerouting.** A rifle squad in East suburb ordered to Old town; Town bridge is blown at tick 100, before the squad reaches it. The squad arrives via North or Mill bridge or the ford, and no agent ends a tick in water after the first 10 s.
4. **Caught on a bridge.** A squad crossing Town bridge when it's blown wades to a bank: every agent is on land within 15 s.
5. **No route.** All three bridges blown: light armor east of the river ordered west shows `NoRoute` and doesn't move; a rifle squad with the same order arrives via the ford.

## Step 8: `sim-wasm`, harness, determinism, bench

- `SimHandle::new(content, map, setup, seed)`, `step(commands) -> TickOutput`, `catalog()`. If `&Ts<Vec<Command>>` doesn't work as a parameter, take a `CommandBatch { commands }` wrapper.
- `harness hash --content content --map content/maps/river-town.json --setup content/debug/river-crossing.json --commands content/debug/river-crossing.commands.json --seed … --ticks …`.
- **The demo command log, `content/debug/river-crossing.commands.json`:** at tick 200, move the first squad somewhere new; at tick 400, blow Town bridge; at tick 800, blow Mill bridge. 1,000 ticks then cover spawning, moving, a reroute with rebuilt fields, and both command kinds crossing the WASM boundary.
- `scripts/determinism.mjs` loads the same five inputs and applies the log at the same ticks.
- **Bench** (`benches/tick.rs`): `tick/river-crossing/3000` after 600 ticks, so the columns are at the bridges and dense; `flow_field/build` for each class on River town; `demolish/rebuild` for the tick that blows Town bridge with every scenario field live. Record native and WASM numbers in the status.
- **Budgets:** a normal tick ≤ 12 ms WASM at 3,000 agents (≤ 5 ms native), as before. A field build should be ≤ 3 ms WASM. If the demolish tick exceeds 12 ms in WASM, rebuild dirty fields over several ticks (most-used first); until its field is rebuilt a squad follows the old one, and the movement guard keeps it out of the water.

## Step 9: Client: protocol, snapshot v2, catalog

- `protocol.ts`: `init` gains `content: ContentDef`; new `{ kind: 'commands'; commands: Command[] }`; `ready` gains `catalog: Catalog`; `snapshot` gains `events: PresentationEvent[]`. All types re-exported from the generated ones.
- **Worker:** commands that arrive between wake-ups are queued and passed to the next `step`; when it runs several ticks in one wake-up, the first step gets them. Events of all those steps go out with the snapshot.
- `bridge/snapshot.ts` decodes v2: agents (with squad slot), squads (`SquadView { ref, side, unit, centroid, status, target }`), destructible states. Tests: hand-packed v2 buffers, as in M1.
- `app/start.ts` imports `content/units.json` and `content/movement.json` (cast to their types, like the map in M2) and `content/debug/river-crossing.json`.
- `SimClient` gains `send(commands)`; `FakeSimClient` records them.

## Step 10: Rendering

- **`AgentLayer`:** dot size from the unit's radius (via the squad's unit in the catalog; at least the M1 size, so soldiers stay visible), and a brighter tint for the selected squad's agents.
- **`TerrainLayer`:** redraws a destructible when its state in the snapshot changes. A destroyed bridge isn't drawn (the water shows); a destroyed building is drawn as rubble (a broken outline in a dusty brown).
- **`OverlayLayer` (new):** for the selected squad, a ring around its centroid and a line to its order's target, with a marker; line widths constant on screen, like the sector lines.
- Draw order: terrain, sectors, agents, overlay.
- `palette.ts` gains the rubble, selection and order colors.

## Step 11: Tools and the debug panel

```
client/src/tools/
  Tool.ts             interface Tool { onPointerDown(at, ctx): Command[]; onKey(key): void; preview(): ToolPreview }
  MoveSquadTool.ts    click a squad (nearest centroid within 12 m) to select; click elsewhere to order it there
  DemolishTool.ts     click a bridge or building to blow it up
  hitTest.ts          pure: nearest squad to a point; destructible under a point
client/src/ui/
  DebugPanel.tsx      tool buttons, selected squad, squad counts by status, last events
```

- `app/` wires it: a left `pointerdown` on the canvas → `renderer.screenToWorld` → the active tool → `sim.send(commands)`. The tool's preview (selected squad) goes to the renderer and the store. Escape deselects; switching tools resets the selection.
- `ToolContext` gives tools the latest `SquadView`s, the map's destructibles and the catalog, all from `bridge/`.
- **Debug panel:** `Move` and `Blow up` buttons (pressed state shows the active tool); `Rifle squad · attacker · moving` for the selection; `squads: 341 · moving 180 · arrived 12 · no route 0`; the last five events as text (`Town bridge destroyed`, `Rejected: Light armor can't go there: ford`).
- The store gains the tool state as a union (`{ kind: 'idle' } | { kind: 'move'; selected: SquadRef | undefined } | { kind: 'demolish' }`), the squad counts and the event log. No logic in the store.

Tests (Vitest, against `FakeSimClient` and fake contexts): `hitTest` picks the nearest squad and the bridge under a point; `MoveSquadTool` selects, then commits `DebugMoveSquad` with the right ref, and a click on empty ground without a selection does nothing; `DemolishTool` commits `DebugDemolish` with the destructible's index; connectSim shows `CommandRejected` and `Demolished` in the panel.

## Step 12: e2e and docs

- **e2e (`expectGameScreen`):** the badge names River town and `3000 agents`; the M1 tick-rate check and the M2 camera check stay; the panel shows squads moving; choosing `Blow up` and clicking Town bridge (screen position computed from the fitted view) shows `Town bridge destroyed` in the panel; no page errors. Web and Electron.
- **Docs:**
  - architecture §2.4 (the API as built), §4.3 (orders, demolish, flow fields in the ownership table), §4.5 (the content files and `ContentDef` → `Content`), §5 (commands, events and the catalog now exist; `SquadRef`)
  - CLAUDE.md: the new `harness hash` arguments
  - the implementation plan's M3 entry links this plan
  - `content/README.md`: what each file holds and how ground costs work

---

## Order of work

1. Steps 1–3: content, squads and spawning, demolition; `cargo test` green with wander removed.
2. Step 4, flow fields, with `flow_field/build` in the bench from the start. **This is the riskiest part:** build time and how paths look decide the rest.
3. Steps 5–7: steering, orders, output, and the River town scenario tests. When they pass, the done criterion holds in code.
4. Step 8: WASM, harness, determinism with the command log, bench. Run `test:determinism` before any client work.
5. Steps 9–11: client data, layers, tools, panel. Watch the demo at 4x and judge the look of the paths and the jams.
6. Step 12, then `npm run check`.
7. Fill in this plan's status section (numbers, differences from the plan) and update the docs.

## Risks

| Risk | Mitigation |
|---|---|
| Field builds or the demolish tick are too slow in WASM | Dial's algorithm on integer costs; measured in the bench; fallback: rebuild dirty fields over several ticks (Step 8) |
| Paths look gridded (8 directions on 2 m cells) | Turn-rate smoothing; fallback: blend the four nearest cells' directions, or steer along the integration field's gradient |
| 1,500 attackers jam at a 4 m bridge; dense separation slows the tick | The bench measures the jammed tick; the guard keeps the jam on the bank, not in the water; spatial cell size derived from radii |
| Separation pushes agents into water or off a bridge | The guarded move (Decision 11) and the proptest invariant |
| A vehicle (3 m wide) fits through a 2 m gap, since passability is checked at the center | Accepted for M3; revisit in M11 if it reads wrong (cost penalty near impassable cells, or a clearance field per class) |
| Agents stranded on a blown bridge forever | Escape directions (Decision 10) and scenario test 4 |
| Tie-breaking differs between native and WASM | Integer costs, bucket queue with insertion order, fixed neighbour order; the command log in the determinism test blows bridges |
| tsify types for `Cost`, `Vec<Command>` or the nested layout come out wrong | Check the generated `.d.ts` right after Step 1 and Step 8; hand-written `#[tsify(type)]` or a wrapper struct where needed |
| Debug orders leak into the real game | Named `Debug…`; M6 decides when they're accepted |

---

## Files created or changed (representative)

**Rust:** `crates/sim/src/{lib,setup,world,pipeline,output,orders,forces,content,testing}.rs`, `crates/sim/src/content/{defs,load,catalog}.rs`, `crates/sim/src/forces/{agents,squads,spawn}.rs`, `crates/sim/src/orders/command.rs`, `crates/sim/src/output/{snapshot,events}.rs`, `crates/sim/src/map/demolish.rs`, `crates/sim/src/movement/{costs,flow_field,flow_fields}.rs`, `crates/sim/src/behavior/steer.rs` (and `behavior/wander.rs` deleted), `crates/sim/src/core/{ids,events}.rs`, `crates/sim/tests/river_town.rs`, `crates/sim/benches/tick.rs`, `crates/sim-wasm/src/lib.rs`, `crates/harness/src/{main,hash}.rs`.

**Content:** `content/{units,movement}.json`, `content/README.md`, `content/debug/river-crossing.json`, `content/debug/river-crossing.commands.json` (and `content/debug/wander.json` deleted).

**Client:** `client/src/bridge/{protocol,snapshot,SimClient,WorkerSimClient,FakeSimClient,testSnapshots}.ts`, `client/src/worker/sim.worker.ts`, `client/src/render/{Renderer,AgentLayer,TerrainLayer,OverlayLayer,palette}.ts`, `client/src/tools/{Tool,MoveSquadTool,DemolishTool,hitTest}.ts`, `client/src/state/store.ts`, `client/src/ui/{App,DebugPanel,SimStatusBadge}.tsx`, `client/src/app/{start,connectSim}.ts`, plus tests next to each.

**Scripts, tests and docs:** `scripts/determinism.mjs`, `e2e/expectGameScreen.ts`, `docs/architecture.md`, `docs/implementation-plan.md`, `CLAUDE.md`.

## Verification

1. `cargo test --workspace`: content, spawning, demolition, flow field, steering and order tests pass, including the five River town scenarios and the "never on impassable ground" proptest.
2. `npm run test:determinism`: all hashes match over 1,000 ticks of the river-crossing scenario with its command log (a move and two blown bridges).
3. `cargo bench`: a normal tick at 3,000 agents within budget; field build and demolish-tick times recorded.
4. `npm run dev`: 3,000 dots in squads; the attackers stream toward the river, through the three bridges, and the rifle squads in the south also wade the ford while the light armor next to them takes Mill bridge. About 60 fps.
5. Blow Town bridge with the debug tool while a column is on it: the bridge disappears, the agents on it wade ashore, and the column reroutes to the other crossings.
6. Select a light armor squad and order it onto the ford: the panel shows `Rejected: Light armor can't go there: ford`.
7. Blow all three bridges: vehicles east of the river show "no route"; foot squads still cross at the ford.
8. Break `content/units.json` by hand (`"speed": 0`): the app shows the sim's error, and nothing moves.
9. `npm run check` passes.
