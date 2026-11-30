# M7: Territory and momentum — detailed plan

## Context

M6 is built: the player buys a defense of River town in prep and starts the assault; a scripted attack of 406 soldiers comes over all three bridges and the ford ([plans/m6-prep-orders.md](m6-prep-orders.md)). But the attack is one wave that spawns at the map edge and grinds down: across 20 seeds the battles end in draws, both sides worn out, because nothing grows. Ground the attacker takes gives it nothing, and a breach is no worse in minute eight than in minute two.

**M7 is done when** a sector that falls visibly changes color, enemy reinforcements arrive from it faster, and momentum speeds up the next wave. A scenario test shows a sector retaken early stopping the snowball. `npm run check` passes.

M7 builds the replacement for the infection engine (design-research §B.2): **every leak grows**. It builds:

- `territory`: who holds each sector, taken by standing in it; the capture progress; the momentum meter
- rally points per sector, authored in Tiled. Shaken squads run to the nearest sector their side holds that's clear of the enemy; taken sectors become the attacker's forward spawn points
- supply: a sector is supplied when it's connected to its side's starting ground over borders soldiers can walk across. Squads in supplied sectors rally faster; cut-off squads rally slower. Blowing a bridge can cut a bridgehead off
- waves: the attack comes as scripted waves on a clock; momentum speeds the clock up. Each wave arrives at its entry, or at a taken sector nearer its target
- snapshot v6 (sectors, momentum, waves) and two events (`sectorTaken`, `waveArrived`)
- the client: the territory wash and the front line over the map (replacing M2's debug sector layer), rally and spawn markers, the momentum meter and the wave countdown, notices when a sector changes hands

**Not in M7:** the AI deciding what a wave is and where it goes (M8: M7's waves are a scripted list, like M6's attack); telegraphing (M8); observation, the attacker's artillery firing on what a taken sector sees, and momentum shortening the enemy's ability cooldowns (M9); win and loss by territory, and score for sectors lost and retaken (M10); **ammo** (supply works through morale; per-soldier ammo and a resupply loop add a resource the slice doesn't need to show the snowball, so it's left for after M12's playtest); sector values or weights; momentum for the defender; buying reinforcements in the assault (M9); civilians.

## Status: built (2026-11-30); test 6 answers the question only in part

Built as planned, all thirteen steps. Rust tests: 331 in `sim` (one per territory rule, the wave clock, the eight territory scenarios on the strip; one tuning report ignored), 5 River town territory tests, 4 prep, 7 battle and 5 M3 River town tests, 32 in `harness`. Vitest: 106. Determinism: native and WASM hashes match over 2,000 ticks of river-crossing, 6,000 ticks of River town with its defense (prep, four waves, sectors changing hands) and 3,000 ticks of river-breach (North crossing falls, waves come out of it). The e2e tests pass on web and Electron: prep (now with `Wave 1/4` after the start), the breach (`North crossing lost` within about 49 s of real time at 4x, momentum above zero), and M5's checks on river-crossing. Clippy (native and wasm32), rustfmt, eslint and depcruise are clean.

Measured:

| What | Result | Budget |
|---|---|---|
| Native `territory::update` at the contact tick (2,845 agents) | 10 µs | ≤ 50 µs |
| Native tick at the contact tick (M6: 2.11 ms) | 1.84 ms | ≤ 5 ms |
| WASM tick, river-crossing (2,000 ticks, 3,000 → 2,711 agents) | 2.26 ms mean, 11.4 ms worst (tick 0) | ≤ 12 ms |
| WASM tick, River town with its defense (6,000 ticks) | 0.27 ms mean; 24.4 ms at tick 0 (the defense's 31 commands), 9.4 ms at tick 600 (wave 1) | — |
| WASM tick, river-breach (3,000 ticks) | 0.16 ms mean | — |
| `cargo test --workspace` (debug) | about 4 minutes (the territory scenarios are 100 s of it) | — |

**Test 6, the milestone's question.** On the strip, with a small first wave (2 rifle squads) that makes the breach and bigger ones after (4 each, every 90 s), a token MG team in *Front* and a reserve of 4 rifle squads and an MG behind a wood in *Rear*, over 20 seeds:

| | Front retaken before established | A wave out of Front | Rear falls | Last wave arrives |
|---|---|---|---|---|
| (a) the reserve counterattacks when Front falls | 17 | 3 | 0 | later than (b) in ≥ 16 seeds |
| (b) the reserve stays | — | 20 | 0 | |

So an early retake does what M7's rules promise: it stops the forward spawns (no wave comes out of *Front* until the attacker takes it again) and cancels the momentum, so the attack comes slower. What it doesn't do in this sim is make *Rear* hold where it would otherwise fall: in every configuration tried (waves of 2–6 squads, 60 or 90 s apart, *Rear* lines of 0–2 squads, reserves of 2–4, `outnumber` 2 or 3), a reserve held back at the wood edge beats waves that arrive piecemeal, forward spawns or not, and a reserve sent into the open loses more than the retake saves. Forward spawns shift the waves' timing (they arrive about 110 s sooner at *Rear*) and avoid losses at the bridge, but with no defense at the bridge in (b) there's little to avoid. The test asserts what holds (retaken early in ≥ 80%, no wave out of *Front* after the retake in ≥ 80%, the attack slower after a retake in ≥ 80%) and not the plan's "*Rear* falls twice as often in (b)" or "momentum lower after 6 minutes" (momentum decays to 0 in both within about two minutes of the last sector falling, and a sector taken back and forth gives the attacker +0.25 every time it falls). Whether that's enough snowball is the open question for M8 (a doctrine that commits waves where the front broke) and M9 (observation and artillery from taken ground, which make holding ground matter more).

**Step 10, River town.** M6's attack arriving at the entries, all from one point per road, is much stronger than M6's attack placed 30–100 m in front of them: on M6's own build, moving its 406 soldiers to the entries turns 1 attacker win and 9 draws in 10 seeds into 4 and 6, with 3% of the defense left. M7's rules themselves barely change the balance (supply off, captures off: within noise). So the waves are smaller than the plan's first guess:

| Waves (soldiers) | Defender wins | Attacker wins | Draw | Mean | Left D / A | Sectors lost | Peak momentum |
|---|---|---|---|---|---|---|---|
| M6: 406 at its old positions, 600 s | 0 | 1 | 19 | 585 s | 32% / 18% | — | — |
| 406, 160, 164, 200 (first guess) | 0 | 20 | 0 | 276 s | 0% / 76% | 3.0 | 0.59 |
| 244, 80, 82, 100 | 11 | 0 | 9 | 680 s | 55% / 4% | 0.5 | 0.12 |
| **294, 60, 62, 70 (shipped)** | **5** | **3** | **12** | **716 s** | **33% / 14%** | **1.2** | **0.23** |
| 294, 80, 82, 100 | 3 | 4 | 13 | 762 s | 17% / 20% | 1.6 | 0.27 |
| 304, 60, 62, 70 | 1 | 1 | 18 | 857 s | 25% / 19% | 1.6 | 0.25 |

(900 s, seeds 1–20, `--commands content/missions/river-town.defense.json`.) Both outcomes occur and draws are fewer than M6's 19. In the three attacker wins, North crossing or another west-bank sector falls first, three sectors are lost in all, momentum peaks at about 0.5, and the last wave comes 2–23 s early (246–267 s instead of 269 s). Draws are still the most common outcome: survivors hold where their orders left them, as in M6; M8's doctrine and M10's win rules are where that resolves.

Where the implementation differs from the plan:
- **`establish` is 60 s, not 30.** A counterattack from behind the wood takes 40–50 s (the walk, then 20 s to take the sector back); at 30 s, no retake came before the sector was established. Tuned in `territory.json` first, as the plan says.
- **The test strip has a wood along the *Rear*–*Front* border** (24 m deep): rifles reach 120 m, so in the open *Rear*'s line fought *Front*'s battle from behind the border, and nothing fell.
- **`behavior::objective` doesn't take `&Territory`:** the rally pick is in the squad's state, so it resolves `Rally::Sector(s)` through `map.rally_point(s)` and `Rally::Home` through the mission's `home`. `Territory` keeps a copy of each sector's starting holder (static, from the mission), so supply and forward sectors need no `&Mission`.
- **Map validation rejects a rally point on water, a ford, a bridge (it can be blown) or a building;** whether every movement class can stand there is the same check at the content-free level (forest, hills, roads and open ground are passable for every shipped class).
- **`harness battle`'s attacker "start" count** adds each wave's soldiers as it arrives; the line lists the waves' arrival times in seconds of the assault.
- **The mines bench** builds River town's minefield through the defense log and puts a column of attackers from a separate battle on it (`Prep.attack`, which used to place them, is gone).
- **The store has no `territory` array:** the renderer reads the sectors from the snapshot, and the store carries what the UI shows (`mission.momentum`, `mission.waves`, and `news`, a second notice line next to the refusals, so the prep panel's refusal line is unchanged).
- **Capture progress is drawn as the taker's color fading in over the wash** (opacity rising with progress), not filling upward.
- **No flow-field test for "built once per pick":** the pick is stored and kept (the state machine's test), which is what keeps the field.
- `river-breach.json` has eight waves (3 rifle squads, then 4) every 60 s: North crossing falls about 150–200 s in, after five.

---

## Decisions

1. **A sector is taken by standing in it.** Each tick `territory::update` counts each side's **presence** per sector: the soldiers standing in its cells (seated soldiers too), whose squad isn't falling back or routed. Pinned soldiers count: they're still there. A vehicle counts as one. Presence is derived each tick, like the rosters, and not hashed.

   The side that doesn't hold a sector is its *taker*. Each sector's capture progress (0–1) moves by the rules in `content/territory.json`:

   | Case | When | Progress |
   |---|---|---|
   | taking | taker ≥ `capture.soldiers`, and taker ≥ `capture.outnumber` × holder | up by 1 / `capture.seconds` per second |
   | contested | taker ≥ `capture.soldiers`, but not outnumbering the holder | stays |
   | held | taker below `capture.soldiers` | down by `capture.decay` per second |

   At 1 the sector changes hands: the taker holds it from this tick, its progress is 0, and `territory` pushes `SectorTaken { sector, by }`. With `outnumber` 3, a single soldier hiding in a corner of a 250 m sector doesn't hold it against a platoon, but a garrison does until it's thinned out. Buildings become what the design wants: strongpoints that hold the ground around them.

2. **`Territory` stores facts; statuses are derived** (rule 2):
   ```rust
   pub struct Control {
       pub holder: Side,
       /// The tick it changed hands (Tick(0) for the mission's starting owner).
       pub since: Tick,
       /// 0–1: how far the other side is to taking it.
       pub capture: Scalar,
   }
   pub struct Territory {
       control: Vec<Control>,      // per SectorId; written only by territory::update
       momentum: Scalar,           // 0–1, the attacker's
       presence: Vec<PerSide<u16>>,// derived, rebuilt each tick
       crossable: Vec<bool>,       // per border (Decision 5); derived, rebuilt on MapChanged
   }
   ```
   Derived, never stored: `contested(sector)` (both sides present), `safe(sector, side)` (no enemy present), `supplied(sector)` (Decision 5), `forward(sector)` (Decision 6). There is no "under attack" flag; the snapshot packs these when it's built.

3. **Rally points are authored per sector, on the map.** Tiled's `spawns` layer gains points of class `rally`. A rally point belongs to the sector it lies in; every sector has exactly one, on ground every movement class can enter. `MapDef` gains `rallyPoints: [{ name, at }]`; `map::validate` checks them (`sector "Old town" has no rally point`, `rally point "Mill yard" is on water`, `sector "Old town" has 2 rally points: Square, Market`). The importer reads them like entries.

   **The setup's `rally` becomes `home`**: each side's rear, where its shaken squads go when it holds no sector that's safe. It's M5's rally point under a clearer name, and it keeps every side's fall back defined even when it holds nothing.

4. **Shaken squads run to the nearest safe sector their side holds.** When a squad starts falling back or breaks, `behavior::update_squads` picks where it goes:
   ```rust
   pub enum Rally { Sector(SectorId), Home }
   pub enum SquadState {
       …
       FallingBack { since: Tick, to: Rally },
       Routed { since: Tick, to: Rally },
   }
   ```
   - The pick: the rally point nearest to the squad's centroid (straight line, ties by sector ID) among the sectors its side holds that are safe; none safe: `Home`.
   - **The pick is stored in the state and kept** until its side loses that sector, then picked again. Re-picking every tick would flip a running squad between two rally points as fighting moves, and churn the flow fields.
   - So a squad breaking at the bridge exit runs out of the contested sector to the next one back, and a broken line streams back to where its side still holds. `behavior::objective` reads the rally point from the state; flow fields, steering, arrival and the snapshot follow.

5. **Supply runs over borders soldiers can walk across.**
   - A border is *crossable* when at least one pair of cells across it is passable on foot. On River town, the borders over the river are crossable only at the bridges and the ford, so blowing North bridge cuts North crossing off from East fields. Crossability is derived from the ground, rebuilt when `MapChanged` arrives.
   - A sector is **supplied** when its holder can reach one of its own **starting sectors** (the sectors the mission gave it), through sectors it holds, over crossable borders. A search over 8 sectors, done when packing and when morale needs it.
   - **What supply does:** a squad whose centroid stands in a sector its side holds and that's supplied recovers morale × `supply.supplied`; a squad in an enemy sector, or in an own sector that's cut off, × `supply.cut`. Only recovery changes, not losses: supply decides how fast a line recovers between attacks, not how it fights.
   - The design's ammo half of supply is left out (see *Not in M7*).

6. **Taken sectors are the attacker's forward spawn points.** A sector is a **forward** sector when the attacker holds it, it isn't one of the attacker's starting sectors, it has been held for `establish` seconds, no defender is in it, and it's supplied. Each wave group arrives at its entry, or at the rally point of the forward sector nearest its target if that's nearer than the entry. That's "reinforcements arrive faster and closer", and it gives the player three ways to stop it, each a decision worth making: retake the sector before it's established, keep a soldier in it, or blow the bridge behind it.

   Spawning only from forward sectors (not from the attacker's starting sectors' rally points) keeps the first wave exactly where M6's attack starts. Dots appearing mid-map read as reinforcements only if the player can see why: forward sectors are marked on the map (Decision 11).

7. **The attack comes in waves on a clock.** `MissionSetup` gains `attack` (replacing `Prep.attack`):
   ```json
   "attack": {
     "interval": 90,
     "waves": [
       { "groups": [ { "unit": "rifle_squad", "count": 6, "from": "Main road",
                       "order": { "kind": "assault", "to": { "x": 330, "y": 200 } } } ] },
       …
     ]
   }
   ```
   - The first wave arrives when the assault starts (a mission that starts in the assault: at tick 0, beside its placed squads). Each next wave arrives when the wave clock's progress reaches 1. The progress grows by `1 / interval × (1 + momentum × momentum.waveSpeedup)` per second, so at full momentum with `waveSpeedup` 1, waves come twice as fast.
   - `from` names a map entry. The order is `moveTo` or `assault` (a wave needs a target, Decision 6). The total of every wave and every placed squad stays under `MAX_AGENTS`.
   - The clock is a store with one writer, `mission::reinforce`:
     ```rust
     pub enum Waves {
         Coming { next: u16, progress: Scalar },
         Done,
     }
     ```
   - **M8's split:** the doctrine will decide what each wave is and where it goes, replacing the scripted list. The clock, momentum and the spawn points stay as they are: they're territory's, not the doctrine's.
   - `attack` is optional (`{ "interval": 60, "waves": [] }` by default): the debug battles have none.

8. **Momentum is one number for the attacker, 0–1.** Written only by `territory::update`:
   - +`momentum.taken` when the attacker takes a sector
   - −`momentum.retaken` when the defender takes one
   - −`momentum.decay` per second, never below 0 or above 1
   
   In M7 it does one thing: it speeds up the wave clock (Decision 7). M9 adds the enemy's ability cooldowns. An early retake cancels a gain at once; a late one comes after the waves it already sped up.

9. **`MissionSetup` names who holds what at the start.** `territory: { "defender": [...], "attacker": [...] }`, sector names; every sector named exactly once (`setup.territory: "Old town" is named twice`, `setup.territory: "Mill quarter" has no holder`). These are each side's starting sectors (supply's sources). River town: the defender holds the five sectors west of the river, the attacker the three east of it. The deployment area (M6) stays a separate list: a mission may hold more than it lets the player build in.

10. **The pipeline.** Two new lines and one moved responsibility:
    ```
    orders::apply             as in M6
    mission::start_assault    the phase only (the attack moved to reinforce)
    mission::reinforce        the wave clock (momentum from last tick); due waves spawn at their
                              entry or a forward sector; WaveArrived
    forces::deploy … movement::move_agents    as in M6
    territory::update         presence from the new positions; capture; holders; momentum;
                              SectorTaken; crossable borders on MapChanged
    ```
    `territory::update` runs after movement so presence sees where soldiers are now; `update_squads`, `morale` and `reinforce` read last tick's territory, like they read last tick's rosters.

11. **Territory is public.** Both sides' snapshots carry every sector's holder, capture progress and status. It tells a player that the enemy is in a sector, not where: a radio report, not sight. The front line has to be readable at a glance (design pillar 6), and fogging it would hide the one thing M7 is for.

12. **Snapshot v6.**
    - Header (44 → 64 bytes) gains: sector count, momentum × 255, waves arrived, waves in total, and ticks to the next wave at the current momentum (`u32::MAX` when none is coming). The countdown is derived when packing; when a sector falls, the player sees it jump.
    - A sector section after the structures: one `u32` per sector in sector order: holder bits 0–7, capture × 255 bits 8–15, contested bit 16, supplied bit 17, forward bit 18.
    - An own squad's target while shaken is its rally point (sector or home).

13. **Presentation events:** `SectorTaken { sector: u16, by: Side }` and `WaveArrived { wave: u16 }`, sent to both sides.

14. **Content is `content/territory.json`** (first guesses, tuned in Step 10 and M11):
    ```json
    {
      "capture": { "seconds": 20, "soldiers": 4, "outnumber": 3, "decay": 0.05 },
      "establish": 30,
      "supply": { "supplied": 1.5, "cut": 0.5 },
      "momentum": { "taken": 0.25, "retaken": 0.25, "decay": 0.002, "waveSpeedup": 1.0 }
    }
    ```
    One taken sector keeps waves about 25% faster for a couple of minutes; three in a row nearly double their pace.

---

## Step 1: Content (`content/territory.json`, `sim/src/content/`)

- `ContentDef` gains `territory: TerritoryDef` (`deny_unknown_fields`, generated TS types); `Content::territory()` returns the validated rules. Tools that assemble the content (client `start.ts`, harness `--content`, `scripts/determinism.mjs`) read the eighth file.

**Validation:**

| Check | Example message |
|---|---|
| capture seconds 1–600 | `territory: capture seconds must be between 1 and 600, got 0` |
| capture soldiers 1–100, outnumber 1–10, decay 0–1 per second | `territory: capture outnumber must be between 1 and 10, got 0.5` |
| establish 0–600 s | `territory: establish must be between 0 and 600, got -5` |
| supply factors 0–10 | `territory: supply cut must be between 0 and 10, got 12` |
| momentum taken, retaken 0–1; decay 0–1 per second; waveSpeedup 0–10 | `territory: momentum taken must be between 0 and 1, got 2` |

Tests: one small `ContentDef` per check; the shipped file parses and validates; the generated `.d.ts` has `TerritoryDef`.

## Step 2: Map: rally points (`map/`, `harness import-map`, `maps-src/`)

- `MapDef.rally_points: Vec<RallyPointDef { name, at }>`. `Map` keeps one `Vec2` per `SectorId` (`map.rally_point(sector)`), resolved at load.
- `map::validate` (Decision 3): each sector exactly one; inside the map; on ground every movement class can enter; names unique.
- The importer reads points of class `rally` from `spawns`; `maps-src/README.md` documents the class.
- **River town:** 8 rally points, added in Tiled. The defender's near the middle of each west sector on open ground or road; the attacker's three near their entries (so a squad shaken east of the river runs back the way it came). Run `npm run import:maps`.
- `TestMap`: `.rally(sector_key, at)`. Without one, sector `A`'s rally point is the passable cell nearest the middle of the map's west edge (where M5's default defender rally point was), and any other sector's is the passable cell nearest its centroid.

Tests: each validation message; the importer reads a `rally` point and reports a missing one by sector; River town has 8, each in its own sector.

## Step 3: Setup and mission (`setup.rs`, `mission.rs`)

- `MissionSetup { player, home: PerSide<Vec2>, territory: PerSide<Vec<String>>, attack: Attack, start }`. `Prep.attack` is gone (Decision 7).
- `Mission` gains `starting: PerSide<Vec<SectorId>>` and the validated `waves: Vec<Wave { groups: Vec<WaveGroup { unit, count, entry: EntryId, order } > }>`, `interval: Tick`.
- **Validation:**

  | Check | Example message |
  |---|---|
  | every sector named exactly once | `setup.territory: "Old town" is named twice` / `setup.territory: "Mill quarter" has no holder` |
  | names exist | `setup.territory.attacker[1]: no sector named "East town"` |
  | interval 10–1,200 s | `setup.attack.interval: must be between 10 and 1200, got 5` |
  | `from` names an entry | `setup.attack.waves[1].groups[0].from: no entry named "Rail yard"` |
  | a wave group's order has a target | `setup.attack.waves[0].groups[2].order: a wave needs moveTo or assault` |
  | at most 1,000 waves; count ≥ 1 | as M5's groups |
  | placed squads plus every wave under `MAX_AGENTS` | as in M5 |

- Migrate `content/missions/river-town.json` (`home` = the old rally points, `territory`, M6's attack as wave 1 with `from` instead of `at`, more waves added in Step 10) and the two debug missions (`home`, `territory`, no attack).
- `TestWorld`: `.territory(side, &["A"])`, `.waves(interval, waves)`; by default every sector is the defender's, so existing tests see M5's rally behavior (the defender's one sector is contested while both sides fight in it; the attacker holds none and goes home).

Tests: each message; the shipped missions validate; the River town defense log is still accepted command for command.

## Step 4: Territory (`territory.rs`, `territory/`)

```
crates/sim/src/territory.rs           Territory, Control, update; read API (holder, capture, momentum,
                                      contested, safe)
crates/sim/src/territory/presence.rs  counting soldiers per sector and side
crates/sim/src/territory/supply.rs    crossable borders (from the ground), supplied (search)
crates/sim/src/territory/places.rs    rally pick (Decision 4), forward sectors and arrival points
                                      (Decision 6)
```

- `territory::update(territory, forces, map, content, clock, map_changed, taken_out, out)`.
- Tests (small `TestWorld`s, one rule each):
  - capture: 4 soldiers in an empty sector take it in 20 s (± 1 tick); 3 don't; progress decays when they leave; against 2 holders, 5 attackers are contested and 6 take it
  - routed and falling-back soldiers don't count; seated ones do
  - a flip sets `since`, zeroes the progress, pushes one `SectorTaken`
  - momentum: +0.25 per sector taken, −0.25 per retake, decays, stays in 0–1
  - crossable: a border over water is crossable at a bridge, not after the bridge is blown
  - supplied: a sector connected to a starting sector through held sectors is; cut by the blown bridge or by an enemy sector between, it isn't
  - rally pick: the nearest safe held sector; a contested one is skipped; nothing safe: home; same distance: the lower sector ID
  - forward: not a starting sector, not before `establish`, not with a defender in it, not cut off; the group arrives at the forward sector only when it's nearer its target than its entry

## Step 5: Behavior and morale (`behavior/`, `morale.rs`)

- `SquadState::FallingBack` and `Routed` gain `to: Rally` (Decision 4). `SquadContext` gains the pick for this tick and whether the stored `to` is still held; `next_state` keeps `to` unless it's lost.
- `behavior::objective` and `destination` take `&Territory` and the map's rally points instead of `&PerSide<Vec2>`; `Rally::Home` resolves through the mission's `home`. Flow fields, steering, arrival, statuses and the snapshot follow through `objective`, as they did in M5.
- `morale::update` takes `&Territory` and the map: recovery × `supply.supplied` or `supply.cut` by the squad's centroid's sector (Decision 5).
- Tests: a squad breaking in a contested sector heads for the next safe one and keeps heading there while fights move; it re-picks when that sector falls; a falling-back squad's flow field is built once for its pick; a shaken squad in a supplied sector rallies in ~1/3 of the time of the same squad cut off (1.5 vs 0.5).

## Step 6: Waves (`mission.rs`)

- `World.waves: Waves`, starting `Coming { next: 0, progress: 0 }`.
- `mission::reinforce(waves, phase, mission, territory, content, map, clock, rng, forces, out)`: in the assault, wave 0 arrives at once; after that the clock runs (Decision 7); a due wave's groups spawn through `forces::spawn_groups` at their arrival points (Decision 6); pushes `WaveArrived`. After the last wave: `Done`.
- `mission::start_assault` only switches the phase now.
- Tests: wave 0 spawns on the tick the assault starts, at its entries, as M6's attack did; at momentum 0 wave 1 comes after `interval`; at momentum 0.5 with `waveSpeedup` 1, after ~2/3 of it; momentum rising mid-way brings it forward; a wave with no forward sector arrives at its entry; with one, at its rally point; after the last wave nothing spawns.

## Step 7: Pipeline, output, hash

- Pipeline as Decision 10. `World` gains `territory` and `waves`; `rally` becomes `home`. `Events` gains `sector_taken` if anything inside the tick needs it (momentum is written in the same function, so likely not).
- **`state_hash`** adds each sector's control, the momentum and the wave clock. Presence and crossable borders are derived and not hashed.
- **Snapshot v6** (Decision 12). Golden bytes, layout-matches-pack, and: both sides' snapshots carry the same sector words; the countdown is `u32::MAX` once the waves are done; the forward bit is set only after `establish`.
- `catalog()` gains the mission's wave count and interval; the client takes rally points and sectors from the map it already loads.
- architecture §4.3's owner table gains: sector control and momentum (`territory::update`), the wave clock (`mission::reinforce`), where a shaken squad runs (`behavior::update_squads`).

## Step 8: Scenario tests (the done criterion, in code)

**Territory** (`crates/sim/src/tests/territory.rs`, small `TestMap`s through the full pipeline, 20 seeds where there's randomness). The strip map for 2–5: three sectors west to east, *Rear* | *Front* | *East*, a river between *Front* and *East* with one bridge; the defender holds *Rear* and *Front*, the attacker *East*; one entry at the east edge.

| # | Setup | Expected |
|---|---|---|
| 1 | Two rifle squads walk into an empty defender sector; another time, into one with a rifle squad garrisoning a house | the empty one falls in 20 s; the garrisoned one stays contested until the garrison is down to a third of the attackers, then falls |
| 2 | The defender's line in *Front* breaks under an assault | its squads run to *Rear*'s rally point, not to *Front*'s; once *Front* falls they keep going to *Rear* |
| 3 | **Forward spawn.** A weak defense in *Front*; waves every 60 s from the entry | after *Front* falls and holds for `establish`, the next wave arrives at *Front*'s rally point and reaches *Rear* sooner than the wave before it (time from arrival to contact) |
| 4 | As 3, but the bridge is blown right after *Front* falls | *Front* is cut off: no wave arrives there; its attackers rally slower than in 3 |
| 5 | **Momentum.** As 3, with the waves' arrival ticks logged | the wave after *Front* falls arrives earlier than `interval` after the one before, by the factor momentum gives |
| 6 | **The snowball, and stopping it early.** As 3, with a defender reserve in *Rear*, two variants per seed: (a) on `SectorTaken(Front)` the test sends the reserve to a zone in *Front*; (b) the reserve stays | (a) retakes *Front* before it's established in ≥ 80% of seeds, no wave ever arrives at *Front*, and momentum after 6 minutes is lower than (b)'s on the same seed in ≥ 80%; *Rear* falls in (b) at least twice as often as in (a) |

Test 6 is the done criterion's "a sector retaken early stopping the snowball". Its numbers are first guesses, tuned with the test (`territory.json` first, the strip map second), and written in this plan's status.

**River town** (`crates/sim/tests/river_territory.rs`, public API, shipped content, map and mission):

1. **Starting ground.** The snapshot has 8 sectors, held as the mission says; nothing changes hands in prep (the M6 defense log up to `startAssault`).
2. **The first wave is M6's attack.** It arrives at the three entries on the assault's first tick.
3. **A breach snowballs.** `content/debug/river-breach.json`: the assault from tick 0, a token defense of North crossing (one rifle squad) and `river-battle`'s defense at Town bridge, waves every 60 s with North road groups. North crossing falls; the next waves arrive at its rally point, earlier than 60 s apart; the snapshot marks it forward.
4. **Blowing the bridge cuts the bridgehead.** As 3, with North bridge blown (debug command) right after North crossing falls: it isn't supplied, and no wave arrives there.
5. **Deterministic.** Same seed and log, same `state_hash` every tick for 6,000 ticks of the River town mission with its defense (prep, two waves and more).

M4–M6's scenarios keep passing. Some M5 scenarios may move where a broken squad runs; a change there is checked by hand (is the new rally point right?), not tuned away.

## Step 9: `sim-wasm`, harness, determinism, bench

- `SimHandle` and the catalog: Step 7's fields.
- **Harness `battle`:** a side is beaten when it has no fighting soldiers and, for the attacker, no waves left to come (otherwise the lull between waves counts as a defender's win). The summary gains *sectors lost* (mean), *waves arrived*, and *peak momentum*. `hash` is unchanged apart from the new setup fields.
- **`test:determinism`:** the River town run grows to 6,000 ticks (prep, several waves, contact everywhere); `river-breach` is added at 3,000 ticks (a sector falls, a forward spawn).
- **Bench:** `territory::update` at the river-crossing contact tick (~3,000 agents, target ≤ 0.05 ms native); the contact tick stays within budget (≤ 5 ms native, ≤ 12 ms WASM).

## Step 10: Tuning pass

`harness battle` on the River town mission with its defense log, seeds 1–20, 900 s. M6's draws came from an attack that couldn't grow; M7's goal is a battle that turns:
- the attack gets 4 waves (M6's 406 soldiers as wave 1, then smaller waves of 150–250 at a 90 s interval, sized so live agents stay under 3,000)
- across seeds, **both outcomes occur, and draws are fewer than in M6** (M6: 19 of 20)
- in the seeds the attacker wins, at least one sector falls before the defense collapses, and the waves after it arrive faster (the harness's per-run line shows the wave ticks)

Tune `territory.json` and the waves, in that order; write the table in this plan's status. River town's sector shapes stay; if a sector can't fall (a corner garrison holding it all battle), note it for M11's sector pass.

## Step 11: Client: protocol, snapshot v6, store

- `bridge/snapshot.ts` decodes v6: the header's momentum and waves, the sector words. Tests: hand-packed v6 buffers, as before.
- `protocol.ts` takes `TerritoryDef`, the setup's `home`, `territory` and `attack`, and the two events from the generated types; `MapDef` brings `rallyPoints`.
- `app/start.ts` bundles `territory.json`; `?mission=river-breach` loads the new debug mission.
- The store gains `territory: { holder, capture, contested, supplied, forward }[]`, `momentum`, `waves: { arrived, total, nextInTicks }`, and a notice for `sectorTaken` (Step 12).

## Step 12: Rendering and UI

**Rendering** (`render/`):
- **`TerritoryLayer`** replaces `SectorLayer`:
  - each sector washed in its holder's color (low alpha), built once per sector from the sector grid's row runs; only its tint and alpha change per frame, and only when the sector's word changed
  - the capture progress as the taker's color rising over the wash; a contested sector's wash pulses slowly
  - **the front line**: borders between sectors held by different sides drawn bold, the other borders thin, as now. The player reads the battle from how this line moves (design §B.2)
  - a sector that changes hands flashes in its new holder's color for 1.5 s (from the `sectorTaken` event)
  - names stay, at a fixed screen size
- **Markers** (in `TerritoryLayer`): a small flag at each rally point of a sector the viewer's side holds; a chevron pointing west at the rally point of each forward sector (the enemy's spawn points); a cut-off own sector's flag dimmed.
- `palette.ts` gains the wash, front line, flash and marker colors (side colors from the existing agent palette, so a red wash means red dots).

**UI** (`ui/`):
- `AssaultBar`: `Assault 04:12 · Wave 2/4 · next 0:48` and a momentum meter (a short bar, labeled `Momentum`). The countdown is the snapshot's, so it jumps when a sector falls; the meter pulses when momentum rises.
- **Notices** in the assault (the notice line M6 built for rejections, now in the assault bar too): `North crossing lost`, `North crossing retaken`, `East fields taken` (from the player's side), and `Wave 3 arrived`, for 4 s each.

Tests: the pure helpers without Pixi (sector row runs, front-line edges from holders, wash color from holder and capture, the notice text for each holder change from each side); the assault bar's countdown and meter with React Testing Library.

## Step 13: e2e and docs

- **e2e** (web and Electron):
  - *Breach* (`?mission=river-breach`, 4x): within 60 s of real time the notice `North crossing lost` appears and the momentum meter is above zero; no page errors.
  - *Prep* (default mission): M6's checks, plus `Wave 1/4` in the assault bar after `Start assault`.
  - *Battle* (`?mission=river-crossing`): M5's checks, unchanged.
- **Docs:**
  - architecture §2.4 (`MissionSetup`'s `home`, `territory`, `attack`), §3 (the pipeline as built), §4.3 (owners), §4.4 (`Control`, `Rally`, `Waves` as built), §4.8 (rally points and crossable borders), §4.9 (the `rally` class in `spawns`), §5 (snapshot v6, the events), §6 (`TerritoryLayer`)
  - `content/README.md`: `territory.json`; how sectors are taken, supply, momentum, waves; the mission file's new fields; `debug/river-breach.json`
  - `maps-src/README.md`: rally points
  - the implementation plan's M7 entry links this plan

---

## Order of work

1. Steps 1–3: content, rally points on the map (River town in Tiled), setup and mission. The debug missions in their new shape still run; `cargo test` green.
2. Step 4 and the capture and rally tests: territory alone, driven by hand-placed soldiers.
3. Step 5, then scenario test 2: shaken squads run to the right place.
4. Step 6, then Step 7, then scenario tests 3–6. **Test 6 is the milestone's question: does an early retake stop the snowball?** If it doesn't, stop and fix the rules before building the client.
5. The River town tests and `river-breach.json`.
6. Step 9, then Step 10: WASM, harness, determinism, bench, tuning. Run `test:determinism` before any client work.
7. Steps 11–12. **Play River town at 1x and 2x: let a sector fall, then retake one.** Can you see where the front is without reading anything? Do you notice a sector falling before the notice tells you? Is it clear where the enemy's reinforcements come from, and why?
8. Step 13, then `npm run check`.
9. Fill in this plan's status section (numbers, differences from the plan) and update the docs.

## Risks

| Risk | Mitigation |
|---|---|
| Sectors are too big to fall: a few survivors hold a 250 m sector all battle | `outnumber` (3:1) takes it from a platoon past a lone holdout; Step 10 measures it; River town's sector shapes are M11's (bridgehead sectors if needed) |
| Dots appearing mid-map read as cheating | Only at forward sectors: taken, established, clear of defenders, supplied; marked with a chevron before anything spawns there; checked in Step 7 of the order of work. Fallback: arrive at the forward sector's border nearest the entry |
| A shaken squad flips between rally points as the fight moves | The pick is stored in its state and changed only when that sector is lost (Decision 4; Step 5 test) |
| The snowball is too strong (one lost sector loses the mission) or too weak to notice | All of it is in `territory.json`; test 6 sets the intent (an early retake stops it, a late one doesn't); Step 10 checks River town |
| Momentum is invisible | The meter, and the wave countdown jumping when a sector falls |
| Waves pile up past the agent budget | Validation caps the total; River town's waves are sized so live agents stay under 3,000; the contact tick bench |
| The territory wash hides the dots or the terrain | Low alpha, holder colors from the agent palette; tuned by eye in step 7 of the order of work |
| Territory tells the player where hidden enemies are | Accepted (Decision 11): it says which sector, not where; the front has to be readable |
| M5 scenarios change because broken squads run elsewhere | `TestWorld` defaults put rally points where M5's were; a changed scenario is checked by hand |
| M8's doctrine needs a different wave model | Decision 7's split: the doctrine replaces only the scripted list; the clock and spawn points stay |
| `territory::update` gets slow at 10,000 agents | One grid lookup per soldier; benched at 3,000; the per-sector counts are a `Vec`, no maps |

---

## Files created or changed (representative)

**Rust:** `crates/sim/src/{lib,world,pipeline,setup,mission,territory,testing}.rs`, `crates/sim/src/territory/{presence,supply,places}.rs`, `crates/sim/src/content.rs`, `crates/sim/src/content/{defs,load,catalog}.rs`, `crates/sim/src/content/defs/territory.rs`, `crates/sim/src/content/load/territory.rs`, `crates/sim/src/map.rs`, `crates/sim/src/map/{def,validate}.rs`, `crates/sim/src/testing/map.rs`, `crates/sim/src/behavior/{destination,state,squads,arrival,status,steer}.rs`, `crates/sim/src/morale.rs`, `crates/sim/src/movement/flow_fields.rs`, `crates/sim/src/output/{events,hash,snapshot}.rs`, `crates/sim/src/output/snapshot/{pack,read}.rs`, `crates/sim/src/tests/territory.rs`, `crates/sim/tests/river_territory.rs`, `crates/sim/benches/tick.rs`, `crates/sim-wasm/src/lib.rs`, `crates/harness/src/{main,battle,import_map}.rs` (and the importer's modules).

**Content and maps:** `content/territory.json`, `content/missions/river-town.json`, `content/debug/{river-battle,river-crossing,river-breach}.json`, `content/maps/river-town.json`, `maps-src/river-town.tmj`, `content/README.md`, `maps-src/README.md`.

**Client:** `client/src/bridge/{protocol,snapshot,testSnapshots,FakeSimClient}.ts`, `client/src/app/{start,connectSim}.ts`, `client/src/render/{TerritoryLayer,Renderer,palette}.ts` (`SectorLayer.ts` removed), `client/src/state/store.ts`, `client/src/ui/{AssaultBar,App}.tsx`, plus tests next to each.

**Scripts, tests and docs:** `scripts/determinism.mjs`, `e2e/{web.spec,electron.spec}.ts`, `docs/architecture.md`, `docs/implementation-plan.md`.

## Verification

1. `cargo test --workspace`: content, map, setup, territory, wave, behavior and morale tests pass, including the six territory scenarios, the River town territory tests, and every M4–M6 scenario.
2. `npm run test:determinism`: hashes match for river-crossing (2,000 ticks), River town with its defense (6,000 ticks) and river-breach (3,000 ticks).
3. `cargo bench`: `territory::update` and the contact tick within budget, native and WASM.
4. `harness battle --mission content/missions/river-town.json --commands content/missions/river-town.defense.json --seeds 1..20 --seconds 900`: both outcomes occur, fewer draws than M6, and sectors fall in the attacker's wins.
5. `npm run dev`: River town in prep shows the west bank in the defender's color, the east bank in the attacker's, the front line bold along the river, and a flag at each own rally point.
6. Start the assault: the assault bar shows `Wave 1/4` and a countdown. Let North crossing go undefended: its wash fills red as the attackers stand in it, flashes when it falls, the notice says `North crossing lost`, the front line moves, the countdown jumps, the momentum meter rises, and after a while a chevron marks its rally point and the next wave comes out of it.
7. Send a reserve into North crossing before the chevron appears: it's retaken (`North crossing retaken`), the momentum meter drops, and the wave comes from North road instead.
8. Let it fall again and blow North bridge: the chevron goes, and the attackers stranded on the west bank rally slowly.
9. Break `content/territory.json` by hand (`"outnumber": 0`): the app shows the sim's error, and nothing moves. Delete a rally point from the map: the importer names the sector that has none.
10. `npm run check` passes.
