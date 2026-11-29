# M5: Squad behavior and morale — detailed plan

## Context

M4 is built: two forces fight across the river on River town, with fog per side, squads picking target squads, soldiers aiming at soldiers, and suppression that slows soldiers and spoils their aim ([plans/m4-vision-combat.md](m4-vision-combat.md)). But soldiers stand where they were put and fight to the last one. Squads hold, or walk to a point, whatever happens to them.

**M5 is done when** squads take cover, get pinned, break and stream back visibly, and a scenario test shows a suppressed squad losing a fight it would otherwise win. `npm run check` passes.

M5 answers the second half of the slice's question, **does combat read well as dots?** M4 covered fire; M5 covers how soldiers react to it. It builds:

- content: `content/behavior.json` (morale, contact, cover, routing), and per unit `nerve`, `cover` and `garrison`
- the squad state machine: holding, advancing, in contact, assaulting, falling back, routed. One pure `next_state` function.
- morale per squad: casualties, suppression, a friendly squad breaking nearby (the cascade), recovery
- agent tactics: a post with cover near the squad's position, huddling when pinned, running when routed, a seat in a building
- garrisons: seats inside buildings, picked from the map; soldiers walk in, see out of the walls and fire from them
- orders: `assault` and `garrison` alongside `moveTo`; a rally point per side in the setup
- snapshot v4 (visual state per agent, new squad statuses, morale, who holds each building), and `SquadBroke`, `SquadRallied`, `Garrisoned` events
- the client: distinct dots for suppressed, pinned, routing and garrisoned soldiers, building outlines by holder, and the debug tool's assault and garrison clicks

**Not in M5:** zones and drawn positions, prep, budget and the `Phase` enum (M6); rally points that move with territory, supply, and morale from supply (M7); doctrines and AI-issued orders (M8); abilities that hit morale directly (M9); ammo; melee or close assault; vehicles carrying infantry; weapons damaging buildings; leaders or individual soldiers' morale; losing equipment to the enemy.

## Status: done (2026-11-29)

