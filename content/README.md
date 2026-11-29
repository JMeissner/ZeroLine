# Content

Game data, read by the simulation. Every file is validated when a simulation starts (`Sim::new`); a broken value stops it with a message that names the file's entry and the problem, one per line:

```
unit "light_armor": speed must be positive, got 0
weapon "smg": accuracy far (0.5) is above near (0.4)
movement class "vehicle": cost of road must be between 0.25 and 10, got 0
```

| File | Holds |
|---|---|
| `units.json` | The unit definitions: a list of `{ id, name, squadSize, speed, movement, radius, health, armor, sight, weapon }` |
| `weapons.json` | The weapons units carry: range, rate, accuracy, damage, penetration, suppression |
| `movement.json` | Movement classes (a cost per kind of ground) and steering tuning |
| `combat.json` | How seeing and fighting work: what blocks sight, cover per ground, hills, suppression, blasts |
| `maps/*.json` | Maps, written by `harness import-map` from `maps-src/` (see `maps-src/README.md`). Don't edit by hand |
| `debug/river-crossing.json` | The demo scenario: squad groups on River town, 3,000 agents; with M4 they fight |
| `debug/river-battle.json` | A smaller battle at Town bridge (74 defenders, 162 attackers), for tests and `harness battle` |
| `debug/river-crossing.commands.json` | Its command log: a move at tick 200, Town bridge blown at 400, Mill bridge at 800 |

The simulation reads the four files together as one `ContentDef` (`{ units, weapons, movement, combat }`). Tools assemble it from the files: the client in `client/src/app/start.ts`, the harness from `--content <dir>`, the determinism script in `scripts/determinism.mjs`.

## Ids

Entries are named by `id`: `snake_case`, unique within the file. Other files refer to them by id (`"movement": "foot"`); the simulation turns ids into indexes in file order, so reordering a file changes nothing but those indexes.

## Units (`units.json`)

| Field | Meaning | Range |
|---|---|---|
| `id`, `name` | How content and the UI name it | non-empty |
| `squadSize` | Soldiers (or vehicles) per squad | 1–50 |
| `speed` | Speed on open ground, m/s | > 0 |
| `movement` | A movement class `id` | must exist |
| `radius` | Body radius, m: how much room it takes (separation, drawing) | 0.1–5 |
| `health` | Hit points of one soldier (or vehicle) | > 0 |
| `armor` | 0 soft (infantry), 1 light armor. Only weapons with `penetration ≥ armor` hurt it | 0–3 |
| `sight` | How far the squad sees, m | 1–500 |
| `weapon` | A weapon `id`; every soldier of the squad carries it. Its range must not exceed `sight` | must exist |

Units don't have a side; a setup says which side each squad fights on.

## Weapons (`weapons.json`)

| Field | Meaning | Range |
|---|---|---|
| `id`, `name` | How content and the UI name it | non-empty |
| `range` | The farthest it hits, m | 1–500 |
| `interval` | Seconds between shots | ≥ 0.05 (one tick) |
| `aim` | Seconds before the first shot at a new target | ≥ 0 |
| `accuracy` | `{ near, far }`: hit chance at point blank and at full range, linear in between | 0–1, near ≥ far |
| `damage` | Damage of one hit | > 0 |
| `penetration` | The heaviest armor it hurts. A weapon never targets what it can't hurt | 0–3 |
| `suppression` | What one shot adds to its target's suppression, hit or miss | 0–1 |
| `prefers` | `infantry` or `armor`: what it picks first (a squad of the other kind counts as twice as far) | |
| `look` | `bullet`, `rocket` or `shell`: how the client draws its shots | |

**Hit chance** = `lerp(near, far, distance / range) × (1 − cover of the target's ground) × (1 − suppression.accuracy × shooter's suppression) × movingAccuracy if the shooter moves`, at most 0.95. The time between shots grows with the shooter's suppression (`× (1 + suppression.fireRate × s)`) and varies by ±15 %, so volleys don't line up.

## Combat rules (`combat.json`)

| Field | Meaning |
|---|---|
| `blocksSight` | Per kind of ground: `true` where nobody sees (or shoots) through. Forest and buildings in the slice. A soldier at the edge of a wood sees out and is seen; one cell deeper, he's hidden |
| `cover` | Per kind of ground: how much harder a soldier standing there is to hit (0.4 = 40 % fewer hits). Negative is exposed: a soldier in a ford is easier to hit. −1–0.9 |
| `hill` | `{ sight, range }`: factors for a squad looking from, or a soldier firing from, a hill. 1–2 |
| `suppression` | `{ recovery, accuracy, fireRate, speed }`: recovery per second, and what a suppression of 1 does to hit chance, time between shots and speed |
| `movingAccuracy` | Hit chance factor while moving, 0–1 |
| `scanInterval` | Seconds between a squad's searches for target squads |
| `demolition` | `{ damage, suppression, margin }`: the blast of a blown bridge or building, which hits everyone within its area plus `margin` m |

Suppression is a number per soldier, 0–1. Statuses like "pinned" are derived from it (M5).

## Movement classes and ground costs (`movement.json`)

A movement class gives a cost for each kind of ground: `open`, `road`, `forest`, `water`, `ford`, `hill`, `bridge`, `rubble` (a destroyed building), `building`. Every kind must be listed.

A cost is **seconds per meter relative to open ground**: `1` is the unit's own speed, `2` half of it, `0.7` faster (vehicles on roads). `"impassable"` means the class can't go there. Open ground must be passable. Other costs are 0.25–10.

The same number drives both:
- **pathing**: flow fields prefer cheap ground, so vehicles take roads and go round forest, and foot soldiers cross the ford where vehicles can't;
- **speed**: on a cell with cost 2.5 (foot in the ford) a soldier moves at speed / 2.5.

Ground changes during a battle: a blown bridge leaves `water` (or whatever is under it), a destroyed building `rubble`. Fields of the classes whose costs changed are rebuilt.

## Steering (`movement.json`)

| Field | Meaning |
|---|---|
| `turnRate` | How fast an agent turns, rad/s |
| `separationGap` | Room kept between two bodies, m (they push apart closer than `rA + rB + gap`) |
| `separationStrength` | Push speed between two agents at the same spot, m/s (a faster unit pushes at its own speed) |
| `spacing` | Distance between the soldiers of a squad that has arrived, m. Wider bodies use `2 × radius + gap` |
| `lookahead` | How many cells ahead along the flow field an agent aims, so paths aren't gridded (1–16) |
| `wadeSpeed` | Speed of an agent stranded on ground its class can't enter (a bridge blown under it), m/s |

## Setups (`debug/*.json`)

A setup is a list of squad groups:

```json
{ "unit": "rifle_squad", "side": "attacker", "at": { "x": 524, "y": 52 }, "count": 50,
  "order": { "kind": "moveTo", "to": { "x": 330, "y": 60 } } }
```

`count` squads of `unit` are placed on free cells around `at` (meters), squad by squad, on ground the unit's class can enter and connected to `at`. `order` is `{ "kind": "hold" }` (the default) or `moveTo`. Squads sent to the same point share one flow field and spread into a formation around it.

A command log is a list of `{ "tick": t, "command": … }`; each command goes into the step that starts at tick `t`.
