# M11.2: River town and balance — detailed plan

## Context

M11.1 put the slice into its final screens. The battle underneath is still M10's: a blockout map, and the first numbers that made each system's tests pass. M10's sweeps showed a win path and a loss path ([plans/m10-objectives-flow.md](m10-objectives-flow.md), Status). Nobody had played a full mission until the first playtest after M11.1. It found three things:

- **AT teams are powerless.** Two armored cars drove right past an AT team's house, and the team didn't shoot back. It was wiped out.
- **The upper left of the map is empty.** The West road sector is 144 × 200 m of open field with one rally point in it, and it's one of the two sectors the player must keep.
- **The roads are blocky.** They're painted tile by tile, so every road is a straight line or a right angle.

This stage merges the old M11.2 (River town sector tuning) and M11.3 (unit, structure, ability and doctrine tuning). Map and numbers are one loop: moving a house changes what an AT team can do, and an AT team's range changes where the house should be. Tuning them in two passes would mean doing the first pass twice.

**M11.2 is done when** (implementation plan, M11.2):
- every sector can be the enemy's main axis and is defensible
- the example defense wins at Bronze or better on most seeds, and doing nothing loses
- sweeps show a clear win path and a clear loss path, and the debrief names a different cause of loss on at least two different axes
- no unit or ability is dominant or useless
- a full mission takes 10–20 minutes
- the tick stays within 12 ms at 3,000 agents in WASM
- `npm run check` passes

M11.2 builds:
- **the tools to tune with:** a per-unit and per-ability ledger in `harness battle`, content overrides (`--set`), `harness sweep`, the example defense as a harness input, and one forced-axis mission per sector
- **AT teams that fight armor:** two small rule fixes in target choice, plus numbers (Decision 3)
- **River town, finished:** roads drawn as polylines in Tiled at any angle, a filled West road sector, and whatever the axis checks demand
- **numbers** for units, structures, abilities, *Steamroller*, waves and score tiers, all in `content/`
- **the example defense** (`content/missions/river-town.example.json`) that M11.1's **Load example defense** button is waiting for
- **the two items M10 left for M11:** the bridge blast that kills its own engineers, and the score weights

