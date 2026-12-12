# M21: Loiter and sensing

## Context

The fourth of the air milestones ([air-and-anti-air.md](air-and-anti-air.md)). Since M18 aircraft are sim entities that AA can shoot down; M19 added the air search radar and the SAM battery, M20 the four strikes. M21 adds four abilities that **watch** rather than strike once: the **AWACS** (a wide reveal from a high circle), the **Armor radar sweep** (every vehicle in a wide zone, no infantry), the **Loitering munition** (circles until a vehicle comes, then dives on it) and **Fighter cover** (two fighters that shoot enemy aircraft over an area).

M21 in the [implementation plan](../implementation-plan.md#m21-loiter-and-sensing).

## Decisions

### 1. Nothing shipped changes (River town stays as it is)
- The four abilities are cast only in the air debug missions (`debug/river-air.json`, `debug/river-town-air.json`), by the defender. No shipped mission lists them, and the commander doesn't cast them (M23).
- The recon drone flies and reveals exactly as before. The abilities are appended to `abilities.json`, so command logs that name abilities by index are unchanged.
- A strike that doesn't loiter is timed as before; an aircraft that isn't armed fires nothing and draws nothing from the rng.

### 2. Content shape
**Steps** (`abilities.json`):
- `reveal` gets `only: "vehicles"` (optional): the side sees the enemy vehicles in the zone, not the ground between them.
- `patrol { seconds }` (new): the carriers circle over the target for `seconds`, each firing its own weapon at the enemy aircraft over the target's area. Needs an area target and a carrier whose aircraft has a weapon.
- `loiter { seconds }` (new): the carrier circles over the target until it finds an enemy vehicle in the zone, then dives on it. The steps after it count from the dive's end; if it finds none in `seconds` it flies home and they don't happen. At most one per ability, not in a repeat; needs an area target and a carrier.
- `impact` gets `place: "dive"`: on the vehicle the loiter dove on, where it is when the impact lands (where it was seen, if it's gone). Needs a loiter before it.
- A reveal's radius and an area's may now be up to 600 m (they were 200).

**An aircraft** (`air.json`) gets an optional `weapon`: a weapon id (`weapons.json`) that targets the air. Its `air` block is used against aircraft as AA's is (range as slant range over the altitude between them, ceiling, tracking × accuracy), its `interval` between shots.

**New aircraft:**
| id | Speed | Altitude | Health | Crash | Weapon |
|---|---|---|---|---|---|
| `awacs` (a transport with a rotodome) | 110 m/s | 2,800 m | 400 | large | – |
| `fighter` (after an F-16) | 220 m/s | 1,800 m | 250 | medium | `aam` |
| `loitering_munition` (a small X-wing) | 45 m/s | 300 m | 30 | none | – |

- The AWACS flies above the AA team (2,500 m), the AA gun and the Flak tank: only the SAM carrier (4,000 m, within about 1 km of under it) and the SAM battery (cued) reach it.
- The fighter flies above the Flak tank's ceiling; the AA team reaches it, poorly (tracking 100 against 220 m/s).
- The munition flies low enough for the MG, the HMG, the autocannon and the tank gun to try, and the Flak tank tracks it fully.

**New weapon** `aam` (air-to-air missile): ground fields zero (as the AA team's), air range 2,500 m, ceiling 6,000 m, tracking 260, accuracy 0.8 near to 0.4 far, damage 200, a shot every 5 s.

**New abilities**, all cast by the defender in the debug missions:
| Ability | From | Carrier | Target | Steps | Look | Reload |
|---|---|---|---|---|---|---|
| AWACS | air control post, air entry | `awacs` | area 350 m | reveal 350 m for 75 s | `awacs` | 180 s |
| Armor radar sweep | air control post, overhead | – | area 500 m | reveal 500 m, vehicles only, 8 s | `sweep` | 45 s |
| Loitering munition | drone station | `loitering_munition` | area 80 m | 3 s, loiter 30 s, impact at `dive` (radius 3 m, 1,300 damage) | `loiter` | 60 s |
| Fighter cover | air control post, air entry | 2 × `fighter` | area 300 m | patrol 60 s | `fighters` | 120 s |

The munition's 1,300 damage kills a tank (1,200 hp; blasts ignore armor) and anyone within 3 m of it.

### 3. Stations: one circle for every watcher (`air/flight.rs`)
- The first reveal, patrol or loiter beat of an ability with a carrier is its **station**: the carrier flies the drone's circle (`Flight::Orbit`) round the target, there at the beat, round it for the beat's seconds, then home. The AWACS flies from its air entry; the munition from its drone station.
- A lap takes 9 s (as the drone's) or, for a wider or faster circle, its length at the aircraft's speed if that's longer: the drone's lap doesn't change.
- A patrol's beat and a loiter's beat do nothing themselves; a reveal's is an effect carried by its aircraft (M18): the AWACS's reveal ends when it's shot down.

### 4. Armor radar sweep (`vision.rs`)
- `EffectKind::Sweep { at, radius }` (snapshot code 2), from overhead: nothing to shoot down.
- At each vision swap, for each enemy vehicle (a body over 1 m, as `largest`) whose middle is in the zone, every sight cell within its body's radius + 4 m of it is set in the side's fog. The 4 m (a sight cell) covers a vehicle's drive between swaps; a soldier right beside a vehicle may show with it.
- What the side sees through it, it may fire on, as through the drone's reveal.

### 5. Loitering munition (`abilities/loiter.rs`)
- A strike gets `dive: Dive`: `Pending`, or `On { agent, at, began, lands }`.
- While its next beat is the loiter (from the loiter beat's tick): each tick its **seeker** looks for the enemy vehicle nearest its carrier (by last tick's air) whose middle is in the zone, seen by its side or not (its own camera; the first in agent order on a tie). Found: the dive starts, landing after the way from the carrier to the vehicle at twice the aircraft's speed (at least a tick); the strike goes on to the next beat.
- The beats after the loiter count from `lands` (`Strike::beat_at`, none while it's pending). Not found by the loiter's end: the strike is over and the carrier flies home (its circle ends then). A lost carrier ends the strike too.
- `air::fly` turns the carrier of a strike that has dived into `Flight::Dive { from, to, began, lands }`: from where it was toward the vehicle (`to` follows it each tick), straight, spent at `lands` with no crash (as the cruise missile). Shot down in the dive, its impact doesn't come.
- The snapshot's strike record ends at its impact once it has dived (at the loiter's end before), and `incoming` lists the dive's impact only once it's known.

### 6. Fighter cover (`air/patrol.rs`)
- An aircraft gets `duty: Duty`: `Carry` (what its strike's beats do), or `Patrol { center, radius, from, until, next_shot }` for an armed carrier of a strike with a patrol.
- In `air::fly`, after the moves: each patrolling aircraft not falling, from `from` to `until`, once `next_shot` has come, fires at the nearest enemy aircraft (by slant range) that isn't falling, whose middle is over the zone (within `radius` of `center` on the ground), within its weapon's reach (slant range over the altitude between them; no higher than its ceiling). No tracking needed: fighters have their own radar.
- The hit chance is AA's: accuracy at that share of the range × min(1, tracking ÷ the target's speed); one draw from `World.rng` per shot. Each shot is an `AirHit` (applied by `air::apply_hits` after AA's, so a fighter's kill shows as `AircraftDowned` with the `aam` weapon) and an `AirShot` from the fighter. Then `next_shot` = now + the weapon's interval.
- Fighters fight fighters too.

### 7. The state hash and the snapshot
- The hash: the new step kinds, `only` on reveals, `place: dive`, each aircraft kind's weapon, a strike's dive, an aircraft's duty, the dive flight and the orbit's lap.
- The snapshot is v17 only if a layout changes; the effect record already has a kind code (2: sweep), so no layout changes are planned.

### 8. Client
- **Looks:** the AWACS (straight wings, a long body, a rotodome disc on top), the fighter (cropped delta, one tail, a slim body), the loitering munition (a small X-wing body); their crash wrecks from the existing broken shapes. AA fire from a fighter is the missile's white trail from it.
- **The sweep** drawn as a dashed ring with a radar wedge sweeping round it while it lasts, distinct from a reveal's thin circle.
- **Targeting:** an orbiting carrier from an air entry previews its way in straight onto its circle (not a bomb run).
- **Icons** for the four, the radio's nouns (*Enemy AWACS over …*, *Enemy radar sweep over …*, *Enemy loitering munition over …*, *Enemy fighters over …*), the debrief's nouns, and sound cues (reusing the jet, the drone and the shell).
- `ui/kit/Icon.tsx`, `app/strikeText.ts`, `app/debriefText.ts`, `bridge/abilitySections.ts`, `render/aircraft.ts`, `render/unitArt.ts`, `render/FlightLayer.ts`, `render/StrikeLayer.ts`, `render/crashArt.ts`, `tools/TargetAbilityTool.ts`, `content/sounds.json`.

### 9. Harness
`--ledger`'s aircraft rows add the air shots, hits and aircraft shot down by each armed aircraft kind (the fighter).

## Order of work
1. Content: the steps, `place: dive`, `only` on reveals, the aircraft's weapon; loaders, compile, the hash, the catalog.
2. Stations in `Flight::launch`, the derived lap.
3. The sweep in `vision`.
4. The loiter: `Dive`, `Strike::beat_at`, the seeker, the runner, `Flight::Dive`.
5. The patrol: `Duty`, the fighters' fire.
6. The aircraft, the weapon, the abilities, the debug missions; `harness battle --ledger`.
7. Client.
8. Docs.

## Tests
- Content load tests: patrol needs an armed carrier and an area; loiter needs a carrier and an area, one per ability, not in a repeat; `dive` needs a loiter before it; `only` on a reveal; an aircraft's weapon must exist and target the air.
- `air/tests.rs`: the AWACS circles at its derived lap and its reveal ends when it's shot down; the drone's lap is unchanged.
- `vision/tests.rs`: a sweep shows an enemy tank in a forest but not the soldiers 20 m from it, only to its side, only for its lifetime.
- `abilities/tests.rs` (or `tests/abilities/`): the munition dives on a vehicle that drives into its zone after it arrives and kills it there; with no vehicle it flies home without an impact; shot down in the dive, no impact; it ignores soldiers and its own side's vehicles.
- `air/tests.rs`: fighter cover shoots down an enemy bomber over its area, not one outside it; fires every interval; draws nothing with no target.
- Client: the looks, the radio nouns, the icons, the sweep's effect read back.

## Checks for the user
`test:determinism` (new state in the hash, a new tick step in `air::fly`), `test:river` (should be unchanged: confirm), `test:slow`, `test:e2e` (the targeting tool, the effect section).

## As built (2026-12-12)

**What differs from the plan:**
- **No derived lap.** At these speeds and radii a lap never comes out longer than the drone's 9 s, so every circle keeps the 9 s lap and `Flight::Orbit` is unchanged.
- **The debug missions hold nine abilities a side** (a mission's limit, keys 1–9). The defender in `river-town-air.json` gives up the rocket strike and the dumb bomb for the four; in `river-air.json` the dumb bomb. The attacker's list is as before: the commander doesn't cast these until M23.
- **The catalog gains `stationSeconds`** (how long an ability's carriers circle; 0 for those that don't), so the targeting tool previews an AWACS's or the fighters' way in straight onto the point, not a bomb run.
- **Reveals and sweeps moved to `vision/reveal.rs`** (vision.rs was over 400 lines).
- **The assault's ability keys go up to 9** (`client/src/app/keys.ts` had 3 since M11.1, though the bar labels 1–9). Without this, keys 4–9 did nothing, so none of the M21 abilities had a working key in the debug missions.
- **`river_air.rs` strips the SAM battery too** when it plays "without AA". M19 added the battery to the debug defense but not to the test's list, so the test had failed since M19.

**Checked: River town plays identically.** `harness battle` on *Hold the line* with the example defense (seeds 1–12, `--ledger`) and with `river-town.abilities.json` (seeds 1–8): byte-identical to the build before M21.

**Numbers** (`harness battle --mission content/debug/river-town-air.json --ledger`, seeds 1–6, the defender casting the four from a command log): 6 AWACS sorties, 3 shot down (by SAM carriers); 44 fighter sorties, 9 shot down, 12 air-to-air shots, 7 hits, 2 bombers downed (ground AA got most of them first); 24 loitering munitions, 20 shot down on their way in over the attacker's Flak tanks, 4 kills. Nothing tuned yet: that's M23.

**Seen in the game** (`?mission=river-air`, seeds 42 and 7, at 1×): fighter cover's aim (its 300 m circle and the straight way in from the west entry); the radar sweep's dashed 500 m ring with its turning beam; the AWACS, rotodome on its back, circling 140 m from its point while its reveal clears the fog over the east bank; a fighter circling its patrol trailing smoke after a SAM hit, the other shot down; the munition shot down by the enemy's Flak tank on its way in. The ability bar's nine tiles are wider than a 1,600 px window: the first and last are cut off (not changed here).

**For the user to run:** `test:determinism`, `test:river` (should be unchanged), `test:slow`, `test:e2e`, `check:missions`.
