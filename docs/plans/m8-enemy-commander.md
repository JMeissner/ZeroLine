# M8: Enemy commander — detailed plan

## Context

M7 is built: territory, supply, momentum and forward spawns work, and the attack comes as a scripted list of waves on a clock ([plans/m7-territory-momentum.md](m7-territory-momentum.md)). But nobody commands the attacker. Each wave group was given its entry and its target by hand when the mission was written, so the attack hits all three crossings at once, never shifts toward a breach, and never shows what it's about to do. Across 20 seeds River town ends in 5 defender wins, 3 attacker wins and 12 draws: survivors hold wherever their orders left them. M7's own status leaves the open question to M8: a doctrine that commits its waves where the front broke.

**M8 is done when** the AI attacks River town in waves that the player can see coming, and a scripted defense that read the doctrine wins more often than one that didn't, across seeds. `npm run check` passes.

M8 builds the strategic layer (design-research §B.5, architecture §4.7). It builds:

- `ai/`: the `Doctrine` trait, the `Commander` the world keeps, and `CommanderView`, a read-only, fog-filtered view of the world for one side. The commander's only output is `Command`s, applied by `orders` like the player's
- `ai/picture.rs` and `ai/scoring.rs`, shared by every doctrine: what the commander remembers seeing of the enemy, and utility scores for the sectors it could attack
- *Steamroller*: massed pushes on one axis at a time. Each wave gathers at a staging area opposite its target, waits there long enough to be seen, then goes in together, with a reserve held back and committed where the push is winning
- telegraphing: staging areas (authored in Tiled) that fill up where the defender can see them, and **intel reports** (radio chatter): `Enemy armor massing opposite Old town`, `Enemy attacking Old town`, `Enemy reserves moving up`. Reports are presentation events; the current one is in the snapshot, so the map can show it as an arrow
- two player orders the commander needs and the player is allowed too: `advance` and `assault` on an own squad (until now debug-only)
- snapshot v7 (the intel), the `intel` event, harness support for a defense that reacts to reports, and the client: the radio line and the intel arrow on the map

**Not in M8:** the pre-bombardment (it moves to M9: it's the enemy's artillery, and M9's done criterion is that the enemy's artillery uses the player's ability code; M8's Steamroller has the place in its push where M9 adds it, Decision 9); smoke before the assault (an ability, M9); *Probe-and-exploit*, *Feint* and other doctrines; the intel forecast in prep (design-research §B.4, not in the slice); a commander for the defender's side; a player tool for `advance` and `assault` (the orders exist and are checked; the debug move tool keeps working; a real tool comes with M9's targeting work or M10); the client's AI debug overlay (the harness prints the scores instead, Step 9); new enemy unit types (the three the slice needs, rifle squad, assault squad and light armor, exist since M3–M4; M8 gives them a role in the push and checks them, Decision 10); difficulty settings.

## Status: built (2026-11-30); the question is answered on the two-axis map, not yet on River town

Built as planned, all thirteen steps. Rust tests: 368 in `sim` (content, staging points, setup, the new orders, the view and the picture, scoring, every rule of the push, the five commander scenarios; two tuning reports ignored), 2 River town commander tests, 4 prep (one revised, below), 7 battle, 5 territory and 5 M3 River town tests, 33 in `harness`. Vitest: 114. The e2e tests add *Commander* on web and Electron: at 4x the radio line says `Enemy … massing opposite …` as the first wave arrives, the intel the arrow is drawn from is that sector, and the push goes in on the same sector. Clippy (native and wasm32), rustfmt, eslint and depcruise are clean.

Measured:

| What | Result | Budget |
|---|---|---|
| Native `ai/explain` on River town 150 s into the assault (422 agents): the view, the picture's update and the scores, the bulk of a decision | 1.8 µs | ≤ 0.2 ms |
| Native tick of that decision (`ai/step`) | 0.37 ms | — |
| Native tick at the river-crossing contact tick (2,845 agents; M7: 1.84 ms) | 2.05 ms | ≤ 5 ms |

**Test 5, the milestone's question: yes, on the two-axis map.** Same budget per seed: (a) *spread*, two rifle squads and an MG team at each bridge; (b) *reads*, one rifle squad and an MG team at each and a reserve of two rifle squads in *Rear* that the test sends to a zone along the line in the sector each `Massing` names. Waves every 60 s, 600 s, seeds 1–20, both west sectors held throughout:

| Waves (rifle + assault squads × waves) | (a) spread holds | (b) reads holds |
|---|---|---|
| **3 + 1 × 5 (shipped in the test)** | **1** | **10** |
| 3 + 1 × 4 | 11 | 20 |
| 4 + 0 × 4 | 1 | 15 |
| 4 + 1 × 4 | 11 | 20 |

