# M16: Mortar team and AT gun

## Context

Two ideas from `docs/ideas.md` (*Mortar team*, *AT gun*) become units the player can buy in prep. Today every squad shoots in a straight line it can see along, every squad can move, and nothing in combat depends on direction (cover comes only from the ground under the target; `Agent.heading` is written only by steering). Both units need small, data-driven additions to combat and orders, not just content.

Decided with the user:
- **Mortar team:** a squad that **fires by itself** (no player aiming). It lobs **one shell per shot** over houses, forest and cover at enemies **its side sees**. It has a minimum range, a shell flight time, and **less range than the artillery barrage** (500 m).
- **AT gun:** a squad that **can't move once placed**. Its facing is set when it's placed. It fires only inside a front arc, and a shield gives it cover from shots coming from the front. You beat it by flanking it or shelling it.
- **Defender only:** sold in prep. The enemy commander doesn't field them. A mission that puts them in an attack wave is refused.

M16 in the [implementation plan](../implementation-plan.md#m16-mortar-team-and-at-gun).

## Decisions

### 1. Content shape (rule 1: enums, not flags)

**Weapon `trajectory`**, default `{ "kind": "direct" }`:
```json
"trajectory": { "kind": "arc", "minRange": 40, "flight": 4 }
```
- An `arc` weapon must have a `blast`. Its shell does nothing but the blast, so `damage` and `suppression` must be 0 (checked at load).
- The loader also checks `minRange < range` and that `flight` is within bounds.

**Unit `mobility`**, default `{ "kind": "mobile" }`:
```json
"mobility": { "kind": "emplaced", "arc": 60, "shield": 0.6 }
```
- `arc` is the full traverse in degrees, (0, 360].
- `shield` is cover from 0 to under 1 against weapon fire that comes from inside the arc.
- An emplaced unit must have `garrison: false`, `wires: false` and `builds: false`.
- `speed` stays required and positive (the loader demands it), but nothing reads it for an emplaced unit.

**Unit `crew`**, default `{ "kind": "all" }` (every soldier carries the weapon, as today):
```json
"crew": { "kind": "served", "guns": 1 }
```
- Only `guns` of the squad's soldiers fire: its first `guns` living members, in roster order. That's derived each tick, not stored.
- The others serve the gun and carry no weapon of their own.
- When the gunner falls, the next living soldier takes over the tube.
- A gun with fewer than a full crew fires more slowly: interval × (squadSize ÷ soldiers alive). With 3 crew it fires at the normal rate, with 2 at 1.5×, with 1 at 3×.
- The loader checks `1 ≤ guns ≤ squadSize`.

**Rust types:**
- `Trajectory { Direct, Arc { min_range, flight: Duration } }` on `Weapon`.
- `Mobility { Mobile, Emplaced { arc, shield } }` on `Unit`.
- `Crew { All, Served { guns } }` on `Unit`.
- The JSON-side defs go in `content/defs.rs`, the validated types in `content.rs`, the checks in `content/load.rs` and `content/load/combat.rs`.
- Add all three to `CatalogUnit`/`CatalogWeapon` (`content/catalog.rs`) so the client gets them through tsify.
- Add all three to the content hash (`output/hash.rs` `hash_content`, and the weapons part).

**Starting values** (tune later, see Verification):

| id | values |
|---|---|
| `mortar_team` | squadSize 3 (gunner, loader, commander), crew served guns 1 (one tube), speed 1.2, foot, health 100, sight 120, weapon `mortar`, nerve 1.0, cover 8, garrison false, cost 130 |
| `mortar` weapon | range 300, interval 4 (one shell every 4 s from the one tube), aim 3, accuracy near 0.5 / far 0.15, damage 0, penetration 0, suppression 0, calibre explosive, prefers infantry, look `lob`, trajectory arc minRange 40 flight 4, blast radius 6 / damage 80 / suppression 0.7 / scatter 15 |
| `at_gun` | squadSize 1 (the gun and its crew as one body), speed 0.5, foot, radius 1.0, health 300, armor 0, sight 160, weapon `at_gun`, nerve 3.0, cover 0, garrison false, cost 150, mobility emplaced arc 60 shield 0.6 |
| `at_gun` weapon | its own id, so the ledger credits its kills to it rather than to `at_team` (`ledger.rs` `shooter()`). range 250 (outranges the tank's 200 from the front), interval 5, aim 2, accuracy near 0.8 / far 0.4, damage 600, penetration 2, suppression 0.4, explosive, prefers armor, look shell |

### 2. Mortar: indirect fire in `combat/`

Combat stays the only writer.

**`targets::rank`** (`combat/targets.rs`):
- An arc weapon skips squads closer than `minRange`.
- It also skips squads that have an own squad within `blast.radius + blast.scatter` of them (danger close). Mortars don't shell a melee.
- "Seen by the side" is already the rule here: that is what lets other squads spot for the mortar.

**`fire::valid`** (`combat/fire.rs:211`): for an arc weapon, drop `line_clear` and require `distance >= minRange`.

**`fire::soldier`**:
- An arc weapon doesn't fire while its soldier is moving (`me.moving()`): a mortar has to be set up.
- A soldier of a `served` crew who isn't one of the squad's first `guns` living members (from `Rosters`) doesn't aim: he returns `Searching`.
- In `shoot`, the gap between shots is multiplied by squadSize ÷ alive for a served crew.

The crew rule is generic (it lives in `fire.rs`, not in a mortar check), so a later crew-served weapon can reuse it.

**`fire::shoot`** for an arc weapon:
- Roll the hit with cover 0, using `hit_chance`. Cover acts later, through `blast_cover` in `explode`.
- The shell's landing point is the target's position now on a hit, and within `scatter` of it on a miss. It's chosen when the shell is fired, so a target that moves away gets out from under it.
- Push no `Hit`. Push a `Shell { lands_at, at, weapon, side }` into a new `Combat.shells: Vec<Shell>`. The shell is a temporary thing with an end time (rule 3).
- Push `Fired` (the muzzle flash, so firing gives the team away) and `PresentationEvent::Shot { from, to: at, … }`.

**Landing:** at the start of `combat::fire`, every shell with `lands_at <= clock` becomes an `Explosion` with `Blast::Weapon { weapon, side }`, and the shell is removed. `explode` already turns it into hits on everyone, friend or foe, with blast cover. `pipeline.rs` doesn't change.

**State hash:** hash `Combat.shells` next to the aims and candidates.

**Garrison:** the mortar team can't be ordered into a building (`garrison: false`).

### 3. AT gun: emplaced in `orders/`, `forces/`, `behavior/`, `movement/` and `combat/`

**Placement**
- New `Place::Emplacement { at: Vec2, toward: Vec2 }` (`orders/command.rs`). It's dragged like the air strike's line, with the same 0.5 m minimum.
- New `SquadOrder::Emplaced { at, toward }`. The facing is a fact stored in the order. The agent's heading is derived from it at spawn.
- `orders/squads.rs` `check` and `settle` check the point with `check_point` (deployment area and passable ground).

**What the orders accept and refuse**

| Order | Emplaced unit | Mobile unit |
|---|---|---|
| `Place::Emplacement` | accepted | refused |
| `Advance`, `Assault`, `Send`, `Relocate`, `Wire`, `Construct`, `Work`, debug moves | refused: "An AT gun can't move" | — |
| `Withdraw` (prep) | still works, so re-placing a gun = sell + buy | — |

This is one check on `Mobility` in `orders.rs` `apply_one`, in the style of `can_garrison`.

**Deploy** (`forces/deploy.rs`): spawn the single agent at `at`, with heading `(toward − at).angle()`. `spawn()` gets the heading as a parameter, instead of always using `rng.angle()`.

**Staying put**
- `behavior/destination.rs` `objective`: an emplaced squad has no objective. Check this before the rally. It still falls back or routs by morale, and routed it stops firing (`fire.rs:63`). A broken crew falls silent until it rallies; nerve 3.0 keeps that rare.
- `behavior/steer.rs`: check that a routed squad with no destination doesn't run.
- `movement.rs` `move_agents`: separation doesn't push emplaced agents (as for seated soldiers). Others still push off them.

**Arc of fire** (`targets::rank` and `fire::valid`): the target must be within `arc / 2` of the shooter's heading. Heading is constant, because steering writes it only when the agent moves.

**Shield** (`fire::shoot`): if the target is emplaced and the shooter is inside the target's front arc, add `shield` to its cover. That lowers both the hit chance and the suppression, the same way `proneCover` does. Blasts ignore the shield: shell it or flank it.

**Setup and checks**
- `setup/defense.rs`: `DefensePlace::Emplacement { at, toward }`, placed through `orders/defense.rs`.
- `mission/defense.rs` `report_defense` builds the same place from `SquadOrder::Emplaced`, so a retry places the gun again.
- Regenerate `content/missions/mission.schema.json` (`harness mission schema`).
- `setup/attack.rs` (around lines 146–170) refuses an emplaced unit in an attack wave.

**Snapshot:** no layout change. The agent record already carries heading and bearing. The squad's order packing (`pack.rs` `post_word`) and `hash_order` get the new variant.

### 4. Client

**Deploying** (`client/src/tools/DeployTool.ts`): for an emplaced unit, press at a point, drag toward the facing, release. That sends `Deploy { to: { kind: 'emplacement', at, toward } }`. The preview draws the arc as a wedge out to its range, using the same drag logic as `TargetAbilityTool`.

**Looks** (`render/unitLooks.ts`, `render/VehicleLayer.ts` or a small `GunLayer`):
- The AT gun is a carriage drawn by heading, with a barrel drawn by bearing, a shield plate, and its arc wedge while it's selected. It leaves a wreck (`wrecks.ts`).
- The mortar team uses the infantry look with its own marker.

**Symbols and markers:** `content/unitSymbols.ts` (APP-6 marks for both), `render/markers.ts`, and the marker atlas in `MarkerLayer.ts`.

**Mortar shot** (`render/effects.ts`):
- The look `lob` is a tracer that flies the weapon's `flight` seconds, taken from the catalog, on a height arc.
- Reuse the arc helper M15 added in `render/flights.ts`.
- The burst is the sim's `Explosion` at landing.

**HUD and cards**
- `ui/hud/SquadPanel.tsx`: hide Hold/Advance/Assault for emplaced squads.
- `app/cardText.ts` `unitCard`:
  - AT gun: "Can't move once placed", "Fires in a 60° arc", "Shield at the front".
  - Mortar team: "1 tube, crew of 3" (the squad line reads the crew instead of "3 soldiers"), "Fires over cover at what your squads see", "Min range 40 m", "Shells land after 4 s", "Fewer crew, slower fire".
- The mortar team's look: the gunner (the first living member) is drawn with the tube, the other two as plain soldiers. This is derived on the client from the roster order the snapshot already gives.

**Sounds** (`content/sounds.json`):
- `shot:mortar` (a thump; reuse an existing file or add one in `tools/sounds/generate.py`).
- `shot:at_gun` (reuse the tank's).
- `killed:at_gun` → `vehicle`.
- `bank.test.ts` enforces these cues.

### 5. Missions, harness and docs

**Shop lists:** add `mortar_team` and `at_gun` to `start.units` in:
- `content/missions/river-town.json`
- `river-town-bridges.json`
- `hochdorf/hold.json`
- `linthal/hold.json`
- `practice-field/hold-the-farm.json`
- `starter.json`

Not the tutorial. Example defenses stay as they are, so the balance targets don't move.

**Debug missions:** add two, after `content/debug/river-town-tanks.json`:
- `content/debug/river-town-at-gun.json`: tank waves against a defense with an AT gun facing the main road.
- `river-town-mortar.json`: infantry waves against a mortar team behind houses with spotters forward.

**Harness**
- `crates/harness/src/balance.rs`: add the two units to the single-unit defenses list (line 180) and the price table (lines 198–208).
- `--respond` (`respond.rs`) skips emplaced squads.

**Docs**
- `content/README.md`: units and weapons tables, plus the `trajectory` and `mobility` fields.
- Move both idea entries to `docs/implemented-ideas.md`.
- Add an *As built* section to the M16 plan when done.

## Order of work

1. Docs: `docs/plans/m16-mortar-at-gun.md` (this plan) and M16 in the implementation plan.
2. Content types and loader:
   - `trajectory`, `mobility` and `crew`, with load tests for each bound and each refusal;
   - the catalog and the content hash;
   - then the JSON entries.
3. Mortar in combat: arc `valid`/`rank`, set-up rule, served crew, shells, landing, hash.
4. AT gun:
   - `Place`/`SquadOrder` variants;
   - order refusals;
   - deploy heading;
   - destination, separation;
   - arc and shield;
   - defense round-trip, schema, attack-wave refusal.
5. `npm run build:wasm`, then the client: deploy drag, looks, symbols, lob tracer, panel, cards, sounds.
6. Missions, debug missions, harness, README and ideas docs.
7. Tune with `harness battle` and `sweep` (see Verification).

## Tests

**Load** (`content/load/tests.rs`, `load/combat.rs` tests):
- an arc weapon without a blast;
- nonzero damage on an arc weapon;
- `minRange ≥ range`;
- `flight` out of bounds;
- an emplaced unit that can garrison, wire or build;
- `crew.guns` of 0, or more than `squadSize`;
- `arc` and `shield` out of range;
- an emplaced unit in an attack wave.

Also update the counts: `tests.rs:189` (units 8 → 10), `catalog.rs:466–493`, and `setup/tests/river_town.rs:41` (River town sells 5 → 7).

**Combat** (`combat/tests/mortar.rs`, `combat/tests/at_gun.rs`, small `TestWorld`s):
- Mortar:
  - fires over a house at a target a second squad sees;
  - holds fire inside `minRange`;
  - holds fire while moving;
  - holds fire on a target next to an own squad;
  - its shell bursts after `flight`, where it was aimed, and misses a target that ran away;
  - of its 3 soldiers, only one fires;
  - when the gunner dies, the next soldier fires, at 1.5× the interval.
- AT gun:
  - holds fire at a tank outside its arc and kills it inside;
  - a rifle in front of it hits less often than one at its flank;
  - is never pushed and never moves (separation, routed);
  - spawns facing `toward`.

**Orders:** every refusal in the table above. `Place::Emplacement` is refused for a mobile unit. `report_defense` round-trips an emplaced gun.

**Scenarios** (in `mod slow`):
- AT gun facing the road against tanks: it holds from the front, and dies when flanked by infantry.
- Mortar team against infantry behind cover, compared with a rifle squad.

**Client:**
- `cardText.test.ts`, `unitLooks.test.ts`;
- `effects.test.ts` (the lob flies `flight`);
- `tools.test.ts` (the emplacement drag sends the right `Deploy`);
- `bank.test.ts` (passes with the new cues).

## Verification

- **Run myself:** `npm run test:fast` and `npm run lint`. Then `npm run build` and screenshot both units in the client: placement drag, arc wedge, gun look, lob arc (memory: user plays `client/dist`).
- **Tuning runs** (harness):
  ```
  cargo run -p harness --release -- battle --content content --map content/maps/river-town.json \
    --mission content/debug/river-town-at-gun.json --seeds 1..20 --ledger
  cargo run -p harness --release -- sweep ... --vary weapons.mortar.range=250,300,350 --watch mortar_team
  ```
  Aim for:
  - an AT gun facing a tank column outtrading two AT teams for its cost;
  - a flanked or shelled AT gun dying;
  - a mortar team pinning infantry behind houses without killing its own side.
- **Groups to name for the user to run:**
  - `test:determinism`: hash, shells, new order variant;
  - `test:slow` and `test:river`: combat and River town's shop;
  - `check:missions`: schema, shop lists;
  - `test:e2e`: deploy tool, HUD.

## Later (not in this plan)

- The enemy commander fielding either unit.
- Re-facing an AT gun in prep without selling it.
- A crew that bails out of a destroyed gun.
- Shells from the mortar that wear structures (`structureDamage`).
- Counter-battery against mortars.

## As built (2026-12-08)

What differs from the decisions above, and why:

- **The mortar fires every 8 s for 30 damage**, not every 4 s for 80. At 80 every 4 s one team killed about 100 soldiers a battle (79.5 per 100 cp; the MG team 14, rifles 4.5): attacking squads bunch, and a shell aimed at a soldier lands among them. At 30 (four hits to kill) every 8 s it's 9.5 per 100 cp, and the example defense with one team added wins 9 of 20 on the tanks mission against 8 without (`content/debug/river-town-mortar.defense.json`, seeds 1–20). 35 gave 17.7; 25 and 30 play the same (both take four hits).
- **The AT gun is as built.** Two guns in place of the example's two AT teams win 9 of 20 against 8, kill 28 tanks against 25, and score the same per cost (6.5 per 100 cp against 6.4; `content/debug/river-town-at-gun.defense.json`). Most guns die by the end: infantry flanks them.
- **A gun's selection** has no Hold/Advance/Assault, its hint says "Delete sells it", and the shop item's `shape` is `gun` ("press where it stands, drag the way it faces"). Its card says "1 gun", "Never moves once placed", "Only 60° ahead".
- **No change to `--respond`**: its reserve is a list of squads the file names, so an AT gun is there only if someone lists it, and then its order is refused.
- **The balance suite's single-unit check** (`harness/src/balance.rs`) now includes the mortar team; the AT gun can't hold a zone, which every squad of that defense does.
- **`content/debug/river-town-tanks.json`** sells both, for the debug defenses above.
- **Not done:** the slow scenario tests (the harness runs above stand in for them for now), the gun's field of fire while it's selected (only while it's placed), and a mortar sound of its own (it uses the autocannon's).
- **The mortar is set up before it fires** (asked for after the first build): a weapon field `setUp` (8 s), a `mounts` store in `Combat` (per gunner, the tick it's ready; moving packs it up), the snapshot's agent style bits 13–14 (none, setting up, set up; layout v13), and the client's `MountLayer` drawing it on the ground. A team placed in prep sets up in prep, so the battles above didn't change.
- **The AT gun is drawn larger**: radius 1.3 m (was 1.0) and a barrel of 5 turret radii (was 3.2). Its battles didn't change either.
