# M15: Ability assets

## Context

Today, abilities come from nowhere. `useAbility` checks the phase, ownership, the target's shape and place, the cooldown and the command points, with "no sight or range check" (`orders/abilities.rs`). The cooldown is one `ready_at` per side and ability (`abilities.rs`). The sim has no guns and no aircraft: the shells, the plane and the drone are only drawn by the client (`render/flights.ts`). Nothing on the map can stop an ability, so the only answer to a barrage is to be somewhere else.

M15 builds the first iteration of [Abilities come from assets on the map](../implemented-ideas.md#abilities-come-from-assets-on-the-map). Each ability gets a building that has to be placed, can be found, and can be destroyed:

| Ability | Asset | Limits |
|---|---|---|
| Artillery barrage | **Artillery gun** | range, reload, ammo |
| Recon drone | **Drone station** | reload |
| Air strike | **Air control post** | reload; the plane flies in from an **air entry** at the map's edge |

Air entries give the air strike a real approach, which is where [AA](../implemented-ideas.md#aa-team-flak-tank-sam-carrier-aa-gun) can stand once it exists.

What the code gives us:
- **Structures** have hp, take `structureDamage` from blasts (`map/demolish.rs` `wear`), are removed at 0 hp, can be built by engineers as sites, and can stamp a kind of ground (`StructureEffect::Ground`). `map::build` is their only writer.
- **The fog** already hides enemy structures in the snapshot and in `CommanderView` (`enemy_structures`).
- **A strike** keeps its ability, side, target, cast tick and seed. Each impact is a pure function of the strike and its beat (`abilities/strike.rs`), so the client knows where a shell lands before it does.
- **The air strike's target** is a line with a start and a heading (`Target::Line { from, toward }`). The player drags it, and the client draws the plane along it.

## Decisions

1. **Assets are structures.** There are three new fixed-shape structures, each a `ground` effect on the new ground kind `post`. A `post` is impassable and gives cover next to it, like a small house:
   - `artillery_gun` "Artillery gun", 3×3 cells;
   - `drone_station` "Drone station", 3×3;
   - `air_control_post` "Air control post", 4×4.

   They cost prep budget, and engineers can build or rebuild them in the assault with long `work`. Hp, wear and removal come from the existing `Ground` effect. One structure is one asset: two guns are two barrages. An asset counts only once it is `Standing`, not while it's a site. Radar stays free as a word for a later air search radar.
2. **An ability names its assets** in `abilities.json`. An ability without `assets` works as today.
   ```json
   "assets": { "structures": ["artillery_gun"],
               "reach": { "kind": "within", "range": 600 },
               "ammo": { "kind": "rounds", "count": 5 } }
   ```
   - `reach`: `anywhere` (the default) or `within { range }`.
   - `ammo`: `unlimited` (the default) or `rounds { count }`, the number of casts per asset.
   - With assets, `cooldown` becomes each asset's reload.
   - Only the gun has a range and ammo. The station and the post only enable their ability: while one stands, it can be cast anywhere.
3. **No command points.** All three abilities cost 0, missions drop `commandPoints` (it becomes optional), and the HUD hides the counter for a side without income. Assets, reload and ammo are the limits. The command point code stays for later abilities.
4. **The cast picks the asset.** Among the side's standing assets of the ability's kinds, the order keeps those in reach of the target that have ammo left, are ready, and haven't been taken by another cast queued this tick. It picks the one with the most ammo left, then the nearest, then the first in slot order. If none qualifies, the order refuses with the first reason that applies, in this order:
   1. "Build an Artillery gun first"
   2. "No Artillery gun left"
   3. "Out of range of your guns"
   4. "Your guns are out of ammo"
   5. "Artillery gun ready in 0:12"

   An empty gun stays on the map: it still blocks movement and can still be hit.
5. **Each asset's use is stored as facts.** `Abilities` keeps `SecondaryMap<StructureId, AssetUse { ready_at, fired }>`, in slot order, and `abilities::run` is its only writer. "Reloading" (`ready_at > now`) and "ammo left" (`count − fired`) are derived. `run` drops the entries of assets that are gone. The per-side `ready_at` stays for abilities without assets. The attacker's momentum still shortens the reload.
6. **A strike has an origin.**
   - `Cast` gets `reload: Reload { Side | Asset(StructureId) }`: where the reload goes.
   - `Cast` and `Strike` get `origin: Origin { Overhead | From { at } }`: where the shells, the drone or the plane come from.
   - Abilities get `approach`, an enum:
     - `none` (the default);
     - `asset`: from the asset that fired (the gun, the drone station);
     - `airEntry { speed }`: from the side's air entry nearest to the run's start.
7. **Air entries are on the map.** They are named points at the map's edge in `maps-src` (`airEntries: [{ name, at }]`), placed in the editor like road entries. `map-source` checks that the names are unique and that each entry is at the edge (a warning otherwise). Each mission lists the entries each side flies from: `abilities.<side>.airEntries: ["West air"]`.
8. **The air strike is dragged as today.**
   - The plane flies from its entry to the run's start, turns in, flies the run, and goes on straight.
   - Its first bomb falls when it arrives. `Strike::start` is `cast + |run start − origin| / speed`, derived rather than stored, and every beat counts from `start` instead of `cast`. The ability's own `delay` shrinks to the time it takes to line up.
   - `Strike::flight_path()` gives `[origin, run start, run end]`, for AA to read later.
   - The drone keeps its fixed delay.
9. **The enemy has guns.** A mission places structures for a side at load, for free: `abilities.<side>.assets: [{ "structure": "artillery_gun", "at": … }]`. They use the defense's piece format and go through the same site checks, without the deployment area.
   - The attacker's guns stand in its rear, hidden by fog. Their number and ammo replace the old command point income as the dial for enemy shelling.
   - `CommanderView` gets `own_assets(ability)`: the commander's own assets, so they are not fog-filtered.
   - `bombard` only scores aim points in range of a usable gun.
   - The commander doesn't hunt or guard assets yet.
10. **Shells fly from their gun.** Each shell leaves its gun on a ballistic arc (a height parabola with a ground shadow) and lands where and when the sim says: inside the circle the player aimed at, with today's timing. An own gun shows a muzzle flash. An enemy shell is drawn only where it flies over ground the viewer sees: it comes out of the fog, and the gun stays hidden until it is scouted. The drone launches from its station and returns there.
11. **Readability.**
    - **Ability bar:** each ability shows its ready assets out of all of them and the next ready time; the barrage also shows its ammo left. A button with no asset, or with every gun empty, is greyed with the sim's reason. The snapshot's `availability` is `ready | reloading { inTicks } | empty | noAsset`.
    - **Aiming:** while an ability is picked, its assets are highlighted with their timers, each gun's range circle is drawn, and the pointer is blocked outside every usable gun's range.
    - **Air strike:** the preview draws the path from the entry, with the turn, and the corridor. The player's air entries show at the map's edge in prep and while the air strike is picked.
12. **Missions.**
    - Every mission whose defender has these abilities sells the three buildings in prep, and its example defense places them in the rear.
    - The tutorial's mission places them for the player, and the ability cards point at them.
    - `harness mission check` refuses an ability that a side can never get an asset for, an unknown air entry, and an `airEntry` ability without entries. It warns about an attacker barrage whose guns reach no deployment sector.

## Order of work

1. Docs: this plan, M15 in the implementation plan, and the idea marked `picked`.
2. Map: `airEntries` in `map-source` and `MapDef`, the editor's tool, and the maps (River town, Hochdorf, Linthal, Practice field). Then `build:maps`.
3. Content: the `post` ground, the three structures, and the abilities' `assets` and `approach`, with load tests. Check first that a `fixed` shape with a `ground` effect loads and places: today only lines use it.
4. Sim:
   - the asset store, `useAbility`'s checks and pick, `Reload` and `Origin`, `Strike::start` and `flight_path`;
   - the state hash, snapshot and catalog;
   - the mission's `airEntries`, `assets` and optional `commandPoints`.
5. AI: `own_assets`, and `bombard` in range.
6. Missions: the enemy's guns, the defender's buildings, the example defenses, the tutorial, no command points, and harness `describe`, `check` and `--ledger` (casts and ammo per asset).
7. Client: looks with a reload ring and ammo pips, the ability bar, the targeting previews, the air entry layer, and the shells, plane and drone in `flights.ts`.
8. Balance: `harness battle --ledger` and `sweep` (ammo, gun count, range, plane speed), and River town's targets again. Enemy shelling changes from command point income to guns × ammo.

## Tests

- **Load:** unknown asset structures, `approach: asset` without assets, and the bounds of `range`, `count` and `speed`.
- **`useAbility`:** each refusal in Decision 4's order, the pick (most ammo, then nearest), and two casts in one tick taking two assets.
- **`abilities::run`:** reload and `fired` per asset, momentum on the attacker's reload, entries dropped with their structure, and `start` with the beats counted from it.
- **Scenarios:**
  - the 6th barrage from one gun is refused;
  - two guns alternate;
  - a destroyed post stops air strikes;
  - two stations send two drones in a row.
- **AI:** a gun that can't reach the cluster doesn't fire.
- **Client (`flights.ts`):** the arc lands on the impact at its tick, the fog clips enemy shells, the plane turns in, and the drone leaves from its station.
- **Groups for the user:** `test:determinism` (hash, tick), `test:slow`, `test:river`, `test:balance`, `check:maps`, `check:missions`, `test:e2e` (tutorial, HUD).

## Later

- [AA team and SPAAG](../implemented-ideas.md#aa-team-flak-tank-sam-carrier-aa-gun), which read `flight_path`.
- The commander scoring and guarding assets.
- Firing that reveals a gun ([Counter-battery](../ideas.md#counter-battery)).
- Resupply for empty guns.
- Range for the drone and the post.
- An air search radar.
- Picking the gun by hand.

## As built (2026-12-08)

What differs from the decisions above, and why:

- **Air entries are a point kind** (`"kind": "airEntry"` in `maps-src`'s `points`), not a separate `airEntries` list: the editor's point tool, the inspector, resizing and naming already handle points. The built map has `airEntries: [{ name, at }]`. `map-source` warns about one more than a cell from the edge; the sim checks names and bounds. River town has *West air*, *Southwest air* and *East air*; Hochdorf, Linthal and Practice field one or two per side.
- **The refusal for no building** is "Build an X first" when the player's mission sells one (engineers can rebuild it too), and "No X left" otherwise (the attacker, the tutorial). The sim keeps no history of what stood.
- **The reported defense** (`report_defense`, which a retry places) lists only structures the mission sells, so the tutorial's buildings, which its mission places, aren't placed twice.
- **The barrage reloads in 65 s**, not 45. With the enemy's points gone its gun fires from the first gathering, every reload, instead of first at 90 s and then every 90 s; at 45 s *Hold the line*'s respond defense fell from 19 wins to 14. 65 s puts the targets back near the baseline (seeds 1–20):

  | Target | Before M15 | Now |
  |---|---|---|
  | Example defense | won 16 | won 16 |
  | Example + respond | won 19 | won 18 (best Platinum) |
  | Barrage alone / reserves alone | — | 16 / 18 |
  | Axes north / main / forest | — | 12 / 16 / 18 |
  | Bridges (delay & demolish) | won 11 | won 16 |
  | Doing nothing | won 0 | won 0 |

- **The bridges mission has no enemy guns.** Shelling from the first gathering killed the engineers wiring the bridges (2 wins of 20); without the enemy's barrage it's 16, easier than before (11). Its tiers may want a look.
- **Ammo is 5 barrages per gun**; more ammo didn't help the defender (one gun ran dry once in 20 battles) and armed the enemy. Range 500 m, plane 120 m/s with a 2 s line-up.
- **Missions:** every mission with the defender's abilities sells the three buildings and its budget grew by their cost (River town and its family +330, Hochdorf and Linthal +450 for two guns, Practice field +330), so a defense that buys them keeps its score. The attacker gets one gun in its rear (two on Hochdorf and Linthal). The example defenses buy them in the rear (River town: gun at cell (30, 60), station (30, 104), post (20, 96)). The tutorial's mission places them; its *assets* card points at them.
- **The editor** sets a side's air entries and command points (now optional); placing a side's assets is done in the JSON for now.
- **The client:** each building has its own look, and the player's carry a reload ring and ammo pips; the ability bar shows `ready/standing · ammo` and, greyed, the sim's reason; aiming rings each building (green ready, amber with its countdown), dashes each gun's reach, draws the plane's way in with its turn, and blocks the pointer where no ready, loaded gun reaches; the player's air entries show in prep and while the air strike is aimed. Shells fly on an arc from their gun (an enemy's only over ground the viewer sees), the own gun flashes, the plane comes from its air entry and turns in, the drone leaves from its station and lands back on it.
- **Not done:** the plan's open *Later* items, and placing assets in the editor.

## Since (2026-12-09): fewer guns, further back

The guns reached only 500 m, so on Hochdorf and Linthal the example defenses stood them, and the drone station, on the defense line. Now:

- **The barrage reaches 1,000 m.** The defender's guns stand in the rear and still reach the line and the enemy's nearest staging points; the enemy's stand in its rear too (Hochdorf's moved back to the east end of Kleiner Grund, about where they reach what they did before).
- **Missions limit the buildings** (`start.limits`, per structure of one piece): the player may have at most so many, built or a site, bought in prep or laid out by engineers. Hochdorf 4 of each, Linthal 3, River town, its bridges mission and Practice field 2; the starter 2. The palette shows `have/most`. This is a building block for resupply.
- **The example defenses** keep two guns, a station and a post: Hochdorf's guns at cells (690, 300) and (690, 600), the station at (600, 450); Linthal's guns at (322, 283) and (330, 330), the station at (270, 380). Both are out of reach of the enemy's guns.
- Balance after the change is still to measure (`test:slow`, `test:river`, `test:balance`): the enemy's barrage reaches deeper too.