**Not in M11.2:**
- **How the map looks.** Roads get a plain stroke so they read as smooth lines. Their final look, the terrain texture, forest edges and buildings are M11.3 (art pass).
- **New mechanics.** No concealment or spotting rules, no ammo, no smoke, no reinforcements (all in the implementation plan's *Dropped* list or later). Decision 3 names the one candidate (AT teams that hold fire until armor shows) and leaves it out unless the sweeps need it.
- **A second doctrine or map.**
- **Sound** (M11.4).

## Status: done, with two targets open (*Delay/demolish*'s length, the pushes' spacing) and the manual play-through still to do

**Baseline before the plan** (today's content, `harness battle`, seeds 1–20; the same as M10's final table):

| Mission | Defense | Result |
|---|---|---|
| Hold the line | `river-town.defense.json` | won 12 (Silver 5, Bronze 7) · lost 8 (West road 5, force gone 2, Church hill 1) · mean 535 s |
| Delay/demolish | bridges defense + `"blow": "wired"` | won 6 (Gold 5, Silver 1) · lost 14 (bridges standing 10, West road 3, Church hill 1) |
| Hold the line | no defense | can't be run yet: a prep mission without a `startAssault` in its log never starts (Decision 2) |

What it says:
- **The north is the hole.** In 9 of 20 seeds, North crossing falls at 2:40–2:50. In 5 of those, West road follows at 5:23–5:27, with the defender still holding 79–86 of 108 soldiers. Nothing in the empty West road sector stops a push from the north. That's the playtest's "upper left feels empty", in numbers.
- **The wins are thin.** Two Bronze wins end with 1 of 108 defenders left.
- The static defense never spends a command point. Abilities are only measured by the `--respond` runs.

Step 1 re-runs this as the full Decision 7 table, with the ledger.

### Step 1 baseline: Decision 7 on M11.1's content (seeds 1–20)

There's no example defense yet, so `river-town.defense.json` stands in for it, and `river-town.defense-reserve.json` with `river-town.respond-shells.json` (reserves + barrage) is the respond run.

| Row | Run | Result |
|---|---|---|
| Doing nothing | `river-town.json`, no defense (the harness starts the assault) | lost 20 (force gone 20, at 0:00) |
| The example (stand-in) | `--commands river-town.defense.json` | won 12 (Silver 5, Bronze 7) · lost 8 (West road 5, force gone 2, Church hill 1) |
| Respond | reserve log + `respond-shells` | won 15 (Gold 2, Silver 8, Bronze 5) · lost 5 (West road 4, force gone 1) |
| Respond, no abilities | the same, `--without-abilities defender` | won 15 (Silver 8, Bronze 7) · lost 5 |
| Reserves only | reserve log + `respond.json` | won 15 (Silver 8, Bronze 7) · lost 5 |
| Abilities only | reserve log + barrage, no reserve moves | won 9 (Gold 2, Silver 4, Bronze 3) · lost 11 (West road 6, force gone 4, Church hill 1) |
| North axis | respond on `river-town-axis-north.json` | won 12 · lost 8 (force gone 4, West road 4) |
| Main axis | respond on `river-town-axis-main.json` | won 13 · lost 7 (West road 5, force gone 1, Church hill 1) |
| Forest axis | respond on `river-town-axis-forest.json` | won 12 · lost 8 (Church hill 4, force gone 3, West road 1) |
| *Delay/demolish* | bridges defense + `"blow": "wired"` | won 6 (Gold 5, Silver 1), median win 77 s into the assault · lost 14 (bridges standing 10, West road 3, Church hill 1) |

The ledger (respond run, 20 seeds summed):

| Unit | Side | Squads | Lost / soldiers | Broke | Kills (armor) | Kills/100 cp | Hits / shots |
|---|---|---|---|---|---|---|---|
| Rifle squad | D | 160 | 1299 / 1600 | 61 | 1408 | 8.8 | 3009 / 22115 (14%) |
| MG team | D | 80 | 206 / 320 | 25 | 2459 | 25.6 | 4942 / 85702 (6%) |
| AT team | D | 40 | 91 / 120 | 8 | 175 (58) | 4.0 | 177 / 545 (32%) |
| Engineers | D | 20 | 68 / 120 | 7 | 0 | 0.0 | 0 / 7 |
| Rifle squad | A | 700 | 3085 / 7000 | 512 | 690 | — | 1343 / 79106 (2%) |
| Assault squad | A | 260 | 2010 / 2600 | 165 | 11 | — | 39 / 5461 (1%) |
| Light armor | A | 60 | 58 / 120 | 1 | 370 | — | 706 / 10773 (7%) |

Abilities: the defender's barrage 64 casts, 1111 kills, 1866 pinned; the attacker's 82 casts, 593 kills. Minefields: 20 built, 0 kills in *Hold the line* (85 in *Delay/demolish*).

What it adds to M10's reading:
- **The bridge blast is the defender's worst enemy in *Delay/demolish*:** it killed 249 defenders over 20 seeds (engineers lost 352 of 360). Decision 4.
- ***Delay/demolish* is won in 77 s or not at all.** Its wins are the seeds where every bridge gets wired and blown in the first minute.
- **Abilities don't change the win count yet:** reserves alone win 15, reserves + barrage 15 (with higher tiers), barrage alone 9.
- **Engineers are a rifle squad that never fights** (0 kills), and minefields kill nothing in *Hold the line*.
- **The MG team is the defense:** 25.6 kills per 100 cp against the rifle squad's 8.8 and the AT team's 4.0.
- The AT team does hit armor (58 of the 60 cars that died over 20 seeds), but loses 91 of 120 soldiers doing it.

### After: Decision 7 on M11.2's content (seeds 1–20)

The example is `--defense river-town.example.json`; respond adds `--respond river-town.example.respond.json` (the reserve to the West road village when the enemy masses on North crossing or West road, and the barrage on every gathering).

| Check | Run | Target | Result | |
|---|---|---|---|---|
| Doing nothing loses | `river-town.json`, no defense | lost 20 / 20 | lost 20 (force gone) | ✓ |
| The example wins | the example | won ≥ 14, Bronze or better | won 16 (Gold 1, Silver 7, Bronze 8) · lost 4 (West road 4) | ✓ |
| A clear path above it | the example + respond | more wins and higher tiers; Gold reached | won 20 (Platinum 1, Gold 5, Silver 7, Bronze 7) | ✓ |
| Every axis is defensible | each `river-town-axis-*.json`, example + respond | won ≥ 10 on each | north 12 · main 17 · forest 14 | ✓ |
| Losses have different causes | the example's and each axis's losses | ≥ 2 sectors | West road, Church hill (and force gone) | ✓ |
| *Delay/demolish* is winnable | bridges defense + `"blow": "wired"` | won ≥ 10; losses not mostly `bridges standing` | won 13 (Gold 13) · lost 7 (bridges standing 5, West road 1, Church hill 1) | ½ |
| No unit useless | the ledger, example + respond | kills/100 cp ≥ ½ the median | rifle 6.8 · AT 12.4 · MG 28.4 (median 12.4) | ✓ |
| No unit dominant | one unit at the example's cost | no better than the example | only MG won 5 · only rifles 4 · only AT 7 (example 16) | ✓ |
| No ability useless or dominant | with/without, the ledger | each kills; abilities help; abilities alone ≤ reserves alone | respond 20 vs without abilities 19; barrage alone 16 ≤ reserves alone 19; barrage 1,145 kills over 71 casts, air strike 522 over 69 | ✓ |
| Length | *Hold the line* | 600 s assault plus prep | every win holds 600 s; losses at 4:30–9:00 | ✓ |
| | *Delay/demolish* | median win ≥ 6 min into the assault | median win ≈ 100 s | ✗ |
| Performance | `cargo bench`; `test:determinism`'s WASM step (Node) on `river-crossing` (3,000 agents) | ≤ 5 ms native; ≤ 12 ms WASM | native `tick/contact/2898` 1.91 ms (M10: 1.94); WASM 2.70 ms mean, 11.9 ms on the tick a bridge is blown, 15.5 ms on tick 0 (the first flow fields) | ✓ |

The balance suite (`npm run test:balance`, 6 tests, about 2 minutes) asserts every ✓ row.

**The AT team, before and after** (the respond run's ledger, 20 seeds summed):

| | Squads | Lost | Kills (of them armor) | Kills/100 cp | Hits / shots | Cars lost / 120 |
|---|---|---|---|---|---|---|
| Baseline | 40 | 91 / 120 | 175 (58) | 4.0 | 177 / 545 | 58 |
| After Step 2 (rules + reach) | 40 | 89 / 120 | 635 (84) | 14.4 | 642 / 2,048 | 84 |
| Final (new map, the example) | 40 | 117 / 120 | 545 (96) | 12.4 | 552 / 1,648 | 96 |

**The trace (Decision 3.4).** Over seeds 1–5 of the M11.1 mission, 12 of 44 rockets at armor hit (27%), at 93–110 m, every shooter unsuppressed and standing still: the accuracy curve at that range (0.33–0.36), not a bug. Reach was the fix: accuracy falls linearly over the weapon's range, so a 150 m launcher hits at 100 m with 0.42 instead of 0.33.

**What changed, by step:**
- **Tools:** `Killed { by: Cause }` and `Explosion { from: Blast }` (`Blast::Ability` also names the caster's side: both sides use the barrage); `harness battle --ledger`, `--set`, `--defense`, the assault started by the harness; `harness sweep --vary --watch`; seeds run in parallel (20 full battles in about 9 s); the three forced-axis missions; a respond file's line ability (the air strike) cast from the staging point toward the sector.
- **AT teams:** preferred targets rank first; a soldier aimed at a non-preferred target switches to a preferred one when his shot comes due (`Combat::distracted`), and a seated one moves to the wall facing it; when a squad's candidates mix kinds, every member of the preferred ones is tried before the others. AT launcher range 110 → 150, AT team sight 130 → 150, autocannon range 140 → 120.
- **The bridge blast** is the bridge's rectangle grown by the margin, and the wiring spot is one free cell beyond it (`Map::clear_of_blast`). Over 20 seeds of *Delay/demolish* the blast killed 249 defenders before, 0 after.
- **Roads** are Tiled polylines (`roads` layer, `MapDef.roads`), painted onto the terrain by the importer and stroked smooth by the client (battlefield, minimap, mission cards).
- **River town:** every road redrawn with bends and split at its bridges; Church lane (Farm lane → West road → the Main road → Church hill); the West road village (Smithy, Post office, Cottage, Schoolhouse); an orchard and a hedgerow in West road; a house behind the line at each bridge's west end (Toll house, Boathouse, Sluice house).
- **Numbers:** rifle squad 100 → 85 cp (it was below half the median kills per point); `wire.work` 360 → 600 (*Delay/demolish* was won in 60 s on every seed once the autocannon stopped pinning the engineers from the east bank); *Hold the line*'s tiers 1,600 / 2,100 / 2,800 / 3,400 → 1,740 / 1,850 / 2,450 / 2,750.
- **The example defense** and its respond file; `river-town.defense.json` gained a rifle squad in the Bakery (the cheaper rifles left 150 unspent). Tests that pinned the rifle's price (sim, River town prep, e2e) and the old wiring work now use the new numbers.

**Differences from the plan:**
- **No `weapon.others`.** With preferred candidates strictly first, one factor on all the others changes nothing about their order: there's only one other kind. It comes back when a weapon weighs two kinds differently.
- **The new search applies only when a squad's candidates mix kinds.** Searching every member costs line-of-fire checks; a rifle or MG squad never has armor among its candidates (it can't hurt it), so infantry fire is unchanged, rng draw for rng draw.
- **The balance suite is in the harness** (`crates/harness/src/balance.rs`), not `crates/sim/tests/river_balance.rs`: it needs the battle loop and the respond defense, which live there. `npm run test:balance` runs `cargo test --release -p harness -- --ignored`.
- **The tiers' Gold** is just above the respond run's median, not on it: wins cluster at 1,795 (the line held, nothing retaken), the median of both runs, so Gold on the median would be the example's plateau.
- **Waves are unchanged** (Decision 10): with the units and the map settled, the example wins 16 and the respond run 20, so there was no wave to fix.
- **The plan said cells for `demolition.margin`;** it's meters (2 m). The spot is one free cell past the cells it touches.

**Open, for M12:**
- ***Delay/demolish* is a race, not a delay.** Wiring is won if it's done before the first push reaches the bridge, and lost if not: 540 engineer-seconds wins 19 at 90 s, 720 wins 3. No `wire.work` gives a median win after 6 minutes, and the score rewards blowing early (`secondsLeft` 5 per second). A delay needs a rule: the bridges can't be blown before a time, or the score stops paying for early blows. 5 of its 7 losses are still `bridges standing`.
- **Pushes come every 150–290 s (median 197), not 90–150.** Every push waits out `staging.max` (120 s): 80% of its squads never reach the staging zone. `staging.max` 90 made the example lose more and the respond run gain nothing; a shorter wait needs the squads to gather faster, a doctrine change. Every push is reported at least 30 s before it launches.
- **Not done here:** the manual play-through (does the AT team in the house burn the cars, do the roads read, is a push visible 20 s ahead, does the drone earn its cost, is Diamond reachable by hand) and the WASM step time in the browser at 4x. `npm run test:determinism` reports the WASM step time in Node.
- **MG teams carry the defense** (28 kills per 100 cp, twice the AT team's), but a defense of MG teams alone loses 15 of 20 (they can't hurt armor), so they aren't dominant by Decision 7's measure.
- **The minefield** kills 401 over 20 seeds at the Town bridge exit and none at the ford: it's as good as where it lies.

---

## What the AT problem is (measured)

Before writing this plan, a throwaway scenario (since deleted) put an AT team against armored cars, first on a test strip and then in the real mission.

**On a test strip,** two armored cars drove 15 m past a 10 × 10 m house (10 seeds each):

| AT team | Cars | Cars killed | AT soldiers lost | Notes |
|---|---|---|---|---|
| garrisoned | `Assault` past the house | 20 / 20 | 0 / 30 | the ambush works |
| garrisoned | `Assault`, with a rifle squad | 20 / 20 | 3 / 30 | the soldiers spend a third of the time aimed at riflemen |
| garrisoned | `MoveTo` (stops on contact) | 5 / 20 | 5 / 30 | the cars stop about 140 m out, beyond the AT launcher's reach |
| in the open | `Assault` | 17 / 20 | 14 / 30 | |
| in the open | `Assault`, with a rifle squad | 9 / 20 | 29 / 30 | pinned and shot down |

**In the real mission** (`river-town.json` with `river-town.defense.json`, seeds 1–5): two AT teams hold the west end of the Town bridge.
- The cars come no closer than 90–105 m, and in two seeds no closer than 143 m.
- The AT teams fire 2–3× more rockets at infantry than at cars (21–26 against 8–13).
- They hit a car with 2 of 33 rockets.
- Both teams are dead by the end in 3 of 5 seeds.
- While a car is within 110 m and seen, it's the AT team's first candidate and in a clear line of fire 95–100% of the time. Yet the soldiers are aimed at infantry for 40–60% of that time.

**Two quick changes didn't fix it:**
- **More reach** (AT range 150 m and sight 160 m, autocannon range 120 m): 6 hits from 40 rockets.
- **A strict preference** (×10 instead of ×2) plus a re-check when each shot comes due: still mostly infantry.

That second result shows how the target choice works:
- A soldier keeps his target through the 6 s reload.
- When he does search, `search` tries the squad's candidates in turn and picks a random member of each. If the car it picks is out of reach, the search falls through to the infantry candidate.

**The diagnosis** (Decision 3 fixes each):
1. **Outranged.** The armored car sees 150 m and shoots 140 m. The AT team sees 130 m and shoots 110 m. Armor that stops on contact fights from where the AT team can't answer.
2. **Busy with infantry.** The 2× preference is too weak, a target is kept through the reload, and the search falls through to infantry.
3. **A hit rate far below the table.** At 90–105 m the AT launcher's base chance is about 0.36–0.33, but it hit 6%. Suppression, shooting while moving (a soldier walking to his post) and picking the farther car are the suspects. Step 2 finds out which.
4. **Fragile.** Three soldiers, pinned by MG and autocannon fire in the open.

The garrison seats make problem 2 worse. A seated soldier moves to the wall facing the enemy only while he's idle (`refill_walls`), and a soldier aimed at a rifleman isn't idle. So he never moves to the wall facing the road.

---

## Decisions

1. **One stage, four loops, in this order:**
   1. tools
   2. rule fixes (AT, the bridge blast)
   3. the map
   4. numbers

   The example defense comes last, because it's tuned against the final numbers. Each loop ends with `npm run check` green and can be committed on its own. **Tuning values go in `content/`** (working agreement). The two rule fixes are the only sim changes besides the tools, and each comes with a scenario test.

2. **Tools first: the harness must say *why*, not just who won.**
   - **The ledger** (`harness battle --ledger`). After the summary, it prints one row per unit type and side over all seeds:

     ```
     unit           side  squads  soldiers  lost  broke  kills  kills/100cp  shots   hits
     AT team        D        2        6       5      1      3        1.4        44   4 (9%)
     Light armor    A        3        6       4      0     31          —      1200  …
     ```

     It also prints one row per ability (casts, kills, soldiers suppressed past *pinned*) and one per structure (built, mine kills).
     - Kills need a killer. **`Killed` gains `by: Cause`**, an enum: `Weapon { weapon: u16 }` | `Blast { from: Blast }`, with `Blast = Ability { ability: u16 } | Mine | Demolition`.
     - Today `HitSource::Explosion` doesn't say where the explosion came from. `Explosion` events gain the same `from`, set by whoever pushes them: `abilities`, `combat::mines` and `demolition`.
     - The client ignores `by`. It's in the generated types, and nothing reads it yet.
   - **Content overrides:** `--set <path>=<value>` (repeatable), for example `--set weapons.at_launcher.range=150` or `--set units.at_team.squadSize=4`. The harness loads the content JSON as values, sets the path (an array entry is found by its `id`), then deserializes and validates as usual. A wrong path is an error that names it. No Rust code knows any field.
   - **`harness sweep`:** `battle`'s arguments plus one `--vary <path>=<v1>,<v2>,…`. It runs the battle once per value and prints one summary row per value (wins by tier, losses by reason, median end time, and the ledger's line for a unit you name with `--watch`). The tuning loop is one command per question.
   - **`--defense <file>`** plays a `Defense` (the format of `*.example.json` and of the `Defense` event), placed through the setup exactly as the client's **Load example defense** places it. The example the player loads is the one the sweeps measure.
   - **The harness starts the assault itself** when a prep mission's log has no `startAssault` (with `--defense`, or with no defense at all), after the same 30 s of prep the logs use. Today that run stops with "the assault never started", so "doing nothing loses" can't be measured.
   - **One forced-axis mission per entry road:** `content/debug/river-town-axis-{north,main,forest}.json`. Each is `river-town.json` with every wave group arriving at one entry. It's data only. "Every sector can be the main axis" becomes three sweeps rather than a hope that *Steamroller* picks each one some day.

3. **AT teams fight armor.** Each of the four causes above gets a fix:
   1. **Preferred targets come first, not just nearer.**
      - `targets::rank` puts every candidate of a preferred kind ahead of every other candidate, ordered by distance as before.
      - The factor for the other kind stays and moves to content as `weapon.others` (today a hard-coded `2.0`). It orders the non-preferred candidates against each other's distance, and lets a future weapon weigh them differently.
   2. **A soldier switches to a preferred target when one appears.**
      - When his shot comes due and his target isn't of his weapon's preferred kind, while his squad has a preferred candidate, he searches again.
      - `search` tries the preferred candidates first, and each of their members in turn (not one random member), before falling through to the others.
      - Re-aiming costs the weapon's `aim` time. The reload already running isn't reset.
      - `refill_walls` counts a soldier as idle when he isn't aimed at his squad's first candidate, so a garrison turns to face the armor.
      - Both rules are generic. In the shipped content only the AT launcher prefers armor, so only AT teams change.
   3. **Reach:** the AT launcher's range ≥ the autocannon's, and the AT team's sight ≥ the armored car's. An AT team in position fires first. Starting values for the sweep: AT range 150 m and sight 150 m, autocannon 120 m. Accuracy keeps its shape (`near` > `far`), so long shots are possible but not sure.
   4. **The hit rate:** Step 2 traces it, and the cause gets fixed, not hidden by raising `accuracy`. If it's shooting on the move, the fix is that a soldier doesn't fire until he's at his post. If it's suppression, the numbers in `combat.json` change.
   5. **Fragility** is a number: `squadSize` 3 → 4 and its cost, if the ledger shows AT teams dying before they've fired twice.

   **Not done:** an AT team that holds fire until armor shows. It would make the ambush sharper, but it's a new stance. It's the fallback if the ledger still shows AT teams spending their lives on infantry after 1–5.

   **Scenario tests** (`tests/matchups.rs`, over 40 seeds; the numbers state the intent):
   - Garrisoned in a house, an AT team kills two armored cars driving past with a rifle squad in ≥ 90% of seeds.
   - Behind sandbags, it beats one armored car that stops at the edge of its sight in ≥ 60%.
   - An armored car alone against a rifle squad in the open wins in ≥ 80% (armor stays worth its cost).
   - A soldier aimed at a rifleman switches to a car that comes into his line within one reload.

4. **The bridge blast spares the engineers who wired it.** M10 left this open: the blast is a circle around the bridge's rectangle, so on a long bridge it reaches the cells past each end.
   - The blast becomes the bridge's rectangle grown by `demolition.margin` cells. A circle doesn't fit a bridge.
   - A wiring squad's spot at the bridge's end moves to `margin + 1` cells off the end.
   - Anyone on the bridge or right at its end is still caught. That's the risk the player takes by blowing it late.

   **Also from M10:** in *Delay/demolish*, engineers were pinned from the east bank and never wired (10 of 14 losses). The map pass gives each bridge's west end cover: a low wall, a house or a sandbag-sized `rubble` patch. That's Decision 6.

5. **Roads are polylines in Tiled, drawn at any angle.**
   - A new optional object layer, **`roads`**, holds polylines of class `road`, each with a `width` property in meters (River town: 6 m for the main road, 4 m for lanes).
   - Tiled polylines are straight segments, so a bend is more points. That keeps one shape for the sim and the renderer, with no curve maths to agree on.
   - **The importer paints road cells:** every cell whose center lies within `width / 2` of the polyline becomes `road`, painted over open, forest and hill. Water and fords stay as they are: a road meets a river at a bridge, which is a destructible on top.
   - **Errors:** a polyline with fewer than two points, a non-positive `width`, a point outside the map, or an object that isn't a polyline. Each is reported like the other layers' errors.
   - **`MapDef` gains `roads: [{ name, width, points: [{x, y}] }]`** (meters, `#[serde(default)]`), validated by `sim::map::validate` (points inside, width > 0). The sim never reads roads. The terrain grid is its truth. Roads are there so the client can draw them.
   - **The client draws them smooth:**
     - `TerrainLayer` strokes each road (round joins and caps, the road color) over the terrain texture.
     - `terrainPixels` draws road cells *that a polyline covers* as open ground, so the staircase underneath doesn't show at the edges.
     - `MapPicture` (minimap and mission thumbnail) strokes the same polylines.
     - The style is a placeholder: M11.3 owns the look.
   - Road tiles still work, so small debug maps keep their painted roads. River town's roads all move to the `roads` layer.
   - `maps-src/README.md` documents the layer.

6. **River town changes only where play asks for it.** These stay put:
   - the river's course
   - the three bridges and the ford
   - the three entries
   - the sector names and their rough layout

   Tests, command logs, the menu copy and the approach arrows all depend on them. The pass changes the following:
   - **Roads:**
     - The Main road bends through Old town instead of running ruler-straight.
     - Farm lane curves from the Main road up to the North bridge.
     - The Mill road runs diagonally to the Mill bridge.
     - The church spur winds up the hill.
     - On the east bank, the North road and the Forest track bend toward their bridges.
     - Bridge ends stay straight, because a bridge is a rectangle.
   - **West road gets a village at the Crossroads:**
     - three or four garrisonable buildings round a crossing of the Main road and a new north–south lane from Farm lane down to Church hill
     - an orchard (forest) north-west of it and a hedgerow (a one-cell forest line) across the open field
   - **Why those:**
     - The lane gives the defender a lateral road for reserves, and gives an attacker who took North crossing a road into the rear. That makes the north a real axis to a kept sector.
     - The orchard and hedgerow break the 150 m sight lines that make the field a shooting gallery.
     - The village is the last-ditch strongpoint in a sector the player must keep.
   - **The Crossroads rally point** moves if a building or the road takes its cell. It has to stay on open ground.
   - **Cover at the bridges' west ends** (Decision 4).
   - **The North crossing → West road route is the first target.** It's the baseline's most common loss: West road falls about 2:40 after North crossing, with most of the defense still standing elsewhere. The lane, the village and the hedgerow are aimed at it.
   - **The rest, by evidence:** the forced-axis sweeps (Decision 2) show which sectors can't be held, or can't be lost, and those get changed. Candidates:
     - East fields is open from the river to the camp, so North crossing may be too easy to hold.
     - South woods hides the whole Mill axis, so it may be too hard.
   - **Staging points** stay one per east sector. Each is checked against the telegraph rule (Decision 8).

7. **Measurable targets for "done".** Each line is checked by a sweep over seeds 1–20 to the mission's end, and the results go into this plan's status table.

   | Check | Run | Target |
   |---|---|---|
   | Doing nothing loses | `river-town.json`, no defense | lost 20 / 20 |
   | The example wins | `--defense river-town.example.json` | won ≥ 14 / 20, Bronze or better |
   | A clear path above it | the example + `--respond` (reserves + barrage) | more wins and higher tiers than the example alone; Gold reached |
   | Every axis is defensible | each `river-town-axis-*.json` with the example + `--respond` | won ≥ 10 / 20 on each |
   | Losses have different causes | the example's losses, and each axis's | `What broke` names ≥ 2 different sectors across the axes |
   | *Delay/demolish* is winnable | the bridges defense + `"blow": "wired"` | won ≥ 10 / 20; losses not mostly `bridges standing` |
   | No unit useless | the ledger, example + respond | every defender unit has kills/100 cp ≥ ½ the median, or (engineers) wires every bridge it's sent to |
   | No unit dominant | `sweep` replacing one unit's squads with another's at the same cost | no single-unit defense beats the example's win rate |
   | No ability useless or dominant | `--without-abilities defender` against the full respond run, plus the ledger | barrage and air strike each have kills; abilities raise the win rate, and a defense of abilities alone (no reserve moves) doesn't win more than one with reserves alone |
   | Length | *Hold the line* | 600 s assault plus prep: 12–16 min. *Delay/demolish*: median win ≥ 6 min into the assault |
   | Performance | `cargo bench`; the debug panel's `stepMs` in the browser at 4x on `river-battle` (3,000 agents) | ≤ 5 ms native; ≤ 12 ms WASM at the busiest second |

   - The recon drone has no kills by design, and the scripted defenses don't use it. It's judged in the manual play-through: does revealing a staging point change where you put your barrage? If not, its cost or radius changes.
   - The slow checks are one ignored test file (`crates/sim/tests/river_balance.rs`, `#[ignore]`), run by `npm run test:balance` (`cargo test --release -- --ignored`). It's not part of `npm run check`, because it takes minutes. `cargo test` keeps the fast scenario tests.

8. ***Steamroller* is tuned for legibility first, then strength.** The rules it's tuned against:
   - A push is reported (`Massing`) at least **20 s** before it launches, so a player at 1x can move a reserve or call a barrage. That's a `staging.min` question.
   - Pushes come every **90–150 s**, so the player isn't left waiting, and also has time to see each one coming.
   - The pre-bombardment lands on the push's target before the push, never on empty ground (`bombard.min`).
   - **Armor goes with infantry.** Today the armored cars come no closer than 90–145 m to the AT teams at the Town bridge. They fight from where only they can reach. After Decision 3 that's a fight they should lose to an AT team in position. If they then just die at range, the doctrine keeps them at the push's pace rather than ahead of it. That's a parameter if one exists, otherwise noted for M12.

9. **Score tiers come from the sweeps, not from guesses.**
   - **Bronze** is any win.
   - **Silver** is the example defense's median win.
   - **Gold** is the respond defense's median win.
   - **Platinum** is the best win any reference run reaches.
   - **Diamond** is above every scripted run. A human has to earn it, and the manual play-through checks it's reachable.
   - The `per` weights change only if a term swamps the others. M10 found `secondsLeft` dominating *Delay/demolish*.

10. **Waves are tuned per entry, last.** Wave sizes, mix and `interval` change only after the units and the map are settled. They're the coarsest knob, and turning them first would hide what's wrong with a unit. The first wave keeps its shape (most of the force, all three roads, armor on the Main road), because M11.1's Intel panel and approach arrows describe it.

---

## Step 1: Tools (`crates/harness`, `sim::output`, `sim::core::events`)

- `Killed { by: Cause }`, `Explosion { from: Blast }` (Decision 2), set by `combat`, `abilities`, `combat::mines` and `demolition`. Regenerate the TS types (`npm run build:wasm`). The client compiles unchanged.
- `harness battle`: `--ledger`, `--set`, `--defense`. `harness sweep` with `--vary` and `--watch`.
- `content/debug/river-town-axis-{north,main,forest}.json`.

Tests:
- `Killed` carries the weapon for a shot and the ability for a strike.
- `--set` on a nested path and on an array entry by `id`; a wrong path names itself.
- `--defense` places the same squads as the client would (compare the `Defense` event).
- The ledger's totals match the summary's soldier counts.

Then run the **baseline:** every row of Decision 7 on today's content, into this plan's status. That's the "before" for every change after.

## Step 2: AT teams and the bridge blast (`sim::combat`, `sim::behavior::stances`, `sim::demolition`)

- Trace the hit rate first: a scenario test with the mission's AT position records each rocket's distance, the shooter's suppression and whether he was moving. Fix what it shows (Decision 3.4).
- Decision 3.1–3.2: `rank` with preferred candidates first, `weapon.others` in `weapons.json`, the retarget rule, a `search` that tries preferred members first, and `refill_walls` facing the first candidate.
- Decision 3.3: reach and sight, in content.
- Decision 4: the blast as a grown rectangle, and the wiring spot `margin + 1` off the end.

Tests: Decision 3's scenario tests. The M10 demolition tests still pass, plus one where the wiring engineers survive the blast and a squad on the bridge doesn't.

Then sweep: the AT team's ledger line before and after, on the example's AT positions and on the forced Main axis.

## Step 3: Roads as polylines (`harness import-map`, `sim::map`, `client/src/render`, `client/src/app/mapPicture.ts`)

- Decision 5: the `roads` layer, the raster, `MapDef.roads` and its validation, `TerrainLayer`'s stroke, `terrainPixels`' road-under-polyline as open, and `MapPicture`'s stroke.
- `maps-src/README.md`: the layer, the `width` property, and "bends are points".

Tests:
- Importer: a diagonal polyline paints the cells within `width / 2` and no others; a road over water leaves the water; each error.
- `validate`: a point outside the map, a zero width.
- `terrainPixels`: a covered road cell is drawn as open, and an uncovered painted road cell stays road.

## Step 4: River town (`maps-src/river-town.tmj`)

- Move every road to the `roads` layer with bends (Decision 6). Re-import (`npm run import:maps`) and check that nothing else moved: the importer's report and a diff of `content/maps/river-town.json` outside `terrain` and `roads`.
- Build the West road village, the lane, the orchard and the hedgerow. Add cover at the bridges' west ends.
- Run the forced-axis sweeps, then change what they point at. Repeat until each axis meets Decision 7.
- Fix the tests and logs that the map broke: coordinates in `crates/sim/tests/river_*.rs`, the command logs in `content/missions/` and `content/debug/`, the approach-arrow test in the client, and `scripts/determinism.mjs`'s logs. Each fix is a coordinate, never a looser assertion.

## Step 5: Numbers (`content/*.json`, `content/missions/*.json`)

- **Order:** units and weapons → structures → abilities → *Steamroller* (Decision 8) → waves (Decision 10). Each change is a `sweep` with its before and after noted in the status.
- Watch for these from the code and M10:
  - **Mines:** 8 charges, 20% chance, 80 cp. Are they worth it next to 4 sandbags?
  - **The roadblock** is impassable to vehicles. Does a single roadblock on the Town bridge make the Main road's armor irrelevant?
  - **The air strike** (5 cp, 250 damage over 100 m) against the barrage (3 cp).
  - **The engineers' 6 soldiers** at 90 cp, as a cheap rifle squad.
  - **MG suppression** (0.2 per shot at 4 shots/s) against cover 0.9 in buildings.
- **Score tiers** (Decision 9), once the defenses' numbers have settled.

## Step 6: The example defense (`content/missions/river-town.example.json`)

- Written by hand in the client's prep, then exported from the `Defense` event into the file.
- **What it should teach** (design-research §A.3, "one verb per mission"):
  - a line at each crossing
  - MGs on the bridges
  - AT teams where the armor comes
  - a reserve behind Old town
- It should be readable at a glance. It's the player's first look at a working defense, not the strongest one.
- Must meet Decision 7's "example wins" and leave room above it.
- `river-town.defense.json` (the command log) stays for the determinism run and the integration tests that use it. The harness runs and `CLAUDE.md` switch to `--defense river-town.example.json`.
- The client shows **Load example defense** for River town, with no code change: the file is picked up by `start.ts`'s glob.

## Step 7: Play-through, perf, docs

- **Performance:** `cargo bench`, then `river-battle` in the browser at 4x with the debug panel, on web and Electron. If it's over budget, profile before changing anything. The ledger runs make the hot paths visible (target choice is now a bit more work per search).
- **Manual play-through** of both missions at 1x and 2x, through the menus:
  - Does an AT team in a house now kill the armor that drives past?
  - Does the West road village get used?
  - Do the roads read as roads?
  - Is a push visible 20 s before it lands?
  - Does the recon drone earn its cost?
  - Is Diamond reachable by a human?
- **Docs:**
  - the implementation plan: M11.2 links this plan
  - `content/README.md`: `weapon.others`, and the example defense file
  - `maps-src/README.md`: roads, and River town's description
  - `CLAUDE.md`: `--ledger`, `--set`, `sweep`, `--defense`, `npm run test:balance`
  - architecture §4.9: the roads layer
  - §7: the balance suite

---

## Order of work

1. Step 1, then the baseline table. **Nothing is tuned before the baseline is written down.**
2. Step 2. Check the AT ledger line in the mission. This is the playtest's first complaint, so it's fixed before anything else moves.
3. Steps 3–4: roads, then the map, with the forced-axis sweeps.
4. Step 5: numbers, in Decision 7's order.
5. Step 6: the example defense.
6. Step 7: perf, the play-through, then `npm run check` and `npm run test:balance`.
7. Fill in this plan's status: the before and after tables, differences from the plan, open questions for M12.

## Risks

| Risk | Mitigation |
|---|---|
| Changing the map breaks many tests and command logs at once | The river, bridges, entries and sector names stay put (Decision 6). Coordinates are fixed in one step (Step 4), and assertions are never loosened |
| Tuning against three scripted defenses overfits to them | Forced axes, a no-defense run and a single-unit swap make five different defenses. The manual play-through is the last word |
| A sweep of 20 seeds × 10 minutes is slow | Release harness runs about 9 s per seed. `sweep` runs seeds in parallel threads (each `Sim` is independent; determinism is per seed) |
| The retarget rule makes AT teams too strong against armor | The "armored car beats a rifle squad" test, plus the ledger's armor line. Armor's job is to kill infantry, not to survive AT in position |
| Road polylines and the cell raster disagree visibly | The raster is defined from the polyline (cells within `width / 2`), and covered cells are drawn as open under the stroke. M11.3 restyles both from the same data |
| `Killed`'s new field churns the client | It's an added field in generated types, and nothing reads it. `npm run check` catches any mismatch |
| The 12 ms WASM budget is missed after the target-choice change | `rank` still keeps three candidates. Searching all members of preferred candidates first costs O(members) only for weapons that prefer armor, and there are few such soldiers |

---

## Files created or changed (representative)

**Content:**
- `content/{units,weapons,combat,structures,abilities,doctrines}.json`
- `content/missions/river-town{,-bridges}.json`
- `content/missions/river-town.example.json` (new)
- `content/missions/*.json` (logs, coordinates)
- `content/debug/river-town-axis-{north,main,forest}.json` (new)
- `content/README.md`

**Map:** `maps-src/river-town.tmj`, `maps-src/README.md`, `content/maps/river-town.json`.

**Sim:**
- `crates/sim/src/combat/{targets,fire}.rs`
- `crates/sim/src/behavior/stances.rs`
- `crates/sim/src/demolition.rs`
- `crates/sim/src/map/{def,validate}.rs`
- `crates/sim/src/output/events.rs`
- `crates/sim/src/core/events.rs`
- `crates/sim/src/content/defs.rs` (`others`)
- `crates/sim/src/tests/matchups.rs`
- `crates/sim/tests/river_*.rs`
- `crates/sim/tests/river_balance.rs` (new)

**Harness:**
- `crates/harness/src/{main,battle}.rs`
- `crates/harness/src/{ledger,overrides,sweep}.rs` (new)
- `crates/harness/src/import_map/{convert,raster}.rs`
- `crates/harness/src/import_map/convert/roads.rs` (new)

**Client:**
- `client/src/render/{TerrainLayer,terrainPixels}.ts`
- `client/src/app/mapPicture.ts`
- generated types
- tests next to each

**Scripts and docs:** `package.json` (`test:balance`), `scripts/determinism.mjs` (logs), `docs/architecture.md`, `docs/implementation-plan.md`, `CLAUDE.md`.

## Verification

1. `cargo test`: the AT scenarios, the blast test, the importer's road tests, `validate`, and every River town integration test on the new map.
2. `npm run test:balance`: every row of Decision 7 meets its target.
3. `npm test`, `npm run test:e2e` (web and Electron) and `npm run test:determinism` are green.
4. `npm run check:maps`: `content/maps/river-town.json` matches `maps-src`.
5. `npm run dev`, River town:
   1. **Load example defense**, then start the assault. It holds on most tries.
   2. Put an AT team in the house by the Main road. The armored cars that drive past burn.
   3. The roads curve, the West road village stands at the Crossroads, and the minimap shows both.
6. `cargo bench` ≤ 5 ms native, and `stepMs` ≤ 12 ms in the browser at 4x on `river-battle`.
7. `npm run check` passes.
