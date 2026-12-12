# Content

Game data, read by the simulation. Every file is validated when a simulation starts (`Sim::new`); a broken value stops it with a message that names the file's entry and the problem, one per line:

```
unit "apc": speed must be positive, got 0
weapon "smg": accuracy far (0.5) is above near (0.4)
movement class "vehicle": cost of road must be between 0.25 and 10, got 0
```

| File | Holds |
|---|---|
| `units.json` | The unit definitions: a list of `{ id, name, squadSize, speed, movement, radius, health, armor, sight, weapon, nerve, cover, garrison, mobility?, crew?, cost }` |
| `weapons.json` | The weapons units carry: range, rate, accuracy, damage, penetration, suppression |
| `movement.json` | Movement classes (a cost per kind of ground) and steering tuning |
| `combat.json` | How seeing and fighting work: what blocks sight, cover per ground, hills, suppression, blasts |
| `behavior.json` | How squads react to fire: morale, breaking and rallying, contact, the cover search |
| `structures.json` | What the player can build: sandbags, roadblocks, trenches, dragon's teeth, barbed wire, minefields, AT mines, the abilities' buildings (artillery gun, drone station, air control post, helipad), the observation post and the air search radar |
| `orders.json` | The limits of the player's orders: how big a zone may be |
| `territory.json` | How sectors are taken, what supply does, and the attacker's momentum |
| `doctrines.json` | How the enemy commander plays (*Steamroller*): gathering, launching, the reserve, scoring targets, shelling |
| `abilities.json` | What a side can call in during the assault: an artillery barrage, a recon drone, an air strike, built from four primitives |
| `air.json` | What flies (plan M18): how far a side sees aircraft, how a damaged carrier's bombs scatter, how long a downed one falls, and every aircraft kind (the bomber, the recon drone, the attack jet, the cruise missile, from plan M21 the AWACS, the fighter and the loitering munition, and from plan M22 the gunship, the transport helicopter and the transport plane) |
| `missions/river-town.json` | The River town mission: the player defends; prep with a 2,000 budget west of the river, then four waves, 90 s apart, commanded by *Steamroller*, which has artillery; the player has all three abilities |
| `missions/river-town.defense.json` | A full defense of River town as a command log (bought in prep, then `startAssault` at tick 600): every crossing held, rifle squads in the Town hall, Inn, Bakery and Mill. For tests and the determinism check (the example defense is what `harness battle --defense` and the balance suite measure) |
| `missions/river-town.defense-reserve.json` | The same units and structures, with the rifle squads of the North crossing, Mill bridge and ford lines taken out as a mobile reserve waiting in Old town, and a zone for it behind each crossing. With `river-town.respond.json` (`harness battle --respond`): a defense that reads the reports; with `river-town.respond-shells.json`, one that also shells each gathering |
| `missions/river-town.abilities.json` | The full defense, then the player's barrage, drone and air strike in the assault. For tests and the determinism check |
| `maps/*.json`, `maps/*.drawing.json`, `maps/*.svg` | Maps, built by `harness map build` from `maps-src/` (see `maps-src/README.md`): the simulation's grids, how the map looks, and its picture. Don't edit by hand |
| `map-style.json` | What each kind of map feature becomes in the simulation's grid and how it looks (after MapTiler Basic): area, line and road kinds, lane widths, contour lines, building and bridge looks and defaults, label sizes, minimum widths, and `lint`: the gameplay warnings' thresholds (`sectorCover`, `entryToRally`, `entryToDeploy` m, and the `vehicleClass` every sector must be reachable by), set from River town. Read by `harness map` and the editor |
| `shipped.json` | `{ "maps": ["river-town"] }`: the maps that ship with the game. The map editor hides them and refuses their names; their missions sit directly in `missions/` |
| `missions/starter.json` | The template of a map's first mission (the editor's Test play, *New mission*, `harness mission new`): briefing, budget, what's for sale, the doctrine, the waves (per wave, the groups each entry sends), abilities, `hold` (seconds) and the score |
| `missions/<map>/<id>.json` | A mission for a map made in the editor (`maps-src/<map>.map.json`): the folder names the map. `<id>.example.json` beside it is its example defense. The game lists them under **Your maps** |
| `missions/mission.schema.json` | The mission format as a JSON Schema, generated from the setup types by `harness mission schema`; `check:missions` fails when it's out of date |
| `fonts/` | Noto Sans, the font map labels are set in (OFL; `OFL.txt`) |
| `debug/river-crossing.json` | The demo battle (starts in the assault): squad groups on River town, 3,000 agents; they advance, fight, break and rally |
| `debug/river-battle.json` | A smaller battle at Town bridge: 74 defenders (rifle squads garrisoning the Town hall, Inn and Bakery, MG teams at the bridge exit, AT teams behind) against a 162-soldier assault over the bridge. For tests and `harness battle` |
| `debug/river-crossing.commands.json` | Its command log: defenders into the Town hall at tick 100, a move at 200, an assault at 300, Town bridge blown at 400, Mill bridge at 800 |
| `debug/river-breach.json` | A breach (starts in the assault): one rifle squad holds North crossing, `river-battle`'s defense holds Town bridge, and eight waves of rifle squads come over North bridge every 60 s. North crossing falls; later waves come out of it, and faster. For tests, the determinism check and `?mission=river-breach` |
| `menu.json` | The menu's hand-written copy, read by the client only (the sim never sees it): the title's tagline and backdrop, and which missions the list shows, in order, with their question, length and enemy. See *The menu* below |
| `missions/<id>.example.json` | A mission's example defense (a `Defense`: zones, squads, structures), loaded by prep's **Load example defense**. The button shows only for a mission that has one. A line is `{ structure, from, to }` (cells, any angle); a fixed shape `{ structure, at, turned }`. The older `{ structure, at, turned, length }` for a line still loads: along x from `at` (y when turned) |
| `missions/river-town.example.json` | River town's (M11.2): a line with an MG team behind sandbags at each crossing and at the ford, two AT teams on the Main road behind the Town bridge, a minefield at the Town bridge's west exit, rifle squads in the Town hall, the Mill and the West road village, and a reserve of two rifle squads behind Old town. `harness battle --defense` plays it; it's what the balance suite measures |
| `missions/river-town.example.respond.json` | The example's reserve and barrage for `harness battle --respond`: the reserve goes to the West road village when the enemy masses on North crossing or West road, and the barrage goes to every gathering |
| `missions/river-town-tutorial.json` | The tutorial's mission (M12), not in the list: *Hold the line* for 5 minutes with a 1,200 budget and three small pushes (North road, then Main road with an APC, then the Forest track); the mission places the player's gun, drone station and air control post in West road. At the script's seed the first push masses on North crossing at once and takes it at about 3:20 |
| `missions/river-town-tutorial.defense.json` | What the tutorial's locked prep steps place (a `Defense`): a rifle squad and an MG team by the Town bridge, an AT team on the Main road, a rifle squad in the Town hall, engineers wiring the North bridge, one sandbag position. `harness battle --defense` and the tutorial's river test play it |
| `missions/river-town-tutorial.commands.json` | A command log for the tutorial: the assault started after 30 s of prep, the barrage, drone and air strike on the gathering about 70–90 s in, and a rifle squad's assault on North crossing at 3:40, about when a player following the cards sends them |
| `tutorial.json` | The tutorial's script, read by the client only: see *The tutorial* below |
| `missions/{linthal,hochdorf}/air.json`, `air.example.json` | *Skies over Linthal* and *Skies over Hochdorf* (plan M23): the `hold` missions with an air war. The attacker gets aircraft from posts of its own and AA that escorts its pushes; the player gets the AA units, the radar, the helipad and more air abilities, and a larger budget; what is left of it scores nothing. The examples are `hold`'s with AA teams, a Flak tank and more. The `hold` missions are unchanged |
| `debug/river-town-air.commands.json` | A command log for it: `river-town.defense.json` with two AA teams, a Flak tank and a radar. For `test:determinism` (the commander's air war, plan M23) |
| `debug/river-town-axis-{north,main,forest}.json` | *Hold the line* with every wave from one entry (North road, Main road, Forest track): "every sector can be the main axis" as three sweeps. Regenerate them when `river-town.json` changes (a harness test checks they match) |
| `debug/river-town-air.json`, `debug/river-town-air.defense.json` | *Hold the line* with air on the attacker's side (the air strike and drone from its own post and station, *Broad front*, a Flak tank and a SAM carrier in the first wave) an air search radar for the attacker (plan M19), and the four AA units, the SAM battery and the radar for sale; both sides may cast the strike family (plan M20), and the defender the AWACS, the loitering munition and fighter cover (plan M21) and the gunship, the airlift and the paratroopers (plan M22; others make room for them, at nine abilities a side); the defense is the example's plus an AA team at two crossings, a Flak tank, a SAM carrier, an AA gun, a SAM battery, a radar and a helipad. For `harness battle --ledger` (the air and anti-air rows) and `river_air.rs`; `?mission=river-town-air` plays it (its defense is the example) |
| `debug/river-air.json` | A small battle at Town bridge (starts in the assault) with AA and an air search radar on both sides and the player's air strike, drone and (plan M20) rocket strike, guided bomb and cruise missile, and (plan M21) the AWACS, the armor radar sweep, the loitering munition and fighter cover: `?mission=river-air` shows AA fire, a shoot-down and a crash, and the strike family against the enemy's Flak tank and SAM carrier |
| `debug/river-helicopters.json`, `debug/river-helicopters.commands.json` | A small battle at Town bridge (starts in the assault) with the player's helipad and air control post and the gunship, the airlift and the paratroopers (plan M22), against machine guns only: `?mission=river-helicopters`. The log casts all three (`test:determinism`) |
| `debug/river-town-endless.json` | A test of the commander over generated waves (`attack.generate`, 24 waves from three entries): *Recon in force* until wave 2, then a pool of every doctrine. Run with `harness battle --ai` to see what it played and why |

The simulation reads the ten files together as one `ContentDef` (`{ units, weapons, movement, combat, behavior, structures, orders, territory, doctrines, abilities }`). Tools assemble it from the files: the client in `client/src/app/start.ts`, the harness from `--content <dir>`, the determinism script in `scripts/determinism.mjs`.

## The menu (`menu.json`)

```json
{
  "title": {
    "tagline": "Build a defense, watch thousands of soldiers fight it out, and step in when it cracks.",
    "backdrop": { "src": "backdrops/title.webp", "focus": "70% 50%", "caption": "Behind the menu: River town, minute 1 of the crossing." }
  },
  "missions": [
    { "id": "river-town", "question": "Where do you hold the river?", "length": "10–20 minutes",
      "enemy": "Steamroller: masses, then pushes one sector at a time" }
  ]
}
```

- `missions` lists the missions the list shows, in order; each `id` must be one the client bundles (`client/src/app/start.ts`). The name, objective, brief, budget and abilities come from the mission's own file.
- **The title's backdrop is one picture.** `src` is a path under `client/public/` (served next to `index.html`). To swap it, drop in a new file and change `src`, or overwrite `client/public/backdrops/title.webp`. `focus` is the CSS `object-position`, so a new picture can keep its subject clear of the menu on the left. `caption` is optional.
- The first backdrop is the game's own battlefield: `npm run capture:backdrop` (after `npm run build`) runs the `river-crossing` battle at 4x to minute 1 with no UI and saves the picture. Re-run it only when the old one stops looking like the game.

## The tutorial (`tutorial.json`)

The guided first mission (M12), read by the client only (`client/src/app/tutorial/script.ts`, which checks every name in it against the content, River town and the missions; a bad name fails the client's tests). The sim never sees it: the tutorial pauses, speeds up and gates the player's commands on the client.

```json
{ "mission": "river-town-tutorial", "seed": 26, "next": "river-town",
  "steps": { "prep": [ … ], "assault": [ … ], "debrief": [ … ] } }
```

- `mission`: the mission it plays (one the client bundles); `seed`: its battle's seed, so each lesson comes on cue (the enemy's first target depends on the seed only, not on the defense); `next`: the mission the last card offers (**Play Hold the line**).
- `steps`: the cards in order, by stage. The debrief's come after the battle ends, whenever that is.

A step:

```json
{ "id": "barrage",
  "text": "Pick the Artillery barrage and click on the gathering. The shells land after a short warning.",
  "show": [{ "kind": "ui", "anchor": "ability.artillery_barrage" }, { "kind": "massing" }],
  "act": { "kind": "do", "order": { "kind": "useAbility", "ability": "artillery_barrage" },
           "hint": "Pick Artillery barrage, then click on the gathering.", "others": "drop" },
  "then": { "until": { "kind": "impacts" }, "max": 20, "watch": 6, "pace": "fast" } }
```

| Field | Meaning |
|---|---|
| `id` | Unique; the e2e test answers each card by it |
| `text` | The card, by hand: one idea, two sentences at most, the HUD's words. At most 240 characters |
| `show` | What the card points at: each is a hole in the dim, and the camera goes to the first on the map. `{ kind: "ui", anchor }` (an element's `data-tutorial`: `budget`, `intel`, `start`, `clock`, `sectors`, `supplies`, `abilities`, `speed`, `radio`, `objective`, `squad`, `medal`, `timeline`, `next`, `palette.<unit or structure id>`, `ability.<ability id>`), `{ kind: "sectors", sectors: [names] }`, `{ kind: "bridge", bridge }`, `{ kind: "building", building }`, `{ kind: "point", at: { x, y } }` (m), `{ kind: "squad", unit?, status? }` (the player's first such squad), `{ kind: "massing" }` (the last gathering reported), `{ kind: "lost" }` (the sector lost last) |
| `when` | Optional: the step is skipped unless this holds when it's reached (a sector lost to retake, a bridge wired to blow) |
| `act` | `"read"` (Next), `"end"` (the last card, no Next), or `{ kind: "do", order, hint, others }`: the card waits for the order. `others: "drop"` (default) locks the screen to the holes and drops any other command, showing `hint`; `"pass"` lets other commands through. If the sim refuses the order, the card comes back with its reason |
| `then` | Optional, after the act: the battle runs until `until` holds or `max` game seconds pass (`max` is required, so no step dead-ends), then `watch` seconds at 1x (default 0) before the next card. `pace`: `fast` (8x, the default) or `player` (the player's speed; the card is down) |

**Orders** (`act.order`): `{ kind: "deploy", unit, in?, building? }`, `{ kind: "build", structure, in? }`, `{ kind: "wire", bridge }`, `{ kind: "blow", bridge }`, `{ kind: "startAssault" }`, `{ kind: "useAbility", ability, in? }`, `{ kind: "advance" | "assault", in? }`. `in` is a sector's name, or `"the lost sector"`. A unit or structure must be for sale in the mission.

**Facts** (`when`, `then.until`): `{ kind: "report", report: "massing" | "attacking", sector? }` (the enemy's last report), `{ kind: "sectorTaken", by: "attacker" | "defender", sector? }` (during the wait), `{ kind: "squadStatus", status }` (one of the player's squads, e.g. `pinned`), `{ kind: "wired", bridge }`, `{ kind: "impacts" }` (the step's own cast has landed), `{ kind: "arrived" }` (the squad the step ordered got there), `{ kind: "sectorLost" }`, `{ kind: "ownSquads", unit? }`, `{ kind: "resolved" }`, `{ kind: "not", fact }`, `{ kind: "all", facts: [ … ] }`.

## Ids

Entries are named by `id`: `snake_case`, unique within the file. Other files refer to them by id (`"movement": "foot"`); the simulation turns ids into indexes in file order, so reordering a file changes nothing but those indexes.

## Units (`units.json`)

| Field | Meaning | Range |
|---|---|---|
| `id`, `name` | How content and the UI name it | non-empty |
| `squadSize` | Soldiers (or vehicles) per squad | 1–50 |
| `speed` | Speed on open ground, m/s | > 0 |
| `movement` | A movement class `id` | must exist |
| `radius` | Body radius, m: how much room it takes (separation, drawing). The largest of all units sizes the spatial hash and the separation queries, so a unit larger than every other (today 1.5 m) changes how every battle plays, even where it isn't used | 0.1–5 |
| `health` | Hit points of one soldier (or vehicle) | > 0 |
| `armor` | 0 soft (infantry), 1 light armor (the APC, `apc`), 2 heavy (the tank, `tank`). Only weapons with `penetration ≥ armor` hurt it; blasts (abilities, mines, shells) hurt everyone | 0–3 |
| `sight` | How far the squad sees, m | 1–500 |
| `weapon` | A weapon `id`; every soldier of the squad carries it. Its range may reach past `sight`: a squad fires at what its side sees, so a sniper team (300 m rifle, 140 m sight) needs others to spot for it | must exist |
| `nerve` | How well the squad takes losses and fire: its morale losses are divided by it | 0.1–10 |
| `cover` | How far a soldier looks for a spot with cover when his squad stops, m. 0: he doesn't (vehicles) | 0–30 |
| `garrison` | Whether the squad can be ordered into a building | |
| `wires` | Whether the squad can wire a bridge for demolition (engineers). Default false | |
| `mobility` | `{ "kind": "mobile" }` (the default), or `{ "kind": "emplaced", arc, shield }`: placed in prep at a point facing a way (`Place` `emplacement`, a defense's `{ "kind": "emplacement", at, toward }`) and never moved again: every order that would move it is refused, it's never pushed, and broken it falls silent where it stands. It fires only within `arc`° of where it faces (the whole traverse), and its `shield` is cover against weapon fire from inside that arc (blasts ignore it: flank it or shell it). It can't garrison, wire or build, nor be in a setup's squads or an attack wave (the AT gun, `at_gun`) | arc 1–360, shield 0–0.9 |
| `crew` | `{ "kind": "all" }` (the default: every soldier carries the weapon), or `{ "kind": "served", guns }`: only the squad's first `guns` living soldiers fire it, the rest serve it, the next takes over when a gunner falls, and it fires `squadSize ÷ alive` times slower short-handed (the mortar team: one tube, a crew of three) | guns 1–`squadSize` |
| `cost` | What one squad costs: from the budget in prep, in Supplies during the assault (plan M24) | 0–100,000 |
| `recruit` | Optional (plan M24): `{ "cooldown" }`, seconds from one squad of it bought in the assault to the next (none without it) | 0–600 |

Units don't have a side; a mission says which side each squad fights on.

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
| `prefers` | `infantry` or `armor`: what it picks first; every squad of that kind comes before any of the other | |
| `picks` | `nearest` (the default) or `valuable`: among the squads of the kind it prefers, the nearest first, or the one worth most per soldier first (its unit's `cost ÷ squadSize`: an AT team before an MG team before riflemen), then the nearest. A soldier aimed at a squad worth less turns to the better one when his next shot comes due | |
| `calibre` | `small` (rifles, MGs), `heavy` (heavy MGs, snipers) or `explosive` (cannon, rockets): which of `combat.json`'s `cover` tables its target gets | |
| `look` | `bullet`, `rocket`, `shell` or `lob` (a mortar's shell, high on an arc for its flight): how the client draws its shots | |
| `blast` | Optional `{ radius, damage, suppression, scatter }`: its shell bursts where it lands, on the target on a hit and up to `scatter` m off it on a miss, as a blast on everyone within `radius` (friends too, `blastCover` and trench channels as for an impact). The direct hit still does `damage`. It wears down no structure | radius 0.5–20 m, damage 0–10,000, suppression 0–1, scatter 0–50 m |
| `trajectory` | `{ "kind": "direct" }` (the default), or `{ "kind": "arc", minRange, flight }`: lobbed (the mortar). It needs no line of fire, only that its side sees the target, never fires nearer than `minRange` m, nor at a squad its own side stands within `blast.radius + blast.scatter` of. A hit lands on the target's spot when fired, a miss within `scatter` of it; the shell is in the air for `flight` s and then does only its `blast`: it needs one, and its `damage` and `suppression` must be 0. Cover doesn't lower its hit chance (the blast's cover still counts) | minRange 0 to below `range`, flight 0.1–60 s |
| `setUp` | Seconds its soldier stands still setting it up before it fires (the mortar, 8). Moving packs it up again, and setting up starts over; a served crew's next gunner sets it up anew. The client draws it on the ground while it's set up or being set up. Default 0: it fires as it is | 0–120 s |
| `salvo` | Optional `{ rounds, reload }`: it fires in salvos (the rocket truck's rockets): `rounds` shots `interval` apart, then nothing for `reload` s (±15 %), whatever it aims at and whether it moves or not. `reload` must be longer than `interval` | rounds 1–100, reload 0.1–600 s |
| `targets` | What it fires at (plan M18): `"ground"` (the default), `"air"` (only aircraft: a missile; its ground fields are kept but unused, and `damage` may be 0) or `"both"` (aircraft first, the ground when none is in reach) | |
| `air` | Required for `air` and `both`, refused for `ground`: `{ range, ceiling, tracking, accuracy: { near, far }, damage, cued? }`. It fires at an enemy aircraft its side tracks (`air.json`'s `sight`, or an air search radar) that flies no higher than `ceiling` m, within `range` m of slant range (√(ground distance² + altitude²)). With `cued: { range }` (plan M19), it reaches that far instead while one of its side's standing air search radars has it in range (the SAM battery: 1,000 m alone, 5,000 m cued) | range 10–50,000, ceiling 10–30,000, tracking 1–2,000 m/s, damage 0–100,000; cued range above `range` |

**Hit chance** = `lerp(near, far, distance / range) × (1 − cover) × (1 − suppression.accuracy × shooter's suppression) × movingAccuracy if the shooter moves`, at most 0.95. `cover` is the target's ground's cover against the weapon's calibre, plus `suppression.proneCover` if the target is pinned. A shot's suppression is `weapon suppression × (1 − cover)`, hit or miss: cover stops near misses too (and a ford, exposed, rattles more). The time between shots grows with the shooter's suppression (`× (1 + suppression.fireRate × s)`) and varies by ±15 %, so volleys don't line up. A pinned soldier, or one whose squad is routed, starts no shot.

**Against an aircraft** (plan M18) the hit chance is `lerp(air.near, air.far, slant / range) × min(1, tracking ÷ the aircraft's speed) × (1 − suppression.accuracy × shooter's suppression) × movingAccuracy if he moves`, at most 0.95: no cover. Its `range` is the one in force: the cued one under an own radar. That's what sets the Flak tank (tracking 60 m/s: the bomber at 120 m/s gets half its accuracy) apart from the SAM carrier (250 m/s, ceiling 4,000 m). The MG, HMG, autocannon and tank gun reach the air too, but only up to 300–400 m: under the bomber and the drone, for low flyers later. A shot at an aircraft shows its shooter like any other (`muzzleFlash`).

## Combat rules (`combat.json`)

| Field | Meaning |
|---|---|
| `sight` | Per kind of ground: how far one sees (and shoots) through it. `clear`: nothing in the way. `short`: out to `shortSight`, not farther (forest). `blocked`: never (buildings) |
| `shortSight` | How far soldiers see and shoot through `short` ground, m: two soldiers in a wood fight each other within it. Farther apart, trees hide, but for those within `seeOut` of either soldier. 0–100 |
| `seeOut` | How far into a wood one sees out from, m: a soldier this near its edge sees and shoots across the open at full range, while the open sees only the tree line (the first 4 m), until he fires. 0 – half the `shortSight` |
| `muzzleFlash` | Seconds the enemy sees a soldier's spot (its 4 m sight cell) after he fires: a soldier hidden in a wood's fringe gets the first shots, then is fired back at. Positive |
| `cover` | `{ small, heavy, explosive }`, per kind of ground each: how much harder a soldier standing there is to hit by that calibre (0.4 = 40 % fewer hits). Negative is exposed: a soldier in a ford is easier to hit. A trench stops rifle rounds far better than shells. −1–0.9 |
| `blastCover` | Per kind of ground: how much less a blast (a shell, a bomb, a mine, a demolition) does to a soldier standing there, damage and suppression alike (0.7 = 70 % less). A garrison sits on `building`: its walls shield it until the building comes down. 0–1 |
| `hill` | `{ sight, range }`: factors for a squad looking from, or a soldier firing from, a hill. 1–2 |
| `suppression` | `{ recovery, accuracy, fireRate, speed, suppressed, pinned, proneCover }`: recovery per second; what a suppression of 1 does to hit chance, time between shots and speed; from `suppressed` a soldier is drawn as suppressed (visual only); from `pinned` he keeps his head down (doesn't move or start a shot, unless his squad runs) and gets `proneCover` on top of his ground's. `0 < suppressed < pinned ≤ 1`, prone cover 0–0.9 |
| `movingAccuracy` | Hit chance factor while moving, 0–1 |
| `scanInterval` | Seconds between a squad's searches for target squads |
| `demolition` | `{ damage, suppression, margin }`: the blast of a blown bridge or building (blown, or shelled down to 0 hp), which hits everyone within its area plus `margin` m. A building that comes down also kills everyone sitting in it |
| `wire` | `{ work, reach }`: what it takes to wire a bridge. `work` is engineer-seconds (1–10,000): each soldier of a squad ordered to wire it adds one second of work per second while he stands within `reach` m of it (1–30), isn't pinned, and his squad isn't falling back or routed; only in the assault. 600 means a full squad of six takes 100 s, three soldiers 200 s. Work never decays, and the next squad picks up where the last stopped. A bridge is wired once its side's work reaches `work`; then `blow` destroys it (as `demolition`), with whatever stands on and near it |

Suppression is a number per soldier, 0–1. "Suppressed" and "pinned" are derived from it, never stored.

## Behavior and morale (`behavior.json`)

| Field | Meaning |
|---|---|
| `morale.casualty` | Morale a squad loses when all of it is killed: each death costs `casualty / squadSize` |
| `morale.suppression` | Morale lost per second at full mean suppression |
| `morale.recovery` | Morale gained per second while the squad's mean suppression is below `morale.calm`. A squad falling back or routed recovers only once no enemy squad is in its sights, so it runs before it rallies |
| `morale.garrison` | × on the losses of a squad with soldiers in a building (walls steady nerves), 0–1 |
| `morale.cascade` | `{ radius, shock }`: a squad that breaks costs every friendly squad within `radius` m `shock` morale, at most once per tick |
| `fallBack` | `{ below, seconds }`: below this morale a squad falls back to a rally point (see *Territory*), still firing, for at least `seconds` |
| `break` | `{ below }`: below this morale it breaks and runs |
| `rout` | `{ seconds, speed }`: a broken squad runs for at least `seconds`, at `speed` × its unit's speed, ignoring suppression and pinning, and doesn't fire |
| `rally` | The morale at which a falling-back or broken squad goes back to its order. `0 < break < fallBack < rally ≤ 1` |
| `contact` | `{ suppression, memory }`: an advancing squad stops to fight when one of its soldiers has a target, or its mean suppression reaches `suppression` (shot at by someone it can't see); it goes on `memory` seconds after that ends |
| `cover.distance` | The cover search: a cell scores `cover − distance × meters away` |
| `outOfContact` | `{ every, margin }`: a soldier whose squad is out of contact steers and picks his stance only every `every` ticks (1–20), a share of them each tick; he moves every tick on his last velocity. Out of contact: not falling back or routed, and no enemy squad within the longer of the two squads' reaches (sight or weapon range) plus `margin` m. 1 turns it off |

**Morale** is one number per squad, 0–1, starting at 1. Losses (casualties, suppression, a neighbor breaking) are divided by the unit's `nerve`.

**The squad state machine.** A squad's order is the intention (`hold`, `moveTo`, `assault`, `garrison`); its state is how it carries it out: holding, advancing, in contact, assaulting, falling back, routed. Morale below `break` routs it, below `fallBack` sends it back; both last a minimum time and end once morale is back up to `rally`, and the squad returns to its order. An advance (`moveTo`) stops on contact; an assault doesn't. A garrison walks to the building and holds once every soldier sits or no seat is left.

**Soldiers.** When its squad stops, a soldier picks a post: the best-scoring cell within his unit's `cover` m (where he stands, if that's his own cell), and keeps it until the squad moves again. A garrisoning soldier at a door takes the lowest free seat (seats are spread round the walls; the map gives each building `capacity` of them). A seated soldier with nothing to shoot at moves to a free seat nearer the enemy his squad fights, so a garrison refills the wall it fights from. A building held by the other side has no free seats.

**Who wins.** A battle is over when a side has no soldiers, or only routed squads, and for the attacker no wave left to come (`harness battle` and the tests use this rule; otherwise it's a draw when the time is up).

## Movement classes and ground costs (`movement.json`)

A movement class gives a cost for each kind of ground: `open`, `road`, `forest`, `water`, `ford`, `hill`, `bridge`, `rubble` (a destroyed building), `building`, `sandbags`, `roadblock`, `trench`, `post`, `teeth`, `barbed_wire` (the last six are made by structures). Every kind must be listed, here and in `combat.json`'s `sight`, `cover` (each calibre) and `blastCover`.

A cost is **seconds per meter relative to open ground**: `1` is the unit's own speed, `2` half of it, `0.7` faster (vehicles on roads). `"impassable"` means the class can't go there. Open ground must be passable. Other costs are 0.25–10.

The same number drives both:
- **pathing**: flow fields prefer cheap ground, so vehicles take roads and go round forest, and foot soldiers cross the ford where vehicles can't;
- **speed**: on a cell with cost 2.5 (foot in the ford) a soldier moves at speed / 2.5.

Ground changes during a battle: a blown bridge leaves `water` (or whatever is under it), a destroyed building `rubble` (impassable on foot, a slow drive for vehicles; clear to see through; nobody garrisons it); a structure that changes the ground turns its cells into its kind, and selling it back, or shelling it to 0 hp, gives the ground under it back. Fields of the classes whose costs changed are rebuilt.

A class also says how it turns:

| Field | Meaning |
|---|---|
| `turnRate` | The fastest it turns, rad/s (foot 4.0; vehicle 1.5, a half turn in about 2 s). It moves along its heading, slower the further that is from where it wants to go |
| `holdSpeed` | Wanting to move slower than this (m/s), it keeps its heading and creeps straight to where it wants to be, so a vehicle easing into its slot doesn't pivot. 0 for foot |

## Structures (`structures.json`)

| Field | Meaning | Range |
|---|---|---|
| `id`, `name` | How content and the UI name it (rejections use the name: `Sandbag position can't go on water`) | non-empty |
| `cost` | What one costs in prep: a piece of a fixed shape, a cell of length of a line | 0–100,000 |
| `shape` | `{ "kind": "fixed", "width", "height" }` in cells, unturned (a turned one swaps them); or `{ "kind": "line", "length": { "min", "default", "max" } }`: a line one cell thick, drawn between two cells at any angle, standing as pieces of `default` cells | 1–32 each; lines up to 128 cells |
| `on` | The kinds of ground every one of its cells may stand on | known kinds, not `building`, `water`, or a structure's ground |
| `effect` | `{ "kind": "ground", "ground": "sandbags" \| "roadblock" \| "trench" \| "post" \| "teeth" \| "barbed_wire", "hp", "channel"?, "crushedBy"? }`: its cells become that ground (movement cost, cover and sight from the tables); each impact that touches it takes its `structureDamage` off `hp` (1–10,000), and at 0 it's gone. With `channel: { reach, carry, turn }`, a blast that lands on it runs along the line: `reach` m, `carry` of its damage falling to 0 there, on through joints that turn by at most `turn` degrees. Or `{ "kind": "mines", "charges", "chance", "triggeredBy", "blast": { "radius", "damage", "suppression" } }`: a minefield; `triggeredBy` lists the movement classes that set it off (`["vehicle"]`: AT mines, which infantry walk over). A ground's `crushedBy` lists the movement classes that flatten it: a piece one of their soldiers stands on is gone (barbed wire under a vehicle, whichever side's) | charges 1–100, chance 0–10 per second, radius 0.5–20 m; reach 1–200 m, turn 0–180° |
| `sight` | Optional: how far it sees once it stands, m, for the side that built it, as a squad would, from its footprint's middle and over its own walls (the observation post, 350). A site doesn't see, and one shelled to 0 sees no more | 1–500 |
| `radar` | Optional (plan M19): `{ range }`, an air search radar. Once it stands, its side tracks every enemy aircraft within `range` m (on the ground) of its footprint's middle, and the AA of its side within `range` fires to its weapon's `cued` range. A site tracks nothing, and one shelled to 0 tracks no more | range 10–50,000 |
| `base` | Optional (plan M24): `"command"`, the command post: the squads its side buys in the assault come from it. One piece with hit points; the mission places it (`commandPost`), it's never for sale | |
| `work` | Optional: soldier-seconds per cell for engineers (`"builds": true`) to build it during the assault, for free: a line, or a fixed shape (AT mines, an ability's building). Without it, it can't be built then | 1–10,000 |

**Abilities' buildings** (plan M15). `artillery_gun` (3 × 3), `drone_station` (3 × 3) and `air_control_post` (4 × 4) stand on the ground `post`: impassable, blocking sight and fire like a small house. An ability names them in `abilities.json` (`assets`): one standing building is one asset, a site isn't one yet, and one destroyed takes its casts with it until engineers build another.

**Obstacles.** `dragons_teeth` (ground `teeth`) stops vehicles, slows infantry a little (1.3) and gives a little cover; its 3,000 hp barely notice shelling. `barbed_wire` (ground `barbed_wire`) slows infantry to a fifth, the side's own too, gives no cover (a soldier never goes out to it for cover) and costs a vehicle little; a vehicle on it flattens the piece (`crushedBy`), and 40 hp means one shell cuts it. Engineers lay both in the assault (3.5 s and 2.5 s a cell for a squad of six).

**Observation post.** `observation_post` (2 × 2) stands on the ground `post` and sees 350 m (`sight`) on its own: no squad needs to be in it. The enemy's shells can bring it down (150 hp).

**Air search radar** (plan M19). `air_search_radar` (3 × 3) stands on the ground `post` and reaches 2,500 m (`radar`): its side sees enemy aircraft coming from far out, and a SAM battery in its range fires to 5,000 m instead of 1,000. It sees nothing on the ground, and the enemy's shells can bring it down (250 hp).

**Helipad** (plan M22). `helipad` (5 × 5) stands on the ground `post`: the gunship and the airlift take off from it and come home to it, each reloading on its own. A helicopter in the air doesn't need it any more. Sold only in debug missions so far.

**Minefields.** Each tick, each enemy soldier standing in a field sets off one of its mines with `chance` per second, at most one mine per field per tick. A mine is a blast at the soldier (`radius` m, everyone in it, friends too); a field with no charges left is gone. A side's own soldiers never set off its own mines, nor does anyone of a movement class it isn't `triggeredBy`, and the enemy never sees them (only the blasts). A fixed shape with `work` (AT mines) can also be laid by engineers in the assault, cell by cell, row by row; its mines arm only when the last cell is laid, and blasts don't wear down a field being laid.

## Territory (`territory.json`)

```json
{
  "capture": { "seconds": 20, "soldiers": 4, "outnumber": 3, "decay": 0.05 },
  "establish": 60,
  "supply": { "supplied": 1.5, "cut": 0.5 },
  "momentum": { "taken": 0.25, "retaken": 0.25, "decay": 0.002, "waveSpeedup": 1.0, "abilitySpeedup": 1.0 }
}
```

| Field | Meaning |
|---|---|
| `capture.seconds` | How long taking a sector takes, s (1–600) |
| `capture.soldiers` | The fewest soldiers that take a sector (1–100) |
| `capture.outnumber` | The taker must have this many times the holder's soldiers in it (1–10) |
| `capture.decay` | Capture progress lost per second while the taker has fewer than `soldiers` in it (0–1) |
| `establish` | How long the attacker must hold a taken sector before waves arrive there, s (0–600) |
| `supply` | `{ supplied, cut }`: morale recovery × these (0–10), by where a squad's centroid stands |
| `momentum` | `{ taken, retaken, decay, waveSpeedup, abilitySpeedup }`: gained when the attacker takes a sector, lost when the defender takes one, lost per second (0–1 each); the wave clock runs × `1 + momentum × waveSpeedup` (0–10); the attacker's ability cooldowns are ÷ `1 + momentum × abilitySpeedup` (0–10), fixed when it casts |

**Sectors are taken by standing in them.** Each tick, each side's *presence* in a sector is the soldiers standing in its cells (seated and pinned ones too) whose squad isn't falling back or routed; a vehicle counts as one. The side that doesn't hold a sector is its taker. When the taker has at least `capture.soldiers` there and at least `capture.outnumber` × the holder's, the capture progress rises by 1 / `capture.seconds` per second; when it has enough soldiers but doesn't outnumber the holder, the sector is *contested* and the progress stays; when it has too few, the progress decays. At 1 the sector changes hands. So a lone holdout doesn't keep a sector from a platoon, but a garrison holds it until it's thinned out.

**Rally points.** Every sector has one (on the map). A squad that starts falling back or breaks runs to the rally point nearest its centroid among the sectors its side holds that no enemy stands in; with none, to its side's `home` (the mission's). It keeps running there until its side loses that sector.

**Supply.** A border between two sectors can be crossed when soldiers can walk across it somewhere (over a river: at a bridge or a ford). A sector is supplied when its holder can reach one of its own starting sectors through sectors it holds, over borders that can be crossed. A squad in a supplied sector its side holds recovers morale × `supply.supplied`; anywhere else (an enemy sector, or an own sector cut off, say by blowing the bridge behind it) × `supply.cut`.

**Forward sectors and waves.** A sector the attacker took (not one of its starting sectors) is a *forward* sector once it has held it for `establish` seconds, no defender stands in it, and it's supplied. Each wave group of the attack's main front arrives at its entry, or at the rally point of the forward sector nearest its target if that's nearer than the entry and the player doesn't see that rally point (the player's fog, last tick's); a group of a listed front (`attack.fronts`) always arrives at its entry.

**Momentum** is one number for the attacker, 0–1. It speeds up the wave clock: the next wave comes when the clock's progress reaches 1, growing by `1 / interval × (1 + momentum × waveSpeedup)` per second.

## Doctrines (`doctrines.json`)

How the enemy commander plays. A mission names its doctrine by `id`. A doctrine is built from slots (plan M17): its `method` (how it attacks), `target` (how it scores where), `timing` (when a gathering launches), `push` (how every push goes in) and `support` (the abilities it calls in). There are ten: `steamroller` (River town: one push at a time) and `three_axes` (Hochdorf: three at once, quicker to launch, nearer targets) mass their pushes; `recon_in_force` (Linthal) probes first and then strikes the weakest spot; `broad_front`, `hammer_and_anvil`, `armored_thrust`, `feint`, `cooldown_hunter`, `siege` and `infiltrator` are in no shipped mission yet (pools, endless):

```json
[ { "id": "steamroller", "name": "Steamroller", "period": 1,
    "method": { "kind": "mass" },
    "target": { "weights": { "weakness": 0.3, "depth": 0.3, "reach": 0.3, "persistence": 0.6 },
                "memory": 60, "tie": 0.1 },
    "timing": { "staging": { "min": 30, "max": 120, "size": 40 }, "launch": 0.8 },
    "push": { "reserve": 0.25, "commit": { "capture": 0.4 }, "spent": 0.35, "attack": { "max": 240 },
              "fireSupport": { "standoff": 0.8, "scoot": 80 } },
    "support": { "bombard": { "ability": "artillery_barrage", "min": 4, "clear": 1.5 } } } ]
```

| Field | Meaning |
|---|---|
| `period` | How often the commander decides, s (0.05–10) |
| `method` | `kind` `mass` (*Steamroller*): `axes` (1–8, 1 by default) pushes go on at once, each on its own target. Squads are dealt out every decision: one assaulting a push's target stays in that push; the others go to the nearest staging point, each push taking at most an even share. The snapshot's intel shows the first active push; the radio reports every push. `kind` `probe` (*Recon in force*): `width` (1–8), `squads` (1–20), `time` (5–600 s) and `resistance { losses, seen, progress }` (0–10 each, not all 0): see below. `kind` `broad` (*Broad front*): a push on every sector it can attack at once, at most `most` (1–8); see below. `kind` `pinAndFlank` (*Hammer and anvil*): `anvil` (0.05–0.8) of its squads fix the target's neighbour; see below. `kind` `bypass` (*Armored thrust*): see below. `kind` `feint` (*Feint*): `decoy` (0.05–0.6), `warning` (20–300 s); see below. `kind` `siege` (*Siege*): `cracked` (0–1), `max` (10–1,200 s); see below. `kind` `infiltrate` (*Infiltrator*): `squads` (1–20) per group, `groups` (1–8) at once; see below |
| `target.weights` | Each term of a target's score (0–10, not all 0): see below |
| `target.memory` | How long a sighting of the enemy counts, s (0–600) |
| `target.tie` | Candidates scoring within this of the best are picked by the seed (0–1) |
| `timing.staging` | `{ min, max }`: a push launches no sooner than `min` s after it's reported, and at the latest after `max` (0–600, `min ≤ max`); `size`: the staging zone's side, m (4 – `orders.zone.maxSide`) |
| `timing.launch` | The share of the push's squads that must stand in the staging zone before it launches (0–1) |
| `timing.bait` | Optional (*Cooldown hunter*): `share` (0.05–0.6), `wait` (0–600 s). When a push is due, `share` of the squads in the zone go in first (`Enemy probing …`): what can't hold a house first, then the shortest reach. The rest launch once a strike of the defender's lands on the commander's soldiers (its guns are now reloading), or after `wait`. The tell: a gathering that's too loud and too obvious; the counter: hold your abilities and meet the bait with units |
| `push.reserve` | The share of the squads in the zone held back when it launches (0–1) |
| `push.commit.capture` | The target's capture progress at which the reserve follows (0–1) |
| `push.spent` | A push whose soldiers left (shaken or not) drop below this share of those launched is spent (0–1) |
| `push.attack.max` | A push that hasn't taken its target after this long is spent, s (10–1,200) |
| `push.fireSupport` | `standoff` (0.1–1), `scoot` (0–300 m): see *Fire support* below |
| `push.escort` | Optional: `standoff` (0–1,000 m), `spacing` (0–300 m): its anti-air units (a weapon that reaches 1,000 m high: the AA team, the Flak tank, the SAM carrier) don't go in. They stand `standoff` behind a push's staging place, then follow that far behind its main body, `spacing` apart, on ground their side holds. Without it they go in with the rest |
| `support.bombard` | Optional: `ability` (an area ability's `id`), `min` (1–100), `clear` (0–5): see *Shelling* below |
| `support.airStrike` | Optional, as `bombard` but a line ability (`air_strike`): when it isn't shelling, a run along the densest group it sees in a push's target, flown from the side of its squads, if at least `min` seen soldiers lie in the corridor and none of its own within `clear` × half its width. Never without an air entry for its side |
| `support.drone` | Optional: `ability` (an area ability, `recon_drone`), `stale` (0–600 s): when it calls in nothing else, a look at the rally point of a sector it could attack that it never saw, or saw longest ago and more than `stale` ago. |
| `support.precision` | Optional, a list as `bombard` (area abilities: `guided_bomb`, `loitering_munition`): flown at the heaviest vehicle or gun it sees in a push's target, if the zone there holds at least `min` of them |
| `support.strafe` | Optional, a list as `bombard` (`gunship`, `rocket_strike`, `dumb_bomb`): flown at the densest group it sees in a push's target. The first of the list that can be cast goes first |
| `support.suppress` | Optional, a list of `{ ability, clear }` (an area ability with an impact: `artillery_barrage`): what it silences anti-air with; see *The air war* below |
| `support.hunt` | Optional, as `suppress` (`cruise_missile`): struck at the buildings it has seen that abilities are cast from, and radars (a radar first, then the nearest) |
| `support.drop` | Optional: `ability` (one with a `drop` step, `paratroopers`), `most` (0–100): paratroopers at the rally point of the sector behind a push's target, where it remembers at most `most` of the enemy. *Infiltrator* has it: each squad that lands is a group of its own, already through |
| `support.air` | Optional: `risk` (0–10), `memory` (0–600 s): how careful it is with its aircraft; see *The air war* below. Without it, it flies regardless |
| `traits` | Optional, none by default. `learns { fresh, spread }`: `fresh` (0–10) is added to `target.weights.fresh`, so it avoids the sectors that cost it most, and when that turns it away from the target it was on the radio says so (`Avoiding`); after a strike landed on it in the last minute its staging zones are `spread` (1–4) times as wide (still within `orders.zone.maxSide`). `adapts { shift, exploit }`: a gathering whose target now scores `shift` (0–10) less than the best other candidate (reinforced in sight) moves there, once a push (`Shifting`, then `Massing`); a target taken within `exploit` (0–600 s) of the launch, everyone goes straight on through to the best sector beyond it (`Exploiting`, then `Attacking`), without staging again |
| `fit` | Optional, all 0 by default (−10–10 each): how much it suits each situation, when a mission's phase gives the commander a pool (see *Missions*, `attack.phases`). Its fit is `base` + `armor` × the share of its squads that are armor + `antiTank` × the share of the enemy it remembers that's anti-tank + `mg` × the same for MGs + `shelled` (its soldiers were shelled in the last minute) + `setbacks` × its spent pushes (up to 3, over 3) + `artillery` (one of its abilities is ready) + `wide` × the sectors it could attack (up to 4, over 4) + `repeat` × how worn it is (1 for the doctrine it plays, halving with each change after it: below 0, it likes to change and doesn't swing straight back), plus a seeded nudge up to the doctrine's `target.tie`. The best fit plays; its biggest term is why (`Changing` on the radio) |

**How *Steamroller* plays.** One push at a time, on one axis:

- **Scoring a target.** The candidates are the defender's sectors bordering the attacker's over a border someone can cross (a blown bridge cuts it; a ford doesn't). Each gets `weakness` (1 − the defenders it remembers seeing in it and half of those next door, against the most of any candidate: it reacts only to what it has seen, for `memory` s), `depth` (how few steps it is from the defender's home), `reach` (how near its staging place is to the attacker's squads) and `persistence` (1 for the current target), each 0–1, weighted and summed. Two more weights are 0 unless given: `armorSafety` (1 − the anti-tank weapons it remembers in and next to it, against the most of any candidate, times the share of its squads that are armor: armor stays out of AT's way) and `fresh` (1 − the soldiers it has lost there, against the most of any candidate: it avoids what cost it most). Candidates within `tie` of the best are picked by the seed: a defense can't hard-code the axis. What it remembers seeing, it remembers by role: infantry, MG (a weapon whose suppression per second is at least 0.3), anti-tank (a weapon that prefers armor), armor, and indirect fire (a weapon that lobs).
- **Gathering.** Every squad goes to a staging zone opposite the target: the staging point (authored on the map) of an attacker's sector bordering it, or a taken sector's rally point, the one nearest the target. The radio reports it: `Enemy (armor) massing opposite Old town`. The push launches once `launch` of its squads stand in the zone and `staging.min` has passed, or at `staging.max`.
- **Attacking.** All but the reserve assault the target's rally point (`Enemy attacking Old town`); armor and assault squads always go, the reserve is the rifle squads nearest the zone's center. When the target's capture reaches `commit.capture`, the reserve follows (`Enemy reserves moving up to Old town`). Waves arriving meanwhile join the reserve.
- **After a push.** *Taken:* the next gathering stages from the taken ground. *Spent* (too few left, or `attack.max`): `Enemy regrouping`, and a new gathering, maybe on the same sector. *Cut* (the target can't be crossed into any more): a new gathering at once.
- A unit goes only where it can cross into the target (armor not over a ford); otherwise it waits in the staging zone. Its reports are always true.
- **Fire support.** Squads whose weapon lobs (an arc `trajectory`: the mortar, the rocket truck) neither go in nor stay as the reserve. When the push launches, each drives to a firing spot `standoff` × its range back from the target's rally point, toward the staging point: one of three across that line, `scoot` m apart. It fires from there at what its side sees. Each time it starts reloading a salvo, it drives to whichever of the three is farthest from it ("shoot and scoot"). Probes never take them. The reserve is line infantry (units that can `garrison`): vehicles, armored or not, always go in.
- **Shelling.** While a push gathers or goes in, at each decision: if the mission gives the attacker `bombard.ability`, it's ready and the attacker can pay, it aims at the enemy soldier it sees in the target with the most seen soldiers within the ability's radius. It casts if that's at least `min` soldiers and none of its own stand within `clear` × the radius. It fires only at what it sees: taken ground, which sees farther, makes it reach farther. A mission without enemy artillery is an easier mission, not an error.

**The air war** (plan M23). At most one cast a decision, in this order: suppress, bombard, a strike from the air (`precision`, `strafe`, then `airStrike`), hunt, drop, drone.

- **What it knows.** It remembers anti-air where it saw it last, for `support.air.memory`, or until it sees that spot without it. AA that fires shows itself like any gun. A building (an artillery gun, a drone station, an air control post, a helipad, a radar) it remembers until it sees it gone, or until it has thrown more at it than it withstands.
- **The risk of a flight.** Along the way an aircraft would fly, it adds up what the anti-air it knows of would take off it: each weapon's reach, rate of fire and chance to hit. 1 is all of its health. Over `support.air.risk` it doesn't fly: it tries an air strike along other headings, then another strike, then waits.
- **SAM batteries and radars.** It takes a SAM battery to have a radar until it has seen one. From then on only the radars it takes to be standing count, so knocking them out opens the sky.
- **Suppressing.** While anti-air keeps a strike it wants on the ground, it shells the worst of it that its guns reach, or the radar behind it, before anything else.

**How *Recon in force* plays** (`"method": { "kind": "probe", "width": 3, "squads": 2, "time": 50, "resistance": { "losses": 1, "seen": 1, "progress": 1 } }`). It feels out the line, then throws everything at the spot that gave least:

- **Where it looks.** Only forward, and only from its own ground: the candidates bordering a sector it holds where its squads stand, and of those, the ones fewer steps from the defender's home than that ground (while there are any). An open sector off to the side or behind isn't worth a push.
- **Probing.** It scores those candidates as *Steamroller* does (`reach` from its own squads) and sends a probe of `squads` squads at each of the best `width`: line infantry, the longest reach first, nearest where the probe sets off, never more than half its squads. Each probe assaults its target's rally point, and the radio says so: `Enemy probing Linthal`. Everyone else, and every new wave, assembles in a zone at its own staging point nearest the probes' staging places. The snapshot's intel stays quiet.
- **Weighing.** The probing ends when every probe has an answer (it reached its target, lost soldiers, saw the enemy in or next to it, is spent or cut off), when one takes its target, or after `time` s. Each probed target that's still a candidate gets a resistance: `losses` × the share of its probe's soldiers lost, plus `seen` × the enemy remembered in and around it against the most of any probed target, minus `progress` × the capture its probe reached. The lowest wins; within `tie` of it, the one that scores best, so equally open spots go to the deepest. A probe that took its target opened a gap: the strike goes at the best candidate beyond it.
- **Striking.** Everything masses opposite that sector (`Enemy massing opposite …`) and goes in as one push: launch, reserve, commitment, bombardment and the end of a push as *Steamroller*'s. When the push is over (taken, spent or cut), it probes again from wherever its line now runs.
- **Fronts.** With `attack.fronts`, each front's squads are an effort of their own, with their own probes, assembly and strike, never at another effort's target. A front that hasn't opened has no squads and waits. The snapshot's intel shows the first strike.

**How *Broad front* plays** (`"method": { "kind": "broad", "most": 4 }`, with `push.reserve` 0). A push on every sector it can attack, all at once (up to `most`): the radio fills with massings, the tell. Its squads stay with their push (those assaulting its target or holding its staging zone); everyone else, every new wave, goes to the attack that got furthest (the highest capture) and straight in, or, while none is attacking, to the nearest gathering. Area abilities and MGs beat it; a thin line breaks. It's all in: surviving the first push means winning.

**How *Hammer and anvil* plays** (`"method": { "kind": "pinAndFlank", "anvil": 0.3 }`). The hammer is a push on the best target; the anvil, `anvil` of its squads (line infantry, the longest reach first), keeps the target's best-scored neighbour under fire from a firing line and never goes in (`Enemy fixing North crossing`), so that sector's defenders can't shift to the target. The firing line is out from the neighbour's staging place toward its rally point by `push.fireSupport.standoff` × the anvil's reach. When the hammer's push is over, the anvil stands down and both are chosen again. The tell: an attack that doesn't move forward. The counter: depth, and a reserve on the flank, not the front.

**How *Armored thrust* plays** (`"method": { "kind": "bypass" }`). Everyone gathers opposite the target (`Enemy armor massing…`, the tell). At the launch its vehicles (units that can't garrison and don't lob: APCs, tanks, Humvees) don't go into the target: they race past it to the sector behind it they can reach through it, the fewest steps from the defender's home (`Enemy vehicles bypassing …`), while the infantry clears the target. The thrust is over when its vehicles are gone, its sector is taken, or after `push.attack.max`. The counter: AT and dragon's teeth placed deep, not only at the front.

**How *Feint* plays** (`"method": { "kind": "feint", "decoy": 0.25, "warning": 25 }`). A decoy, `decoy` of its squads (the showiest: what can't hold a house, the shortest reach), masses openly opposite one sector (`Enemy massing opposite …`); the rest assemble opposite the real target, the best-scored candidate, without a report. The decoy's sector is the best of the others, one that doesn't border the real target if it can. When the decoy is due to go in, it fixes its sector from a firing line instead (`Enemy fixing …`), and only then is the real push reported (`Enemy massing opposite …`); it goes in no sooner than `warning` s later. Reports stay true: they leave things out, never lie. The tell: a massing too small for its report, and a late second one; the counter: keep a reserve and look before moving it.

**How *Siege* plays** (`"method": { "kind": "siege", "cracked": 0.4, "max": 180 }`). A push gathers as usual, but when it's due it moves up to a firing line instead (`Enemy shelling … ahead of an attack`), out from the staging place toward the target by `push.fireSupport.standoff` × the squads' shortest reach, and holds it while `support.bombard` works the target. It goes in (with the reserve, as any push) once the enemy seen in the target is down to `cracked` of the most seen there since the siege began, at once if it stands on the line and has seen nobody, or after `max` s. The counter: depth, and keep units out of the shelling until the assault comes.

**How *Infiltrator* plays** (`"method": { "kind": "infiltrate", "squads": 2, "groups": 4 }`). Never a massed push: groups of `squads` squads, up to `groups` at once, each through a sector it could attack (spread over different ones) toward the sector behind it. A group goes first to the cover (forest, a building, rubble) in that sector nearest its way, then on to its target's rally point, advancing (it stops to fight on contact). Each is reported as it sets off, by the sector it slips through, never its goal (`Enemy infiltrating through …`). What lobs never goes. The tell: small groups everywhere and no massing; the counter: depth and patrols.

## Abilities (`abilities.json`)

What a side can call in during the assault. Both sides use the same definitions; the mission says who may use which. An ability with `assets` comes from buildings on the map (plan M15); one without them from nowhere, whenever its cooldown allows.

```json
[ { "id": "artillery_barrage", "name": "Artillery barrage", "cooldown": 65,
    "target": { "kind": "area", "radius": 25 }, "look": "shells",
    "assets": { "structures": ["artillery_gun"],
                "reach": { "kind": "within", "range": 1000 },
                "ammo": { "kind": "rounds", "count": 5 } },
    "approach": { "kind": "asset" },
    "steps": [
      { "kind": "delay", "seconds": 8 },
      { "kind": "repeat", "count": 16, "interval": 0.4,
        "step": { "kind": "impact", "place": "scatter", "radius": 8, "damage": 50, "suppression": 0.8 } } ] } ]
```

| Field | Meaning |
|---|---|
| `cooldown` | Seconds from one use to the next (0–600): with `assets`, each asset's reload for this ability (one building's abilities reload apart, and count their `ammo` apart: plan M20). The attacker's is shorter with momentum |
| `assets` | Optional: `structures` (ids from `structures.json`): the side casts it only from a standing one of these. `reach`: `{ "kind": "anywhere" }` (the default) or `{ "kind": "within", "range" }` (10–5,000 m from the building's middle to the target point, a line's start). `ammo`: `{ "kind": "unlimited" }` (the default) or `{ "kind": "rounds", "count" }` (1–99 casts per building; an empty one still stands). The cast takes the building in reach with ammo that's ready, the one with the most ammo left, then the nearest; the order says why when none can (`Build an Artillery gun first`, `No Artillery gun left`, `Out of range of your Artillery guns`, `Your Artillery guns are out of ammo`, `Artillery gun ready in 0:12`) |
| `approach` | Optional: where its strike comes from. `{ "kind": "none" }` (the default, from overhead), `{ "kind": "asset" }` (from the building that fired: a gun's shells, a station's drone; needs `assets`), or `{ "kind": "airEntry", "speed" }` (a plane from the side's air entry nearest the run's start, at `speed` m/s, 10–500: its steps count from when it gets there, so its `delay` is only the time to line up), or `{ "kind": "takeoff", "speed" }` (plan M22: a helicopter from the building that sent it, at `speed` m/s: its steps count from when it's there; needs `assets`, and a `carrier` that's a helicopter) |
| `target` | `{ "kind": "area", "radius" }` (1–600 m): the player clicks a point. `{ "kind": "line", "length", "width" }` (10–400 m, 1–50 m): the player drags from a start toward a heading; the length is the ability's, not the drag's. `{ "kind": "lift", "radius" }` (5–100 m; plan M22): the player picks an own squad, then the spot to fly it to. The squad holds where it is until it's picked up, and must still be within `radius` of there when the helicopter is ready to go |
| `look` | How the client draws it: `shells`, `bombs`, `drone`, `rockets` (from their jets, quicker than bombs), `missile` (the missile itself is the aircraft; no shell is drawn), or (plan M21) `awacs`, `sweep` (its effect a dashed ring with a turning beam), `loiter` and `fighters`, or (plan M22) `gunship`, `airlift` (its pickup and its spot ringed, the way between dashed) and `paratroopers`. The radio says *artillery*, *air strike*, *drone*, *rocket strike*, *cruise missile*, *AWACS*, *radar sweep*, *loitering munition*, *fighters*, *gunship*, *airlift*, *paratroopers* (*over* a place for those that watch, *on* it for the rest) |
| `carrier` | Optional (plan M18): `{ "aircraft", "count" }`: the aircraft (an id from `air.json`, 1–4 of them, side by side) that fly it, from the air entry (`airEntry`, whose `speed` must be the aircraft's) or from the asset (`asset`, or `takeoff` for a helicopter, at the aircraft's speed). They take off at the cast and follow the strike's timeline (so the impacts come when they would without them). Impact *i* (counted among the impacts) is carried by aircraft *i* mod `count`, a reveal by the first. A carrier shot down drops nothing more and its reveal ends; a damaged one's impacts land up to `damagedScatter × (1 − health share)` m off their point. An ability's first `reveal`, `patrol` or `loiter` is its carriers' station: they circle the target (at 0.4 of the zone's radius, a lap in 9 s) from that step for its seconds, then fly home. Without one (the barrage's shells) nothing flies that AA could hit |
| `steps` | What happens after the cast, in order; at least one `impact` or `reveal`; the last lands at most 120 s after the cast |

**Steps** (tagged by `kind`):

| Step | Fields | Does |
|---|---|---|
| `delay` | `seconds` (0–60) | Waits before the next step |
| `repeat` | `count` (1–50), `interval` (0.05–10 s), `step` | Its `step` `count` times, `interval` apart; the steps after it start `count × interval` after its first. A repeat can't hold a repeat |
| `impact` | `place`, `radius` (0.5–50 m), `damage` (0–2,000), `suppression` (0–1), `structureDamage` (0–2,000), optional `spread` (0–50 m) and `only` | A blast: everyone within `radius`, friend or foe, takes `damage` and `suppression` (no falloff, no armor; less on ground with `blastCover`, such as a building). Every building, sandbag position and roadblock it touches loses `structureDamage` hit points; a building at 0 comes down (as `demolition`, killing its garrison) and leaves rubble. Bridges and minefields are untouched. `place`: `scatter` (uniform over the target: the disc, or a line's corridor), `along` (evenly along a line: the *i*-th of the repeat's `count`; line targets only), `center`, or `largest` (plan M20; area targets only): aimed as it lands at what the side saw last tick in the disc: the heaviest enemy vehicle (armor, then its kind's health; a unit over 1 m in radius is a vehicle or a gun), else the middle of the densest group of enemy soldiers (the most within `radius` of one of them), else the center. `only: "vehicles"` (with `largest`) skips the soldiers: no vehicle, the center (the guided bomb). `dive` (plan M21; after a `loiter` only): on the vehicle the loiter dove on, where it is as the impact lands (where it was seen, if it's gone). `spread`: each lands uniformly within that many m of its place (the rockets) |
| `reveal` | `radius` (1–600 m), `seconds` (1–120), optional `only` | The caster's side sees everything within `radius` of the target, forest and buildings too, for `seconds`. With `only: "vehicles"` (plan M21, the armor radar sweep) it sees only the enemy vehicles and guns whose middle is within `radius`: each one's body and 4 m round it, not the ground or the infantry between them |
| `patrol` | `seconds` (1–120) | Plan M21: the carriers circle over the target for `seconds`, each firing its aircraft's `weapon` at the enemy aircraft over the target's area (on the ground, within its radius) that it reaches, nearest first, by AA's hit rules (slant range over the altitude between them), a shot each weapon `interval`. No radar needed. Needs an area target and an armed carrier (fighter cover). A carrier whose weapon targets the ground (plan M22, the gunship) fires at the enemy on the ground in the area instead: what its side sees and the weapon can hurt, of the kind it `prefers` first, then the nearest, by a soldier's hit rules (cover counts) at the slant range, with no line of fire needed. A helicopter doesn't circle: it hovers at the area's edge on the side it came from (0.6 of the radius out), facing the middle |
| `loiter` | `seconds` (1–120) | Plan M21: the carrier circles over the target until an enemy vehicle or gun is in the zone, seen by the side or not, then dives on the one nearest it (at twice its speed); the steps after it count from the dive's end. With none in `seconds` it flies home and they don't happen. Once per ability, not in a `repeat`; needs an area target and a carrier. Its steps count it in their 120 s at its full length (the loitering munition) |
| `pickup` | `seconds` (0–30) | Plan M22, for a `lift` only: the helicopter is on the ground at the squad for `seconds`, then leaves with it. The steps after it also wait for the flight to the spot. A squad that isn't there any more (or is routed) isn't picked up: the helicopter flies home and the rest doesn't happen |
| `setDown` | `seconds` (0–30) | Plan M22, after the `pickup`: the helicopter is on the ground at the spot for `seconds`, then the squad is out, as hurt and as rattled as it boarded, and carries out its order (one given in the air too). Shot down with the squad aboard, all of it is lost |
| `drop` | `unit`, `seconds` (0.5–30) | Plan M22: a squad of `unit` (soldiers on foot; or the one the mission names, `abilities.<side>.paratroopers`) jumps from the plane over the target, and lands `seconds` later, each man somewhere in the area he can stand. Nobody can shoot them on the way down, and the plane no longer matters to them; shot down before, nobody jumps. On the ground it's a squad like any other, gathering at the middle. Needs an area target and a plane |

The warning a strike gives is the time to its first step that does something: every strike is in both sides' snapshots from its cast, so the client draws its circle (or corridor) with a ring closing until then. **A new ability is a new entry here:** a mortar is a short `delay` and a few `scatter` impacts; a flare is a `reveal` with no delay. A new kind of step needs code (one variant and one handler in `crates/sim/src/abilities/`).

## Air (`air.json`)

What flies (plan M18). Aircraft are the strikes' carriers: they take off at a cast, fly the strike's timeline, and AA fires at them.

```json
{ "sight": 700, "damagedScatter": 40, "fall": 4,
  "aircraft": [
    { "id": "bomber_jet", "name": "Bomber", "speed": 120, "altitude": 600, "health": 300,
      "crash": { "radius": 12, "damage": 150, "suppression": 1.0 } } ] }
```

| Field | Meaning | Bounds |
|---|---|---|
| `sight` | A side tracks an enemy aircraft within this many meters (on the ground) of one of its squads' middles, or within a standing air search radar's `radar.range` (plan M19): only those does its AA fire at, and only those does its snapshot show. The first time it tracks an aircraft of a strike, the radio says so (*Bomber inbound from the east*) | 10–10,000 |
| `damagedScatter` | How far off its point a bomb of a carrier with no health left lands, m; less for one less damaged | 0–200 |
| `fall` | How long a downed aircraft glides on, slowing, before it crashes, s | 0.5–30 |
| `aircraft` | Each kind: `id`, `name`, `speed` (m/s: what AA's `tracking` is measured against), `altitude` (m: above an AA weapon's `ceiling` it's out of reach), `health`, an optional `crash` blast `{ radius, damage, suppression }` where it comes down (friend or foe; none for a drone or a missile, which just break up), and `airframe` (plan M20): `plane` (the default) or `missile`: it flies straight from its air entry onto the strike's middle, arriving at its impact, and is spent there; or `helicopter` (plan M22): from its pad to each place it's needed, there on time, hovering or on the ground, and home. An optional `weapon`: a weapon id it fires on a `patrol`, at aircraft if it targets the air (plan M21, the fighter's `aam`), else at the ground (plan M22, the `gunship_cannon`; it must fire straight, without salvos). An optional `seats` (plan M22): how many soldiers it carries; a lifted squad must fit. A loitering munition is spent on its dive's impact, with no crash. How it looks is the client's, by its id (`loitering`, `gunship`, `helicopter`, `transport`, `awacs`, `fighter`, `drone`, `missile`, `attack` in it, else a bomber) | speed 5–500, altitude 10–20,000 |

## Orders (`orders.json`)

`{ "zone": { "minSide": 4, "maxSide": 120 } }`: each side of a zone the player draws is `minSide`–`maxSide` m (`0 < minSide ≤ maxSide ≤ 400`).

## Steering (`movement.json`)

| Field | Meaning |
|---|---|
| `separationGap` | Room kept between two bodies, m (they push apart closer than `rA + rB + gap`) |
| `separationStrength` | Push speed between two agents at the same spot, m/s (a faster unit pushes at its own speed) |
| `spacing` | Distance between the soldiers of a squad that has arrived, m. Wider bodies use `2 × radius + gap` |
| `lookahead` | How many cells ahead along the flow field an agent aims, so paths aren't gridded (1–16) |
| `wadeSpeed` | Speed of an agent stranded on ground its class can't enter (a bridge blown under it), m/s |

## Missions (`missions/*.json`, `debug/*.json`)

A mission names the player's side, each side's home, who holds which sector at the start, the attacker's waves, and how it starts:

```json
{ "player": "defender",
  "home": { "defender": { "x": 150, "y": 201 }, "attacker": { "x": 600, "y": 201 } },
  "territory": { "defender": ["West road", "Old town"], "attacker": ["East fields"] },
  "attack": { "doctrine": "steamroller", "interval": 90, "waves": [
    { "groups": [ { "unit": "rifle_squad", "count": 6, "from": "North road" } ] } ] },
  "start": { "kind": "prep", "budget": 2000,
             "deploy": ["West road", "Old town"], "units": ["rifle_squad"], "structures": ["sandbags"] } }
```

- `home`: each side's rear, on ground every movement class can enter: where its falling-back and broken squads go when it holds no sector free of the enemy.
- `territory`: sector names (from the map), each named exactly once: each side's *starting sectors*, supply's sources (`setup.territory: "Old town" is named twice`, `"Mill quarter" has no holder`). The deployment area is a separate list: a mission may hold more than it lets the player build in.
- `attack` (optional; none by default): `doctrine` (a doctrine `id`), `interval` (10–1,200 s) between waves at no momentum, and the waves in order (at most 1,000). The first arrives when the assault starts (in a battle that starts in the assault: on the first tick); each next one when the wave clock comes due (see *Territory*). A wave group is `count` squads of `unit` arriving at the map entry `from` (or a forward sector the player doesn't see). The mission says what attacks and when; the doctrine says where and how: with a `doctrine`, groups have no `order` (`setup.attack.waves[0].groups[1].order: the doctrine gives the orders`), arrive toward the defender's home and are commanded from there, and the attacker must hold a sector (`setup.territory.attacker: a doctrine needs ground to stage on`). Without one (the debug missions), each group needs a `moveTo` or `assault` order and nothing commands it afterwards. The placed squads and every wave together stay under 20,000 agents, and each wave must fit at its entries.
- `attack.phases` (optional; instead of `doctrine`): the commander's doctrines in order, each `{ "doctrines": [ids], "until": <condition> }`; the last has no `until` and lasts to the end. `until` is `{ "kind": "wave", "wave": n }` (once n waves arrived), `{ "kind": "time", "seconds": s }` (into the assault), `{ "kind": "taken", "sector": <name> }` (once the attacker holds it) or `{ "kind": "setbacks", "count": n }` (once n of its pushes were spent). A phase naming several doctrines is a pool: at each new push (after `stint` of a doctrine's pushes ended, 1 by default) the commander plays the one whose `fit` suits the situation best. A change lets the running pushes run out, so every reported massing still goes in, then the radio reports it (`Changing`). A mission with phases: `"phases": [ { "doctrines": ["recon_in_force"], "until": { "kind": "wave", "wave": 3 } }, { "doctrines": ["steamroller", "hammer_and_anvil", "armored_thrust"] } ]`.
- A wave group's `or` (optional, with a doctrine): other entries of the same front the commander may send it to instead. About 30 s before such a wave arrives, the commander picks one for the whole wave: the one nearest the staging place of the target it likes best (`Column` on the radio: `Enemy column coming in on West road`).
- `attack.generate` (optional; instead of `waves`, and needs a doctrine): `{ "waves": n, "start": soldiers, "grow": soldiers, "mix": [{ "unit", "weight", "fromWave"? }], "from": [entry names], "seed"? }`. Wave *k* (from 0) has at least `start + grow × k` soldiers, drawn squad by squad from `mix` by weight (a unit joins from its `fromWave`, 1 by default), all coming in at the first of `from` or one of the others the commander picks (as `or`). The draw depends only on `seed` and the wave's number, so the waves are the same every time, and each is checked like a listed one. `harness mission describe` lists them. `content/debug/river-town-endless.json` uses it.
- `attack.fronts` (optional; none by default): fronts after the main one, each `{ "entries": [entry names], "opens": { "kind": "taken", "sector": <name> } }`. A wave group from a front's entry is held while the front is closed; when the attacker takes `opens`, the front opens and everything held arrives at once at its entries, and its later groups come with their waves. An entry belongs to at most one front; every other entry is the main front's. The doctrine commands each front's squads as its own effort (*Recon in force*: its own probes and strikes; *Steamroller* deals squads to its axes as before). Linthal's mission opens a second front on the Schwettiberg once Betschwanden falls:

  ```json
  "fronts": [ { "entries": ["Schwettiberg"], "opens": { "kind": "taken", "sector": "Betschwanden" } } ]
  ```
- `abilities` (optional; none by default): per side, `{ "use": [ability ids], "airEntries"?, "assets"?, "paratroopers"? }`. At most 9 abilities per side, in the order of the ability bar (hotkeys 1–9); nothing can be used in prep. A side left out has no abilities.
  - `airEntries`: the map's air entries (by name) the side's planes fly from; an ability with an `airEntry` approach needs one.
  - `assets`: buildings placed for the side before the first tick, for free, in the defense's structure format, anywhere on the map (the ground and overlap checks still apply): the enemy's guns in its rear, hidden by fog, or the tutorial's buildings for the player. The number of guns (times their ammo) is the dial for enemy shelling. An ability cast from buildings needs a way to get one: placed here, or (for the player) sold in prep. `harness mission check` warns when the attacker's placed guns reach no deployment sector.
  - `paratroopers` (optional; plan M22): the unit that jumps when the side drops paratroopers (soldiers on foot); left out, the ability's own (`assault_squad`).

  ```json
  "abilities": {
    "defender": { "use": ["artillery_barrage", "recon_drone", "air_strike"],
                  "airEntries": ["West air", "Southwest air"] },
    "attacker": { "use": ["artillery_barrage"],
                  "assets": [{ "structure": "artillery_gun", "at": { "x": 308, "y": 110 } }] } }
  ```
- `"kind": "prep"`: the player buys a defense with `budget`, then starts the assault. `deploy` names the sectors (by name, from the map) where the player may deploy and build; `units` and `structures` (ids) are for sale. Nothing is placed at the start: everything the player has, they bought. `limits` (optional) caps a structure of one piece the player may have at once, built or a site, whether bought in prep or laid out by engineers: `"limits": { "artillery_gun": 4, "drone_station": 4, "tank": 2 }`. It caps a unit the same way: at most so many squads of it standing, in prep and in the assault. A limit names something for sale and is at least 1; one not named is limited only by its cost. The order at the cap is refused with `Artillery gun limit reached (4)`, and the palette shows `have/most`.
- `defense` (in `"kind": "prep"`, optional): what's placed before the first tick, as if the player had bought it, through the same checks and paid from the budget; everything in it sells back in prep. The sim reports the defense standing at the assault's start in this format, and a retry starts from it. A file for `harness battle --defense` may add `"assault": [{ "at": 120, "command": { "player": 0, "order": { "kind": "recruit", … } } }]`: commands `at` seconds after the assault starts, which the harness plays and the game ignores:

  ```json
  "defense": {
    "zones": [ { "area": { "x": 185, "y": 20, "width": 2, "height": 14 } } ],
    "squads": [ { "unit": "rifle_squad", "to": { "kind": "zone", "zone": 0 } },
                { "unit": "mg_team",     "to": { "kind": "building", "building": "Town hall" } },
                { "unit": "rifle_squad", "to": { "kind": "point", "at": { "x": 300, "y": 190 } } },
                { "unit": "rifle_squad", "to": { "kind": "assault", "at": { "x": 300, "y": 190 } } },
                { "unit": "engineers",   "to": { "kind": "wire", "bridge": "Town bridge" } } ],
    "structures": [ { "structure": "sandbags", "at": { "x": 186, "y": 20 }, "turned": true } ] }
  ```

  A zone is an index into the defense's `zones`; buildings and bridges are named; a squad sent to a point or a bridge spawns around it (the bridge's end nearer the defender's home). An entry the player couldn't have bought is an error that names it (`setup.start.defense.squads[3]: Outside your deployment area`).
- `"kind": "assault"`: a debug or test battle with both sides placed, `{ "kind": "assault", "squads": [ …squad groups… ] }`, running from tick 0.

### Missions for any map

A mission for a map made in the editor lives in `missions/<map>/<id>.json` (`<id>`: lowercase words joined by `-`); the folder says which map it plays on, so `harness battle` and `sweep` find the map without `--map`. River town's missions stay where they are, named after it.

```
cargo run -p harness --release -- mission new test-valley hold          # the starter, for a built map
cargo run -p harness --release -- mission check content/missions/test-valley/hold.json
cargo run -p harness --release -- mission check --all                   # every mission (npm run check:missions)
cargo run -p harness --release -- mission describe content/missions/test-valley/hold.json
cargo run -p harness --release -- mission schema                        # content/missions/mission.schema.json
```

- `new` writes the starter (`missions/starter.json`): the attacker holds the sectors its entries lie in (all but one, at most), the defender the rest and deploys there and holds the sector of its home (the rally point farthest from the first entry), with its command post on the nearest clear ground; every wave comes in at every entry. On a map where every sector has an entry there's no ground to stage on: the waves assault the defender's home without a doctrine.
- `check` lists every problem, one per part of the mission (homes, territory, start, attack, abilities, briefing, objective, command post, Supplies; a part whose inputs failed isn't checked), as `error: mission › attack.waves[1].groups[0].from: no entry named "North" (entries: East road, Mill lane)`, and places the example defense (`<id>.example.json`) as **Load example defense** does. Then the warnings: a deployment sector less than `entryToDeploy` m on foot from an entry the attack uses. It's `map_source::mission::check`, which the editor runs on every edit too. The game's `Sim::new` fails with the first of the same problems (`MissionSetup::validate`).
- `describe`: the sides, homes, deployment area and what's for sale (and what the budget buys of each unit), each wave with its squads, soldiers, armour, entries and arrival at momentum 0, the entries used and not, the abilities, the objective and the score's tiers.

**In the editor**, *Map | Missions* shows the map read-only in the game's look with the open mission over it: sectors washed in their holder's colour, the deployment area hatched, the kept sectors outlined in amber, bridges to blow crossed out, each side's home, the command post. The mission tools set them with a click (*Territory*, *Deploy*, *Keep*, *Bridges*, the homes, *Command post*); the form sets the briefing (40 and 400 characters), objective, score, prep, Supplies, doctrine, interval, waves (unit, count and entry per group, with a timeline) and each side's abilities. It has its own undo, **Save mission**, and **Test play mission** (the game at `?map=<map>&mission=<map>/<id>`). Its problems are listed by field; a click goes to the field. Renaming a sector, entry or bridge on the map renames it in every mission of the map; what other map edits break (a sector merged away) shows under *Missions* in the map's Problems. **Resize…** moves the missions with the map.

**In the game**, the mission list shows the editor's built maps under **Your maps**, each with its missions; Play loads the map and the mission's briefing. Best medals are kept per `<map>/<id>`.

**Prep.** The player deploys squads into zones (rectangles they draw) or buildings, and builds structures, all inside the deployment area; the budget pays, and anything sold back in prep (a squad, a structure, a zone with its squads) is refunded in full. The squads holding a zone split it along its long side, each a share as long as its squad size; soldiers spread over their share, and a squad that fell back returns to it after it rallies. The simulation runs during prep, so deployed squads walk to their posts. In the assault, squads can still be sent anywhere, and fresh ones are bought with Supplies (below); nothing can be sold.

**The command post and Supplies** (plan M24):

```json
"commandPost": { "at": { "x": 72, "y": 190 } },
"supplies": { "bounty": 0.4, "maxSquads": { "defender": 60, "attacker": 120 }, "attacker": { "start": 0 } }
```

- `commandPost.at` is the middle (m) of the player's command post, the structure with `"base": "command"` in `structures.json`. It stands from the start, in a sector the objective keeps (without an objective: one the player holds), on ground it may stand on, and not on the player's home or a rally point. Destroyed, the mission is lost; only blasts destroy it (its `hp`). It can't be sold back. A mission with an objective needs one.
- **Supplies** buy squads in the assault. The player starts with what prep left of the budget, 1:1. Each enemy soldier killed pays `bounty` (0–10, by default 0) × his unit's cost ÷ its squad size, whatever killed him; a soldier killed by his own side's ability or shell pays nobody. The attacker earns the same way and starts with `attacker.start`; it doesn't spend any yet.
- **Recruiting:** the mission's `units` at their `cost`. A squad appears next to the command post and walks to its point, zone or building; a gun is towed to its point, then stands for good. It's refused at the unit's limit, while it cools down (`recruit.cooldown` in `units.json`), with `maxSquads` squads standing, or without enough Supplies.

**Squad groups.** A group is:

```json
{ "unit": "rifle_squad", "side": "attacker", "at": { "x": 524, "y": 52 }, "count": 50,
  "order": { "kind": "moveTo", "to": { "x": 330, "y": 60 } } }
```

`count` squads of `unit` are placed on free cells around `at` (meters), squad by squad, on ground the unit's class can enter and connected to `at`. `order` is `{ "kind": "hold" }` (the default), `{ "kind": "moveTo", "to": … }` (advance), `{ "kind": "assault", "to": … }` or `{ "kind": "garrison", "building": <destructible index> }` (a standing building; the unit must be able to garrison). Squads sent to the same point share one flow field and spread into a formation around it.


**Objectives, score and briefing** (optional; a mission without an objective never ends on its own, like the debug battles):

```json
"briefing": { "name": "Hold the line", "text": "Hold West road and Church hill for ten minutes." },
"objective": { "kind": "holdTheLine", "keep": ["West road", "Church hill"], "seconds": 600 },
"objective": { "kind": "demolish", "bridges": ["North bridge", "Town bridge", "Mill bridge"],
               "keep": ["West road", "Church hill"], "seconds": 600 },
"score": { "per": { "held": 400, "retaken": 200, "kept": 10, "supplies": 1, "secondsLeft": 5 },
           "tiers": { "silver": 1740, "gold": 1850, "platinum": 2450, "diamond": 2750 } }
```

- An objective is written from the defender's side: it needs `"player": "defender"`, a prep start, an attack and a `commandPost`. `keep` names sectors the defender holds at the start (at least one); `bridges` names bridges; `seconds` (60–3,600) counts from the assault's start: how long to hold, or the deadline for the bridges. `briefing.name` is at most 40 characters, `text` at most 400.
- **The rules,** checked at the end of every tick of the assault, losses first. Lost: the player's command post is destroyed; the attacker holds a `keep` sector (once it's taken, not while it's contested); the player has no squad that isn't routed; for `demolish`, `seconds` passed with a target standing. Won: every wave has arrived and the attacker has no squad that isn't routed; for `holdTheLine`, `seconds` passed; for `demolish`, every target is down. The first rule that holds ends the battle and the world stops.
- **The score** of a win (a loss has none): `held` per starting sector the player holds at the end, `retaken` per sector taken back during the battle, `kept` per own soldier alive in a held sector connected to the player's home (soldiers cut off behind a blown bridge, or in the enemy's sectors, don't count), `supplies` per point of Supplies left (what prep didn't spend, and the bounties), `secondsLeft` per second left on the clock (0 for a line held to the end). Weights 0–10,000. Bronze is any win; `tiers` are the least scores for Silver, Gold, Platinum and Diamond, rising.

A command log is a list of `{ "tick": t, "command": … }`; each command goes into the step that starts at tick `t`.
