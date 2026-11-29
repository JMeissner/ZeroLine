# Content

Game data, read by the simulation. Every file is validated when a simulation starts (`Sim::new`); a broken value stops it with a message that names the file's entry and the problem, one per line:

```
unit "light_armor": speed must be positive, got 0
movement class "vehicle": cost of road must be between 0.25 and 10, got 0
```

| File | Holds |
|---|---|
| `units.json` | The unit definitions: a list of `{ id, name, squadSize, speed, movement, radius }` |
| `movement.json` | Movement classes (a cost per kind of ground) and steering tuning |
| `maps/*.json` | Maps, written by `harness import-map` from `maps-src/` (see `maps-src/README.md`). Don't edit by hand |
| `debug/river-crossing.json` | The M3 demo scenario: squad groups on River town, 3,000 agents |
| `debug/river-crossing.commands.json` | Its command log: a move at tick 200, Town bridge blown at 400, Mill bridge at 800 |

The simulation reads `units.json` and `movement.json` together as one `ContentDef` (`{ units, movement }`). Tools assemble it from the two files: the client in `client/src/app/start.ts`, the harness from `--content <dir>`, the determinism script in `scripts/determinism.mjs`.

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

Units don't have a side; a setup says which side each squad fights on. Weapons and health arrive in M4.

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
