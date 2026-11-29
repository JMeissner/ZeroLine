# Content

Game data, read by the simulation. Every file is validated when a simulation starts (`Sim::new`); a broken value stops it with a message that names the file's entry and the problem, one per line:

```
unit "light_armor": speed must be positive, got 0
weapon "smg": accuracy far (0.5) is above near (0.4)
movement class "vehicle": cost of road must be between 0.25 and 10, got 0
```

| File | Holds |
|---|---|
| `units.json` | The unit definitions: a list of `{ id, name, squadSize, speed, movement, radius, health, armor, sight, weapon, nerve, cover, garrison }` |
| `weapons.json` | The weapons units carry: range, rate, accuracy, damage, penetration, suppression |
| `movement.json` | Movement classes (a cost per kind of ground) and steering tuning |
| `combat.json` | How seeing and fighting work: what blocks sight, cover per ground, hills, suppression, blasts |
| `behavior.json` | How squads react to fire: morale, breaking and rallying, contact, the cover search |
| `maps/*.json` | Maps, written by `harness import-map` from `maps-src/` (see `maps-src/README.md`). Don't edit by hand |
| `debug/river-crossing.json` | The demo scenario: squad groups on River town, 3,000 agents; they advance, fight, break and rally |
| `debug/river-battle.json` | A smaller battle at Town bridge: 74 defenders (rifle squads garrisoning the Town hall, Inn and Bakery, MG teams at the bridge exit, AT teams behind) against a 162-soldier assault over the bridge. For tests and `harness battle` |
| `debug/river-crossing.commands.json` | Its command log: defenders into the Town hall at tick 100, a move at 200, an assault at 300, Town bridge blown at 400, Mill bridge at 800 |

The simulation reads the five files together as one `ContentDef` (`{ units, weapons, movement, combat, behavior }`). Tools assemble it from the files: the client in `client/src/app/start.ts`, the harness from `--content <dir>`, the determinism script in `scripts/determinism.mjs`.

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
| `nerve` | How well the squad takes losses and fire: its morale losses are divided by it | 0.1–10 |
| `cover` | How far a soldier looks for a spot with cover when his squad stops, m. 0: he doesn't (vehicles) | 0–30 |
| `garrison` | Whether the squad can be ordered into a building | |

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

**Hit chance** = `lerp(near, far, distance / range) × (1 − cover) × (1 − suppression.accuracy × shooter's suppression) × movingAccuracy if the shooter moves`, at most 0.95. `cover` is the target's ground's cover, plus `suppression.proneCover` if the target is pinned. A shot's suppression is `weapon suppression × (1 − cover)`, hit or miss: cover stops near misses too (and a ford, exposed, rattles more). The time between shots grows with the shooter's suppression (`× (1 + suppression.fireRate × s)`) and varies by ±15 %, so volleys don't line up. A pinned soldier, or one whose squad is routed, starts no shot.

## Combat rules (`combat.json`)

