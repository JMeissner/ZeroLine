# M19: Air search radar and SAM battery

## Context

The second of the air milestones ([air-and-anti-air.md](air-and-anti-air.md)). Since M18 a side sees enemy aircraft only within `air.sight` (700 m) of its own squads, so on a large map the warning comes late, and AA reaches only what its squads see. M19 adds the **Air search radar**, a structure that tracks enemy aircraft far out and warns on the radio, and the **SAM battery**, an emplaced launcher that reaches far only while a radar covers it. The client gets coverage rings, a targeting preview that shows the known enemy AA along an air ability's way in, and broken crash wrecks.

M19 in the [implementation plan](../implementation-plan.md#m19-air-search-radar-and-sam-battery).

## Decisions

### 1. Nothing shipped changes (River town stays as it is)
- The radar and the SAM battery are sold only in `content/debug/river-town-air.json`.
- Tracking by squads is unchanged; a radar only adds to it. The cued range applies only to a weapon with a `cued` block (only `sam_long`).
- No new draws from `World.rng`, and no new system in the tick.
- A new unit must not be larger than every other: `Content::max_radius` sizes the spatial hash and the separation queries, so it would change every battle. The SAM battery's radius is 1.5 m, the largest there was.

### 2. Content shape
- **A structure's `radar`**: `{ "range": 2500 }` (m, on the ground, from its footprint's middle). Checked 10–50,000.
- **A weapon's `air.cued`**: `{ "range": 5000 }` (slant range, m). Checked within the air range's bounds and above the weapon's own `range`.
- `air_search_radar`: a 3 × 3 structure on the ground `post`, 250 hp, 120, buildable in the assault (40 soldier-seconds a cell).
- `sam_battery`: one emplaced launcher (arc 360°, shield 0.3), 400 hp, 380; `sam_long` is air only: 1,000 m, 5,000 m cued, ceiling 12,000 m, tracking 300 m/s, accuracy 0.85 → 0.5, 300 damage (one hit downs the bomber), one missile every 10 s after 3 s of aiming.

### 3. Tracking and the warning (`vision::track`)
- A side tracks an enemy aircraft within `air.sight` of one of its squads, **or within the range of one of its standing radars**. A site under construction, or a radar shelled to 0, tracks nothing.
- `Vision.warned`: per side, the strikes it has been told of, kept while any of their aircraft is in the air. When a side first tracks an aircraft of a strike not in the list, `AircraftSpotted { at, heading, aircraft, side, by }` goes to `by` only. One line per strike, however many carriers it has and however often it drops out of sight and back.
- The client names the way from the middle of the map to where it was spotted: *Bomber inbound from the east*.

### 4. The cued range (`combat::fire`)
- Derived per shot, never stored: `vision::cue(radars, side, pos)` gives `Cue::Radar` when one of the side's standing radars has the shooter in range, else `Cue::Alone`. `AirFire::range(cue)` is the cued range under a radar (if the weapon has one), else its own.
- Reach and hit chance both use the range in force: under a radar the SAM battery is as sure at 1,000 m as it is a fifth of the way out.
- `combat::fire` lists the standing radars once a tick, and only while anything flies.

### 5. Client
- **Coverage rings (`ReachLayer`)**, in prep and on selection, as the other rings: an AA squad's reach into the air as a sky-blue ring (its slant range, the cued one when an own standing radar covers it, then drawn wider), a radar's range dashed in the same blue. What's being placed is ringed where it would stand.
- **Targeting preview (`TargetAbilityTool`, drawn by `StrikeLayer`)**: for an ability with a carrier, every enemy squad the player sees whose weapon reaches the carrier's altitude is ringed in red, its reach dashed (`√(slant² − altitude²)`, the cued slant range if a seen, standing enemy radar covers it), and the stretches of the way in inside a ring are drawn in red over the path. A drone's way is drawn too: from the nearest station that could send it to the pointer.
- **Looks**: the radar is a trailer with a wide bar antenna that sweeps round slowly (`AssetLayer`); the SAM battery a truck and its trailer in a ring of sandbags, four big canisters raised on a turntable that turns to its target (`launcher` hull, `canisters` turret). Symbols: radar's dish and beam (an asset mark), air defense with a missile over a towed gun's wheels.
- **Broken crash wrecks** (`render/crashArt.ts`): still one sprite per wreck, one texture per look and variant. The bomber: its nose bent askew, a wing torn off at a jagged stub; the wing, a wheel and a shard lie off it. The drone: short of its tail, a wing stub; the wing and the tail lie beside it. Three variants (the second the first mirrored), chosen from the crash's position.
- The radio line, a sound cue (`aircraftSpotted`: the massing intel sound for now), and `sam_long`'s shot (the launcher's).

