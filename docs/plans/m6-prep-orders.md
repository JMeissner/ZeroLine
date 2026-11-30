# M6: Prep phase and player orders — detailed plan

## Context

M5 is built: squads take cover, get pinned, break, rout and rally; garrisons hold buildings; a battle is over when a side has no soldiers or only routed squads ([plans/m5-behavior-morale.md](m5-behavior-morale.md)). But every battle is a setup file: both sides are placed by hand, and the only way to change one is a debug command that can move any squad, of either side, anywhere, for free.

**M6 is done when** the player can build a full defense of River town with the budget and start the assault, and invalid placements are rejected with a reason. `npm run check` passes.

M6 gives the slice its first half, **prep**: read the map, spend a budget, commit, watch. It builds:

- the mission: `MissionSetup` replaces `Setup`. It names the player's side, and starts either in prep (a budget, a deployment area, what's for sale, the attack that comes) or straight in the assault (the debug and test battles)
- `Phase` (`Prep`, `Assault { since }`), owned by a new `mission` module; `StartAssault` spawns the attack
- `economy`: the prep budget; unit and structure costs in content; a full refund for anything sold back during prep
- zones: rectangles the player draws for squads to hold. Each squad gets a share of its zone and spreads over it; after a fall back it returns to its zone (M5's "hold where it rallied" risk)
- structures from content: sandbag position, roadblock, minefield. Sandbags and roadblocks change the ground (cover, movement cost) and reuse M3–M5's derived-ground machinery; minefields go off under enemy soldiers
- player orders, checked against the phase, the side and the budget, every rejection with a short reason
- snapshot v5 (phase, budget, zones, structures) and the catalog's mission info
- the client: a prep panel (palette, budget, start button), the deploy, structure and select tools, zones, structures and the deployment area on the map, and rejection notices

**Not in M6:** the briefing and debrief screens, score, restart, win and loss (`Phase::Resolved`, M10); sectors changing hands and rally points per sector (M7); the AI deciding the attack (M8: M6's attack is a scripted list of groups); command points, abilities, and buying reinforcements during the assault (M9); trenches, bunkers and other structures; zone postures (hold to the last, delay, counter-attack); fallback lines; recon in prep; engineers building or clearing anything; structures being damaged; co-op.

## Status: built (2026-11-30); Step 9's tuning goal not met

Built as planned, all thirteen steps. Rust tests: 296 in `sim` (the nine prep and structure scenarios, the budget proptest, one test per rejection), 4 River town prep scenarios, 7 River town battle and 5 M3 River town scenarios, 31 in `harness`. Vitest: 93. Determinism: native and WASM hashes match over 2,000 ticks of the river-crossing battle and over 2,400 ticks of the River town mission with its defense log (prep, the start, contact). The e2e tests pass on web and Electron: the prep flow on the default mission, M5's checks on `?mission=river-crossing`. Clippy (native and wasm32), rustfmt, eslint and depcruise are clean. The river-crossing battle's agent positions over 1,200 ticks are identical before and after the move to `MissionSetup` (its state hashes differ only because the content and the mission are hashed and the content grew).

Measured:

| What | Result | Budget |
|---|---|---|
| WASM tick, river-crossing (Node, determinism script, 2,000 ticks, 3,000 → 2,804 agents) | 2.31 ms mean, 9.88 ms worst (tick 0) | ≤ 12 ms |
| WASM tick, River town mission with its defense (2,400 ticks, 0 → 388 agents) | 0.33 ms mean; 18.4 ms at tick 0 (31 commands: 15 squads deployed, 15 structures, 17 flow fields built), 10.2 ms at tick 600 (the attack spawns) | — |
| Native prep tick, River town with its defense standing (108 agents) | 0.12 ms | ≤ 0.5 ms |
| Native tick, river-crossing after 600 ticks (2,938 agents; M5: 2.38 ms) | 2.09 ms | ≤ 5 ms |
| Native tick at the contact tick (2,980 agents; M5: 2.23 ms) | 2.11 ms | ≤ 5 ms |
| Native `combat::mines`, 200 attackers on the ford's minefield (308 agents) | 1.2 µs | — |
| Native `behavior::update_agents` at the contact tick, from no stances (now with zone slots) | 0.99 ms (M5: 1.19 ms) | — |

`harness battle` on the River town mission with the defense log, seeds 1–20, 600 s, by the size of the scripted attack (the defense: 108 soldiers, 1,970 of the 2,000 budget):

| Attack | Defender wins | Attacker wins | Draw | Mean | Left D / A |
|---|---|---|---|---|---|
| 294 | 19 | 0 | 1 | 255 s | 72% / 4% |
| 394 | 3 | 0 | 17 | 569 s | 31% / 12% |
| **406 (shipped)** | 0 | 1 | 19 | 585 s | 32% / 18% |
| 426 | 0 | 6 | 14 | 505 s | 12% / 30% |
| 466 | 0 | 17 | 3 | 290 s | 2% / 51% |
| 546 (first guess) | 0 | 19 | 1 | 218 s | 0% / 64% |

The attack reaches every crossing (the River town test sees contact at all three bridges within 120 s), and across sizes both outcomes occur, but **no single attack size gives both within 20 seeds**: between the two regimes the battles grind into draws, both sides worn down and still standing after 600 s (survivors holding where their orders left them, the reserve never committed). That's the scripted attack's limit, not a tuning knob: it has no follow-up waves or second orders. M8's doctrines (which commit reserves and pick their moment) and M10's win and loss rules are where this resolves; the shipped attack (406) is the middle of the range.

Where the implementation differs from the plan:
- **A zone soldier's post stays inside his squad's share.** The cover search around his slot is limited to the share, and a post outside it is dropped, so when a squad joins or leaves a zone the others walk to their new shares (the plan's posts-around-the-slot alone left them at their old posts: a holding squad keeps its posts).
- **Squads bought into one zone in the same tick all spawn on their final shares** (`forces::deploy` spawns every squad first, then places them); otherwise the first spread over the whole zone and had to walk.
- **The minefield scenario checks morale, not suppression, before contact.** A mine's blast (120 damage) kills everyone it suppresses; the losses shake the rest.
- **Enemy structures show while a cell is in sight** (no memory of what was seen).
- **Erasing a zone in prep also refunds squads bought into it earlier in the same tick** (they haven't spawned yet), so the budget invariant holds within a tick. Likewise a command after `startAssault` in the same batch is treated as in the assault.
- **Setup errors name the start's lists:** `setup.start.squads[2].unit`, `setup.start.attack[0].side`.
- **The scripted attack is 406 soldiers, not about 600** (see the tuning table).
- `output/snapshot.rs` and `output.rs` were split (`snapshot/read.rs`, `output/hash.rs`) to stay near 400 lines.
- In the client, Escape in a palette tool goes back to selecting; a zone's label is `2 squads`; the prep panel shows what to do with the selection, and the refused order's reason in place of it.

---

## Decisions

1. **Prep runs inside the simulation, and the simulation ticks during prep.** Commands are the only input, so a prep is part of the replay (seed + content + map + mission + command log), and the M11 example defense can be a command log. The whole pipeline runs in prep: there's no enemy yet, so deployed squads simply walk to their zones, take posts and take seats, which is the player's first proof that the plan works. The phase changes only two things: which commands are accepted (`orders`), and when the attack spawns (`mission`). No other system looks at the phase. A prep tick with ~200 defenders costs a fraction of a millisecond.

2. **`Phase` is an enum owned by `mission`** (architecture §4.4 rule 5):
   ```rust
   pub enum Phase {
       Prep,
       Assault { since: Tick },
       // M10: Resolved { outcome }
   }
   ```
   - `orders::apply` accepts `StartAssault` only in prep and pushes a `StartAssault` request. `mission::start_assault` (right after `orders`) switches the phase and spawns the mission's attack groups through `forces::spawn_groups`, and pushes `AssaultStarted`.
   - A mission that starts in the assault starts in `Assault { since: Tick(0) }`.
   - The harness and the matchup outcome rule ("a side has no soldiers") count only in the assault: in prep the attacker has none.

3. **`MissionSetup` replaces `Setup`** (architecture §2.4). The JSON is `deny_unknown_fields`, with generated TS types:
   ```rust
   pub struct MissionSetup {
       pub player: Side,                 // the side PlayerId(0) commands
       pub rally: PerSide<Vec2>,         // as in M5
       pub start: Start,
   }
   pub enum Start {                      // tagged by "kind"
       /// Debug and test battles: both sides placed, the assault running from tick 0.
       Assault { squads: Vec<SquadGroup> },
       /// A mission: the player buys a defense, then starts the assault.
       Prep(Prep),
   }
   pub struct Prep {
       pub budget: u32,
       pub deploy: Vec<String>,          // sector names: where the player may build
       pub units: Vec<String>,           // unit ids for sale
       pub structures: Vec<String>,      // structure ids for sale
       pub attack: Vec<SquadGroup>,      // spawned when the assault starts (M8 replaces it)
   }
   ```
   - A mission in prep places no squads at all: everything the player has, they bought, so everything can be sold back at its cost. That keeps the budget rule exact (Decision 4).
   - `content/debug/river-battle.json` and `river-crossing.json` become `{ "player": "defender", "rally": …, "start": { "kind": "assault", "squads": [ … ] } }`. Their command logs don't change.
   - The first real mission is `content/missions/river-town.json` (Step 2).
   - The `Mission` in `World` is the validated form: sector, unit and structure ids resolved, the deployment area as a per-cell lookup built once from the sector grid.

4. **The budget is a number in `economy`, spent only through its API** (architecture §4.3: `orders` spends through `economy`).
   - `Economy { budget: u32 }`, set from the mission. `spend(cost) -> Result<(), String>` fails with `"Not enough budget: needs 120, 80 left"`; `refund(cost)`.
   - Units gain `cost` in `units.json` (every unit, so M8 and M9 can price the enemy and reinforcements the same way). Structures have `cost`.
   - Selling back in prep (withdrawing a squad, removing a structure) refunds the full cost. Erasing a zone withdraws its squads.
   - **Invariant:** in prep, budget + the cost of every own squad and structure = the mission's budget. Nothing can be bought or sold in the assault, and the budget left at the start of the assault stays as it is (M10 may score it).
   - Command points (M9) join `Economy` later; they're a different resource, not this budget.

5. **Zones are entities: a rectangle of cells that squads hold.**
   ```rust
   pub struct Zone { pub side: Side, pub area: CellArea }
   ```
   - The `Zones` store is a slotmap in `World.zones`, written only by `orders`. The client names a zone by `ZoneRef { index, version }`, as with squads.
   - A new order, `SquadOrder::HoldZone { zone: ZoneId }`. For the state machine it reads like `MoveTo` to the squad's share of the zone: advancing on the way, stopping in contact, holding on arrival. After it rallies, the squad goes back to its zone. `Hold` (hold where it stands) stays for setups and for squads whose zone was erased in the assault.
   - **Shares are derived, never stored.** The squads holding a zone (in store order) split it along its long side, each a strip as long as its unit's squad size is a part of the zone's total. A rifle squad and an MG team in a 40 m zone get 29 m and 11 m.
   - **Slots spread over the share:** a squad's arrival slots fill its strip evenly (rows and columns in the strip's proportions, on passable cells, no closer than the unit's spacing), instead of M3's hex around a point. A zone drawn along a riverbank turns into a line of dots. If the strip is too small, M3's hex around the strip's center is used. Posts (M5) are then searched around each soldier's slot, as now.
   - **Flow field:** `Goal::Zone(ZoneId)`, a multi-cell goal of the zone's passable cells, built like M5's `Goal::Building`: soldiers walk to the nearest edge of the zone, then steer to their slot.
   - Limits from `content/orders.json`: each side 4–120 m, at least one cell passable on foot. Zones may overlap.
   - Erasing a zone: in prep its squads are withdrawn (refunded); in the assault its squads get `Hold`.

6. **The player's orders.** `Order` gains:

   | Order | Phase | Does | Main rejections |
   |---|---|---|---|
   | `deploy { unit, to: Place }` | prep | buys a squad and spawns it on its slots in the zone, or at the building's doors, with `holdZone` or `garrison` | unit not for sale, budget, outside the deployment area, the place's own rejections |
   | `send { squad, to: Place }` | both | gives an own squad `holdZone` or `garrison` | not your squad, the place's own rejections |
   | `withdraw { squad }` | prep | removes an own squad, refunds its cost | not your squad, the assault has started |
   | `eraseZone { zone }` | both | removes an own zone (Decision 5) | not your zone |
   | `build { structure, at: Cell, turned: bool }` | prep | buys and places a structure, its top-left cell at `at`, turned 90° if `turned` | not for sale, budget, outside the area, ground, overlap |
   | `removeStructure { structure }` | prep | removes an own structure, refunds its cost | not yours, the assault has started |
   | `startAssault` | prep | Decision 2 | the assault has started |

   ```rust
   pub enum Place {                 // tagged by "kind"
       Zone { zone: ZoneRef },      // an existing own zone
       NewZone { area: CellArea },  // draws the zone and sends the squad into it
       Building { building: DestructibleId },
   }
   ```
   - `NewZone` lets one drag become one command, with no round trip for the new zone's ref.
   - **In prep, every place must be inside the deployment area:** every cell of a zone or a structure, and for a building the building itself. In the assault, zones may be drawn anywhere: sending a squad across the river is the player's call.
   - **Ownership:** `PlayerId(0)` commands `mission.player`'s squads, zones and structures. The debug orders keep working on both sides in every phase (the debug panel and the tests use them).
   - Units and structures are named by index (`UnitDefId`, `StructureDefId`), as in the catalog and the snapshot.

7. **Rejections are short, hand-written, and name the thing.** Every check returns a `String`; `orders::apply` turns it into `CommandRejected { reason, command }` as in M3. Examples:

   | Check | Reason |
   |---|---|
   | wrong phase | `The assault has started` / `Not during prep` |
   | deployment area | `Outside your deployment area` |
   | budget | `Not enough budget: needs 120, 80 left` |
   | for sale | `Assault squad isn't available here` |
   | ground | `Sandbag position can't go on water` |
   | overlap | `Overlaps Roadblock` / `Overlaps Town hall` |
   | zone size | `A zone must be at least 4 m wide` / `A zone can be at most 120 m long` |
   | zone ground | `Nowhere to stand in this zone` |
   | ownership | `Not your squad` / `Not your zone` |
   | garrison (M5) | `Light armor can't garrison`, `Mill is destroyed` |

   Checks run in this order, so the reason is the one a player expects: phase, ownership, for sale, place, budget. Nothing is spent when a command is rejected.

8. **Structures are content, and two of them change the ground.** `content/structures.json`:
   - `sandbags`: 4 × 1 cells, ground `sandbags` (cover 0.6, foot 1.3, vehicle 2).
   - `roadblock`: 5 × 1 cells, ground `roadblock` (cover 0.3, foot 2.5, vehicles can't pass).
   - `minefield`: 8 × 8 cells, effect `mines` (Decision 9). It doesn't change the ground.
   - Each structure lists the ground it may stand on (`"on": ["open", "road", "hill"]`).
   - **Ground kinds `sandbags` and `roadblock` join `GroundKind`.** The cost tables in `movement.json` and the cover and sight tables in `combat.json` gain a row each. Every system that reads ground through its kind (flow fields, steering, cover search, hit chance, sight) handles structures with no change. The cost: a structure that changes the ground differently needs a new ground kind (one variant, one row per table). The alternative, ground properties per structure def, breaks the per-kind tables every system reads, for no second use in the slice.
   - **Structures belong to the map,** beside the destructibles: `map/structures.rs` holds the `Structures` store (`Structure { def, side, area, state }`, `StructureRef` across the boundary). The ground grid is derived from terrain, destructibles and structures. `map::build` is the only writer: it places and removes structures on `Build` and `Clear` requests from `orders`, spends mines on `MineSpent` (Decision 9), and pushes `MapChanged`, so flow fields, the sight grid and arrival all update as they do for a blown bridge.
   - Placing rules, checked in this order: inside the map and the deployment area; no cell on another structure, or on a building (`Overlaps Town hall`); every cell on ground the structure allows (bridges are allowed for sandbags and roadblocks). A structure on a bridge falls with it: `map::demolish` removes it and its cells become water.
   - A structure placed on soldiers is allowed. Ground a soldier's class can't enter walks them out (M3's escape field).

9. **Minefields go off under enemy soldiers.**
   - Each minefield has `charges` (8). Each tick, each enemy soldier inside it (spatial hash, positions from the start of the tick) sets off a mine with `chance` per second. At most one mine per field per tick.
   - A mine is an `Explosion` at the soldier (`blast`: radius 3 m, damage 120, suppression 0.8). `combat::explode` turns it into hits as it does for demolitions, so it hurts and suppresses what's around, friends included.
   - `combat::mines` pushes `Explosion` and `MineSpent { structure }`. It runs before `map::build` in the same tick, so a charge is spent before the next tick's check. A field with no charges left is removed.
   - Own soldiers never set off their own side's mines.
   - The attacker doesn't see minefields: they're never in the attacker's snapshot, and M8's `CommanderView` won't have them. A mine going off shows only its explosion.

10. **Deploying spawns where the squad will stand.** A squad deployed into a zone spawns on its slots in its share (Decision 5), so it's in place at once; the other squads in that zone then walk to their narrower shares. A squad deployed into a building spawns around the building's door cells and walks in. Spawning goes through `forces` (the `Deploy` request), like the setup's groups.

11. **Withdrawn squads leave through the same path as the dead.** `orders` pushes a `Withdraw` request; `forces::despawn_dead` removes those squads as well, so every store that forgets dead soldiers forgets withdrawn ones. It pushes `SquadWithdrawn`, not `Killed`.

12. **Snapshot v5.**
    - Header: phase (0 prep, 1 assault), the viewer's budget (0 for `View::All` and the side without one), zone count, structure count.
    - Zone records (the viewer's own zones only): ref index, ref version, area (x, y, width, height as u16s), and how many squads hold it (derived when packing).
    - Structure records: ref index, ref version, def and side, area, charges. The viewer's own structures always; enemy structures only with a cell in sight, and minefields never.
    - Agent, squad and destructible records are unchanged.

13. **Presentation events:** `AssaultStarted`, `SquadWithdrawn { squad }`. Deploying, building and erasing show up in the snapshot, so they need no event. `CommandRejected` is shown to the player (Step 11).

14. **The catalog carries what the client shows but can't derive:** each unit's `cost`; the structures (name, cost, size, effect, allowed ground); and `mission`: the player's side, the starting budget, the deployment sectors, and the units and structures for sale.

15. **The client's phase comes from the snapshot.** The sim is the only source of truth: the prep panel shows when the snapshot says prep, and the assault HUD when it says assault. The app's own screen union (`loading | running | failed`) stays. M10 adds briefing and debrief around it.

---

## Step 1: Content (`content/`, `sim/src/content/`)

`content/units.json` gains `cost` (first guesses, tuned in M11):

| id | cost |
|---|---|
| `rifle_squad` | 100 |
| `mg_team` | 120 |
| `at_team` | 110 |
| `engineers` | 90 |
| `assault_squad` | 110 |
| `light_armor` | 250 |

`content/structures.json`:

```json
[
  { "id": "sandbags", "name": "Sandbag position", "cost": 20,
    "size": { "width": 4, "height": 1 }, "on": ["open", "road", "hill", "rubble", "bridge"],
    "effect": { "kind": "ground", "ground": "sandbags" } },
  { "id": "roadblock", "name": "Roadblock", "cost": 40,
    "size": { "width": 5, "height": 1 }, "on": ["open", "road", "bridge"],
    "effect": { "kind": "ground", "ground": "roadblock" } },
  { "id": "minefield", "name": "Minefield", "cost": 80,
    "size": { "width": 8, "height": 8 }, "on": ["open", "road", "forest", "hill", "ford"],
    "effect": { "kind": "mines", "charges": 8, "chance": 0.2,
                "blast": { "radius": 3, "damage": 120, "suppression": 0.8 } } }
]
```

`content/orders.json`: `{ "zone": { "minSide": 4, "maxSide": 120 } }`.

`movement.json` and `combat.json` gain the `sandbags` and `roadblock` rows (Decision 8).

- `ContentDef` gains `structures: Vec<StructureDef>` and `orders: OrdersDef`. Structure ids become `StructureDefId(u16)` in file order.
- New checks in `load/structures.rs`.

**Validation:**

| Check | Example message |
|---|---|
| cost 0–100,000 for units and structures | `unit "mg_team": cost must be between 0 and 100000, got -5` |
| structure size 1–32 cells each side | `structure "minefield": size must be 1–32 cells, got 0 × 8` |
| `on` names known ground kinds, at least one, not `building` or `water` | `structure "sandbags": can't stand on building` |
| a ground effect names `sandbags` or `roadblock` | `structure "wall": unknown ground "wall"` |
| mines: charges 1–100, chance 0–10 per second, blast radius 0.5–20 m, damage ≥ 0, suppression 0–1 | `structure "minefield": chance must be between 0 and 10, got 12` |
| zone limits: `0 < minSide ≤ maxSide ≤ 400` m | `orders: zone minSide (8) must not be above maxSide (4)` |
| ids unique, names non-empty | `structure "sandbags": id is used twice` |

Tests: one small `ContentDef` per check (extend `TestContent` with structures); the shipped files parse and validate; the generated `.d.ts` has `StructureDef` and the new `Order` variants (check right after this step).

## Step 2: Mission, phase, economy (`setup.rs`, `mission.rs`, `economy.rs`)

```
crates/sim/src/setup.rs      MissionSetup, Start, Prep, SquadGroup (JSON) and their validation
crates/sim/src/mission.rs    Mission (validated: ids, deployment cells), Phase, start_assault
crates/sim/src/economy.rs    Economy { budget }, spend, refund
```

- **Validation** (one `FieldError` as in M5, path first):

  | Check | Example message |
  |---|---|
  | deploy sectors exist | `setup.start.deploy[2]: no sector named "Old Town"` |
  | at least one deploy sector | `setup.start.deploy: name at least one sector` |
  | units and structures for sale exist | `setup.start.units[1]: unknown unit "tank"` |
  | budget 0–1,000,000 | `setup.start.budget: must be at most 1000000, got 5000000` |
  | attack groups as M5's groups, on the other side | `setup.start.attack[0].side: the attack is the attacker's, got defender` |
  | the total of the attack, at its largest, under `MAX_AGENTS` | as in M5 |

- `content/missions/river-town.json`: player `defender`; budget 2,000; deploy sectors *West road*, *Church hill*, *North crossing*, *Old town*, *Mill quarter* (everything west of the river, including the western halves of the bridges); the four player units and three structures for sale; the M5 rally points. The attack is the stand-in for M8: about 600 soldiers in three columns, one per bridge, `assault` orders to points behind each crossing, and the light armor on the main road. The columns are chosen when this step is built and tuned with `harness battle` in Step 9.
- `Sim::new(&ContentDef, &MapDef, &MissionSetup, seed)`. `World` gains `mission: Mission`, `phase: Phase`, `economy: Economy`, `zones: Zones`. `Sim::phase()` for tests and the harness.
- `mission::start_assault(phase, mission, content, map, requests, clock, rng, forces, out)`.
- Move the two debug setups to the new shape. `TestWorld` gains `.prep(budget, deploy cells)`; it starts in the assault unless told otherwise.

Tests: each validation message; the shipped mission parses and validates; the two debug missions start in `Assault { since: 0 }` and give the same `state_hash` sequence as before the move (the river-crossing determinism hashes don't change); `StartAssault` spawns the attack once, and a second one is rejected; `spend` and `refund` keep the budget exact; `spend` past zero fails and spends nothing.

## Step 3: Zones (`zones.rs`, `behavior/`)

```
crates/sim/src/zones.rs                  Zone, Zones, ZoneRef; shares (pure)
crates/sim/src/behavior/arrival.rs       slots spread over a share
crates/sim/src/behavior/destination.rs   HoldZone: the share's center; the zone as flow-field goal
crates/sim/src/behavior/state.rs         HoldZone in next_state (as MoveTo)
crates/sim/src/movement/flow_fields.rs   Goal::Zone
```

- `shares(zone, squads, content) -> Vec<(SquadId, CellArea)>`, pure. `behavior::Reads` gains `zones`.
- Tests:
  - shares: one squad gets the whole zone; a rifle squad and an MG team split 10:4 along the long side; a tall zone splits top to bottom; shares follow store order and cover the zone without gaps
  - slots: 10 soldiers in a 40 × 4 m strip stand in one line, at least `spacing` apart, on passable cells only; a strip too small falls back to the hex
  - a squad deployed into a zone holds there; a second squad deployed into the same zone makes the first walk to the narrower share
  - a squad that fell back walks back to its zone after it rallies, and holds there (not at the rally point)
  - erasing a zone in the assault leaves its squads holding where they stand
  - `Goal::Zone`: soldiers from either side of the zone go to the nearest edge

## Step 4: Structures (`map/structures.rs`, `combat/mines.rs`)

- `Ground` gains `Structure { id: StructureId, kind: GroundKind }`; the ground grid derives it from the structures over terrain and bridges.
- `map::build(map, content, build, clear, spent, map_changed, out)` places, removes and spends (Decision 8). `map::demolish` also removes structures on a blown bridge.
- `combat::mines(map, forces, spatial, content, rng, explosions, spent)` (Decision 9).
- Tests:
  - placing sandbags turns their cells to `sandbags`, and removing them gives the terrain back; both push `MapChanged`
  - a roadblock on a bridge: vehicles route over another bridge, foot soldiers cross slowly; blowing the bridge removes the roadblock
  - a soldier posting near sandbags takes a post on them; the hit chance on a soldier on sandbags is lower by the cover difference
  - a squad of enemy soldiers walking through a minefield sets off mines, at most one per tick, until the charges run out; then the field is gone
  - own soldiers walking through their own minefield set off nothing
  - the same seed gives the same detonations

## Step 5: Orders (`orders/`)

```
crates/sim/src/orders.rs            apply: the phase rules and the dispatch; Reads and Writes
crates/sim/src/orders/command.rs    Order, Place
crates/sim/src/orders/prep.rs       deploy, withdraw, build, removeStructure, startAssault
crates/sim/src/orders/squads.rs     send, eraseZone; place checks shared with deploy
```

- `orders::apply(commands, &Reads { content, map, mission, phase }, &mut Writes { squads, zones, economy, requests, out })`. Requests: `Deploy`, `Withdraw`, `Build`, `Clear`, `StartAssault`.
- `forces::deploy` (right after `mission::start_assault`) spawns the `Deploy` requests (Decision 10).
- Tests:
  - one test per rejection of Decision 7, each checking that nothing changed and nothing was spent
  - the check order: a command that is both outside the area and too expensive says `Outside your deployment area`
  - `deploy` with `newZone` creates exactly one zone and one squad; with `zone` it adds to that zone; with `building` the squad gets `garrison`
  - `send` works in both phases; `withdraw`, `build`, `removeStructure` and `deploy` only in prep
  - the player can't send, withdraw or erase the attacker's squads and zones; the debug orders still can
  - **invariant (proptest over random prep command sequences on a small map):** budget + the cost of every own squad and structure = the mission's budget, and the budget is never negative

## Step 6: Pipeline, output, hash

```
orders::apply             commands → orders, zones, budget; Deploy, Withdraw, Build, Clear,
                          StartAssault requests; rejections
mission::start_assault    phase; spawns the attack; AssaultStarted
forces::deploy            spawns bought squads on their slots
combat::mines             mines under enemy soldiers → Explosion, MineSpent
map::build                structures placed, removed, spent; MapChanged
map::demolish             as in M5; structures on a blown bridge go with it
vision::update … movement::move_agents   as in M5
forces::despawn_dead      the dead and the withdrawn
```

- `combat::mines` reads positions from the start of the tick (the spatial hash), like `combat::fire`.
- `World.events` gains the new request queues. `forces.rs`'s owner list gains `forces::deploy`; architecture §4.3 gains the phase (`mission`), the budget (`economy`, spent by `orders`), zones (`orders`) and structures (`map::build`).
- **`state_hash`** adds the phase, the budget, the zones and the structures. The mission is static and hashed once with the setup.
- **Snapshot v5** (Decision 12). Golden bytes, layout-matches-pack, and: the attacker's snapshot has no minefield; an enemy sandbag position appears only once seen; zones are only the viewer's own.

## Step 7: Scenario tests (the done criterion, in code)

**Prep and structures** (`crates/sim/src/tests/prep.rs`, small `TestMap`s, through the full pipeline; 40 seeds where there's randomness):

| # | Setup | Expected |
|---|---|---|
| 1 | Three rifle squads deployed into one 60 × 6 m zone | within 15 s every soldier stands in the zone, in three shares, no two closer than `spacing` |
| 2 | **Sandbags win.** A rifle squad on a sandbag line vs. a rifle squad in the open, 100 m | the sandbags win ≥ 70% |
| 3 | Light armor ordered over a bridge with a roadblock on it, another bridge 100 m away | it crosses by the other bridge; a rifle squad crosses the blocked one |
| 4 | Two rifle squads assault across a minefield toward a holding rifle squad | mines go off, the attackers lose soldiers and suppression before contact, and no defender's walk over its own field sets one off |
| 5 | A squad in a zone falls back under fire, then rallies | it returns to its share of the zone and holds there |

**River town** (`crates/sim/tests/river_prep.rs`, public API, shipped content, map and mission):

`content/missions/river-town.defense.json` is a command log: a full defense bought in prep, then `startAssault`. It covers North bridge, Town bridge, Mill bridge and the ford: rifle squads garrisoned in the Town hall, the Inn and the Mill, rifle squads and MG teams in zones behind sandbags at each bridge exit, AT teams on the main road, a roadblock on Town bridge, a minefield in front of the ford, a reserve in the old town. Its total cost is close to, and at most, the budget.

1. **A full defense fits the budget.** Every command of the defense log is accepted; the budget left is ≥ 0; the snapshot shows the zones and structures where the log put them.
2. **The defense stands before the assault.** By the `startAssault` tick, every bought squad holds its zone or sits in its building.
3. **The assault starts.** After `startAssault` the phase is `Assault`, the attack's squads exist, and within 120 s the sides are in contact at all three bridges.
4. **Rejections.** A deploy across the river (`Outside your deployment area`), sandbags in the water (`Sandbag position can't go on water`), a roadblock on the Town hall (`Overlaps Town hall`), and a deploy past the budget (`Not enough budget: …`) are each rejected; a `build` after `startAssault` says `The assault has started`.
5. **Deterministic.** Same seed and log, same `state_hash` every tick for 2,400 ticks (prep included); another seed differs by tick 200 after the assault starts.

M5's behavior scenarios, M4's matchups and the River town battles keep passing, unchanged apart from the setup's new shape.

## Step 8: `sim-wasm`, harness, determinism, bench

- `SimHandle::new` takes the `MissionSetup`. The catalog gains Decision 14's fields.
- **Harness:** `--setup` becomes `--mission` in `hash` and `battle`. `battle` gains `--commands` (applied on every seed) and counts the outcome only from the start of the assault, so `harness battle --mission content/missions/river-town.json --commands content/missions/river-town.defense.json` plays the defense against the scripted attack.
- **`test:determinism`:** a second run, the River town mission with its defense log, 2,400 ticks (prep, start, and contact), beside the river-crossing run.
- **Bench:** a prep tick with the defense standing (≤ 0.5 ms native); `combat/mines` with a full column on a field; the river-crossing contact tick stays within budget (≤ 12 ms WASM at 3,000 agents, ≤ 5 ms native).

## Step 9: Tuning pass

`harness battle` on the River town mission with the defense log, seeds 1–20, 600 s. The goal for M6 is a battle, not balance: the attack must reach every crossing and both outcomes must occur. Tune the attack's columns and the costs in content until they do; write the result in this plan's status. Balance across defenses is M11's.

## Step 10: Client: protocol, snapshot v5

- `bridge/snapshot.ts` decodes v5: phase, budget, zones, structures. Tests: hand-packed v5 buffers, as before.
- `protocol.ts` takes `MissionSetup`, `Place`, the new orders and events from the generated types. `SimClient.start(content, map, mission, seed)`.
- `app/start.ts` loads `content/missions/river-town.json` by default; `?mission=river-crossing` or `?mission=river-battle` loads a debug mission (the M5 e2e checks use it). It bundles `structures.json` and `orders.json` with the content.

## Step 11: Tools

```
client/src/tools/DeployTool.ts       a unit from the palette: drag = new zone; click in an own zone = join it;
                                     click on a building = garrison
client/src/tools/BuildTool.ts        a structure from the palette: footprint snapped to cells, R turns it,
                                     click places
client/src/tools/SelectTool.ts       the default: click an own squad, zone or structure;
                                     with a squad: click a zone or building, or drag a new zone → send;
                                     Delete → withdraw / erase / remove; Esc clears
client/src/tools/geometry.ts         drag → CellArea (snapped, normalised), footprint at a cell
```

- `Tool` gains `onPointerMove` and `onPointerUp`, and its preview gains a shape (`zone` or `footprint`, with `hint: 'ok' | 'blocked'`). `ToolHost` passes the preview to the battlefield through `app/`, as it does the selection; tools never import `render/`.
- **The hint is a hint, never the rule.** A footprint or zone is drawn blocked when it's outside the deployment area or unaffordable (data the client has: the sector grid, the catalog, the budget). Every other check is the sim's, and comes back as a rejection.
- Selection is a union: `{ kind: 'squad', ref } | { kind: 'zone', ref } | { kind: 'structure', ref }`.
- `MoveSquadTool` and `DemolishTool` stay as debug tools.

Tests (Vitest, against `FakeSimClient`): a drag sends one `deploy` with a `newZone` snapped to cells, and a click in a zone sends `zone`; a click on a building sends `building`; a tiny drag is a click; R turns the footprint and the `build` carries `turned`; Delete sends the right order for each selection kind; the hint is blocked outside the area and when the budget is short; a selection that disappears from the snapshot is cleared.

## Step 12: UI and rendering

**UI** (`ui/`, from the store; actions go out as callbacks wired in `app/`):
- `PrepPanel` (in prep): the budget (`Budget 1,240 / 2,000`); the palette of units and structures for sale with name and cost, items the budget can't pay for dimmed; the active item highlighted; a `Start assault` button; the notice line.
- **Notices:** the reason of the last rejected command the player sent, as the sim wrote it (`Outside your deployment area`), for 4 s. `app/connectSim.ts` picks out the `commandRejected` events; the store holds the text.
- `AssaultBar` (in the assault): `Assault 02:31` (time since the start), next to the speed control.
- The debug panel stays, collapsed by default (a toggle), so the prep panel has room.

**Rendering** (`render/`):
- `ZoneLayer`: own zones as outlined rectangles with a light fill in the side's color, the selected one brighter, and the number of squads holding it. The tool's zone preview is drawn here too.
- `StructureLayer`: sandbags as a brown strip, roadblocks as a dark bar with stripes, minefields as a dotted area (own only); the build preview's footprint (blocked: red).
- `DeploymentLayer` (in prep): everything outside the deployment area dimmed; the attacker's entry points as arrows at the map's east edge.
- `palette.ts` gains the zone, structure and deployment colors.

Tests: the pure helpers (zone label, dimming mask from the sector grid, footprint cells) without Pixi; the panel's affordability and notice rendering with React Testing Library.

## Step 13: e2e and docs

- **e2e** (web and Electron):
  - *Prep* (default mission): the panel shows `Budget 2,000`; choose Rifle squad and drag a zone west of Town bridge, and the budget drops by 100 and a zone appears; choose Sandbag position and click in the river, and the notice says `Sandbag position can't go on water`; click `Start assault`, and the bar shows `Assault` and the agent count rises; no page errors.
  - *Battle* (`?mission=river-crossing`): M5's checks, unchanged.
- **Docs:**
  - architecture §2.4 (`MissionSetup` as built), §3 (the pipeline as built), §4.3 (owners: phase, budget, zones, structures, deploys), §4.4 (`Phase` as built; why the whole pipeline runs in prep), §4.8 (structures in the derived ground), §5 (snapshot v5, the new orders and events), §6 (the tools as built)
  - `content/README.md`: `structures.json`, `orders.json`, unit costs, the mission file, and how deployment, zones and refunds work
  - `CLAUDE.md`: `--setup` → `--mission` in the harness commands
  - the implementation plan's M6 entry links this plan

---

## Order of work

1. Steps 1–2: content, mission, phase, economy. The debug missions in their new shape give the same hashes as before. `cargo test` green.
2. Step 5 without structures, then Step 3: orders, deploy, zones, shares, slots. Test 1 and 5 of Step 7.
3. Step 4, the rest of Step 5, and tests 2–4: structures and mines.
4. Step 6, then the River town tests and the defense log.
5. Step 8, then Step 9: WASM, harness, determinism with prep, bench, a first tuning pass. Run `test:determinism` before any client work.
6. Steps 10–12: client data, tools, panel, layers. **Build a defense by hand in the browser, then start the assault and watch at 1x.** Is a zone easy to draw where you meant it? Can you see what you bought and where? Does the line you drew become the line that fights?
7. Step 13, then `npm run check`.
8. Fill in this plan's status section (numbers, differences from the plan) and update the docs.

## Risks

| Risk | Mitigation |
|---|---|
| Shares reshuffle when a squad in a zone dies or is sent away, so the others leave their posts under fire | Accepted: the line closes the gap, which reads well. Watched in the River town battle. Fallback: shares change only while no squad of the zone is in contact. |
| Zones drawn across water or buildings give slots nobody can reach | Slots only on passable cells; a zone with no passable cell is rejected; Step 3's slot tests |
| The client's hint and the sim's rule disagree | The hint covers only two checks, both from data the sim sent; the rejection is always what counts |
| Prep at 4x speed, or a long prep, makes replays long | A prep tick is cheap (bench); the log only records commands |
| Minefields are too strong or never go off | Test 4 sets the intent; tune `chance`, `charges` and `blast` |
| Roadblocks leave the vehicles no route at all | Accepted: the squads show `noRoute` (M3), and M8's doctrine picks another axis. Not rejected at placement; the player can block every crossing if they pay for it. |
| A structure on a bridge outlives the bridge | `map::demolish` removes it (Step 4 test) |
| The scripted attack (M8's stand-in) makes the defense look too easy or hopeless | Step 9 asks only for a battle with both outcomes; balance is M11's |
| The debug orders let the player cheat | Accepted for the slice; the debug panel is collapsed. M12 decides whether release builds keep it. |
| `orders::apply` grows past 400 lines | Split as in Step 5 (`prep.rs`, `squads.rs`) |

---

## Files created or changed (representative)

**Rust:** `crates/sim/src/{lib,world,pipeline,setup,mission,economy,zones,output,testing}.rs`, `crates/sim/src/content/{defs,load,catalog}.rs`, `crates/sim/src/content/defs/structures.rs`, `crates/sim/src/content/load/structures.rs`, `crates/sim/src/orders.rs`, `crates/sim/src/orders/{command,prep,squads}.rs`, `crates/sim/src/map.rs`, `crates/sim/src/map/{terrain,structures,demolish}.rs`, `crates/sim/src/forces.rs`, `crates/sim/src/forces/{spawn,damage}.rs`, `crates/sim/src/behavior/{arrival,destination,state}.rs`, `crates/sim/src/movement/flow_fields.rs`, `crates/sim/src/combat.rs`, `crates/sim/src/combat/mines.rs`, `crates/sim/src/core/events.rs`, `crates/sim/src/output/{snapshot,events}.rs`, `crates/sim/src/output/snapshot/pack.rs`, `crates/sim/src/tests/prep.rs`, `crates/sim/tests/river_prep.rs`, `crates/sim/benches/tick.rs`, `crates/sim-wasm/src/lib.rs`, `crates/harness/src/{main,battle,hash}.rs`.

**Content:** `content/{units,movement,combat,structures,orders}.json`, `content/missions/river-town.json`, `content/missions/river-town.defense.json`, `content/debug/{river-battle,river-crossing}.json`, `content/README.md`.

**Client:** `client/src/bridge/{protocol,snapshot,testSnapshots,SimClient,FakeSimClient,WorkerSimClient}.ts`, `client/src/worker/sim.worker.ts`, `client/src/app/{start,ToolHost,connectSim}.ts`, `client/src/tools/{Tool,DeployTool,BuildTool,SelectTool,geometry}.ts`, `client/src/render/{ZoneLayer,StructureLayer,DeploymentLayer,Renderer,palette}.ts`, `client/src/state/store.ts`, `client/src/ui/{App,PrepPanel,AssaultBar,DebugPanel}.tsx`, plus tests next to each.

**Scripts, tests and docs:** `scripts/determinism.mjs`, `e2e/{expectGameScreen,web.spec,electron.spec}.ts`, `docs/architecture.md`, `docs/implementation-plan.md`, `CLAUDE.md`.

## Verification

1. `cargo test --workspace`: content, mission, economy, zone, structure, mine and order tests pass, including the five prep scenarios, the River town prep tests, the budget proptest, and every M4 and M5 scenario.
2. `npm run test:determinism`: all hashes match for river-crossing (2,000 ticks) and for the River town mission with its defense log (2,400 ticks, prep included).
3. `cargo bench`: the prep tick, the mines, and the contact tick within budget, native and WASM.
4. `harness battle --mission content/missions/river-town.json --commands content/missions/river-town.defense.json --seeds 1..20`: the attack reaches every crossing, and both outcomes occur.
5. `npm run dev`: River town opens in prep, with everything east of the river dimmed and the budget at 2,000. Drag a zone along the riverbank north of Town bridge with Rifle squad: ten dots appear in a line and the budget drops by 100. Add an MG team to the same zone: the rifle squad shifts over to make room.
6. Place sandbags on the bridge exit, a roadblock on Town bridge and a minefield before the ford. Try sandbags in the river and a deploy across it: each is refused with its reason. Spend more than the budget: refused, with what it costs and what's left.
7. Select a squad and press Delete: it's gone and the budget is back. Erase a zone: its squads go and are refunded.
8. Start the assault: the prep panel goes, the attack comes over all three bridges, the armor avoids the roadblock, mines go off at the ford, and a squad that falls back returns to its zone after it rallies.
9. Break `content/structures.json` by hand (`"chance": 50`): the app shows the sim's error, and nothing moves.
10. `npm run check` passes.
