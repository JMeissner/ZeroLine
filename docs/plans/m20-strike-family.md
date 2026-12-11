# M20: The strike family

## Context

The third of the air milestones ([air-and-anti-air.md](air-and-anti-air.md)). Since M18 the air strike's bomber and the recon drone fly as aircraft that AA can shoot down. M20 adds four strikes cast from the air control post: the **Rocket strike**, the **Dumb bomb**, the **Guided bomb** and the **Cruise missile**. Two of them aim themselves: a new impact place, `largest`, picks the heaviest vehicle the side sees in the zone, or else its densest group of soldiers, when the impact lands.

M20 in the [implementation plan](../implementation-plan.md#m20-the-strike-family).

## Decisions

### 1. Nothing shipped changes (River town stays as it is)
- The four strikes are cast only in the air debug missions (`debug/river-air.json`, `debug/river-town-air.json`). No shipped mission lists them.
- The air strike, the barrage and the drone land exactly where they did: an impact with no `spread` draws nothing new, so a strike's beat rng is unchanged.
- No new store, no new system in the tick. The `largest` pick is derived when the impact lands; nothing is remembered.

### 2. Content shape
**An impact step** gets two optional fields:
- `only: "vehicles"` (with `place: "largest"` only): skip the soldiers.
- `spread` (m, 0–50, default 0): each impact lands uniformly within `spread` m of its place, drawn from the beat's rng after the place's own draws. The rockets use it.

`place: "largest"` needs an area target (as `along` needs a line).

**An aircraft** gets `airframe`: `"plane"` (the default) or `"missile"`. A missile flies straight from its entry to the strike's middle and is spent on its impact: it's gone then, with no crash. Shot down, it falls like any other; `cruise_missile` has no `crash` blast.

**New aircraft** (`air.json`):
| id | Speed | Altitude | Health | Crash |
|---|---|---|---|---|
| `attack_jet` (after an Su-25) | 140 m/s | 500 m | 200 | small |
| `cruise_missile` | 70 m/s | 450 m | 40 | none |

Both fly above every ground weapon's ceiling (MG to tank gun: 300–400 m), so only real AA reaches them ("jets and cruise missiles fall only to real AA"). The missile is slow and fragile: the Flak tank tracks it almost fully.

**New abilities** (`abilities.json`), all from the air control post and its side's air entry:
| Ability | Carrier | Target | Steps | Look | Reload |
|---|---|---|---|---|---|
| Rocket strike | 2 × `attack_jet` | area 40 m | 1 s, then 12 rockets 0.15 s apart at `largest`, spread 8 m, radius 6 m, 160 damage | `rockets` | 60 s |
| Dumb bomb | `bomber_jet` | area 14 m | 1.5 s, one impact at the center, radius 14 m, 1,000 damage | `bombs` | 75 s |
| Guided bomb | `bomber_jet` | area 60 m | 1.5 s, one impact at `largest` vehicles only, radius 5 m, 1,400 damage | `bombs` | 90 s |
| Cruise missile | `cruise_missile` | area 10 m | one impact at the center, radius 10 m, 500 damage | `missile` | 45 s |

An impact's damage may now be up to 2,000 (it was 1,000): one guided bomb kills a tank (1,200 hp; blasts ignore armor).

**Each strike reloads on its own** (decided with the user after the first build). M15 reloaded the asset that fired, whatever it fired, so a guided bomb tied the post up for 90 s and blocked the cruise missile. Now an asset's reload and shots are kept per asset *and* ability (`Abilities.assets: BTreeMap<(StructureId, AbilityDefId), AssetUse>`): one post can send a rocket strike and a cruise missile in the same tick, and each reloads by its own cooldown. Ammo counts per ability too (each ability's `rounds`). Where one building serves one ability (River town's gun, station and post), nothing changes.

### 3. `largest` (`abilities/largest.rs`)
- Picked when the impact lands, from what the caster's side saw last tick (`Vision::sees`, as the commander's view): enemy soldiers within the zone (the target's disc).
- **A vehicle** is a unit whose body is more than 1 m in radius (a soldier's is 0.4 m): tanks, APCs, cars, trucks, and the emplaced guns. Derived from the unit, never stored.
- The heaviest seen vehicle wins: armor, then its kind's health; the first in agent order on a tie. The impact lands on it.
- With none (and `only` isn't `vehicles`): the densest seen group, the seen soldier with the most seen soldiers within the impact's radius of him (the first on a tie); it lands on their middle.
- With nothing seen, or `only: "vehicles"` and no vehicle: the zone's center.
- So the guided bomb follows a tank that drove across its zone during the flight in; the dumb bomb doesn't.
- `Strike::impact_point` takes the beat and a `Sighting` (forces, vision, content), and reads the place from the timeline. The snapshot's `incoming` uses the same function: a rocket or a guided bomb is drawn falling toward where it would land now, and the strike record shows the zone, as before.

### 4. The cruise missile's flight (`Flight::Missile`)
- `from` its air entry, `to` the strike's middle (the impact's own point; its spread from damage comes on top), `launched` at the cast, `arrive` at its impact's tick. Its pose is linear between them.
- At `arrive` it's done: `abilities::run` reads last tick's air, so the impact is delivered, and `air::fly` lets it go that tick without a crash.
- `Strike::start` is unchanged: an air entry's flight at the carrier's speed. With no delay in its steps the missile flies at exactly its speed.

### 5. Client
- **Looks:** the attack jet after an Su-25 (long straight wings, two engines along the body, pylons); the cruise missile a thin body with small wings and a white exhaust trail. Its crash wreck uses the bomber's broken shape, smaller; a downed missile leaves no wreck.
- **Shells:** a rocket comes down from its plane as a bomb does, quicker; a cruise missile isn't drawn as incoming (the missile itself is).
- **Targeting:** an area strike from an air entry previews its way in (onto the point, as the sim flies it); a missile's is the straight line.
- **Icons** for the four, the radio's nouns (*Enemy rocket strike on …*, *Enemy cruise missile on …*), and sound cues (reusing the jet, the bomb and the shell).
- `ui/kit/Icon.tsx`, `app/strikeText.ts`, `app/debriefText.ts`, `render/aircraft.ts`, `render/unitArt.ts`, `render/FlightLayer.ts`, `render/WreckLayer.ts`, `tools/TargetAbilityTool.ts`, `content/sounds.json`.

## Order of work
1. Content: `only`, `spread`, `largest`, `airframe`; the loaders, the hash, the catalog.
2. `abilities/largest.rs`, `Sighting`, the impact point by beat; `abilities::run` and the snapshot's `incoming`.
3. `Flight::Missile`.
4. The aircraft, the abilities, the debug missions; `harness battle --ledger`.
5. Client.
6. Docs.

## Tests
- `abilities/largest.rs`: the heaviest seen vehicle wins; an unseen one doesn't count, nor one outside the zone or of its own side; the densest group; vehicles only falls on the center; nothing seen falls on the center.
- `abilities/tests.rs`: the guided bomb lands on a vehicle that moved during the flight in; a rocket's spread stays within its bound; an impact without spread lands as before.
- `air/tests.rs`: the cruise missile arrives at its impact and is gone, with no crash; shot down, it falls and its impact doesn't come.
- Content load tests: `largest` needs an area, `only` needs `largest`, `spread`'s bounds, `airframe`.
- `tests/abilities/strikes.rs`: one post sends two strikes in one tick, each reloads apart, and the snapshot's asset section tells each.
- Client: the looks, the radio nouns, the icons; the asset section read back; the targeting tool reads the aimed ability's own record.

## Checks for the user
`test:determinism` (content fields and the per-ability asset uses in the hash), `test:river` (should be unchanged: confirm), `test:slow`, `test:e2e` (the targeting tool, snapshot v16).

## As built (2026-12-12)

**What differs from the plan:**
- **The rockets ripple one a tick** (12 × 0.05 s), not 0.15 s apart. For a point target a plane flies its run at full speed, so on a small map the jets left it mid-salvo and the later rockets were lost with their carriers; a 0.6 s ripple keeps both jets within about 85 m of the target.
- **The snapshot's `incoming` tells a `largest` impact one tick early** (it lists impacts at least a tick ahead), so a guided bomb drawn falling onto a vehicle trails it by one tick of its drive.
- **Per-strike reloads** came after the first build (Decisions, 2). The snapshot is v16: a new **asset section** holds one record per (own standing building, ability of the viewer's cast from it): its index in the structure section, the ability, ticks until ready, casts left. The building's own asset word is now the soonest ready of its abilities (for the map's reload ring), and the targeting tool reads the aimed ability's record. Two casts of one ability in a tick still take two buildings; two abilities may share one. The ledger's `fired` per building sums its abilities, and `empty` means every one of them is.
- `abilities::run` takes the `Sighting` as one more argument; `Strike::impact_point` and `impacts_between` take the beat and the `Sighting` instead of the place's fields.

**Checked: River town plays identically.** `harness battle` on *Hold the line* with the example defense (seeds 1–12) and with `river-town.abilities.json` (seeds 1–8): byte-identical to the build before M20. The abilities are appended to `abilities.json`, so command logs that name them by index are unchanged.

**Numbers:** none to tune yet. The four aren't in a shipped mission, and the commander doesn't cast them (M23). `harness battle --mission content/debug/river-town-air.json --ledger` runs as before.

**Seen in the game** (`?mission=river-air`, seed 42, at 2×, the enemy's AA swapped for an APC and a Humvee for the shots, then restored): the targeting preview's way in from the west entry, marked red where the enemy AA covers it; with the AA in place, both attack jets shot down within a second of reaching it, a jet wreck and a smoke trail; without it, the two attack jets (straight wings, engine pods) passing over the target and the rocket ripple destroying the leading vehicle at the bridge; the guided bomb then falling on the zone's center (both vehicles gone); the cruise missile flying in, landing where it was aimed. The missile's exhaust was too faint at the default zoom: its puffs are now larger.

**For the user to run:** `test:determinism`, `test:river` (should be unchanged), `test:slow`, `test:e2e`.
