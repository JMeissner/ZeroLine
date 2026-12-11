# M18: Aircraft and the first AA

## Context

The first of the air milestones ([air-and-anti-air.md](air-and-anti-air.md)). Today nothing in the air exists in the simulation. A strike's plane or drone is a path the client derives (`bridge/planePath.ts`, `render/flights.ts`), and AA would have nothing to aim at. M18 puts aircraft in the sim, gives weapons a way to reach them, makes the air strike's plane and the recon drone real aircraft, and adds four AA units.

M18 in the [implementation plan](../implementation-plan.md#m18-aircraft-and-the-first-aa).

## Decisions

### 1. Nothing shipped changes (River town stays as it is)
- **The impact times stay the same.** `Strike::start` stays as it is: cast + straight-line distance ÷ the approach's speed. The aircraft *follows* the strike's timeline, never the other way round. A plane flies the turn-in path (ported from `planePath.ts`) and eases its speed so that it reaches the run's start exactly at `start`, as the client's `approachDistance` does today. A drone reaches its circle when its reveal starts.
- **No shipped unit fires at the air in River town.** The recon drone flies at 500 m and the bomber at 600 m. The MG, HMG, autocannon and tank gun get `air` blocks with ceilings of 300–400 m: they will matter against helicopters and loitering munitions (M21, M22), not yet. The four new AA units are sold only in `content/debug/river-town-air.json`.
- **No draws without aircraft.** The air branch of firing draws from `World.rng` only when it shoots at an aircraft, so rng sequences are unchanged where nothing flies or nothing can reach.
- Determinism still needs `test:determinism`, because the tick has new systems and the hash has new stores.

### 2. Content shape
**`content/air.json`** (new; as built it holds the rules below and the aircraft):
```json
{ "id": "bomber_jet", "name": "Bomber", "speed": 120, "altitude": 600, "health": 300,
  "crash": { "radius": 10, "damage": 150, "suppression": 1.0 } }
```
`crash` is optional (none for drones and missiles: they just break up). Checked: snake_case id, speed 5–500 m/s, altitude 10–20,000 m, health > 0, a crash blast within the weapon blast bounds.

**An ability's `carrier`** (optional): `"carrier": { "aircraft": "bomber_jet", "count": 1 }`. It needs an `airEntry` or `asset` approach. An `airEntry` approach's `speed` must equal the aircraft's (so both say the same). `count` is 1–4. A rule for later strikes: impact beat *i* (counted among the impacts) belongs to carrier *i* mod `count`, and a reveal to carrier 0. `ApproachDef` itself stays as it is.

**A weapon's `targets`** (`"ground"`, the default, `"air"` or `"both"`) and its **`air`** block, required for `air` and `both` and refused for `ground`:
```json
"air": { "range": 1000, "ceiling": 1500, "tracking": 60,
         "accuracy": { "near": 0.5, "far": 0.15 }, "damage": 40 }
```
- `range` is slant range: √(horizontal² + altitude²).
- An aircraft above `ceiling` is out of reach.
- The hit chance is the accuracy, lerped near → far over the slant range, × min(1, `tracking` ÷ the aircraft's speed). The shooter's suppression lowers it as on the ground. Cover doesn't count.
- An `air`-only weapon's ground fields (`range`, `damage`, …) are still checked, but it never fires on the ground.
- `cued` (the radar's range) comes in M19.

**`air.json`'s rules:** `sight` (m: how far an own soldier sees an aircraft, measured on the ground), `damagedScatter` (m: how far off a fully damaged carrier's impact can land), `fall` (s: how long a downed aircraft falls).

### 3. Aircraft are a store, `air` its only writer
- `crates/sim/src/air/`: `Air { aircraft: SlotMap<AircraftId, Aircraft> }`.
- `Aircraft { side, def, strike: StrikeId, carrier: u8, health, pos, heading, flight }`.
- `Flight` is an enum with data:
  - `Strike { path, cast, at_from, line_speed }`: a plane on its run. `path` is the turn-in from the air entry, then the run's line.
  - `Orbit { home, center, radius, arrive, leave }`: a drone flies from `home` to its circle, arriving at `arrive`, circles until `leave`, then flies home at its speed.
  - `Falling { since, from, velocity }`: it glides on, slowing, for `air.fall` seconds, then crashes.
- `pos` and `heading` are written every tick from the flight. They are the aircraft's place, as an agent's `pos` is.
- `air::fly` runs right after `abilities::run`:
  - It reads the tick's `Launch` events (pushed by `abilities::run`, one per carrier of each new strike) and inserts the aircraft.
  - It moves each aircraft.
  - A falling one whose time is up crashes: an `Explosion` with `Blast::Crash`, and `AircraftCrashed`. It is removed then, as is one that has left the map (past its margin) or flown home.
- `air::apply_hits` runs after `combat::explode`. It takes `AirHit`s off health. At zero the aircraft starts `Falling`, with `AircraftDowned`.

### 4. Strikes read their carriers
- `abilities::run` reads last tick's `Air`. A beat whose carrier is gone or falling is skipped; the cast's own tick counts as alive, since aircraft launch after it.
- A damaged carrier's impact lands up to `damagedScatter × (1 − health share)` m off its point. The offset comes from extra draws on the beat's own `Rng::new(seed, beat)` after the existing ones, so an undamaged strike lands exactly as before.
- The snapshot's `incoming` impacts use the same rule.
- An effect gets a source: `EffectSource::Overhead | Carried(AircraftId)`. `abilities::run` ends a carried reveal once its carrier is gone or falling.

### 5. Seeing and shooting aircraft
- `vision::update` derives, per side, the enemy aircraft it **tracks**: those within `air.sight` (on the ground) of any own squad's centroid, plus its own. The snapshot sends a viewer its own aircraft and those it tracks.
- `combat::fire`: `Aim::Tracking { aircraft, next_shot }`.
  - A soldier whose weapon reaches the air looks for the nearest tracked enemy aircraft in reach before anything on the ground.
  - An `air`-only weapon never searches the ground.
  - A shot pushes an `AirHit` (damage 0 on a miss), a `Fired` (its flash: AA shows where it is) and an `AirShot` presentation event.
  - The usual rules apply: pinned or routed soldiers, served crews and emplaced traverse (an AA gun turns all the way round).

### 6. Output
- **Hash:** the `Air` store; `Aim::Tracking`; the carriers in the ability hash.
- **Snapshot:** layout v15 with an aircraft section. Per record: ref index and version, info (side bits 0–7, def bits 8–23, health × 255 bits 24–31), x, y, heading, and fall (0 while it flies, else the ticks since it was shot down + 1).
- **Presentation events:** `AirShot { from, to, weapon, side, hit }`, `AircraftDowned { at, aircraft, side }` and `AircraftCrashed { at, aircraft, side }`. A crash's blast is an ordinary `Explosion` with `Blast::Crash { aircraft, side }`.
- **The catalog** gets `aircraft` (id, name, speed, altitude, health), each weapon's `targets` and air reach, and each ability's carrier.
- **Ledger:** a row per aircraft kind and side (sorties, damaged, downed), and per unit its air shots, air hits and aircraft downed.

### 7. Units (debug mission only)
| Unit | Weapon | Notes |
|---|---|---|
| AA team | `manpad`, air | 3 soldiers, every one with a launcher, slow to reload |
| Flak tank | `flak_twin`, both | tracked vehicle, armor 1. High rate, low tracking (jets get away), ceiling 1,500 m |
| SAM carrier | `sam_short`, air | tracked vehicle, armor 1, expensive. High tracking, ceiling 4,000 m |
| AA gun | `aa_twin`, both | emplaced, `arc` 360, a small shield |

### 8. Client
- `bridge/snapshot.ts` reads the aircraft section.
- `FlightLayer` draws aircraft from it, interpolated between snapshots like agents. The plane and drone paths the client derived (`planePose`, `stepDrone`) go away. `planePath.ts` stays for the aiming preview; a Rust test runs the same cases as `planePath.test.ts`.
- **Looks:**
  - The bomber: an F-15-like silhouette.
  - The drone: as today.
  - Damaged (health below ⅔): a black smoke trail.
  - Falling: it spins and sinks toward its shadow, burning.
  - Crash: a fireball, then a burning wreck that fades.
  - `AirShot`: guns (`flak`) as tracer lines and flak puffs at the aircraft; missiles (`missile`) as a white smoke trail curving up to it.
- **Units:**
  - The AA team carries the `manpad` marker.
  - The Flak tank is a `chamfered` hull with a `twin` turret (two barrels at its sides, a turning dish).
  - The SAM carrier is a `chamfered` hull with a `missiles` turret.
  - The AA gun is a `cross` carriage with a twin barrel, in a ring of sandbags.
  - Symbols: APP-6 air defense, with a gun or missile modifier.
- **Sounds** (placeholders): a jet pass, flak, a missile launch, an aircraft exploding.

## Order of work
1. Content: `air.json`, `targets`/`air`, `carrier`, the loaders and the catalog. Every place that builds a `ContentDef` reads the new file.
2. `air`: the store, the flights (`path.rs` ported from `planePath.ts`), `fly`, launches, carriers in `abilities::run`, effect sources, the pipeline.
3. Tracking in `vision`, `Aim::Tracking` in `combat::fire`, `air::apply_hits`, crashes.
4. Hash, snapshot, events, the catalog for the client, the ledger.
5. The units, weapons and debug mission; tuning with `harness battle --ledger`.
6. The client: reading, `FlightLayer`, looks, events, sounds.
7. Docs: `content/README.md`, `architecture.md`, ideas → implemented.

## Tests
- `air/tests.rs`:
  - A plane reaches its run's start at the strike's start and flies its line over its bombs.
  - A drone circles while its reveal lasts and flies home.
  - A downed plane falls for `air.fall`, crashes with its blast, and its strike's later beats don't happen.
  - A damaged carrier's bombs land off their points, within the bound.
  - A downed drone ends its reveal.
- `combat/tests/anti_air.rs`:
  - Ceiling and slant range.
  - Tracking against fast and slow aircraft.
  - An air-only weapon ignores the ground; a `both` weapon takes the aircraft first.
  - Only tracked aircraft are fired at.
  - AA fire flashes its shooter.
- Content load tests for `targets`, `air`, `carrier` and `air.json`.
- A `mod slow` battle: on the air debug mission, the defender's AA downs some attacker sorties over seeds 1..8, and without AA it downs none.
- Client:
  - The snapshot reader for aircraft.
  - The aircraft poses and their interpolation.
  - The look of a damaged or falling aircraft.

## Checks for the user
`test:determinism`, `test:river` (should be unchanged: confirm), `test:slow`, `test:e2e`.

## As built (2026-12-11)

**What differs from the plan:**
- One new content file, `content/air.json`, holds the rules (`sight` 700 m, `damagedScatter` 40 m, `fall` 4 s) and the aircraft (`bomber_jet`: 120 m/s, 600 m up, 300 hp, a crash blast; `recon_drone`: 40 m/s, 500 m up, 60 hp). `combat.json` is unchanged. Every place that assembles a `ContentDef` reads it (the harness, the tests, the bench, the client, the editor, `determinism.mjs`; `--set air.…` works).
- `ApproachDef` is unchanged. An ability's `carrier: { aircraft, count }` is a field of its own, and an `airEntry` approach's `speed` must equal its aircraft's (a load check), so `Strike::start` is untouched.
- The plane's turn-in is ported to `air/path.rs` with the client's test cases. The plane eases along it to reach its run when the first bomb is due, exactly as the client drew it. **Checked: River town plays identically.** `harness battle` on *Hold the line* with the example defense (seeds 1–12) and with `river-town.abilities.json` (the player's barrage, drone and air strike, seeds 1–8): the output is byte-identical to the build before M18.
- Tracking is its own small system, `vision::track`, right after `vision::update`.
- An air-only weapon ranks no ground candidates (`targets::rank` returns early), and needs no ground `damage`.
- **Client:** `FlightLayer` draws the snapshot's aircraft (`render/aircraft.ts`: interpolated poses, the fall, smoke trails) and the fire at them (`render/airFire.ts`). The derived plane and drone flights in `flights.ts` and their tests are gone; `planePath.ts` stays for the aiming preview. A crash leaves a burnt silhouette in a scorch (`WreckLayer`). The bomber is a new silhouette (`bomberArt`, after an F-15).
- **Looks:** the Flak tank's dish is drawn at the back of its turret but doesn't turn on its own (it turns with the turret). The AA gun's sandbag ring is part of its hull's texture, tinted by its side.
- **Sounds:** no new placeholder sounds yet. The air events reuse existing ones (`content/sounds.json`): flak plays the autocannon, a missile the AT launcher, a downed aircraft a vehicle exploding, a crash a bomb. New jet, flak and missile sounds are left for later.
- Two debug missions: `debug/river-town-air.json` (with its defense, for `harness battle --ledger`) and `debug/river-air.json` (`?mission=river-air`, for seeing it in the game).

**Numbers** (`harness battle --mission content/debug/river-town-air.json --defense content/debug/river-town-air.defense.json --seeds 1..8 --ledger`): the enemy flew 16 air strike sorties and the defender's AA downed 12. The AA team hit 40 % of 53 missiles and downed 8; the Flak tank hit 13 % of 159 rounds against the bomber; the SAM carrier hit 75 % of 16. The defense loses every seed on this mission (its waves also bring a Flak tank and a SAM carrier); balancing air is M23's.

**Tests:** `air/tests.rs` (6), `air/path.rs` (5), `combat/tests/anti_air.rs` (6), `content/air.rs` (2), `content/load/tests/air.rs` (5), the snapshot's aircraft record, `crates/sim/tests/river_air.rs` (River group: AA downs enemy sorties, nothing does without it). Client: `aircraft.test.ts`, `airFire.test.ts`, the snapshot reader's aircraft. Seen in the game (`?mission=river-air`, three seeds): the bomber's way in, missile trails and flak bursts round it, its smoke when damaged, a bomber and a drone shot down, burning and spinning down, the crash wreck, and the AA units' looks and symbols.

**For the user to run:** `test:determinism`, `test:river` (should be unchanged; `river_air.rs` is new), `test:slow`, `test:e2e`.
