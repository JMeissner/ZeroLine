# M22: Helipad, helicopters and drops

## Context

The fifth of the air milestones ([air-and-anti-air.md](air-and-anti-air.md)). M18–M21 gave the sky planes, drones and missiles. M22 adds a building, the **Helipad**, and three abilities: the **Gunship** (hovers at an area's edge and fires at what its side sees there), the **Airlift** (flies an own squad to a spot, lost with its helicopter) and the **Paratroopers** (a plane drops a real squad).

M22 in the [implementation plan](../implementation-plan.md#m22-helipad-helicopters-and-drops). Done when each can be cast and shot down, airlifted and dropped squads take orders on landing, and `npm run check` passes.

## Decisions

### 1. Nothing shipped changes (River town stays as it is)
- The three abilities and the helipad are only in debug missions. No shipped mission lists them, and the commander doesn't cast them (M23).
- Everything is appended to its file (`abilities.json`, `structures.json`, `weapons.json`, `air.json`), so command logs that name things by index are unchanged.
- A ground shot draws from the rng exactly as before.

### 2. Content shape
**Abilities** (`abilities.json`):
- A target `lift { radius }`: an own squad, and the spot to fly it to. `radius` is how close to the pickup point the squad must still be when the helicopter is ready to go.
- An approach `takeoff { speed }`: a helicopter that takes off from the asset and flies at `speed` (its aircraft's). The ability's beats count from when it gets there, as a plane's do from its air entry. The drone keeps `asset` (there in a fixed time).
- `pickup { seconds }`: the helicopter is on the ground at the squad for `seconds`, then leaves with it. The steps after it also wait for the flight to the spot.
- `setDown { seconds }`: on the ground at the spot for `seconds`, then the squad is out.
- `drop { unit, seconds }`: the carrier drops a squad of `unit` over the area; it lands `seconds` later, scattered over it. The mission can name another unit for a side (`abilities.<side>.paratroopers`).
- `patrol` works with any armed carrier: one whose weapon fires at the ground fires at the enemy on the ground in the area.

**Aircraft** (`air.json`): the airframe `helicopter`, `seats` (how many soldiers it carries), and a `weapon` that may fire at the ground.

**New aircraft:**
| id | Speed | Altitude | Health | Crash | Weapon / seats |
|---|---|---|---|---|---|
| `gunship` | 70 m/s | 150 m | 240 | medium | `gunship_cannon` |
| `transport_helicopter` | 60 m/s | 120 m | 220 | medium | 12 seats |
| `transport_plane` | 100 m/s | 450 m | 400 | large | – |

The helicopters fly low enough for the MG, the heavy MG, the autocannon and the tank gun to try (ceilings of 300–400 m); the transport plane flies above them all.

**New weapon** `gunship_cannon`: fires at the ground, range 350 m (slant), a burst every second, hurts armor, small blast.

**New structure** `helipad`: a 5 × 5 cell pad. An asset of the gunship and the airlift.

**New abilities:**
| Ability | From | Carrier | Target | Steps | Reload |
|---|---|---|---|---|---|
| Gunship | helipad, takeoff | `gunship` | area 120 m | patrol 30 s | 120 s |
| Airlift | helipad, takeoff | `transport_helicopter` | lift 30 m | pickup 4 s, set down 3 s | 60 s |
| Paratroopers | air control post, air entry | `transport_plane` | area 35 m | 1 s, drop `assault_squad`, down in 7 s | 180 s |

### 3. The flight (`air/stops.rs`)
- `Flight::Stops { home, stops, launched, speed }`: from home through each `Stop { at, arrive, leave, hover }`, then home. `Hover` is `Down` (on the ground, still) or `Facing { round }` (the gunship: at the area's near edge, swaying slowly from side to side, its nose on the middle). Each leg eases in and out.
- A pure function of the tick, like the other flights. The stops' times come from the strike's beats, so the flight can't disagree with them.

### 4. The gunship (`air/patrol.rs`, `combat/shot.rs`)
- Its duty is the fighters' `Patrol`. Once `next_shot` has come it fires at the enemy in the zone its side **sees** and its weapon can hurt and reach: the kind its weapon prefers first, then the nearest.
- The shot is the one a soldier fires (hit chance, cover, a shell's burst, `Shot`), moved out of `combat/fire.rs` into `combat/shot.rs` so both use it. It needs no line of fire from the air: what its side sees, it can hit. It shows no muzzle flash on the ground.

### 5. The airlift
- **Command:** `useAbility` with `target: { kind: "lift", squad, to }`. Refused, with the reason, for: not an own squad, one that isn't soldiers on foot (a vehicle, an emplaced gun), more soldiers than seats, one already being lifted or in the air, a spot it can't stand on.
- The cast orders the squad to hold where it is, and fixes the pickup point there (`Aimed::Lift { squad, from, to }`). A strike's target is an `Aimed`, resolved from the command's `Target`.
- At the pickup, the squad boards if it's still within `radius` of the pickup point and isn't routed. Else the helicopter turns back empty and the strike is over (`LiftMissed`).
- **Aboard**, the squad stays in the store (its ref, order and morale), with no soldiers on the map: they're the aircraft's `Cargo` (health and suppression each). Orders given meanwhile are carried out on landing.
- `forces` is still the only writer of soldiers and `air` of aircraft. Boarding: `abilities::run` asks (`Embark`), `forces::embark` takes the soldiers off the map at the end of the tick, with the dead, and `air::load` puts them aboard. Setting down: `abilities::run` asks (`Handling::SetDown`), `air::fly` hands the riders over (`Landing::SetDown`), `forces::land` puts them on the map.
- Shot down with the squad aboard, every rider dies where it crashes (`Killed` by the crash, `SquadDestroyed`).

### 6. Paratroopers (`forces/land.rs`)
- At the drop, if the plane still flies, `abilities::run` asks for a jump (`Landing::Jump`). `forces` keeps the **stick** (its points, when it lands) in `Forces::sticks`: nobody can shoot it, and the plane no longer matters to it.
- Each trooper's point is drawn over the area on ground he can stand on. The client hears them at the jump (`Jumped { from, points, seconds }`), so the parachutes come down where they land.
- On landing the squad spawns and gathers at the area's middle. It takes orders from then on (`SquadLanded`).

### 7. Client
- **Looks:** the gunship (slim, stub wings and pods) and the transport (fat, tandem rotors), their rotors turning over a translucent disc; the transport plane; a helicopter sinks onto its shadow when it's down. Crash wrecks from the existing shapes. Parachutes drifting down with their shadows.
- **The helipad:** a square pad with a circle and an H, a camouflage-net tent beside it; its map symbol is APP-6's rotary-wing bow tie.
- **Targeting the airlift** takes two clicks: an own squad, then the spot. Escape goes back to picking the squad. The preview shows the way from the pad to the squad and on to the spot.
- Icons, radio and debrief nouns, sounds.

### 8. Harness
- `--ledger`: a gunship's ground kills, next to the aircraft's crash kills.
- A debug mission, `debug/river-helicopters.json` (`?mission=river-helicopters`): a battle at Town bridge with a helipad, an air control post and the three abilities, and light AA on the enemy's side. `debug/river-town-air.json` sells the helipad and gives the defender the three.

## Order of work
1. Content: defs, loaders, compile, hash, catalog, the mission's `paratroopers`.
2. `Aimed`, the takeoff approach, beat times over a lift.
3. Stops, the gunship's fire, `combat/shot.rs`.
4. Boarding, cargo, setting down, losses.
5. The jump and the landing.
6. Harness, missions, numbers.
7. Client.
8. Docs.

## Tests
- Content load: each new rule.
- Flight: on time at each stop; home after.
- Gunship: fires only at seen enemies in its zone, in its window, at its interval; shot down it stops.
- Airlift: the same ref, health and order at the spot; a squad that left isn't picked up; shot down loaded, all lost; shot down before, none lost; orders given in the air; each refusal.
- Paratroopers: a full squad in the zone after the descent, taking orders; none if the plane falls first; unharmed if it falls after.
- Client: the two-step tool, looks, parachutes.

## Checks for the user
`test:determinism`, `test:river`, `test:slow`, `test:e2e`, `check:missions`.

## As built (2026-12-12)

**What differs from the plan:**
- **The helicopters are fragile** (240 and 220 health instead of 700 and 500), and the gunship's cannon is weaker than first written. As planned, the gunship pinned every AA unit in its area with its first shells (a pinned crew doesn't fire) and then destroyed it. Its shells now barely suppress.
- **Machine guns hurt aircraft less:** the MG's `air` damage is 15 (was 50), the heavy MG's 20 (was 60). Nothing shipped flies low enough for them to reach, so this shows only against helicopters and the loitering munition. Four MGs would have out-shot a Flak tank.
- **A machine gun's shots at aircraft no longer draw flak bursts** (`airFire.ts`): now that they have something to fire at, each bullet did. Only flak guns burst; a bullet sparks where it hits.
- **`debug/river-helicopters.json` has no AA,** only machine guns: with an AA team on the map both helicopters were shot down on nearly every flight. `debug/river-town-air.json` has all the AA.
- **The planes' run moved to `air/run.rs`,** and the aircraft's art to `render/aircraftArt.ts`: both files were too long.
- **A lift starts with the squad that was selected,** so selecting a squad, the airlift's key and one click is enough. The ability bar says what the next click picks.
- `test:determinism` plays `river-helicopters` with its command log: cargo, sticks and spawned squads, native and WASM.

**Checked: River town plays identically.** `harness battle` on *Hold the line* with the example defense (seeds 1–8, `--ledger`): byte-identical to the build before M22.

**Numbers.** A gunship's visit to ten riflemen in the open, 600 m from its pad (12 seeds; `tests/abilities/lifts.rs`):

| Beside them | Riflemen left, mean | Gunships lost |
|---|---|---|
| Nothing | 0.1 | 0 |
| MG team | 0 | 0 |
| Autocannon (APC) | 2.4 | 0 |
| AA team | 4.4 | 8 of 12 |
| Flak tank | 8.9 | 8 of 12 |
| SAM carrier | 7.0 | 7 of 12 |
| AA gun | 9.7 | 12 of 12 |

In `debug/river-town-air.json` (seeds 1–6, cast from a command log): 20 gunship sorties, 10 shot down, 124 kills; 6 airlifts, 5 shot down, 30 soldiers lost with them; 12 paratroop drops, none shot down. Balancing is M23's.

**Seen in the game** (`?mission=river-helicopters`, seed 42): the helipad with its H and net tent; the airlift's two steps, the way from the pad to the squad and on; the transport down on the ground beside the squad, then at its spot; the plane passing over and ten parachutes drifting apart; the gunship hovering over the river with its nose on the enemy; and, with an AA team added for the shot, both helicopters burning, falling and their wreck with its blades thrown about.

**Not done:** the score's *brought through* counts soldiers on the ground, so a squad in the air at the very end of a battle doesn't count.

`test:determinism` and `check:missions` pass.

**For the user to run:** `test:river` (should be unchanged), `test:slow`, `test:e2e`.