Two things had to change before reading paid off at all (both runs held fewer with the reserve at first):
- **The map.** With the bridges 100 m apart (the plan's 200 m-tall map), each bridge's line fires on the other bridge's approaches: the spread defense is concentrated already, and moving a reserve buys nothing. The two-axis map is 400 m tall, its bridges 300 m apart, beyond any weapon's reach.
- **The spent rule.** A push counted only its squads that weren't shaken, so it was "spent" 10–20 s after launching whenever a few squads fell back under fire; survivors regrouped for up to two minutes and the attack came in trickles that any defense outlasted. Spent now counts every soldier left in the push, shaken or not: they rally and go back to it.

**Step 10, River town: the done criterion's second half isn't met there.** `harness battle`, seeds 1–20, 900 s, the shipped waves (294, 60, 62, 70 soldiers): *spread* is M7's defense; *reads* is the same units and structures with the rifle squads of the North crossing, Mill bridge and ford lines taken out as a mobile reserve in Old town (`river-town.defense-reserve.json`, `river-town.respond.json`).

| Configuration | spread: D wins / A wins / draws, sectors lost | reads: D / A / draws, sectors lost |
|---|---|---|
| depth 0.3, tie 0.05, staging points in rifle range, a first reserve layout (MG teams alone at the crossings, six reserve rifle squads) | 0 / 0 / 20, 2.4 | 0 / 12 / 8, 2.4 |
| Staging points moved out of rifle range | 0 / 0 / 20, 1.9 | 0 / 0 / 20, 2.1 |
| **Shipped: depth 0.3, reach 0.3, tie 0.1; reserve = spread's line rifles** | **0 / 3 / 17, 2.5** | **0 / 7 / 13, 1.9** |
| Smaller first wave (16 rifle, 5 assault, 2 armor squads; then 60–62) | 0 / 0 / 20, 1.6 | 1 / 2 / 17, 1.5 |
| A first wave of 12 + 4 + 1, then four of 60–64 | 0 / 3 / 17, 1.8 | 0 / 5 / 15, 1.9 |

Every push is telegraphed (`Massing` → `Attacking` on the same sector, at least 30 s apart; no `CommanderRejected` in any run), the first axis now depends on the seed (Old town 7, North crossing 8, Mill quarter 5 of 20), and taken ground stages the next push. But reading the reports doesn't win more on River town: the reading defense loses fewer sectors (1.9 vs 2.5) and is wiped out more often (7 vs 3). The likely cause is the one the two-axis map showed: River town's crossings are 60–150 m apart (Mill bridge to the ford 58 m, Town bridge to Mill bridge 82 m), inside rifle and MG range of each other, so a line at one crossing already helps the next and the spread defense is effectively concentrated; the three rifle squads taken out of the lines leave MG teams alone at the crossings the push doesn't name. Elimination is also a poor measure of a defense here (draws dominate, as in M7): the attacker now regroups instead of dying in place. Both are for M10 (win rules) and M11 (the River town layout); the waves stay M7's.

Where the implementation differs from the plan:
- **Picking:** the rng picks among *every* candidate within `tie` of the best, not only the best two (on River town, Old town beat North crossing by 0.0525 with Mill quarter 0.01 behind, so with "best two" Mill quarter was never first). Weights shipped: weakness 0.3, depth 0.3, reach 0.3, persistence 0.6, tie 0.1 (with depth 1.0 the first push went to Old town on every seed: the defender's home lies in it).
- **Staging points:** *Field edge* (505, 70) and *Garage yard* (505, 196) are 125–135 m from the North crossing and Town bridge lines: in sight and MG range, out of rifle range. At first they were 90–110 m away, and every gathering became a firefight with the line. *Woods clearing* stayed (470, 300).
- **Taken:** no separate hold zone around the taken sector's rally point. The next gathering stages there whenever it's the nearest staging place for the next target, which it is for the sectors beyond (scenario test 3, River town), so the survivors gather on the taken ground anyway; where it isn't, they go to the new staging zone.
- **Crossability per movement class** is derived in `Territory` (next to the walkable `crossable`, rebuilt on `MapChanged`), and ignores structures, so an unseen roadblock doesn't tell the commander anything.
- **Launch at `staging.max` with nobody in the zone:** the push goes from where it is (otherwise a push whose squads were held up never launched).
- **Line infantry** for the reserve is generic: unarmored, the longest-reaching weapon first, nearest the zone's center.
- **The staging zone** is drawn by the first squad's `send` (a new zone); the others are sent to it the next decision, once it exists. Zones nobody holds any more are erased.
- **Scenario test 2** places an attacker scout midway between the staging points: at the first decision no wave squad can see the west bank, so nothing would ever be "seen" otherwise. The hidden garrison's seeds pick exactly as without it.
- **The River town prep test** (M6) now checks that the assault reaches the bridge its first push names, not every bridge.
- **The bench** measures `ai/explain` and the decision's tick on River town 150 s into the assault (the contact tick is river-crossing's, which has no commander).
- **e2e:** there's no UI test hook, so *Commander* buys its defense through the UI (`expectPrep`); the arrow is checked through the radio line's `data-intel` (the intel the arrow is drawn from), not pixels. A screenshot at 4x shows the dashed arrow with its ring while the enemy masses, and the solid one once it attacks.
- The catalog's `mission.doctrine` is the doctrine's name, omitted for a scripted attack.

---

## Decisions

1. **The mission says what attacks and when; the doctrine says where and how.** Difficulty is the mission's (design-research §B.5: budget and reinforcement rate, not cheating), so the force and the clock stay mission data:
   ```json
   "attack": {
     "doctrine": "steamroller",
     "interval": 90,
     "waves": [
       { "groups": [ { "unit": "rifle_squad", "count": 8, "from": "Main road" }, … ] },
       …
     ]
   }
   ```
   - `from` stays: it's the road those units come down, which is geography, not a decision. A group's `order` becomes optional. With a `doctrine`, groups take no order (`setup.attack.waves[0].groups[1].order: the doctrine gives the orders`); they arrive holding and the commander takes them. Without one (the debug missions, M7's tests), groups still need `moveTo` or `assault`, as in M7, and nothing commands them afterwards.
   - **Arrival** (M7 Decision 6) needs a target to compare distances to. A group without an order uses the defender's home: reinforcements arrive at the forward sector deepest toward the defender, if there is one. One line in `mission::reinforce`; the clock, momentum and spawn points stay territory's, as M7 promised.
   - This revises M7's note that "the doctrine decides what each wave is": it decides what each wave *does*.

2. **The commander is world state behind one trait.**
   ```rust
   pub trait Doctrine {
       /// Called every `period` ticks with what its side knows. Returns commands through
       /// `out`, and reports what the enemy is allowed to learn.
       fn decide(&mut self, view: &CommanderView, rng: &mut Rng, out: &mut Decision);
       /// What the defender knows of the current plan (the snapshot's intel).
       fn intel(&self) -> Intel;
   }
   pub enum Commander {
       /// The mission's waves carry their own orders; no decisions, no intel.
       Scripted,
       Steamroller(Steamroller),
   }
   pub struct Decision { pub commands: Vec<Command>, pub reports: Vec<Report> }
   ```
   - Two real implementations (`Scripted`, `Steamroller`), so the trait is allowed (rule 8); the enum dispatches, which keeps `World` `Clone` and `Debug` and avoids `dyn`. Test fakes implement the trait too (a commander that issues a fixed list).
   - `World.commander`, written only by `ai::decide`. Its state is hashed: it decides the future.
   - The commander has **its own rng stream** (`Rng::new(seed, AI_STREAM)`, kept inside `Commander`), so a decision drawing a number doesn't shift every combat roll after it.
   - It decides every `period` (1 s in `doctrines.json`), on ticks where `clock % period == 0`, only in the assault.

3. **`CommanderView` can't see what its side can't.** It borrows the stores it reads (no copies) and exposes only filtered methods; the fields are private, so a doctrine has no way around the fog:

   | The view gives | From |
   |---|---|
   | own squads: ref, unit, centroid, soldiers left, order, status (holding, in contact, falling back, routed…) | forces, rosters, `behavior::status` |
   | own zones: ref, area, squads holding it | zones |
   | enemy soldiers its side sees now: position, unit | forces filtered by `vision.sees(side, pos)` |
   | enemy structures with a cell in sight; enemy minefields never | as the snapshot (M6) |
   | each sector's holder, capture, contested, supplied, forward | territory (public, as in the snapshot) |
   | the map: sectors, borders and which are crossable (per movement class), rally and staging points, entries, destructibles and whether they stand | map (public) |
   | phase, clock, momentum, the wave clock, both sides' homes | mission, waves |

   Not in it: presence counts (the snapshot shows only `contested`), enemy squads' orders or morale, unseen enemies. A test builds a world with a hidden garrison and checks that no method of the view reveals it.

4. **The commander issues the player's commands.** `orders::apply` takes the side it acts for: the pipeline calls it for the player's commands (the mission's player side) and then for the commander's (the other side). Ownership checks do the rest: the commander can't order a defender squad or use a defender zone.
   - The commander uses `send` (staging and holding zones: `Place::NewZone`, then `Place::Zone`), `eraseZone`, and two new orders on an own squad, valid in both phases (in prep only inside the deployment area, like `send`):
     ```rust
     Order::Advance { squad: SquadRef, to: Vec2 }   // SquadOrder::MoveTo: stop and fight on contact
     Order::Assault { squad: SquadRef, to: Vec2 }   // SquadOrder::Assault: through fire
     ```
     `debugMoveSquad` and `debugAssault` stay for either side's squads (logs and the debug tool use them); the commander never uses debug orders.
   - A rejected commander command is a bug in the doctrine, not something to show the player: it goes out as `CommanderRejected { reason, command }`, which the client logs to the console in dev and otherwise ignores. Tests and the harness count them and expect none.

5. **Staging points are authored on the map.** Tiled's `spawns` layer gains points of class `staging`. A staging point belongs to the sector it lies in; a sector has at most one. `MapDef` gains `stagingPoints: [{ name, at }]`; `map::validate` checks them like rally points (inside the map, on ground every class can stand on, not on a bridge, ford or building, at most one per sector, names unique).
   - **The staging place for a target** is chosen from the sectors the attacker holds that border the target over a crossable border: each one's staging point, or its rally point if it has none. The nearest to the target's rally point wins (ties: lower sector ID). So the first push stages at the authored point opposite a crossing, and a push from a taken sector stages at that sector's rally point, without new map data.
   - **River town** gets three, one per east sector, placed so the defender can see them from a good position on the west bank and so each axis keeps its character: *East fields* in the open (seen from North crossing, in MG range: the player can fire into it), *East suburb* among the houses (seen from the Town bridge line), *South woods* inside the forest edge (hidden: the Forest track axis is the one where the report matters most).

6. **Sector scoring is shared; weights are the doctrine's.** `ai/scoring.rs` scores each **candidate target**: a sector the enemy holds that borders a sector the attacker holds over a border crossable on foot. Each term is 0–1:

   | Term | What it measures |
   |---|---|
   | `weakness` | 1 − the enemy soldiers the commander remembers in or next to it (the picture), against the largest such count |
   | `depth` | how close it is to the enemy's home, in sector steps: the direct road to the objective |
   | `reach` | how close its staging place is to the commander's free squads (centroid) |
   | `persistence` | 1 for the current target, else 0: don't flip between axes every second |

   Score = Σ weight × term. If the best two scores are within `tie`, the rng picks between them: the axis depends on the seed, so a defense can't hard-code it and has to read the report. Ties after that: lower sector ID.
   - **The picture** (`ai/picture.rs`): per sector, the enemy soldiers last seen there and when; an entry older than `memory` counts as nothing. Updated each decision from the view. It's the commander's memory, kept in its state and hashed. It's what lets a doctrine react to the defense it has seen, and only to that.

7. **Steamroller is one push at a time, as one state machine** (rule 1; transitions in `next_push`, one function):
   ```rust
   pub enum Push {
       /// No free squads yet (before the first wave arrives).
       Waiting,
       /// Free squads walk to the staging zone opposite `target`.
       Gathering { target: SectorId, staging: Vec2, since: Tick },
       /// The push goes in; the reserve waits in the staging zone.
       Attacking { target: SectorId, staging: Vec2, since: Tick, launched: u16 },
   }
   ```
   - **Gathering.** Every squad holding at its arrival point (or left over from the last push) is sent to the staging zone, a strip `staging.size` across, centered on the staging point, drawn with the first squad's `send` and reused by the others (found in the view as the own zone containing the staging point). It launches when at least `staging.min` seconds have passed since the report **and** `launch` of the push's squads stand in the zone, or after `staging.max` regardless.
   - **Attacking.** On launch, all but `reserve` of the squads in the zone get `assault` to the target's rally point (the reserve: the rifle squads nearest the zone's center; armor and assault squads always go first). `launched` remembers how many soldiers went in.
     - The reserve is **committed** when the target's capture progress reaches `commit.capture`: the push is winning, so it goes where the front broke (report: `ReserveCommitted`).
     - **Taken:** the target falls. Squads still in it get `send` to a new zone around its rally point (holding it is what makes it a forward sector); the push becomes `Gathering` on the next target, staging from the taken ground.
     - **Spent:** the push's fighting soldiers drop below `spent` × `launched`, or it has run for `attack.max` seconds without taking the target. Survivors are sent back to the staging zone; next is `Gathering` on a re-scored target (it may be the same).
     - **Cut:** the target stops being a candidate (its border is no longer crossable: a bridge blown). Re-score at once; a new `Gathering`, a new report.
   - **New waves** arriving during `Attacking` gather in the staging zone too: they join the reserve, so a push that's winning gets bigger and a spent one has something to regroup with.
   - Armor goes only to a target whose border is crossable for vehicles (River town's ford isn't); otherwise it waits in the staging zone with the reserve.
   - *Steamroller* is legible by construction: one axis at a time, a long visible gathering, the same target until it falls or the push is spent, the reserve where the push is winning. A defense that reads it keeps a mobile reserve and moves it on the report.

8. **Intel reports are the telegraph, and they're true.**
   ```rust
   pub enum Report {
       Massing { sector: SectorId, at: Vec2, armor: bool },  // a gathering starts
       Attacking { sector: SectorId },                       // the push goes in
       ReserveCommitted { sector: SectorId },
       Regrouping,                                           // the push is spent
   }
   pub enum Intel {
       Quiet,
       Massing { sector: SectorId, at: Vec2, armor: bool },
       Attacking { sector: SectorId, from: Vec2, reserve: bool },
   }
   ```
   - Reports become the presentation event `Intel { report }`, sent to both sides. `intel()` is the current state, packed into the snapshot, so the map's arrow doesn't depend on catching an event.
   - The doctrine decides what it reports, which is how a later *Feint* lies. *Steamroller* never does: every `Massing` is followed by `Attacking` on the same sector (or by a new `Massing` when the target is cut), never sooner than `staging.min`.
   - The report names a sector and a staging point, not unit positions or numbers. It's a radio intercept, like territory is a radio report (M7 Decision 11). The dots themselves are seen only by line of sight; on River town two of the three staging points are visible from the west bank.
   - The text is the client's (short, hand-written): `Enemy massing opposite Old town`, `Enemy armor massing opposite Old town`, `Enemy attacking Old town`, `Enemy reserves moving up to Old town`, `Enemy regrouping`.

9. **The pre-bombardment is M9's.** It's the enemy's artillery: a delay, warning circles, impacts. M9 builds exactly that as data, and its done criterion is that the enemy's artillery uses the same code path as the player's. In M8, `Gathering → Attacking` is the place it goes: M9 adds a `bombard` step to the push (fire at the target at the start of the staging time, so the barrage is the second telegraph). The implementation plan's M8 and M9 entries are updated.

10. **The enemy units exist; M8 gives them a role and checks them.** Rifle squads (shared with the player), assault squads and light armor are in `units.json` since M3–M4, and M4's matchups cover armor against AT and against rifles. M8 adds the matchups it relies on: assault squads beat a rifle squad at close range (inside 60 m) and lose to it at 120 m; light armor beats a rifle squad in the open. Their role is in the push (Decision 7): armor and assault squads go in first, rifle squads make up the reserve.

11. **The pipeline.** One new line at the top; `orders::apply` runs once per side:
    ```
    ai::decide                the commander reads last tick's world (CommanderView, its side's fog)
                              every `period` in the assault; commands; Intel reports
    orders::apply             the player's commands as the player's side, then the commander's as
                              the other side; CommandRejected / CommanderRejected
    mission::start_assault … territory::update    as in M7 (reinforce: arrival toward the
                              defender's home for a group without an order)
    ```
    The commander reads what the player would see at the start of the tick: last tick's fog, positions and territory. Its commands take effect in the same tick, like the player's.

12. **Snapshot v7.** The header (64 → 76 bytes) gains the intel: one `u32` (kind bits 0–7: 0 quiet, 1 massing, 2 attacking; sector bits 8–23; armor bit 24; reserve committed bit 25) and the staging point as two `f32`. The same for every view. Events: `intel { report }` (to both sides) and `commanderRejected` (dev only).

13. **Content is `content/doctrines.json`** (first guesses, tuned in Step 10):
    ```json
    [
      { "id": "steamroller", "name": "Steamroller",
        "period": 1,
        "staging": { "min": 30, "max": 120, "size": 40 },
        "launch": 0.8,
        "reserve": 0.25,
        "commit": { "capture": 0.4 },
        "spent": 0.35,
        "attack": { "max": 240 },
        "memory": 60,
        "tie": 0.05,
        "weights": { "weakness": 0.3, "depth": 1.0, "reach": 0.5, "persistence": 0.6 } }
    ]
    ```
    A mission names its doctrine by `id`. `period` and the times are seconds, converted to ticks at load. A *Steamroller* report gives the player at least 30 s of game time (7.5 s at 4x) before the push launches, plus the walk from the staging point.

---

## Step 1: Content (`content/doctrines.json`, `sim/src/content/`)

- `ContentDef` gains `doctrines: Vec<DoctrineDef>` (`deny_unknown_fields`, generated TS types). The slice has one doctrine, so `DoctrineDef` is *Steamroller*'s fields; a second doctrine turns it into an enum tagged by `kind`. `Content::doctrine(id)` returns the validated `Doctrine` tuning (`DoctrineId(u8)`). Tools that assemble the content (client `start.ts`, harness `--content`, `scripts/determinism.mjs`, the River town tests' `content()`) read the ninth file.

**Validation:**

| Check | Example message |
|---|---|
| ids unique, at least one | `doctrines[1]: id "steamroller" is used twice` |
| period 0.05–10 s | `doctrines[0]: period must be between 0.05 and 10, got 0` |
| staging min ≤ max, both 0–600 s; size 4 m–`orders.zone.maxSide` | `doctrines[0]: staging min (130) is more than max (120)` |
| launch, reserve, commit capture, spent, tie 0–1 | `doctrines[0]: reserve must be between 0 and 1, got 1.5` |
| attack max 10–1,200 s; memory 0–600 s | `doctrines[0]: memory must be between 0 and 600, got -1` |
| weights 0–10, at least one above 0 | `doctrines[0]: weights must not all be 0` |

Tests: one small `ContentDef` per check; the shipped file parses and validates; the generated `.d.ts` has `DoctrineDef`.

## Step 2: Map: staging points (`map/`, `harness import-map`, `maps-src/`)

- `MapDef.staging_points: Vec<StagingPointDef { name, at }>` (default empty). `Map` resolves them at load into one `Vec2` per sector: the sector's staging point, or its rally point when it has none (Decision 5), read through `map.staging_point(sector)`.
- `map::validate`: Decision 5's checks, with messages like M7's (`sector "East suburb" has 2 staging points: Yard, Square`, `staging point "Ford bank" is on a ford`).
- The importer reads points of class `staging` from `spawns`; `maps-src/README.md` documents the class.
- **River town:** three staging points in Tiled (Decision 5's placement), then `npm run import:maps`.
- `TestMap`: `.staging(sector_key, at)`.

Tests: each validation message; the importer reads a `staging` point; River town has three, one in each east sector; a sector without one stages at its rally point.

## Step 3: Setup and mission (`setup.rs`, `setup/attack.rs`, `mission.rs`)

- `Attack` gains `doctrine: Option<String>`. Without it the mission is scripted; this is the mission file's choice, and `Mission` stores the resolved `Commander` kind, not an option: `pub commander: CommanderKind { Scripted, Doctrine(DoctrineId) }`.
- `WaveGroupDef.order` becomes `Option<SquadOrder>`; `WaveGroup.order` stays a `SquadOrder` (`Hold` when none).
- **Validation:**

  | Check | Example message |
  |---|---|
  | the doctrine exists | `setup.attack.doctrine: no doctrine "steamroler"` |
  | with a doctrine, groups have no order | `setup.attack.waves[0].groups[1].order: the doctrine gives the orders` |
  | without one, every group has `moveTo` or `assault` | M7's message |
  | a doctrine needs the attacker to hold at least one sector | `setup.territory.attacker: a doctrine needs ground to stage on` |

- `mission::reinforce`: a group without an order arrives toward the defender's home (Decision 1).
- Migrate `content/missions/river-town.json`: `"doctrine": "steamroller"`, orders removed, waves first left as M7 shipped them (re-sized in Step 10). The debug missions and `river-breach.json` stay scripted and unchanged.
- `TestWorld`: `.doctrine("steamroller")`, `.staging(…)`.

Tests: each message; the shipped missions validate; a group without an order arrives at the deepest forward sector, or at its entry when there's none.

## Step 4: Orders (`orders/`)

- `orders::apply(commands, side, reads, writes)`; `Reads` loses nothing, the side comes from the caller. The pipeline passes `mission.player` for the player's commands and `mission.player.other()` for the commander's.
- `Order::Advance { squad, to }` and `Order::Assault { squad, to }` (Decision 4): own squad only (`Not your squad`), `to` inside the map (`Outside the map`), in prep inside the deployment area.
- `apply` pushes rejections of the commander's commands as `CommanderRejected`.

Tests: the new orders on an own squad set `MoveTo` / `Assault`; on an enemy squad they're rejected; in prep outside the deployment area they're rejected; commands applied for the attacker can't touch defender squads or zones; the River town defense log is still accepted command for command.

## Step 5: The view and the picture (`ai.rs`, `ai/view.rs`, `ai/picture.rs`)

```
crates/sim/src/ai.rs             Doctrine, Commander, Decision, Report, Intel; decide (the system)
crates/sim/src/ai/view.rs        CommanderView (Decision 3)
crates/sim/src/ai/picture.rs     the commander's memory of the enemy, per sector (Decision 6)
crates/sim/src/ai/scoring.rs     candidate targets, staging places, scores (Decisions 5 and 6)
crates/sim/src/ai/steamroller.rs Steamroller and its Push (Decision 7)
crates/sim/src/ai/steamroller/tests.rs
```

- `CommanderView::new(side, &forces, &rosters, &zones, &vision, &territory, &map, &mission, &content, phase, waves, clock)`; its methods are Decision 3's table. Visible enemies are iterated, never collected into a map (determinism).
- `Picture::update(&mut self, view, clock)`; `remembered(sector, clock) -> u16`.
- Tests: a defender squad seen is in the view, one behind a building isn't, nor in any of its methods (counts, structures, territory); an enemy minefield never is; the picture keeps a sighting for `memory`, then forgets it; it never holds a soldier its side didn't see.

## Step 6: Scoring and Steamroller (`ai/scoring.rs`, `ai/steamroller.rs`)

- `candidates(view) -> Vec<SectorId>`, `staging_place(view, target) -> Vec2`, `score(view, picture, target, current, weights) -> Scores { weakness, depth, reach, persistence, total }`, `pick(scores, tie, rng)`.
- `Steamroller { tuning, push: Push, picture: Picture }`; `decide` updates the picture, runs `next_push`, emits the commands of the transition and of the state (free squads to the zone, the reserve on commit), and the reports.
- Tests (hand-built `TestWorld`s through the view, one rule each):
  - candidates: only enemy sectors across a crossable border; none across a blown bridge; the ford counts for foot, not for armor
  - scoring: with no picture, `depth` decides; a remembered garrison lowers `weakness`; two scores within `tie` pick by rng (both happen over seeds), outside it never
  - staging place: the authored point, or the rally point of a taken sector
  - push: `Waiting` until a squad arrives; `Gathering` sends every free squad to one zone and reports `Massing` once; no launch before `staging.min`, launch at `launch` after it, launch at `staging.max` regardless; on launch the reserve stays, armor and assault squads go; commit at `commit.capture`; taken → hold zone and the next `Gathering`; spent → back to the zone; cut → a new `Massing`
  - every command the push issues is accepted by `orders` (none rejected), driven for 2,000 ticks on the test map
  - a fake doctrine (a fixed command list) runs through `ai::decide` and its commands reach `orders` as the attacker's

## Step 7: Pipeline, output, hash

- Pipeline as Decision 11. `World` gains `commander: Commander`. `orders::apply` runs twice.
- **`state_hash`** adds the commander: its kind, its rng, the push, the picture.
- **Snapshot v7** (Decision 12). Golden bytes, layout-matches-pack; both views carry the same intel; `Scripted` is always quiet.
- `catalog()` gains the doctrine's name (`Steamroller`) for the briefing M10 builds; the client takes staging points from the map it loads.
- architecture §4.3's owner table gains the commander (`ai::decide`).

## Step 8: Scenario tests (the done criterion, in code)

**Commander** (`crates/sim/src/tests/commander.rs`, small `TestMap`s through the full pipeline, 20 seeds where there's randomness). The **two-axis map** for all of them: a river north–south with a bridge in the north and one in the south; the attacker holds *East north* and *East south* (staging points 120 m from the river), the defender *West north*, *West south* and *Rear* behind them; one entry on the east edge between the two; waves every 60 s.

| # | Setup | Expected |
|---|---|---|
| 1 | **Telegraph.** No defense; a *Steamroller* attack | every `Attacking` follows a `Massing` on the same sector, at least `staging.min` later; squads stand in the staging zone between them; the snapshot's intel matches the last report |
| 2 | **No cheating.** A rifle squad garrisons a house in *West north*, out of the attacker's sight; another time, in sight of the north staging point | hidden: the first target's distribution over seeds is the same as with no garrison; seen: *West north* is picked less often |
| 3 | **Reserve.** A weak defense in *West south* | the reserve stays in the zone until the capture reaches `commit.capture`, then goes (`ReserveCommitted`); *West south* falls; the next `Massing` stages at its rally point and targets *Rear* |
| 4 | **Cut.** Blow the north bridge while the push gathers opposite *West north* | a new `Massing` on *West south* within one `period`; no squad gets `assault` toward *West north* |
| 5 | **Reading the doctrine.** Same budget, two defenses, per seed: (a) *spread*: half the line at each bridge; (b) *reads*: a thinner line at each bridge and a reserve behind them that the test sends to a zone in the sector named by each `Massing` | (b) holds both west sectors for 10 minutes in more seeds than (a), by at least 5 of 20 |

Test 5 is the done criterion's "a defense that read the doctrine wins more often". Its numbers are first guesses, tuned with the test (`doctrines.json` first, the map second), and written in this plan's status. **If (b) doesn't beat (a), stop and fix the doctrine before building the client** (the order of work, step 4).

**River town** (`crates/sim/tests/river_commander.rs`, public API, shipped content, map and mission, one or two seeds; the many-seed numbers come from the harness in Step 10):

1. **The first push is telegraphed.** With the M7 defense log: a `Massing` within 10 s of the first wave's arrival, naming a west-bank sector that borders the east; its `Attacking` no sooner than `staging.min` later; the snapshot's intel shows it in between.
2. **The commander never errs.** No `CommanderRejected` in 6,000 ticks of the mission with its defense.
3. **Deterministic.** Same seed and log, same `state_hash` every tick for 6,000 ticks.

M4–M7's scenarios keep passing; they're scripted, and the commander doesn't run for them.

## Step 9: `sim-wasm`, harness, determinism, bench

- `SimHandle` and the catalog: Step 7's fields.
- **Harness `battle --respond <file>`:** a defense that reads the reports. The file names the reserve squads (refs, which the defense log makes deterministic) and a zone per sector:
  ```json
  { "reserve": [ { "index": 14, "version": 1 }, … ],
    "zones": { "North crossing": { "index": 9, "version": 1 }, "Old town": …, "Mill quarter": … } }
  ```
  On each `Massing`, the harness sends every living reserve squad to the zone of the named sector (if there is one). It's the player's commands, through the public API, nothing more. The per-run line gains the reports' timeline (`M Old town 12s · A 48s · R 71s · M North crossing 160s …`) and the count of `CommanderRejected`.
- **Harness `battle --explain`:** prints the scores of every candidate at each decision where the target changes (the AI debug channel, for tuning, until the client has an overlay).
- **`test:determinism`:** the River town run (6,000 ticks) now has the commander; `river-breach` and `river-crossing` unchanged.
- **Bench:** `ai::decide` at the River town contact tick (target ≤ 0.2 ms native; it runs once per second). The contact tick stays within budget (≤ 5 ms native, ≤ 12 ms WASM).

## Step 10: Tuning pass

`harness battle` on River town, seeds 1–20, 900 s, with two defenses of the same 2,000 budget:
- **spread**: M7's `river-town.defense.json` (every crossing held, no reserve)
- **reads**: a new `river-town.defense-reserve.json` (thinner lines, a reserve of rifle squads near Old town with zones drawn in North crossing, Old town and Mill quarter in prep) with `--respond content/missions/river-town.respond.json`

Goals:
- **reads wins more often than spread**, by at least 5 of 20 seeds (the done criterion)
- spread still sees both outcomes; draws fewer than M7's 12 of 20
- every push is telegraphed: the timeline shows `Massing` → `Attacking` on the same sector each time, at least `staging.min` apart
- at least one sector falls in the attacker's wins, and the next push comes out of it

A massed push on one axis is much stronger than M7's attack split three ways, so the waves will need resizing. Tune `doctrines.json` and the waves, in that order; then the staging points' positions. Write the table in this plan's status.

## Step 11: Client: protocol, snapshot v7, store

- `bridge/snapshot.ts` decodes v7: the intel. Tests: hand-packed v7 buffers, as before.
- `protocol.ts` takes `DoctrineDef`, the `intel` and `commanderRejected` events and `Advance`/`Assault` orders from the generated types; `MapDef` brings `stagingPoints`.
- `app/start.ts` bundles `doctrines.json`.
- The store gains `intel` (from the snapshot) and `radio: { at: number, text: string }[]` (the last three reports, text from `app/intelText.ts`). `commanderRejected` is logged with `console.warn` in dev.

## Step 12: Rendering and UI

**Rendering** (`render/`):
- **`IntelLayer`**: from the snapshot's intel.
  - *Massing:* a broad arrow in the enemy's color from the staging point to the target sector's border, dashed and pulsing slowly; a ring at the staging point. Drawn under the dots, over the territory wash.
  - *Attacking:* the same arrow, solid; it fades out 10 s after the attack goes in (it's news, not a plan anymore). A second, thinner arrow when the reserve is committed.
  - The pure geometry (arrow from a point to a sector's nearest border point, the arrow's polygon) in `render/intel.ts`, tested without Pixi.
- `palette.ts` gains the intel colors (the attacker's side color, so it reads as "theirs").

**UI** (`ui/`):
- **`RadioLine`** below the assault bar: the last report, newest first, `02:14 Enemy armor massing opposite Old town`; a new one highlighted for 4 s; the two before it dimmed underneath. A report also briefly flashes the arrow.
- Text in `app/intelText.ts`: one short line per report kind, with the sector's name and `armor`.

Tests: `intelText` for each report; the arrow's geometry; the radio line's order and highlight with React Testing Library; the store's `radio` keeps three.

## Step 13: e2e and docs

- **e2e** (web and Electron):
  - *Commander* (default mission, the defense log's commands sent through the UI's test hook as in M7's prep test, 4x): within 60 s of real time after `Start assault`, the radio line shows `Enemy … massing opposite …` and the intel arrow is drawn; later `Enemy attacking …` on the same sector; no page errors.
  - *Prep*, *Breach*, *Battle*: M7's checks, unchanged.
- **Docs:**
  - architecture §2.4 (`attack.doctrine`, optional group orders), §3 (the pipeline as built), §4.3 (owners: the commander), §4.7 (the AI as built: `Commander`, the view's contents, scoring, the push, reports), §4.9 (the `staging` class), §5 (snapshot v7, the events, `advance`/`assault`), §6 (`IntelLayer`, the radio line)
  - `content/README.md`: `doctrines.json`; how *Steamroller* plays (gather, report, launch, reserve, taken / spent / cut); the mission's `doctrine`
  - `maps-src/README.md`: staging points
  - the implementation plan: M8's entry links this plan (done when the plan is written); M9's entry gains the pre-bombardment (Decision 9)

---

## Order of work

1. Steps 1–4: content, staging points (River town in Tiled), setup and mission, orders. Every mission still runs; `cargo test` green.
2. Step 5: the view and the picture, with the no-cheating tests first. **Nothing in `ai/` reads a store directly except through the view.**
3. Step 6, then Step 7, then scenario tests 1–4.
4. Scenario test 5. **This is the milestone's question: does reading *Steamroller* beat not reading it?** If it doesn't, stop: check the telegraph's lead time, the reserve rule and the scoring before going on.
5. The River town tests, then Step 9 and Step 10: WASM, harness (`--respond`, `--explain`), determinism, bench, tuning. Run `test:determinism` before any client work.
6. Steps 11–12. **Play River town at 1x and 2x with a reserve.** Do you notice the massing before the push hits? Is there time to move the reserve at 2x? Can you tell from the arrow alone which sector is next, without reading the radio line? Does the enemy feel like it's doing something, or just arriving?
7. Step 13, then `npm run check`.
8. Fill in this plan's status section (numbers, differences from the plan) and update the docs.

## Risks

| Risk | Mitigation |
|---|---|
| The massed push is too strong: one axis at a time overwhelms any line, read or not | The waves are resized in Step 10; `reserve` and `launch` keep part of the force back; the reading defense moves its reserve to exactly that axis. If it still overwhelms, smaller waves before more time |
| The massed push is too weak: a reading defense wins trivially and the spread defense also holds | `staging.max` and `attack.max` keep pushes coming; momentum still speeds up the waves; the waves grow |
| The telegraph comes too late to act on at 2x–4x | `staging.min` is a floor in game time; the walk from the staging point adds to it; checked by playing (order of work, step 6) and by test 1 |
| The commander flips between axes and never commits | One push at a time, `persistence`, a target kept until taken, spent or cut (test 1 checks `Massing` → `Attacking` pairs) |
| The AI cheats through a leak in the view | The view exposes only filtered methods (private fields); test 2 and the Step 5 tests; the view gets the stores, not `&World` |
| The commander's commands are rejected (zone too small, nowhere to stand) and squads idle | `CommanderRejected` counted in tests and the harness, which expect none; staging points validated on ground every class can stand on |
| Armor stuck at a target it can't reach (ford, blown bridge) | Candidates and armor's part in the push use crossability for vehicles (Decision 7) |
| The reports give away too much (the defense always knows) | Accepted for *Steamroller*, the doctrine meant to be read; a sector and a staging point, never numbers or positions; *Feint* later reports falsely |
| A decision on the world's rng shifts every combat roll after it | The commander has its own rng stream |
| `ai::decide` is slow at 3,000 agents | Once per second; the view filters visible enemies by one fog lookup each; benched |
| Draws stay common because survivors hold where they stopped | The push sends survivors back to the staging zone and on to the next target; M10's win rules finish the rest |

---

## Files created or changed (representative)

**Rust:** `crates/sim/src/{lib,world,pipeline,setup,mission,ai,testing}.rs`, `crates/sim/src/ai/{view,picture,scoring,steamroller}.rs`, `crates/sim/src/ai/steamroller/tests.rs`, `crates/sim/src/setup/attack.rs`, `crates/sim/src/mission/waves.rs`, `crates/sim/src/content.rs`, `crates/sim/src/content/{defs,load,catalog}.rs`, `crates/sim/src/content/defs/doctrines.rs`, `crates/sim/src/content/load/doctrines.rs`, `crates/sim/src/map.rs`, `crates/sim/src/map/{def,validate}.rs`, `crates/sim/src/map/validate/staging.rs`, `crates/sim/src/testing/map.rs`, `crates/sim/src/orders.rs`, `crates/sim/src/orders/{command,squads}.rs`, `crates/sim/src/output/{events,hash,snapshot}.rs`, `crates/sim/src/output/snapshot/{pack,read}.rs`, `crates/sim/src/tests/{commander,matchups}.rs`, `crates/sim/tests/river_commander.rs`, `crates/sim/benches/tick.rs`, `crates/sim-wasm/src/lib.rs`, `crates/harness/src/{main,battle,respond}.rs` (and the importer's modules).

**Content and maps:** `content/doctrines.json`, `content/missions/{river-town,river-town.defense-reserve,river-town.respond}.json`, `content/maps/river-town.json`, `maps-src/river-town.tmj`, `content/README.md`, `maps-src/README.md`.

**Client:** `client/src/bridge/{protocol,snapshot,testSnapshots,FakeSimClient}.ts`, `client/src/app/{start,connectSim,intelText}.ts`, `client/src/render/{IntelLayer,intel,Renderer,palette}.ts`, `client/src/state/store.ts`, `client/src/ui/{RadioLine,App}.tsx`, plus tests next to each.

**Scripts, tests and docs:** `scripts/determinism.mjs`, `e2e/{web.spec,electron.spec}.ts`, `docs/architecture.md`, `docs/implementation-plan.md`.

## Verification

1. `cargo test --workspace`: content, map, setup, orders, view, picture, scoring and push tests pass, including the five commander scenarios, the River town commander tests, the new matchups, and every M4–M7 scenario.
2. `npm run test:determinism`: hashes match for river-crossing (2,000 ticks), River town with its defense and the commander (6,000 ticks) and river-breach (3,000 ticks).
3. `cargo bench`: `ai::decide` and the contact tick within budget, native and WASM.
4. `harness battle --mission content/missions/river-town.json --commands content/missions/river-town.defense-reserve.json --respond content/missions/river-town.respond.json --seeds 1..20 --seconds 900` wins more seeds for the defender than the same run with `river-town.defense.json` and no `--respond`, by at least 5; no `CommanderRejected`.
5. `npm run dev`: start the assault on River town. Within the first minute the radio line says `Enemy … massing opposite …`, a dashed arrow points from a staging point across the river at that sector, and (for North crossing or Old town) dots gather at the staging point in view.
6. Move a reserve into the named sector: the push hits it; the arrow turns solid on `Enemy attacking …`; when the capture climbs, `Enemy reserves moving up` and a second arrow.
7. Let the sector fall: the next `Massing` stages inside it, at its rally point, and points deeper.
8. Blow the bridge behind a gathering push: within a second a new `Massing` names another sector.
9. Break `content/doctrines.json` by hand (`"reserve": 2`), or name an unknown doctrine in the mission: the app shows the sim's error, and nothing moves. Put two staging points in one sector: the importer names the sector.
10. `npm run check` passes.