## Order of work
1. Content: `radar`, `cued`, the loaders, the catalog, the hash.
2. `vision::track` with radars and the warning; `AircraftSpotted` and its audience; `Cue` in `combat::fire`.
3. The structure, the unit, the weapon; the debug missions.
4. Client: the radio line, the rings, the targeting preview, the looks, the wrecks.
5. Docs.

## Tests
- `combat/tests/radar.rs`: without a radar a side tracks only aircraft near its squads, with one far out too; an enemy's radar tracks nothing for us; one warning per strike, none for what isn't tracked; the SAM battery fires far under its radar and not once the radar is shelled down (a spotter still tracks the bomber); without a radar it still reaches close.
- `content/air.rs`: the SAM battery's reach and hit chance with and without a radar. `content/load/tests/air.rs`: a cued range at or under the range is refused; a radar's range is checked.
- Client: `app/airText.test.ts` (the way and the line), `tools/airThreats.test.ts` (known threats, the cue from a seen enemy radar, the exposed stretches), `render/coverageAir.test.ts` (the rings), `render/crashArt.test.ts` (inside the frame, the pieces, the variants).

## Checks for the user
`test:determinism` (the hash has `Vision.warned` and the new content fields), `test:river` (should be unchanged: confirm), `test:slow`, `test:e2e`.

## As built (2026-12-11)

**What differs from the plan:**
- **The SAM battery can't be placed in an assault start or a wave**: an emplaced unit comes only from the player's prep (`start.defense`), so `debug/river-air.json` has radars on both sides but no SAM battery, and the battery is the defender's in `debug/river-town-air.json`. The attacker's waves use the SAM carrier.
- **Its radius was 1.6 m at first, which changed every River town battle** (above). At 1.5 m River town plays byte-identically to the build before M19: `harness battle` on *Hold the line* with the example defense (seeds 1–12) and with `river-town.abilities.json` (seeds 1–8).
- **The radio names the way from the middle of the map**, not from the aircraft's heading: a bomber turning onto its run first pointed north and was called *inbound from the south* when it came from the east entry.
- **The targeting preview has no fill under a threat's ring.** On River town every AA reach is larger than the map, so the fills stacked into a red wash; instead each known AA squad gets a ring of its own.
- `?mission=river-town-air` is in the client's mission table (its defense is the example), so the radar and the SAM battery can be bought and seen. It isn't on the menu, so **Load example defense** doesn't show; buy them in prep.

**Numbers** (`harness battle --mission content/debug/river-town-air.json --defense content/debug/river-town-air.defense.json --seeds 1..8 --ledger`): the enemy flew 16 air strike sorties and the defender downed all 16 (12 in M18 without the radar and the battery). The SAM battery fired 15 missiles, hit with 10 and downed 1 (the AA teams, quicker to fire, finished most). The defense still loses every seed: balancing air is M23's.

**On River town (640 × 400 m)** squads see aircraft almost everywhere and every AA reach is larger than the map, so the radar matters there through the SAM battery's cued range, and the rings lie off the map. Hochdorf and Linthal (2–3 km) are where the radar's tracking will show.

**Seen in the game** (`?mission=river-town-air`, seed 3, the radar, the SAM battery and four rifle squads bought in prep): the radar's antenna sweeping, the SAM battery's truck and canisters, both symbols zoomed out, *Bomber inbound from the southeast* on the radio after *Enemy air strike on Old town*, the SAM battery's missile trail, a crash wreck broken apart in Old town, and the air strike aimed east with the known enemy AA on North road ringed and the whole way in marked.

**For the user to run:** `test:determinism`, `test:river` (should be unchanged), `test:slow`, `test:e2e`.