`npm run check` passes. Clippy (native and wasm32), rustfmt, eslint and depcruise are clean. Rust tests: 250 in `sim` (the twelve behavior scenarios, M4's eleven matchups, the proptests for morale bounds and nobody walking into a building without a seat), 7 River town battle scenarios, the 5 M3 River town scenarios, 30 in `harness`. Vitest: 74. Determinism: 2,001/2,001 hashes match over 2,000 ticks of the river-crossing battle with its command log (now with a garrison and an assault order). The e2e test passes on web and Electron: squads in contact, a `broke` line in the log, and the M4 checks.

Measured:

| What | Result | Budget |
|---|---|---|
| WASM tick (Node, determinism script, 2,000 ticks, 3,000 → 2,804 agents) | 2.94 ms mean, 10.92 ms worst (tick 0: every holding squad's cover search at once) | ≤ 12 ms |
| Native tick, river-crossing after 600 ticks (2,938 agents; M4: 1.93 ms) | 2.38 ms | ≤ 5 ms |
| Native tick at the contact tick (2,980 agents) | 2.23 ms | ≤ 5 ms |
| Native `behavior::update_squads` / `update_agents` / `morale::update` at the contact tick (392 squads) | 48 µs / 1.19 ms / 5 µs. `update_agents` is benched from no stances at all, every stopped squad searching for cover at once (the worst case, the tick-0 spike above); in a normal tick posts are kept | ≤ 1 ms together on average (WASM); not measured separately in WASM |
| Native full vision refresh at the contact tick (392 squads, seated eyes included; M4: 3.66 ms) | 3.88 ms | — |

`harness battle` on `river-battle.json`, seeds 1–20, 300 s: defender wins 19 · attacker wins 0 · draw 1 · mean 231 s · left D 49% / A 1%. The same soldiers holding in the open instead of garrisoning: defender wins 1 · attacker wins 15 · draw 4 · mean 165 s · left D 7% / A 50%. Over seeds 1–50 the garrisoned defense wins 47 and draws 3.

Where the implementation differs from the plan:
- **Content was tuned to make the scenarios hold** (they encode the intent; first guesses failed several): `casualty` 0.8 → 1.4 (a squad that loses 6 of 10 at once must break within a second: test 5), `rout.speed` 1.3 → 1.6 (30 m toward the rally point in 15 s), building cover 0.5 → 0.9 (test 10), AT team nerve 0.9 → 1.5 and autocannon suppression 0.2 → 0.15 (M4's AT-beats-light-armor matchup), and the MG pins instead of killing: accuracy 0.3/0.08 → 0.2/0.05, suppression 0.15 → 0.2 (test 3: with M4's MG a squad died in 8 s and never showed pinned).
- **Three rules the plan didn't have:**
  - *Cover also lowers the suppression a shot causes* (`× (1 − cover)`). Without it a garrison's facing wall was pinned by the volume of fire walls should stop, and lost to anything bigger.
  - *A seated soldier with nothing to shoot at moves to a free seat nearer the enemy his squad fights.* Seats are spread round the walls, so only the facing wall fires; without refilling it, a garrison stopped fighting once that wall's soldiers fell.
  - *A squad falling back or routed recovers morale only once no enemy is in its sights.* Rifle near misses hardly suppress, so broken squads rallied within seconds of breaking, under fire. (Applying this to every squad, not just shaken ones, made every long firefight end in a stand-off and was reverted.)
- **Contact is "one of its soldiers has a target", or mean suppression ≥ `contact.suppression`,** not "a candidate target": candidates are ranked by centroid distance minus both squads' extents, so an advance stopped 138 m out, beyond rifle range, and never fired.
- **Arrival:** the centroid inside the slot's radius (not radius plus one rank), so soldiers have gathered before posting; once holding, the looser radius plus one rank plus the cover radius, so moving to posts doesn't restart the walk. The `arrived` status is "holding at its order's target" (M3's every-soldier rule is gone).
- **Posts are points:** in the soldier's own cell, where he stands (a walk to the cell center made a holding line "move", at half accuracy, at the start of every fight).
- **Two destination functions:** `destination` (where it's moving now) and `objective` (where it's headed even while holding or in contact). Slots, flow fields and the snapshot's target use the objective, so a pause in contact doesn't drop the squad's field or slot.
- **The River town battle is an assault, with all six rifle squads in the buildings (two per building; the soldiers who find no seat wait outside).** An advance (`moveTo`) stalls in contact at long range against a garrison, which is right for an advance; pushing on is the AI's call (M8). M4's column walked in without stopping, which is what `assault` is.
- **Verification 4 is not met: on River town the attacker never wins** (0 of 50 seeds). A 162-soldier assault over Town bridge into rifle squads behind walls with cover 0.9 (which test 10 needs) is beaten every time; garrisoning one squad per building, or only the Town hall and the Inn, didn't change that (0 attacker wins in 30 seeds each). Turning it into a contest needs more than this setup can give: a base of fire that pins the garrisons, smoke (M9), or doctrines that pick their moment (M8). The River town tests ask what the plan asks (garrisons beat the open defense, 1.5 attackers per defender), and pass.
- **The River town collapse test runs on 25 s after the battle is decided,** then measures how far the routed squads got from where they broke. In this battle most attacks end with the attackers dead rather than routed away (they break on the bridge, under the garrisons' fire), so it often has few squads to measure.
- **Squads loop.** In the river-crossing demo squads break and rally many times (some 500 breaks in 5 minutes among 352 squads): an advance against a dug-in defense breaks, rallies, and goes back to its order. The plan's fallback (each break lowers the squad's morale ceiling) isn't built; it's left for the M11 tuning pass, with M6 zones and M8 doctrines changing what squads go back to.
- **`update_agents` and `morale::update` read `Combat`** (aims and candidates, for re-seating and for shaken squads' recovery). `orders::apply` keeps its signature. `update_squads` takes a `Reads` struct, and `summarize` and `pack` take `Picture` and `Sources`, to stay under clippy's argument limit.
- **Vision casts a seated soldier's eye from his seat's cell,** not his position (he may still be walking to it).
- **The e2e check goes back to 1x and the defender's view before blowing the bridge,** and the event log holds 8 lines: with breaks this frequent, the `destroyed` line scrolled away before it was seen.
- **Not checked by hand:** how the battle looks in a headed browser (dot states, building outlines) and its frame rate. The dot look is a tested pure function, and the e2e test sees contact and breaks.

---

## Decisions

1. **The order is the intention; the state is how the squad carries it out.** `Squad` keeps `order` (written only by `orders`) and gains `state: SquadState` (written only by `behavior::update_squads`) and `morale: Scalar` (written only by `morale::update`). A squad's state never copies what its order already says: the target of an advance is in the order, not in the state. After it rallies, a squad goes back to its order. A squad ordered to move goes back to its target; a holding squad holds where it ends up. (M6's zones give "hold" a place to return to.)

2. **Orders:** `SquadOrder` gains two variants. Setup JSON and debug commands can use both:
   - `Assault { to }`: go to `to` through fire, firing on the move, without stopping for contact.
   - `Garrison { building: DestructibleId }`: walk to the building and take seats inside.
   - `MoveTo { to }` now means *advance*: stop and fight on contact, then go on.
   - Debug commands: `DebugAssault { squad, to }` and `DebugGarrison { squad, building }`, beside the existing `DebugMoveSquad`. A garrison order is rejected with a reason if the target is not a building, is destroyed, or the squad's unit can't garrison (`"Light armor can't garrison"`). It isn't rejected for a full building or one held by the enemy: the soldiers who find no seat wait outside, and the reason shows on the map.

3. **The state machine:**
   ```rust
   pub enum SquadState {
       Holding,                       // standing; soldiers at posts with cover
       Advancing,                     // moving to the order's destination
       InContact { until: Tick },     // stopped to fight; resumes after `until`
       Assaulting,                    // moving through fire to the order's target
       FallingBack { since: Tick },   // shaken: walking back to the rally point, still firing
       Routed { since: Tick },        // broken: running to the rally point, not firing
   }
   ```
   Transitions are in one pure function, `next_state(state, &SquadContext, &BehaviorRules) -> SquadState`, checked in this order:

   | # | When | Then |
   |---|---|---|
   | 1 | `Routed { since }` | stays until `since + rout.seconds` has passed **and** morale ≥ `rally`; then the order's state (row 5) |
   | 2 | morale < `break` | `Routed { now }`, and a `Broke` event |
   | 3 | `FallingBack { since }` | stays until `since + fallBack.seconds` **and** morale ≥ `rally`; then the order's state |
   | 4 | morale < `fallBack` | `FallingBack { now }` |
   | 5 | the order's state: | |
   | | `Hold` | `Holding` |
   | | `MoveTo`: arrived | `Holding` |
   | | `MoveTo`: in contact (a candidate target, or mean suppression ≥ `contact.suppression`) | `InContact { until: now + contact.memory }` |
   | | `MoveTo`: `InContact { until }` with `now < until` | unchanged |
   | | `MoveTo`: otherwise | `Advancing` |
   | | `Assault`: arrived | `Holding`; otherwise `Assaulting` |
   | | `Garrison`: every living soldier seated, or no seat left | `Holding`; otherwise `Advancing` |

   - `SquadContext` is built once per squad per tick: order, morale, the clock, whether the squad has arrived, whether it has combat candidates, its mean suppression (from the roster), and how many of its soldiers are seated.
   - "In contact" counts being shot at, not only seeing someone: a squad under fire from a tree line it can't see still stops and takes cover.
   - "Arrived" means the squad's centroid is within its slot's radius plus one rank (`Arrivals`). That's simpler than M3's every-soldier rule, which stays for the `arrived` status.
   - `Routed` and `FallingBack` hold `since` so they last a minimum time; `InContact` holds `until`, so contact is remembered for a moment after the enemy drops out of sight. Being "pinned" is not a state: it's derived from suppression (Decision 7).

4. **Morale is a squad fact in `[0, 1]`, starting at 1.** `morale::update` runs between `apply_hits` and `despawn_dead`, as M4 planned. Each tick:
   - **casualties:** each `Death` in the squad: `−casualty / squadSize / nerve`. With `casualty` 0.8, a rifle squad that loses half its soldiers loses 0.4.
   - **suppression:** `−suppression × mean member suppression / nerve`, per second
   - **the cascade:** each `Broke` this tick takes `cascade.shock / nerve` off every other squad of the same side within `cascade.radius` of the broken squad's centroid. A squad gets at most one shock per tick, however many neighbors broke. That way a cascade spreads one ring of neighbors per tick instead of all at once, which is visible and testable.
   - **garrison:** a garrisoned squad's losses are multiplied by `garrison` (0.6). Walls steady nerves.
   - **recovery:** `+recovery` per second while mean suppression is below `calm`
   - clamped to `[0, 1]`
   - `nerve` is per unit (rifle squad 1.0, assault squad 1.2, AT team 0.9, engineers 0.8, light armor 2.0), so tougher units break later.
   - The squad state is written by `behavior`, which reads morale; morale reads the `Broke` events behavior pushed earlier in the same tick. One writer each, and no system calls another.

5. **Routing and falling back go to the side's rally point.** The setup gains `rally: { defender: Vec2, attacker: Vec2 }`. It is required and must be passable for every movement class. M7 replaces it with rally points per sector.
   - Both states steer along the flow field to the rally point (one field per side and class, cached like any other) and form up there in hex slots (`Arrivals`), so routed squads gather instead of piling onto one cell.
   - Falling back is a walk, with the usual speed and suppression slowdown, and the squad keeps firing (moving accuracy applies).
   - Routing is a run: `rout.speed × unit speed`, ignoring the suppression slowdown and pinning. The squad doesn't fire. Panic beats huddling, which is what makes the line collapse visibly.
   - Routed enemies stay targetable: shooting a fleeing squad is how a defense finishes an attack.

6. **One function says where a squad is going:** `behavior::destination(squad, rally, map) -> Option<Destination>`, with `Destination { point, goal }`. Routed or falling back: the rally point. Garrison: the building (goal `Goal::Building`, see Decision 9). Advancing or assaulting: the order's `to`. Holding: none. Arrival slots, flow-field keys, steering, status and the snapshot's squad target all use it, so they can't disagree about where a squad is headed.

7. **Agent tactics are a stance per agent, plus what's derived from suppression.**
   ```rust
   pub enum Stance {
       Free,                                          // follows the squad's movement
       Posted { post: Vec2 },                         // standing at a spot with cover
       Seated { building: DestructibleId, seat: u8 }, // inside a building
   }
   ```
   - The `Stances` store is a `SecondaryMap<AgentId, Stance>` in `World.behavior`, written only by `behavior::update_agents`. A missing entry means `Free`, so spawning needs no behavior code (the same convention as combat's aims).
   - **Posts:** when its squad stops (Holding or InContact), a free soldier picks a post. The search covers the cells within its unit's `cover` radius (8 m for infantry, 0 for vehicles) of where it stands. A cell must be passable for its class and not already taken as a post by its squad. The score is `cover(ground) − cover.distance × meters away`; ties go to the lower cell index. It keeps that post until the squad moves again, so soldiers don't shuffle between cells. Cover is the same per-ground table hit chance uses, so "taking cover" and "being harder to hit" are one rule.
   - **Pinned** is derived: `suppression ≥ combat.suppression.pinned` (0.7). A pinned soldier doesn't move unless its squad is routed, doesn't start a new shot (it keeps its head down), and is harder to hit: `proneCover` is added to its ground's cover.
   - **Suppressed** (≥ `suppression.suppressed`, 0.3) is only a visual threshold. The continuous effects on aim, fire rate and speed stay as in M4.
   - A squad is shown as *pinned* when at least half its soldiers are.

8. **Garrison seats are map data.** At load, each building gets `capacity` seats: its perimeter cells first, picked evenly around the walls (seat `i` is perimeter cell `⌊i × P / capacity⌋`), then interior cells if the capacity is larger than the perimeter. They're static, in `map/seats.rs`. Which soldier sits where is the `Seated` stance. Occupancy per building is derived from the stances each tick, never stored.
   - **Entering:** a soldier whose squad is garrisoning, standing on a passable cell next to its building, takes the lowest free seat. A seat is free when no soldier sits in it, and a building held by the other side has no free seats. Seats are spread round the walls, so a garrison watches every side.
   - **Inside:** a seated soldier walks to its seat's center at walking speed. The movement guard lets it onto its own building's cells only, and it takes no separation. Its cover is the building's (0.5). Line of fire already works: the end cells are excluded, so a soldier on the east wall fires east out of the building, and its line through the building to the west is blocked. Enemies outside see and hit the soldiers on the walls facing them, not those behind.
   - **Leaving:** a new order, routing, or the building being destroyed makes the soldier `Free`. It then stands on ground its class can't enter, and M3's escape field walks it out to the nearest passable cell, as it does off a blown bridge. A demolished building is rubble: the blast hits the soldiers inside, and the survivors step out onto it.
   - Units with `"garrison": false` (light armor) can't be ordered in.

9. **Flow fields gain a multi-cell goal:** `Goal::Building(DestructibleId)`. The goal cells are the passable cells next to the building, so each soldier walks to the nearest door. The field is built by the same Dijkstra, seeded from all goal cells at once. This is the shape M7's `Goal::Sector` will use.

10. **A garrisoned squad looks out of every wall.** Vision casts one eye per seated soldier instead of one per squad, with M4's same-cell deduplication, so it's at most one eye per occupied sight cell. The eye's own cell is a building cell. Shadowcasting already reveals the origin without testing it, and the building's other sight cells block, so a garrison sees out of its walls and not through the building. River town has nine buildings, so this adds at most ~70 eyes per full refresh.

11. **Combat changes are small:** a soldier of a routed squad, or a pinned one, doesn't start a shot (its aim drops to `Searching`). A pinned target gets `proneCover`. Nothing else in `fire` or `targets` changes.

12. **Visual state is derived when the snapshot is packed (architecture §4.4 rule 2).**
    - Agent style bits 8–11: 0 steady, 1 suppressed, 2 pinned, 3 routing. Bit 12: seated. Routing outranks pinned, and pinned outranks suppressed.
    - Squad status codes keep 0–3 (`holding`, `moving`, `arrived`, `noRoute`) and add 4 `inContact`, 5 `assaulting`, 6 `fallingBack`, 7 `routed`, 8 `garrisoned`, 9 `pinned`. Precedence: routed, falling back, pinned, garrisoned, then the state's own status.
    - **An enemy squad's status** is `routed` or `pinned` when it is (that's visible from across the field), and `unknown` otherwise: a running squad can be seen, its orders can't.
    - The squad record's target is its destination (Decision 6), so the rally point shows when a squad falls back.

13. **Snapshot v4.**
    - Squad `strength` word: bits 24–31 morale × 255, for own squads only (0 for enemies).
    - Destructible `state` word: bit 0 destroyed, bits 8–15 the holder's side (255 none), bits 16–31 seated soldiers. For an enemy-held building, only the visible ones count, and the side shows only if one of them is visible.
    - Agent records keep their 20 bytes. The header is unchanged apart from the version.

14. **Presentation events:** `SquadBroke { squad, side, at }`, `SquadRallied { squad, side }`, `Garrisoned { squad, side, building }`. Like `Shot` in M4, they go to both viewers until M9 brings per-viewer filtering. The client logs only its own side's, and sees enemy routing on the map.

15. **A battle is over when a side has no soldiers or every squad it has left is routed.** `harness battle` and the matchups use this rule, so a morale win counts as a win and fights don't go to the last soldier. `harness battle` also reports the routed squads per side.

---

## Step 1: Content (`content/`, `sim/src/content/`)

`content/units.json` gains three fields per unit (first guesses, tuned in M11):

| id | nerve | cover (m) | garrison |
|---|---|---|---|
| `rifle_squad` | 1.0 | 8 | true |
| `mg_team` | 1.0 | 8 | true |
| `at_team` | 0.9 | 8 | true |
| `engineers` | 0.8 | 8 | true |
| `assault_squad` | 1.2 | 8 | true |
| `light_armor` | 2.0 | 0 | false |

`content/behavior.json`:

```json
{
  "morale": {
    "casualty": 0.8,
    "suppression": 0.06,
    "recovery": 0.03,
    "calm": 0.15,
    "garrison": 0.6,
    "cascade": { "radius": 40, "shock": 0.15 }
  },
  "fallBack": { "below": 0.45, "seconds": 8 },
  "break": { "below": 0.2 },
  "rout": { "seconds": 12, "speed": 1.3 },
  "rally": 0.6,
  "contact": { "suppression": 0.25, "memory": 4 },
  "cover": { "distance": 0.03 }
}
```

`content/combat.json`'s `suppression` gains `"suppressed": 0.3, "pinned": 0.7, "proneCover": 0.2`.

- `ContentDef` gains `behavior: BehaviorDef`. Seconds become ticks at load, and rates per second become per tick, as before.
- `content/load.rs` is already split. The new checks go in `load/behavior.rs`.

**Validation** (added to M4's table):

| Check | Example message |
|---|---|
| unit values: nerve 0.1–10, cover 0–30 m | `unit "mg_team": nerve must be between 0.1 and 10, got 0` |
| morale rates 0–10, `calm` 0–1, `garrison` 0–1, cascade radius 0–500 m, shock 0–1 | `behavior: cascade radius must be between 0 and 500, got -5` |
| thresholds in order: `0 < break < fallBack < rally ≤ 1` | `behavior: break (0.5) must be below fallBack (0.45)` |
| durations: fall back and rout seconds ≥ one tick; contact memory ≥ 0; rout speed 0.5–3 | `behavior: rout seconds must be at least one tick` |
| suppression thresholds: `0 < suppressed < pinned ≤ 1`; prone cover 0–0.9 | `combat: suppressed (0.8) must be below pinned (0.7)` |

Tests: one small `ContentDef` per check (extend `TestContent`); the shipped files parse and validate; check the generated `.d.ts` for `BehaviorDef` right after this step.

## Step 2: Setup, orders, seats and the building goal

- **Setup:** `rally: PerSide<Vec2>` (`{ "defender": …, "attacker": … }`), required. Validation: inside the map and on ground every class can enter (`rally.attacker: Light armor can't stand on forest`). Group orders accept `assault` and `garrison`. A garrison group's building must exist and be a building, and its unit must be able to garrison. Add rally points to `river-battle.json` and `river-crossing.json` on roads behind each side's lines, chosen when this step is built. `TestWorld` gains `.rally(side, at)`, with defaults at the west and east edges of its map.
- **Orders:** `DebugAssault` and `DebugGarrison` with the rejections from Decision 2. `orders::apply` keeps its signature.
- **Seats:** `map/seats.rs`: `Seats` built at load from each building's area and capacity (Decision 8); `seats(building) -> &[Cell]`. Tests: a 6 × 6 building with capacity 12 gets 12 perimeter cells spread round all four walls; capacity 30 spills into the interior; seat order is fixed.
- **Building goal:** `Goal::Building(DestructibleId)`; `FlowField::build` takes a set of goal cells. Tests: every passable cell with a route reaches a cell next to the building; a soldier on the far side goes to the near door, not round the building; a destroyed building's goal is dropped (the squad's destination becomes none, and it holds).

## Step 3: Behavior: states, stances, destinations (`behavior/`)

```
crates/sim/src/behavior.rs                 re-exports; World.behavior: Behavior { stances }
crates/sim/src/behavior/state.rs           SquadState, SquadContext, next_state (pure)
crates/sim/src/behavior/squads.rs          update_squads: contexts, states, Broke and Rallied events
crates/sim/src/behavior/destination.rs     destination(squad, rally, map)
crates/sim/src/behavior/stances.rs         Stance, Stances, update_agents: posts and seats
crates/sim/src/behavior/cover.rs           the cover search (pure)
crates/sim/src/behavior/arrival.rs         slots from destinations, not only MoveTo
crates/sim/src/behavior/status.rs          the new statuses and their precedence
crates/sim/src/behavior/steer.rs           posts, seats, pinned, routing
```

- `update_squads(squads, rosters, combat, stances, map, content, rally, clock, broke, out)` writes `state`. It pushes `Broke` (internal), `SquadBroke` and `SquadRallied` on those transitions.
- `update_agents(behavior, forces, map, content)` writes stances: posts for soldiers of stopped squads, `Free` for moving ones, seats for garrisoning soldiers at a door. Seated soldiers whose building is gone, or whose squad stopped garrisoning, become `Free`.
- `steer` reads states and stances:
  - Routed: along the rally field at rout speed, ignoring pinning and the suppression slowdown.
  - Pinned: wants nothing.
  - Posted: walks to its post and eases to a stop there.
  - Seated: walks to its seat.
  - Otherwise: as in M3 and M4, toward the destination.
- `Rosters` gain mean suppression per squad (one more sum in the rebuild).
- If `behavior.rs` with `World.behavior` grows past ~400 lines, the store goes in `behavior/stances.rs`.

Tests (small `TestWorld`s):
- `next_state`: one test per row of Decision 3's table, plus: routing beats falling back; a routed squad doesn't rally before `rout.seconds` even with full morale; contact is remembered for `memory`, then the advance resumes; an assault ignores contact; garrisoning ends when every soldier sits or no seat is left
- destinations: routed and falling back go to the rally point; garrison goes to the building; holding goes nowhere
- cover search: next to a forest belt, posts land in forest; in the open, the post is where the soldier stands; no two soldiers of a squad share a post; posts stay put while the squad holds; vehicles don't search
- seats: soldiers arriving at a door take the lowest free seats; an enemy-held building gives no seat; a destroyed building frees everyone
- steering: a pinned soldier stands still; a pinned soldier in a routed squad runs; a posted soldier stops at its post

## Step 4: Morale (`morale.rs`)

`morale::update(squads, rosters, stances, content, deaths, broke)` follows Decision 4. `forces.rs`'s owner list gains `morale::update` for `morale` and `behavior::update_squads` for `state`.

Tests:
- each death costs `casualty / squadSize / nerve`; a higher nerve loses less
- full suppression drains `suppression / nerve` per second; below `calm`, morale recovers at `recovery`; it never leaves `[0, 1]` (proptest over random deaths, suppression and breaks)
- a garrisoned squad loses `garrison ×` as much
- a cascade: a `Broke` shocks friendly squads within the radius once, not enemies, and not squads beyond it; two neighbors breaking in the same tick shock a squad once

## Step 5: Movement, vision, combat

- **Movement:** `move_agents` takes `&Stances`. A seated soldier skips separation, and the guard allows its own building's cells. Everything else is unchanged; leaving a building reuses the escape field.
- **Vision:** `vision::update` takes `&Stances` and casts a garrisoned squad from each seated soldier's sight cell (Decision 10). Test: an eye seated on a building's east wall sees east of it and not west; a squad of four in a building spread round the walls sees on all sides.
- **Combat:** routed and pinned soldiers hold fire; a pinned target gets prone cover. Tests: a routed squad fires no shot; a pinned soldier fires no new shot until its suppression drops below the threshold; the hit chance on a pinned target is lower by the prone cover.
- **Invariant (proptest over random orders and blasts on a small map with a building):** no agent ends a tick on a building cell unless it's seated in that building, or it was there when the building fell or its seat was released, and is walking out.

## Step 6: Pipeline, output, hash

```rust
pub fn step(w: &mut World, commands: &[Command]) -> TickOutput {
    orders::apply(commands, &w.content, &w.map, &mut w.forces.squads, &mut w.events);
    map::demolish(&mut w.map, &w.content, &w.events.demolish, &mut w.events.map_changed,
                  &mut w.events.explosions, &mut w.events.out);
    vision::update(&mut w.vision, &w.map, &w.forces.squads, &w.rosters, &w.behavior.stances,
                   &w.content, &w.events.map_changed, w.clock);
    behavior::update_squads(&mut w.forces.squads, &w.rosters, &w.combat, &w.behavior.stances,
                            &w.map, &w.content, &w.rally, w.clock,
                            &mut w.events.broke, &mut w.events.out);
    behavior::update_agents(&mut w.behavior, &w.forces, &w.map, &w.content);
    movement::flow_fields::update(&mut w.flow_fields, &w.map, &w.content, &w.forces.squads,
                                  &w.rally, &w.events.map_changed);
    behavior::steer(&mut w.forces.agents, &w.forces.squads, &w.behavior.stances,
                    &w.flow_fields, &w.map, &w.content, &w.rally);
    combat::fire(/* as in M4 */);
    combat::explode(/* as in M4 */);
    forces::apply_hits(&mut w.forces.agents, &w.content, &w.events.hits, &mut w.events.deaths);
    morale::update(&mut w.forces.squads, &w.rosters, &w.behavior.stances, &w.content,
                   &w.events.deaths, &w.events.broke);
    forces::despawn_dead(&mut w.forces, &w.events.deaths, &mut w.events.out);
    movement::move_agents(&mut w.forces.agents, &w.forces.squads, &w.behavior.stances,
                          &w.spatial, &w.flow_fields, &w.map, &w.content);

    w.spatial.rebuild(w.forces.bodies(&w.content));
    w.rosters.rebuild(&w.forces.agents);
    w.clock = w.clock.next();
    output::collect(&mut w.events)
}
```

- `update_squads` runs before the flow fields, so a squad that breaks this tick gets its rally field this tick.
- It reads last tick's candidates. Combat ranks after steering, so contact lags by at most one tick plus the scan interval.
- `World` gains `behavior: Behavior` and `rally: PerSide<Vec2>` (static, from the setup). `Events` gains `broke: EventQueue<Broke>`.
- **`state_hash`** adds each squad's state and morale, the stances, and the rally points. Seats are map data and are hashed with the map.
- **Snapshot v4** as in Decisions 12 and 13. Golden bytes, layout-matches-pack, and: an enemy squad shows `routed` but not `inContact`; morale is 0 for enemies; a building's holder side is hidden while no occupant is visible.

## Step 7: Scenario tests (the done criterion, in code)

**Behavior and morale** (`crates/sim/src/tests/behavior.rs`, crate tests on small `TestMap`s through the full pipeline, 40 seeds where there's randomness). As with M4's matchups, the numbers encode the intent: when one fails, tune `content/`, not the test.

| # | Setup | Expected |
|---|---|---|
| 1 | **Suppression decides.** 10 rifles vs. 7 rifles, open, 100 m. Then the same with an MG team on the 7's side at 120 m, its bullets tuned to suppress only (damage 0.001) | without the MG, the 10 win ≥ 80%; with it, they lose ≥ 70% |
| 2 | A rifle squad holding in the open, 6 m from a forest belt, comes under fire | within 10 s, ≥ 80% of its soldiers stand in forest |
| 3 | A rifle squad in the open under fire from two MG teams at 120 m | within 10 s it shows `pinned`, and its pinned soldiers fire no new shots |
| 4 | A rifle squad advancing (`moveTo`) toward a holding rifle squad; the same squad ordered to `assault` | the advance stops within 3 s of first contact and fires; the assault keeps moving and reaches its target or dies trying |
| 5 | A rifle squad loses 6 of 10 to a blast | it breaks within a second, moves ≥ 30 m toward its rally point within 15 s, and fires no shot while routed |
| 6 | **Cascade.** Five rifle squads in a line, 25 m apart, morale 0.3; the first is broken. A sixth squad 100 m away | the next four break one after another, a tick apart; the sixth doesn't |
| 7 | A routed squad out of fire | it rallies no sooner than `rout.seconds`, then advances to its order's target again |
| 8 | A squad at morale 0.4 (between `break` and `fallBack`) under light fire | it falls back toward its rally point and keeps firing |
| 9 | A rifle squad ordered into a building with capacity 12 | within 30 s every soldier is seated on a building cell; it sees out of all four walls; it fires at an enemy east of the building, and an enemy west of it can't hit its soldiers on the east wall |
| 10 | **Walls win.** A garrisoned rifle squad vs. two rifle squads in the open, 100 m | the garrison wins ≥ 70% |
| 11 | The building of test 9 demolished with the squad inside | every occupant takes the blast; survivors stand on rubble, unseated, within 5 s |
| 12 | M4's eleven matchups, with morale on and Decision 15's outcome rule | they still pass, retuned if needed |

**River town** (`crates/sim/tests/river_battle.rs`, public API, shipped content and map):

`river-battle.json` puts the defenders where M4 wanted them: rifle squads garrisoned in the Town hall, Inn and Bakery, the MG teams at the bridge exit with their AT teams behind them, and rally points behind each side. The attack is M4's 162-soldier column over Town bridge.

1. **Walls and morale change the battle.** Over 20 seeds, the garrisoned defense wins more often than M4's defense in the open with the same soldiers, and the attackers lose at least 1.5 soldiers per defender.
2. **The line collapses visibly.** In seeds the defenders win, at least half the attacking squads still alive at the end are routed or falling back, and their centroids have moved ≥ 50 m east since they broke.
3. **Garrisons hold their seats.** No seated soldier ever stands outside its building; every shot from a seated soldier passes M4's legality check (range, `line_clear`).
4. **Deterministic.** Same seed, same `state_hash` every tick for 1,200 ticks; another seed differs by tick 200.

M4's River town scenarios keep passing. Those that spawn one side give it a rally point and don't see any fighting.

## Step 8: `sim-wasm`, harness, determinism, bench

- The catalog gains each unit's `garrison` and the buildings' capacities. The client already has the buildings.
- **`harness battle`** uses Decision 15's outcome rule and prints `routed D 1 / A 9` in its summary.
- **`test:determinism`:** the river-crossing command log gains a `debugGarrison` (defenders into the Town hall at tick 100) and a `debugAssault` (an attacker column at tick 300), so seats, routing and cascades cross the WASM boundary. 2,000 ticks.
- **Bench:** `behavior/update_squads`, `behavior/update_agents` on the tick the most squads stop at once (the cover search's worst case), `morale/update`, and the river-crossing tick at contact as in M4. Budgets: behavior and morale together ≤ 1 ms per tick on average in WASM. The whole tick stays ≤ 12 ms WASM at 3,000 agents (≤ 5 ms native).

## Step 9: Client: protocol, snapshot v4

- `bridge/snapshot.ts` decodes v4: the agent visual state (`visualOf(style)`, `seatedOf(style)`), the new statuses, morale in the strength word, and the destructible holder and occupants. Tests: hand-packed v4 buffers, as before.
- `protocol.ts` takes the new orders and events from the generated types.

## Step 10: Rendering

- **`AgentLayer`:** tint and scale by visual state, from `palette.ts`. Suppressed: the side color dimmed. Pinned: darker and 0.75 × the size (huddled). Routing: the side color washed toward white, so a running squad stands out against a steady one. Seated: the normal dot, drawn over the building. Tints are set only when they change, as now.
- **`OverlayLayer`:** occupied buildings get an outline in the holder's side color, with a thicker line when full. For the selected squad, the line to its target now shows where it's really going: the rally point when it falls back, the building when it garrisons.
- `palette.ts` gains the state tints and the holder outlines.

## Step 11: Debug panel and tools

- **`MoveSquadTool`:** with a squad selected, a click on an intact building sends `debugGarrison`. A click elsewhere sends `debugMoveSquad`, and a Shift-click sends `debugAssault`.
- **Selection line:** `Rifle squad · defender · in contact · 7/10 · morale 0.62 · suppression 0.40`.
- **Squad counts** per status, including in contact, pinned, falling back, routed and garrisoned.
- **Event log:** `Rifle squad broke`, `Rifle squad rallied`, `Rifle squad took the Inn`, for the viewer's own side.
- The counting stays in `app/connectSim.ts`; the store only holds it.

Tests (Vitest): the tool sends each of the three orders; the selection line formats each status; own-side events reach the log and the enemy's don't; the agent layer's state → tint and scale mapping (a pure helper, tested without Pixi).

## Step 12: e2e and docs

- **e2e (`expectGameScreen`):** at 4x on river-crossing, the panel shows squads in contact within 20 s and a `broke` line in the event log within 60 s; no page errors. Web and Electron.
- **Docs:**
  - architecture §3 (the pipeline as built), §4.3 (owners: `behavior::update_squads` for squad state, `behavior::update_agents` for stances, `morale::update` for morale; seats are map data; occupancy is derived), §4.4 (`SquadState` as built, and why it doesn't copy the order), §5 (snapshot v4, the new events)
  - `content/README.md`: `behavior.json`, the units' new fields, how morale and the state machine work, and the outcome rule
  - the implementation plan's M5 entry links this plan

---

## Order of work

1. Steps 1–2: content, setup and rally points, orders, seats, the building goal. `cargo test` green.
2. Step 3 without seats, then Step 4: states, posts, morale, routing. Then tests 1–8 of Step 7, tuning `behavior.json` until they pass. **This is where the feel of the game gets decided:** watch the river-crossing battle at 1x before going on. Do squads take cover, freeze under MG fire, and does a broken flank peel away?
3. Seats (rest of Step 3), Step 5 and tests 9–11: garrisons in, invariant green.
4. Step 6 output, then test 12 (M4's matchups) and the River town tests. Retune if needed.
5. Step 8: WASM, `harness battle`, determinism over 2,000 ticks, the bench. Run `test:determinism` before any client work.
6. Steps 9–11: client data, dots, outlines, panel and tool. Judge in the browser at 1x and 4x: can you tell pinned from routing, and see where the line is breaking, without the panel?
7. Step 12, then `npm run check`.
8. Fill in this plan's status section (numbers, differences from the plan) and update the docs.

M6 (prep and player orders) can start in parallel once Step 2 is merged. Its orders and zones build on the `SquadOrder` from Decision 2.

## Risks

| Risk | Mitigation |
|---|---|
| Squads loop: break, rally, re-advance, break again | `rout.seconds` and the gap between `break` and `rally`; watched in Step 7 test 7 and the River town battle. Fallback: each break lowers the squad's morale ceiling (a stored count of breaks). |
| Cascades are too strong: one broken squad routs the whole army | One shock per squad per tick, a small radius, and test 6 pins how far it spreads; tune `shock` and `radius` |
| Cascades are too weak to see | Same test, the other way; the River town test 2 asks for a visible collapse |
| Taking cover scatters squads, or sends them toward the enemy for a forest cell | An 8 m radius and a distance penalty; posts are chosen once per stop. Fallback: only cells no closer to the nearest candidate enemy. |
| Pinned soldiers holding fire makes the MG too strong | It's the point of suppression, but tune `pinned` and MG suppression with tests 1 and 3 and M4's matchups |
| Battles never end (routed squads rally and return) | Decision 15's outcome rule; `harness battle` reports draws; the river battle runs 300 s |
| Soldiers get stuck in walls entering or leaving buildings | The movement invariant (Step 5); leaving reuses the escape field, which is already tested off blown bridges |
| A garrison sees too much (an eye per seat) or too little (one eye) | One eye per seated sight cell, deduplicated; measured in the vision bench |
| Garrisons are too strong (cover plus morale bonus plus hidden walls) | Test 10 and the River town comparison set the intent; tune building cover and `garrison` |
| `Hold` without a place to return to feels wrong after a fallback | Accepted until M6's zones; a holding squad holds where it rallied |
| Morale shifts M4's matchups and River town results | Test 12 runs them all; retune `content/` with `harness battle`, as in M4 |
| Visual states flicker near thresholds | Visual only. Fallback: the client keeps a state for a few frames before it changes the dot. |
| Enemy events (`SquadBroke`) leak positions | Accepted until M9's per-viewer filtering, as with `Shot`; the client doesn't log the enemy's |

---

## Files created or changed (representative)

**Rust:** `crates/sim/src/{lib,world,pipeline,output,testing,setup,morale}.rs`, `crates/sim/src/content/{defs,load,catalog}.rs`, `crates/sim/src/content/load/behavior.rs`, `crates/sim/src/forces/{squads,rosters,spawn}.rs`, `crates/sim/src/forces.rs`, `crates/sim/src/behavior.rs`, `crates/sim/src/behavior/{state,squads,destination,stances,cover,arrival,status,steer}.rs`, `crates/sim/src/map.rs`, `crates/sim/src/map/seats.rs`, `crates/sim/src/movement.rs`, `crates/sim/src/movement/{flow_field,flow_fields}.rs`, `crates/sim/src/vision.rs`, `crates/sim/src/combat/{fire,hit_chance}.rs`, `crates/sim/src/orders.rs`, `crates/sim/src/orders/command.rs`, `crates/sim/src/core/events.rs`, `crates/sim/src/output/{snapshot,events}.rs`, `crates/sim/src/output/snapshot/pack.rs`, `crates/sim/src/tests/{behavior,matchups}.rs`, `crates/sim/tests/{river_town,river_battle}.rs`, `crates/sim/benches/tick.rs`, `crates/sim-wasm/src/lib.rs`, `crates/harness/src/battle.rs`.

**Content:** `content/{units,combat,behavior}.json`, `content/README.md`, `content/debug/{river-battle,river-crossing}.json`, `content/debug/river-crossing.commands.json`.

**Client:** `client/src/bridge/{protocol,snapshot,testSnapshots}.ts`, `client/src/render/{AgentLayer,OverlayLayer,palette}.ts`, `client/src/tools/MoveSquadTool.ts`, `client/src/state/store.ts`, `client/src/ui/DebugPanel.tsx`, `client/src/app/connectSim.ts`, plus tests next to each.

**Scripts, tests and docs:** `scripts/determinism.mjs`, `e2e/expectGameScreen.ts`, `docs/architecture.md`, `docs/implementation-plan.md`, `CLAUDE.md` (if a command changes).

## Verification

1. `cargo test --workspace`: content, state machine, cover, seats, morale and snapshot tests pass, including the twelve behavior tests, M4's matchups, the River town battles and the proptests (morale bounds, nobody stuck in a wall).
2. `npm run test:determinism`: all hashes match over 2,000 ticks of river-crossing with garrison and assault commands.
3. `cargo bench`: behavior and morale within budget; the contact tick at 3,000 agents within budget, native and WASM.
4. `harness battle` on `river-battle.json` over 50 seeds: both outcomes occur, routed squads are reported, and the summary matches what the River town test asserts.
5. `npm run dev`: the river-crossing battle. Advancing squads stop and spread into cover when fired on; squads under MG fire turn dark and freeze; a broken squad turns pale and runs back along the road, and its neighbors follow.
6. Order a rifle squad into the Inn: it walks to the nearest door, its dots fill the walls, the Inn's outline takes its color, and its fog opens on every side. Blow the Inn: the dots that survive step out onto the rubble.
7. Shift-click to assault across Town bridge: the squad keeps moving under fire instead of stopping.
8. Break `content/behavior.json` by hand (`"break": { "below": 0.9 }`): the app shows the sim's error, and nothing moves.
9. `npm run check` passes.
