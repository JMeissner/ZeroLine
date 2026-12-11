# M18–M23: Air and anti-air

> The overview for six milestones. Each one gets its own detailed plan (`m18-….md` and so on) when work on it starts; this document fixes the decisions and the model they share.

## Context

[ideas.md](../ideas.md) has about fifteen air and AA entries: AA team, SPAAG, Rocket strike, Dumb and Guided bomb, Cruise missile, Loitering munition, AWACS, Armor radar sweep, Fighter cover, Paratroopers, Airlift, and the helicopter in *More abilities*. They all hit the same gap: **nothing in the air exists in the simulation.** Today a strike's plane or drone is only a path the client derives from the strike (`abilities/strike.rs` `flight_path`, `client/src/bridge/planePath.ts`, `client/src/render/flights.ts`). AA has nothing to aim at, and a side's abilities can be countered only by killing the asset they're cast from.

The goal: aircraft become sim entities with a position, health and a flight. Both sides field AA that shoots them down. Every air idea is built on that one model and cast from assets, as in M15. Both sides get air and AA: first in debug missions, then in shipped missions after a balance pass with the user.

M18–M23 in the [implementation plan](../implementation-plan.md#m18-aircraft-and-the-first-aa).

## Decided with the user

| Topic | Decision |
|---|---|
| Scope | All of it: the strikes, loiter and sensing, helicopters and drops, and the existing air strike and recon drone made targetable |
| Helicopters | Abilities that fly in, act and leave. A controllable attack-helicopter unit comes later, not in this plan |
| An AA hit | Each aircraft has hit points. A damaged one's bombs scatter wider. A destroyed one cancels its remaining beats, falls and crashes, and its asset reloads anyway |
| Sides | Both sides get air and AA |
| "Largest" target | The heaviest vehicle seen in the zone (armor, then health). With none, the densest seen group of soldiers. The guided bomb takes vehicles only, else it falls on the zone's center |
| Cruise missile | Flies from the side's air entry (needs the air control post). Slow and cheap |
| Riders when shot down | All lost (an Airlift squad, paratroopers still aboard) |
| Fighter cover | Fighters circle and shoot with an air-to-air weapon, under the same hit rules as AA |
| Helicopter abilities | A gunship and a transport helicopter (Airlift) |
| Where helicopters come from | A new **Helipad** structure. Paratrooper planes come from the air entry and need the air control post |
| AWACS | A fixed circle over the spot the player picks |
| Added to the ideas | Air search radar, AA gun, SEAD by the AI, crash sites, and a **SAM battery** (Patriot-like, emplaced: its full range only with a friendly air search radar in reach, very short without) |
| SPAAG | Two vehicles. **Flak tank** (tracked, twin guns): deadly against helicopters, drones and missiles, poor against jets. **SAM carrier** (tracked, missile boxes): expensive, brings down jets |
| Ground weapons against air | MG, heavy MG, autocannon and tank gun can hit low, slow flyers, poorly. Rifles can't. Jets and cruise missiles fall only to real AA |
| Paratroopers coming down | Can't be shot. Only their plane can, by AA |
| Not in this plan | FPV drone team, Jamming, the controllable attack helicopter |

**Names:** AA team · Flak tank · SAM carrier · AA gun · SAM battery · Air search radar · Helipad · Gunship · Transport helicopter · Rocket strike · Dumb bomb · Guided bomb · Cruise missile · Loitering munition · AWACS · Armor radar sweep · Fighter cover · Airlift · Paratroopers.

## The model

### `content/air.json` (new)
One entry per thing that flies: `id`, `name`, `speed` (m/s), `altitude` (m), `health`, an optional `weapon` (the gunship's rockets, the fighters' missiles), a `crash` blast `{ radius, damage, suppression }` (none for missiles and drones) and an optional `cargo` (seats). The sim reads only these. The client decides each one's look from its id, as it does for units.

Planned: `attack_jet`, `bomber_jet`, `fighter`, `transport_plane`, `awacs`, `gunship`, `transport_helicopter`, `recon_drone`, `loitering_munition`, `cruise_missile`.

### Weapons that reach the air
A weapon gets `targets: "ground" | "air" | "both"` (default `ground`). `air` and `both` require an `air` block, checked at load:

```json
"air": { "range": 1200, "ceiling": 3000, "tracking": 120,
         "accuracy": { "near": 0.5, "far": 0.2 }, "damage": 300,
         "cued": { "range": 6000 } }
```

- It fires only at an aircraft no higher than `ceiling`, within `range` measured as slant range: √(horizontal² + altitude²).
- Hit chance = accuracy at that range × min(1, `tracking` ÷ the aircraft's speed). The Flak tank and SAM carrier differ only in this data, and so does "an MG against a helicopter". The MG and the HMG get a low ceiling (about 400 m) and low tracking, so jets (about 600 m and up) are out of their reach.
- `cued.range` applies while a standing own **air search radar** covers the firer. Derived, never stored. The SAM battery has a large `cued` range and a small base range.
- A `both` weapon fires at an aircraft in reach before any ground target.

### Aircraft in the world: `crates/sim/src/air/`
`air` is the only writer.
- `Air { aircraft: SlotMap<AircraftId, Aircraft> }`, with `Aircraft { side, def, strike, pos, heading, health, flight, cargo }`.
- `Flight` is an enum with data (code rule 1): `Inbound { path }`, `Run`, `Orbit { center, radius, until }`, `Patrol { center, radius, until }`, `Hover { at, until }`, `Loiter { until }`, `Diving { target }`, `Leaving { exit }`, `Falling { until, crash_at }`. Position and health are facts; "damaged" is derived from health.
- `Cargo` is `Empty` or `Squad { unit, soldiers, squad }`, for Airlift and paratroopers.
- The plane's turn onto its run (today only in the client's `planePath.ts`) moves into `air/path.rs`, through `core/math.rs`. `Strike::start` derives from that path's length. **The air strike's timing shifts slightly**: `test:river` must be run.

### Abilities carry aircraft
- `ApproachDef` becomes `AirEntry { aircraft, count }` (the speed moves to the aircraft) and `Asset { aircraft }`, where the aircraft is optional (the drone station, the helipad). The artillery barrage keeps an `Asset` approach with no aircraft, so its shells can't be shot down.
- Impact beat *i* belongs to carrier *i* mod `count`. `abilities::run` reads last tick's `Air`. A beat whose carrier is gone or `Falling` is skipped, and the scatter grows with the carrier's damage (`air.json`'s `damagedScatter`).
- New step primitives:
  - `Impact.place: "largest"`, with `only: "vehicles"` for the guided bomb. It is chosen at release from what the side sees in the target. Until then the snapshot shows the zone, not a point.
  - `Orbit { seconds }`: the carrier circles the target. A `Reveal` after it lasts while it orbits (AWACS, recon drone).
  - `Reveal { …, only: "vehicles" }`: the armor radar sweep. Matching agents in the area are seen through fog.
  - `Patrol { seconds, radius }`: the carrier fires its own weapon at what it can target in the radius. Ground for the gunship, air for fighter cover.
  - `Loiter { seconds }` and a dive: the loitering munition circles and dives on the first vehicle its side sees. Its `Impact` lands there.
  - `Drop { unit }`: paratroopers. A real squad spawns, scattered around the target, through a `forces` event.
  - `Pickup` and `Drop` with a new `Target::Lift { squad, to }` for Airlift. The squad's soldiers leave the map into the carrier's `Cargo` and come back at `to` with the same `SquadRef`. All are lost if the carrier falls.
- An effect gets a source: `EffectSource::Overhead | Carried(AircraftId)`. A carried reveal ends when its carrier falls.

### Detection, radar and fog
- Air search radar: a structure field `radar: { range }`. Each tick, `vision::update` derives the enemy aircraft each side **tracks**: those within a friendly radar's range, or within `air.json`'s `sight` of any own squad.
- AA fires only at tracked aircraft. The snapshot shows enemy aircraft only while tracked, so without a radar the warning is short.
- When a side first tracks an enemy carrier, a radio line: "Aircraft inbound, from the west". AA fire shows its firer through the existing `Fired` → `vision::flash`. A missile launch shows it longer (`air.json`'s `launchFlash`).

### Tick order (`pipeline.rs`)
1. `abilities::run`: as today. It also pushes an `EventQueue<Launch>` per carrier, and skips or scatters beats by last tick's `Air`.
2. **`air::fly`** (new, right after): inserts the launched aircraft and moves each along its `Flight`. It also does patrol and gunship fire (`Hit`s, `Explosion`s), dives, pickups and drops (events for `forces`), and crash blasts. It removes aircraft that have left the map or crashed.
3. `vision::update`: adds the tracked aircraft per side.
4. `combat::fire`: `Aim` gets `Tracking { aircraft, next_shot }` for `air` and `both` weapons, and pushes an `EventQueue<AirHit>`.
5. **`air::apply_hits`** (new, after `combat::explode`): damage; at zero, `Falling`. Presentation events `AirShot`, `AircraftHit`, `AircraftDowned`.

Every new store goes into the state hash (`output/hash/air.rs`). The snapshot gets an aircraft section (`output/snapshot/pack/air.rs`): id, def, side, pose, altitude, health fraction and flight, filtered by what the viewer tracks. Few aircraft are alive at once, so the cost is small; `harness profile` checks it.

## Milestones

### M18: Aircraft and the first AA
- The `air` module, `air.json`, the weapons' `air` block, `Aim::Tracking`, `air::fly`, `air::apply_hits`, crash sites, the hash and the snapshot.
- The air strike flies a `bomber_jet` and the recon drone a `recon_drone` aircraft (`Orbit`). Shot down, the bombs stop or the reveal ends.
- Units:
  - **AA team** (`manpad`): air only.
  - **Flak tank** (`flak_twin`): both. High tracking, low ceiling, weak against jets.
  - **SAM carrier** (`sam_short`): air only. Expensive, strong against jets.
  - **AA gun** (`aa_twin`): both. Emplaced like the AT gun, with a 360° arc.
  - MG, HMG, autocannon and tank gun get small `air` blocks.
- Harness: `--ledger` rows per aircraft (sorties, damaged, lost) and the air kills per AA unit. `content/debug/river-town-air.json` gives both sides the air strike and AA.
- Client: `FlightLayer` draws aircraft from the snapshot's poses, interpolated, instead of paths it derives. `planePath.ts` stays only for the targeting preview, with a test that it matches the sim's path. The looks, AA fire, smoke when damaged, the spin down and a crash wreck. Prep cards, symbols, sounds.
- Tests: `air/tests.rs` (flight, hits, ceiling, tracking, falling, cancelled beats, scatter), `combat/tests/anti_air.rs`, and content load tests for the `air` block.

### M19: Air search radar and SAM battery
- The **Air search radar** structure (`radar.range`), tracking per side, the early-warning radio line, and the cued range.
- The **SAM battery**: an emplaced unit, one launcher trailer, `sam_long` with a small base range and a large `cued.range`.
- Client: radar and AA coverage rings in prep and on selection (`ReachLayer`). While an air ability is aimed, the known enemy AA coverage shows along its flight path (`TargetAbilityTool`).
- Tests: tracking with and without a radar; the cued range when the radar is lost.
- **Broken crash wrecks** (from M18's look, which is a whole burnt silhouette). A downed aircraft's wreck is missing pieces, with 2–3 of them scattered round it in its scorch. The bomber: the body with a wing gone and the cockpit bent askew; the lost wing and a wheel lie a few meters off. The drone: the body with one wing and the tail broken off nearby. Still **one sprite** per wreck (`WreckLayer`'s crash texture, drawn once per look), so it costs no more than today; the pieces may differ by a variant chosen from the crash's position, so two wrecks don't look the same.

### M20: The strike family
- **Rocket strike**: two `attack_jet`s, a short delay, rockets at `largest`.
- **Dumb bomb**: one `bomber_jet`, one big impact at the center.
- **Guided bomb**: one `bomber_jet`, `largest` with `only: "vehicles"`.
- **Cruise missile**: a `cruise_missile` from the air entry. Slow, cheap, one impact. No crash blast when shot down.
- `Impact.place: "largest"`. The snapshot shows its zone until release.

### M21: Loiter and sensing
- **AWACS**: an `awacs` circling, a wide reveal while it lives, a long reload. Only the SAM battery and the SAM carrier reach its altitude.
- **Armor radar sweep**: no aircraft. Cast from the air control post, `Reveal` with `only: "vehicles"`.
- **Loitering munition**: from the drone station, `Loiter` and a dive.
- **Fighter cover**: two `fighter`s on `Patrol` over an area for 60 s, with an air-to-air weapon.

### M22: Helipad, helicopters and drops
- The **Helipad** structure: an asset. The helicopter shows only while it flies.
- **Gunship**: a `gunship` that hovers and patrols for about 30 s and fires at what its side sees.
- **Airlift**: a `transport_helicopter` with `Target::Lift`. All riders are lost if it's shot down. Aimed in two steps: pick an own squad, then the spot.
- **Paratroopers**: a `transport_plane` from the air entry (needs the air control post). `Drop { unit }`; the squad is a real squad once it lands. The mission names the unit.

### M23: The commander's air war (SEAD) and missions
- `CommanderView` knows the enemy's AA from seen squads whose weapon reaches the air, and from AA fire it saw. `Picture` keeps both, with a memory.
- An air cast scores the known AA along its flight path: it waits, or picks another run. `bombard` prefers known AA and radars before an air cast.
- A new push role, **escort**: the push's Flak tanks and SAM carriers follow its main body at a standoff instead of going in (next to `push/support.rs`).
- The commander casts the new abilities: the guided bomb on emplaced guns and vehicles, the cruise missile on known assets (the first step of hunting assets), the gunship on dense groups, paratroopers in `infiltrate`. New `support` slots in `doctrines.json`.
- Missions: decide with the user which shipped missions get air and AA. Tune with `harness battle` and `sweep`, then set the tiers.

## Looks

| Thing | Look |
|---|---|
| AA team | Dots, each carrying a short, fat missile tube with a seeker cap (a new marker, `manpad`). A shot leaves a white curling trail to the aircraft |
| Flak tank | A tracked, chamfered hull; a boxy turret with two long thin barrels at its sides; a small radar dish turning at the back |
| SAM carrier | A tracked hull; a turret with two 4-tube missile boxes and a radar on top |
| AA gun | A four-legged cross carriage with a twin barrel, in a ring of sandbags |
| SAM battery | A truck and trailer with four big canisters raised at an angle, turning to its target, in a ring of sandbags |
| Air search radar | A trailer with a wide bar antenna that sweeps slowly. A range ring when selected or while an ability is aimed |
| Helipad | A square pad with a circle and an H, and a camouflage-net tent beside it |
| Planes | Top-down silhouettes, generic shapes after real types, without markings. **Fighter** after an F-16: cropped delta, one tail (Fighter cover). **Attack aircraft** after an Su-25: long, nearly straight wings, two engines along the body, pylons (Rocket strike). **Bomber** after an F-15: larger, two tails, wide body (Air strike, Dumb bomb, Guided bomb). A straight-wing transport (Paratroopers), and the same with a rotodome (AWACS). A shadow below. Zoomed out, APP-6's fixed-wing symbol |
| Helicopters | Body, tail boom and tail rotor; the main rotor a translucent spinning disc. The gunship is slim, with stub wings and pods; the transport is fat, with tandem rotors. Zoomed out, APP-6's rotary-wing symbol |
| Missiles and drones | Cruise missile: a thin body, small wings, an exhaust trail. Loitering munition: a small X-wing that circles, then dives. Recon drone as today |
| AA fire | Guns: tracer lines and flak puffs near the target. Missiles: a white smoke trail. Damaged: a black smoke trail. Destroyed: spins down along its path, burning, then a fireball and a burning wreck |
| Map symbols | APP-6's air defense for the AA units (gun or missile), a radar symbol for the radar |

Where: `render/unitLooks.ts` (new hull and turret kinds: a `twin` turret with a dish, a `missiles` turret, a `cross` carriage, a `launcher` trailer), `render/assets.ts` and `AssetLayer` (radar, helipad), `render/flights.ts` and `FlightLayer` (aircraft), `render/symbols.ts`. Sounds in `content/sounds.json` and `tools/sounds/generate.py`: a jet pass, a rotor loop, flak, a missile launch, an aircraft exploding, a radar warning.

## Files

- **Sim:** `pipeline.rs`; new `air/` (`mod.rs`, `path.rs`, `fly.rs`, `hits.rs`, `tests.rs`); `abilities.rs`, `abilities/strike.rs`, `abilities/beat.rs`; `content/defs/abilities.rs`; `content.rs` (`Weapon`); `combat/fire.rs`; `vision.rs`; `orders/command.rs` (`Target::Lift`); `ai/call_in.rs`, `ai/push/`; `output/hash/`, `output/snapshot/pack/`; `world.rs`.
- **Content:** `air.json` (new: the rules and the aircraft), `units.json`, `weapons.json`, `structures.json`, `abilities.json`, `doctrines.json`, `README.md`, `debug/river-town-air*.json`.
- **Client:** `bridge/` (the aircraft section, protocol types from tsify), `render/` as above, `tools/TargetAbilityTool.ts`, the prep cards and ability bar in `ui/`, `audio/`.
- **Harness:** the ledger rows.

Reused: `combat/fire.rs`'s aim and hit chance, `vision/flash.rs`, `Explosion` and `combat::explode` for crashes and bombs, `forces::deploy` and `spawn` for drops, M15's asset rules (`abilities/assets.rs`), the AT gun's `mobility: emplaced` for the AA gun and the SAM battery, and `ai/push/support.rs` as the pattern for escort.

## Verification

- Every step: `npm run test:fast` and `npm run lint`. Each new system gets unit tests with a `TestWorld`: the flight path, ceiling and tracking, slant range, the cued range, cancelled beats, growing scatter, crash blasts, lost cargo, a drop that spawns a squad, tracking with and without a radar. Battles of seconds or more go in `mod slow`.
- Harness: `battle --mission content/debug/river-town-air.json --seeds 1..20 --ledger` shows sorties, losses and AA kills. `sweep --vary weapons.flak_twin.air.tracking=…` tunes the split between the Flak tank and the SAM carrier.
- `harness profile` on the air debug mission keeps the tick within budget.
- For the user to run: `test:determinism` (new tick systems, the hash), `test:river` (the air strike's timing moves with the sim's path; River town stays as it is until M23), `test:slow`, `check:missions` (mission changes) and `test:e2e` (client screens, the targeting tool).
- In the game: build the client, play the air debug mission from `client/dist`, and take screenshots of each new look, AA fire, a shoot-down and crash, the radar ring and the targeting preview.