| Field | Meaning |
|---|---|
| `blocksSight` | Per kind of ground: `true` where nobody sees (or shoots) through. Forest and buildings in the slice. A soldier at the edge of a wood sees out and is seen; one cell deeper, he's hidden |
| `cover` | Per kind of ground: how much harder a soldier standing there is to hit (0.4 = 40 % fewer hits). Negative is exposed: a soldier in a ford is easier to hit. −1–0.9 |
| `hill` | `{ sight, range }`: factors for a squad looking from, or a soldier firing from, a hill. 1–2 |
| `suppression` | `{ recovery, accuracy, fireRate, speed, suppressed, pinned, proneCover }`: recovery per second; what a suppression of 1 does to hit chance, time between shots and speed; from `suppressed` a soldier is drawn as suppressed (visual only); from `pinned` he keeps his head down (doesn't move or start a shot, unless his squad runs) and gets `proneCover` on top of his ground's. `0 < suppressed < pinned ≤ 1`, prone cover 0–0.9 |
| `movingAccuracy` | Hit chance factor while moving, 0–1 |
| `scanInterval` | Seconds between a squad's searches for target squads |
| `demolition` | `{ damage, suppression, margin }`: the blast of a blown bridge or building, which hits everyone within its area plus `margin` m |

Suppression is a number per soldier, 0–1. "Suppressed" and "pinned" are derived from it, never stored.

## Behavior and morale (`behavior.json`)

| Field | Meaning |
|---|---|
| `morale.casualty` | Morale a squad loses when all of it is killed: each death costs `casualty / squadSize` |
| `morale.suppression` | Morale lost per second at full mean suppression |
| `morale.recovery` | Morale gained per second while the squad's mean suppression is below `morale.calm`. A squad falling back or routed recovers only once no enemy squad is in its sights, so it runs before it rallies |
| `morale.garrison` | × on the losses of a squad with soldiers in a building (walls steady nerves), 0–1 |
| `morale.cascade` | `{ radius, shock }`: a squad that breaks costs every friendly squad within `radius` m `shock` morale, at most once per tick |
| `fallBack` | `{ below, seconds }`: below this morale a squad falls back to its side's rally point, still firing, for at least `seconds` |
| `break` | `{ below }`: below this morale it breaks and runs |
| `rout` | `{ seconds, speed }`: a broken squad runs for at least `seconds`, at `speed` × its unit's speed, ignoring suppression and pinning, and doesn't fire |
| `rally` | The morale at which a falling-back or broken squad goes back to its order. `0 < break < fallBack < rally ≤ 1` |
| `contact` | `{ suppression, memory }`: an advancing squad stops to fight when one of its soldiers has a target, or its mean suppression reaches `suppression` (shot at by someone it can't see); it goes on `memory` seconds after that ends |
| `cover.distance` | The cover search: a cell scores `cover − distance × meters away` |

**Morale** is one number per squad, 0–1, starting at 1. Losses (casualties, suppression, a neighbor breaking) are divided by the unit's `nerve`.

**The squad state machine.** A squad's order is the intention (`hold`, `moveTo`, `assault`, `garrison`); its state is how it carries it out: holding, advancing, in contact, assaulting, falling back, routed. Morale below `break` routs it, below `fallBack` sends it back; both last a minimum time and end once morale is back up to `rally`, and the squad returns to its order. An advance (`moveTo`) stops on contact; an assault doesn't. A garrison walks to the building and holds once every soldier sits or no seat is left.

**Soldiers.** When its squad stops, a soldier picks a post: the best-scoring cell within his unit's `cover` m (where he stands, if that's his own cell), and keeps it until the squad moves again. A garrisoning soldier at a door takes the lowest free seat (seats are spread round the walls; the map gives each building `capacity` of them). A seated soldier with nothing to shoot at moves to a free seat nearer the enemy his squad fights, so a garrison refills the wall it fights from. A building held by the other side has no free seats.

**Who wins.** A battle is over when a side has no soldiers, or only routed squads (`harness battle` and the tests use this rule; otherwise it's a draw when the time is up).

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

`count` squads of `unit` are placed on free cells around `at` (meters), squad by squad, on ground the unit's class can enter and connected to `at`. `order` is `{ "kind": "hold" }` (the default), `{ "kind": "moveTo", "to": … }` (advance), `{ "kind": "assault", "to": … }` or `{ "kind": "garrison", "building": <destructible index> }` (a standing building; the unit must be able to garrison). Squads sent to the same point share one flow field and spread into a formation around it.

A setup also needs each side's rally point, where falling-back and broken squads go, on ground every movement class can enter:

```json
"rally": { "defender": { "x": 150, "y": 201 }, "attacker": { "x": 600, "y": 201 } }
```

A command log is a list of `{ "tick": t, "command": … }`; each command goes into the step that starts at tick `t`.
