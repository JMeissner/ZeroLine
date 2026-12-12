---
name: mission-design
description: Make or change a ZeroLine mission for a map (content/missions/<map>/<id>.json) with the `harness mission` commands - new, check, describe - set its score tiers from `harness battle` over many seeds, and play it. Use when asked to write, tune, balance or fix a mission, its waves, objective, budget or medals, or to give a map made in the editor something to play.
---

# Designing a mission

A mission is one file, `content/missions/<map>/<id>.json`; the folder names the map (`maps-src/<map>.map.json`, built into `content/maps/<map>.json`). The format is in `content/README.md` (*Missions*) and, field by field, in `content/missions/mission.schema.json`. River town's missions (`content/missions/river-town*.json`) ship with the game; edit those only when asked.

Run every command from the repository root (`export PATH="$HOME/.cargo/bin:$PATH"` first in Git Bash). `H` below is `cargo run -q -p harness --release --`.

## The loop

1. **The map first:** it must build without errors (`H map check maps-src/<map>.map.json`, then `npm run build:maps`). See the skill `map-design`.
2. **Start:** `H mission new <map> <id>` writes the starter from `content/missions/starter.json`: the attacker holds the sectors its entries lie in, the defender the rest (and deploys there), the defender keeps the sector of its home, every wave comes in at every entry, a placeholder score. It checks clean as it is.
3. **Edit** the file. The parts:
   - `territory`: every sector named once, `defender` or `attacker`. A doctrine needs the attacker to hold one (it stages there).
   - `home`: each side's rear, on ground every unit can stand on (not water, a ford, a building).
   - `commandPost.at`: the middle (m) of the player's command post, in a sector the objective keeps, behind the line and off the roads, clear of the home and the rally points. Squads bought in the assault come from it, and losing it loses the mission.
   - `supplies`: `bounty` (the share of a killed soldier's cost it pays; 0.4 to start with) and `maxSquads` per side (above what the example defense places, or nothing can be recruited).
   - `start.deploy`: the defender's sectors the player may build in; `units`, `structures` for sale; `budget`.
   - `start.limits`: how many of a unit, or of each ability building (`artillery_gun`, `drone_station`, `air_control_post`) the player may have; scale with the map (River town and Practice field 2, Linthal 3, Hochdorf 4). The gun reaches 1,000 m: in the example defense, put the buildings in the rear, the guns where they still reach the line and the enemy's nearest staging points, out of reach of the enemy's guns.
   - `attack`: `doctrine` (`steamroller`) or none (then every group needs a `moveTo` or `assault` order), `interval` (s between waves at momentum 0), `waves[].groups[]` of `{ unit, count, from: <entry name> }`.
   - `objective`: `holdTheLine { keep, seconds }` or `demolish { bridges, keep, seconds }` (bridges by name: a road's crossings are `<road> bridge`, `<road> bridge 2`, …), with a `score`.
   - `briefing`: `name` (≤ 40 characters) and `text` (≤ 400).
4. **Check:** `H mission check content/missions/<map>/<id>.json` lists every problem by field with what would fit (`error: mission › attack.waves[1].groups[0].from: no entry named "North" (entries: East road, Mill lane)`). One per part: fix them and check again. Warnings (a deployment sector a short walk from an entry the attack uses) don't stop it.
5. **Read:** `H mission describe content/missions/<map>/<id>.json`: who holds what, what the budget buys, each wave's squads, soldiers, armour, entries and arrival, the objective and the tiers. Use it to see the pressure over time without playing.
6. **Fight it:** `H battle --content content --mission content/missions/<map>/<id>.json --seeds 1..20` (the map comes from the folder). With no defense the defender has nothing: every seed should lose. Give it a defense to measure what a player could do: an example defense `content/missions/<map>/<id>.example.json` (a `Defense`: zones, squads, structures; the format of `content/missions/river-town.example.json`), played with `--defense content/missions/<map>/<id>.example.json`. `--ledger` says what each unit, ability and structure did; `--set mission.attack.waves.0.groups.0.count=4` tries a value without editing the file; `H sweep … --vary <path>=a,b,c` tries several.
7. **Set the tiers** from the example defense over many seeds: `H battle … --defense <example> --seeds 1..40`. Each won seed prints its score (`won: held 300 s · Silver 1870`). Silver about the median win, Gold about the top quarter, Platinum and Diamond for what a better defense than the example reaches. Tiers must rise: silver < gold < platinum < diamond.
8. **Play it:** in the editor (`npm run editor`), *Missions* → the mission → **Test play mission**, or the game at `/?map=<map>&mission=<map>/<id>`. Built maps' missions also show under **Your maps** in the mission list.
9. `npm run check:missions` checks every mission and the schema; `npm run check` runs it.

## In the editor

*Map | Missions* in the editor's bar opens the map's missions: the map read-only, the mission drawn over it (sides washed in their colour, the deployment area hatched, the kept sectors in amber, bridges to blow crossed out, the homes, the command post). Click sectors with *Territory*, *Deploy* and *Keep*, bridges with *Bridges*, place the homes and the *Command post*; the form has the rest. Problems are listed by field as `mission check` prints them. When you change a mission file, the open editor reloads it (or offers to, if it has unsaved edits). Renaming a sector, entry or bridge in the map editor renames it in every mission of that map; check them after map edits made from the command line (`H mission check --all`).
