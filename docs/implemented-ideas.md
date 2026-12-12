# ZeroLine — Implemented ideas

> Ideas and playtest findings from [ideas.md](ideas.md) that are built. They move here when they're done, so the ideas list holds only what's still open.

---

## How to use this

Move an entry here once it's built, under the same area it had in [ideas.md](ideas.md). Keep its **Problem** and **Idea**, and add what was built:

```
### Name of the idea
Status: done (December 2026, commit abc1234) · Source: playtest 2 / own idea / design-research §X
**Problem:** what hurt before.
**Idea:** what was meant to change.
**Built:** what the game does now, and where it's described (architecture, content).
```

Playtest findings move here by round once they're fixed. A finding that isn't fixed stays in [ideas.md](ideas.md).

---

## Playtest findings

First round (December 2026, tester 1, River town). Fixed in the same round (commit ad0e21a):
- "Intel would be nicer under the map, so you see it all at a glance." → Intel sits under the minimap.
- "Stats for the troops, or a short description. What do the Engineers do?" → the card next to the build panel: role, numbers, Effective against, Weaknesses.
- "Can sandbags be placed by dragging?" → sandbags and roadblocks are lines, dragged and paid per length.
- "When do troops stop moving?" → the squad panel says why under each status.
- "The Blow button should be at the bridge, not in the side panel." → Blow sits on the map at the wired bridge.
- A picked unit put itself away while moving the map: a right-drag pan counted as a right click. Now only a right click or Esc puts it away.

Still open from this round: "Should Intel also report false things?" → [False intel](ideas.md#false-intel).

---

## Gameplay and rules

### Asymmetric sight in forest
Status: done (December 2026, commit a5f6f3a) · Source: own idea
**Problem:** sight through trees was symmetric: within `shortSight` (25 m), a soldier in the open saw one in the wood exactly when the wood saw him. A wood gave no edge to whoever held it.
**Idea:** seeing into a wood is harder than seeing out of it. A soldier in the trees sees the open ground in front of him at full range, while one in the open sees only a short way in.
**Built:** two combat rules in `content/combat.json`: `seeOut` (10 m) and `muzzleFlash` (3 s). Soldiers in a wood's fringe see out at full range; from the open, sight stops at the tree line. Line of fire stays symmetric, so a fringe soldier who fires can be fired back at, and each shot shows his position to the enemy for the muzzle flash's time. Builds on forest as short sight instead of a wall (commit 34c5ecf, also from playtest 1). Details: [architecture.md §4.8](architecture.md#48-map-vision-and-movement), tested in [the woods-edge matchup](../crates/sim/src/tests/matchups.rs).

### Abilities come from assets on the map
Status: done, first iteration (December 2026, [M15](implementation-plan.md#m15-ability-assets), commit 7304176) · Source: own idea
**Problem:** abilities came from nowhere. Nothing on the map could stop them, so the only counter to an enemy barrage was to be somewhere else.
**Idea:** each ability comes from a real asset on the map: artillery guns placed in prep, a drone team for the recon drone, a post for the air strike. An ability can only be cast when one of its assets is in range of the target and ready (not reloading or out of ammo). That adds a layer of countering: kill the enemy's guns and their barrage stops. The cooldown moves from the ability to the asset, so more guns mean more barrages. The enemy gets the same rules, with its assets hidden by fog until found.
**Built:**
- Three structures, each one asset: `artillery_gun` (3×3), `drone_station` (3×3) and `air_control_post` (4×4), bought in prep and rebuilt by engineers in the assault. A destroyed one takes its casts away.
- An ability lists its `assets` in `content/abilities.json`: `reach` (`anywhere` or `within { range }`) and `ammo` (`unlimited` or `rounds { count }`). The gun reaches 500 m and holds 5 barrages, reloading in 65 s; the station and the post only enable their ability. Each asset's `ready_at` and `fired` are stored, and "reloading" and "ammo left" are derived. A cast picks the asset with the most ammo, then the nearest, and a refusal says why ("Build an Artillery gun first", "Out of range of your guns", "Artillery gun ready in 0:12").
- Command points are gone from the three abilities; assets, reload and ammo are the limits. Missions make `commandPoints` optional (M24 removed them).
- The air strike's plane flies in from an **air entry**, a named point at the map's edge (`"kind": "airEntry"` in `maps-src`), then turns in along the dragged run. Its first bomb falls when it arrives.
- The enemy has guns too: a mission places them for the attacker (`abilities.<side>.assets`), hidden by fog, and the commander's `bombard` only aims where a usable gun reaches. Shells leave their gun, and enemy shells come out of the fog.
- Readability: the ability bar shows ready assets, the next ready time and the barrage's ammo; picking an ability highlights its assets and draws each gun's range.
- On the map they're drawn as the units are, in their side's color (`AssetLayer`): the gun on its carriage in a pit ringed with sandbags, turning onto each target and recoiling as each shell leaves with a muzzle flash and smoke; the drone station's truck by its pad, its drone parked while it's home; the air control post's command vehicle with dish and mast in its ring of sandbags. Zoomed out each shows a map symbol (APP-6's field artillery, UAV and fixed-wing marks). Seen from above a shell flies straight from its gun, its height in its size and shadow; blasts leave a fireball, smoke and a scorch that fades. The plane flies in from its air entry and turns onto its run round a circle (`bridge/planePath.ts`); the drone joins and leaves its orbit along tangents.
- Details and what differed from the plan: [plans/m15-ability-assets.md](plans/m15-ability-assets.md), *As built*.

**Not built yet** (still open in [ideas.md](ideas.md)): the commander hunting and guarding assets, firing that reveals a gun ([Counter-battery](ideas.md#counter-battery)), [AA](#aa-team-flak-tank-sam-carrier-aa-gun) guarding an asset, resupply for empty guns, range for the drone and the post, picking the gun by hand, and placing assets in the editor (the air search radar came in [M19](#air-search-radar-and-sam-battery)). [Decoys](ideas.md#decoys), [Camouflage](ideas.md#camouflage), [Forward observer](ideas.md#forward-observer), [Command post](ideas.md#command-post), [Fighter cover](#awacs-armor-radar-sweep-loitering-munition-fighter-cover) and [Rocket launcher truck](ideas.md#rocket-launcher-truck) build on it.

---

## Units, structures and abilities

### Trenches
Status: done (December 2026) · Source: own idea, design-research §B.1, §F
**Problem:** sandbags were the only cover a defender could build, they stopped every weapon alike, and every line ran along the grid. Nothing made the shape of a position matter, and nothing could be built once the attack came.
**Idea:** trenches that steer explosions. A shell that lands in a trench runs along it: far down a straight one, stopped where it turns sharply. Zig-zags are safer, but take more digging for the same front. Trenches stop rifles and MGs well, cannons little, and artillery and air strikes not at all. Sandbags, roadblocks and trenches are bought in prep for a little budget, or dug by engineers during the assault for free, a few seconds a cell.
**Built:**
- Sandbags, roadblocks and trenches are lines drawn at any angle (Shift: 15° steps); a drag that starts on the end of one of the player's lines of the same kind goes on from it.
- Weapons have a calibre (`small`, `heavy`, `explosive`), and `combat.json` has a cover table per calibre. A trench gives 0.8 cover against small arms, 0.5 against heavy rounds, 0.2 against explosive ones, and no blast cover.
- The trench's `channel` in `content/structures.json` (`reach` 30 m, `carry` 0.8, `turn` 30°) runs a blast along it. The client draws each run as a flash down the trench.
- Engineers (`"builds": true`) lay a line out in the assault from the squad panel and build it cell by cell: `work` per cell in `structures.json` (sandbags 30, roadblock 45, trench 60 soldier-seconds: 5, 7.5 and 10 s for a full squad). Not on ground the enemy holds; pinned or shaken engineers stop. A click on a site sends more engineers to it.
- Details: [architecture.md §4.8](architecture.md#48-map-vision-and-movement). Tests: `combat/channel/tests.rs`, `construction/tests.rs`, `orders/tests/lines.rs`, `core/line.rs`.

### Sniper team
Status: done (December 2026) · Source: own idea, design-research §F
**Problem:** nothing reached past what a squad could see for itself, and every weapon fired at the nearest squad it could hurt. An MG team behind a rifle squad was safe until the rifles were dead.
**Idea:** two soldiers with long range who pick off the most valuable targets first. Once spotted, they die fast.
**Built:** without the squad-leader mechanic the idea first had:
- `sniper_team` (2 soldiers, cost 100) carries a 300 m `sniper_rifle` but sees only 140 m, as far as a rifle squad. A weapon may now reach past its unit's sight: it fires at what its side sees, so the sniper needs others to spot for it. The prep card says so ("Spotters").
- The weapon field `picks: "valuable"` ranks enemy squads by worth per soldier (cost ÷ squad size, derived): AT teams, then MG teams, then riflemen, whatever their distance. A sniper aimed at a lesser squad turns to the better one when his next shot comes due.
- On the map: a dot with a scoped rifle above it, and the infantry symbol with a reticle. For the player only, in every *Hold the line* mission (not the tutorial).
- Details: `content/README.md` (weapons), [architecture.md](architecture.md). Tests: `combat/tests/sniper.rs`.

### Tank
Status: done (December 2026) · Source: own idea
**Problem:** the APC was the heaviest thing on the map. AT teams, minefields and roadblocks had only one kind of target, and an autocannon could hurt anything armored.
**Idea:** a heavy vehicle with a main gun whose shells hit an area. Rifles and MGs can't hurt it; only AT teams, mines, air strikes and other tanks.
**Built:**
- `tank` (one vehicle, cost 400, armor 2, health 1200) with a `tank_gun` (200 m, 500 damage, penetration 2). Its shells burst where they land: the weapon's `blast` (4 m radius, 70 damage) hits everyone near, friend or foe, and a missed shell lands up to `scatter` (10 m) off its target. The AT launcher now has penetration 2, so it hurts both APC and tank; the autocannon (1) hurts only the APC.
- Drawn as a wider hull than the APC's with a longer barrel (the turret look has a `barrel` length now), and the plain armour symbol. It keeps the APC's 1.5 m radius: the largest body in the content sizes the spatial hash, and a wider tank would have changed every battle.
- A unit for both sides, but in no shipped mission yet: `content/debug/river-town-tanks.json` (River town's *Hold the line* with tanks in place of APCs, and tanks for sale) is for `harness battle`. There, River town's example defense, made for APCs, wins 3 of 12 seeds.
- Tests: `tests/tanks.rs`.

### Mortar team
Status: done (December 2026, [M16](plans/m16-mortar-at-gun.md)) · Source: design-research §F
**Problem:** nothing on the map could reach squads behind a house or in a wood: every weapon needed a clear line of fire, and only the artillery barrage (an ability, aimed by hand) fired over cover.
**Idea:** a small team that fires in an arc over cover, houses and forest, onto targets that it or another squad can see. Shells hit an area and suppress.
**Built:** a squad that fires by itself, one shell at a time:
- `mortar_team` (cost 130): one tube served by a crew of three. The unit field `crew: { "kind": "served", "guns": 1 }` lets only the squad's first living soldier fire; the next takes over when he falls, and short-handed it fires `squadSize ÷ alive` times slower.
- Its `mortar` (300 m, against the barrage's 500) has `trajectory: { "kind": "arc", "minRange": 40, "flight": 4 }`: no line of fire needed, only that its side sees the target; never inside 40 m, never at a squad its own side stands close to (blast radius + scatter), never on the move. A shell is aimed when fired and bursts 4 s later where it was aimed (a `Shell` in `Combat`, then an `Explosion`): a squad that moves gets out from under it. 30 damage in 6 m, high suppression, one shell every 8 s.
- Tuning (`content/debug/river-town-mortar.defense.json` on the tanks mission, seeds 1–20): at 80 damage every 4 s it killed 79.5 per 100 cp (the MG team 14); at 30 every 8 s it's 9.5, and the defense wins 9 of 20 against the example's 8.
- Its gunner sets the mortar up before the first shell: the weapon field `setUp` (8 s standing still; moving packs it up). Each set-up mortar is a fact, the tick it's ready (`Combat`'s mounts); the snapshot's agent style says "setting up" or "set up".
- On the map: the gunner carries a mortar silhouette on the move; set up, the mortar stands on the ground in front of him (baseplate, tube toward its target, bipod), faint while he's still setting it up. Its shells fly on a high arc. The symbol is APP-6's mortar.
- Tests: `combat/tests/mortar.rs`.

### AT gun
Status: done (December 2026, [M16](plans/m16-mortar-at-gun.md)) · Source: own idea
**Problem:** every AT weapon could turn to face any threat, and every squad could be moved. There was no strong, fixed point to build a defense around, nor anything that flanking beats.
**Idea:** a towed gun placed in prep that can't move once placed. Long AT range, and a shield at the front.
**Built:** a squad that can't move:
- `at_gun` (one body, the gun and its crew, 1.3 m radius, cost 150, 300 health) with its own `at_gun` weapon (250 m, outranging the tank's 200; 600 damage). The unit field `mobility: { "kind": "emplaced", "arc": 60, "shield": 0.6 }`: it fires only within 60° of where it faces, and its shield is 0.6 cover against fire from inside that arc. Blasts ignore it.
- Placed in prep with a drag (`Place` / `DefensePlace` `emplacement { at, toward }`, `SquadOrder::Emplaced`); every order that would move it is refused ("AT gun can't move"), it isn't pushed, it never turns, and broken it falls silent where it stands. Selling it back in prep is how to place it again. It can't be in a setup's squads or an attack wave.
- Tuning (`content/debug/river-town-at-gun.defense.json` on the tanks mission, seeds 1–20): two guns in place of the example's two AT teams win 9 against 8, with 28 tanks killed against 25 and the same kills per 100 cp.
- On the map: a carriage with its trails turned by its facing, the shield and barrel by its aim; while it's placed, its field of fire shows as a wedge. The symbol is the anti-armour V on two wheels.
- Tests: `combat/tests/at_gun.rs`, `orders/tests/emplaced.rs`, `tests/defense.rs`.

### AT mines
Status: done (December 2026) · Source: own idea
**Problem:** the only minefield went off under anyone. There was no way to close a road to vehicles without closing it to infantry, and nothing to answer armor once the assault had started.
**Idea:** anti-tank mines that only vehicles set off. Bought in prep, and laid by engineers during the assault.
**Built:**
- `at_mines`: a 12 × 8 m field (cost 60) of 3 mines with a 700-damage blast, enough for an APC; infantry walk over it. The `mines` effect's `triggeredBy` lists the movement classes that set a field off; the minefield has both.
- Engineers can lay it during the assault, for free, like a trench (15 soldier-seconds a cell, about a minute for a full squad). The field arms only when its last cell is down; blasts don't wear down a field being laid. Engineers build fixed shapes too now, not only lines.
- Fewer, bigger amber dots than the minefield; the card says who sets it off. The ledger counts kills per mine structure.
- In every *Hold the line* mission (not the tutorial). Tests: `combat/mines.rs`, `construction/tests.rs`.

### Humvee
Status: done (December 2026) · Source: own idea
**Idea:** a lightly armored vehicle with an MG. It's fast, but rifle fire can destroy it (`armor: 0`, more health than a soldier).
**Built:**
- `humvee`: one fast car (8 m/s, 300 hp, `armor: 0`) with a heavy MG (`hmg`, 160 m, heavy calibre). Rifles hurt it; it sets off AT mines and flattens barbed wire.
- Attacker only for now, in Linthal's and Hochdorf's waves. Carrying troops is still open ([Fast reaction force](ideas.md#fast-reaction-force)).
- The commander's reserve is now units that can `garrison`, so a car is never held back with the line infantry (`ai/push.rs`); probes may take it.

### Rocket launcher truck
Status: done (December 2026) · Source: own idea
**Idea:** fires a heavy salvo, then drives off before you can strike back ("shoot and scoot").
**Built:**
- `rocket_truck` with `rockets`: an arc weapon (450 m, minimum 120 m, 15 s to set up) that fires in salvos: a weapon's new `salvo { rounds, reload }`, 8 rockets 0.6 s apart, then 45 s to reload (`combat/salvos.rs`; the gunner's salvo is a fact, firing or reloading).
- Fire support (`ai/push/support.rs`): squads whose weapon lobs don't go in. From the launch each drives to a spot `fireSupport.standoff` × its range back from the target, and when it starts reloading it drives `scoot` m across to another ("shoot and scoot"). Probes never take them.
- Enemy only, in the second half of Linthal's and Hochdorf's waves. Counter-battery is still open.

### Forward observer
Status: done (December 2026) · Source: own idea
**Idea:** a small team with no real weapon. Abilities cast at a spot the observer can see land faster and spread less. If the observer dies, your strikes there become slow and inaccurate.
**Built:**
- `forward_observer`: two soldiers with carbines who see 260 m, past every other unit (120–160 m) and short of the observation post. Snipers, mortars and guns fire at what their side sees, so it spots for them; in a house it sees from every seat.
- No ability bonus: strikes don't land faster or tighter near it. That part stays open with [Pre-registered fire](ideas.md#pre-registered-fire).
- For sale in Linthal and Hochdorf.

### Militia
Status: done (December 2026) · Source: own idea
**Idea:** large, cheap squads with poor aim and morale that break early.
**Built:**
- `militia`: squads of 12 with an old rifle (`militia_rifle`: 110 m, poor aim), nerve 0.6 and cost 45. They break early, but they count in each other's morale support.
- Both sides: for sale in Linthal and Hochdorf, and in their waves in place of some rifle squads.

### Dragon's teeth
Status: done (December 2026) · Source: own idea
**Idea:** concrete blocks that stop tanks and vehicles. Infantry walks through.
**Built:**
- `dragons_teeth`: a line (4 a cell) of the new ground `teeth`: impassable for vehicles, 1.3 for infantry, cover 0.2. 3,000 hp, so shelling barely scratches it.
- Engineers lay it in the assault (21 soldier-seconds a cell: 3.5 s for a squad of six). Clearing it with engineers is still open.
- For sale in Linthal and Hochdorf.

### Barbed wire
Status: done (December 2026) · Source: own idea
**Idea:** infantry nearly stops at it, but vehicles drive straight over and flatten it.
**Built:**
- `barbed_wire`: a line (2 a cell) of the new ground `barbed_wire`: infantry crawl through at a fifth of their speed (both sides'), no cover (soldiers never go out to it for cover), 1.2 for vehicles. 40 hp: one shell cuts it.
- A structure's `crushedBy` lists the movement classes that flatten it: a vehicle standing on a piece removes it (`map/crush.rs`, through the sold-back `Clear` that `map::build` applies).
- Engineers lay it in the assault (15 soldier-seconds a cell: 2.5 s for a squad of six). For sale in Linthal and Hochdorf.

### Observation post
Status: done (December 2026) · Source: own idea
**Idea:** a tower that sees further and spots the enemy gathering earlier, so you get the massing report sooner. The enemy shells it first.
**Built:**
- `observation_post`: a 2 × 2 tower (cost 90, 150 hp) on the ground `post`. A structure's new `sight` makes it see on its own for its side once it stands: 350 m from its middle, over its own walls (`vision.rs`, `cast_towers`). Shelled to 0, it sees no more.
- The client draws it from above with its sight ring, like a squad's. Limited per mission (Linthal 3, Hochdorf 4).
- The enemy doesn't aim its shelling at it yet: it shells only soldiers it sees.

### AA team, Flak tank, SAM carrier, AA gun
Status: done (December 2026, [M18](implementation-plan.md#m18-aircraft-and-the-first-aa)) · Source: own idea, design-research §F (AA gun), the SPAAG and AA team ideas, air and AA planning ([plans/air-and-anti-air.md](plans/air-and-anti-air.md))
**Problem:** nothing could stop a side's air strike or drone: the plane and the drone weren't in the simulation, only drawn.
**Idea:** aircraft that fly in the sim and can be shot down, and AA to do it.
**Built:**
- Aircraft are a store of their own (`air`, `content/air.json`): the air strike's bomber and the recon drone fly their strike's timeline, so their bombs and reveal come when they did. A damaged carrier's bombs land off their points, a downed one drops nothing more and its reveal ends; it falls for 4 s and crashes (the bomber with a blast, the drone without).
- A weapon may reach the air (`targets`, an `air` block): slant range, a ceiling, and `tracking` against the aircraft's speed. Four units: the **AA team** (missiles, air only), the **Flak tank** (twin guns, both, weak against jets), the **SAM carrier** (missiles, air only, expensive, kills jets) and the **AA gun** (emplaced, turns all the way round, both). MGs, HMGs, autocannons and tank guns reach the air too, but under the bomber and the drone.
- A side sees and fires at enemy aircraft within 700 m of its squads. Crash sites: a burnt wreck where one came down.
- On the map: aircraft from the snapshot, AA tracers and flak bursts, missile trails, smoke from the damaged, a downed one spinning down in flames; the AA units' looks and APP-6 air defense symbols. Sold in debug missions and, since M23, in the *Skies over …* missions (`river-town-air`, `?mission=river-air`).
- Details: [plans/m18-aircraft-aa.md](plans/m18-aircraft-aa.md). Tests: `air/tests.rs`, `combat/tests/anti_air.rs`, `tests/river_air.rs`.

### Air search radar and SAM battery
Status: done (December 2026, [M19](implementation-plan.md#m19-air-search-radar-and-sam-battery)) · Source: own idea, [Abilities come from assets](#abilities-come-from-assets-on-the-map) ("an air search radar"), air and AA planning ([plans/air-and-anti-air.md](plans/air-and-anti-air.md))
**Problem:** a side saw enemy aircraft only near its own soldiers, so on a large map the warning came late, and nothing reached jets far out.
**Idea:** a structure that sees enemy aircraft from far out, and a long-range SAM that needs it.
**Built:**
- The **Air search radar** (a structure, 120): a side tracks every enemy aircraft within 2,500 m of its radar, its AA fires at them, and the radio warns once per strike (*Bomber inbound from the east*). Shelled down, it tracks no more.
- The **SAM battery** (an emplaced launcher, 380): 1,000 m alone, 5,000 m while an own radar covers it (`air.cued`), up to 12,000 m high.
- Prep rings: an AA squad's reach into the air (its far range under a radar), a radar's range. Aiming an air ability shows the known enemy AA that reaches its aircraft and the stretches of the way in they cover.
- A crashed bomber or drone lies broken apart, its pieces round it, laid out three ways.
- Details: [plans/m19-radar-sam.md](plans/m19-radar-sam.md). Tests: `combat/tests/radar.rs`, the content's cued range and radar, and on the client `airThreats`, `airText`, `coverageAir` and `crashArt`.
**Not built yet:** a SAM battery in an assault start or an attack wave (emplaced units come only from the player's prep).

### Rocket strike, Dumb bomb, Guided bomb, Cruise missile
Status: done (December 2026, [M20](implementation-plan.md#m20-the-strike-family)) · Source: own ideas (four entries), air and AA planning ([plans/air-and-anti-air.md](plans/air-and-anti-air.md))
**Problem:** the air control post had one strike, the air strike's carpet of bombs. Nothing answered a tank that drove on during the flight in, and nothing cheap hit a fixed target from afar.
**Idea:** four strikes from the post, each with its own trade: quick and narrow, one big blast where you aim, a bomb that finds the heaviest vehicle in a zone as it falls, and a slow, cheap missile.
**Built:**
- **Rocket strike:** two attack jets (after an Su-25), 12 rockets in a ripple at the zone's largest target, each within 8 m of it. **Dumb bomb:** one bomber, one 1,000-damage blast of 14 m where it was aimed. **Guided bomb:** one bomber, one bomb that kills a tank, on the heaviest vehicle seen in a 60 m zone, else its center. **Cruise missile:** a missile at 70 m/s from the air entry, straight onto the point; spent there, or falls without a blast if shot down.
- **"Largest"** (`abilities/largest.rs`): picked as the impact lands, from what the caster's side saw last tick: the heaviest seen enemy vehicle (armor, then its kind's health; a body over 1 m in radius is a vehicle or a gun), else the middle of the densest seen group of soldiers, else the zone's center. The snapshot's incoming impacts use the same pick, so a guided bomb is drawn falling onto the vehicle.
- Jets and the missile fly above every ground weapon's ceiling: only AA brings them down. The missile is slow, so the Flak tank tracks it well.
- Each strike from a post reloads on its own: a post can send a rocket strike and a cruise missile at once (an asset's reload and ammo are kept per ability). Sold in the air debug missions and, since M23, in *Skies over Linthal* and *Skies over Hochdorf*.
- Details: [plans/m20-strike-family.md](plans/m20-strike-family.md). Tests: `abilities/largest.rs`, `tests/abilities/strikes.rs`, the missile's flight in `air/tests.rs`, the content checks, and on the client the looks, the way in and the icons.
**Not built yet:** smoke or jamming that spoils the guidance; a launcher structure for the missile; a bomb that breaks a [Bunker](ideas.md#bunker) (structure damage per weapon).

### AWACS, Armor radar sweep, Loitering munition, Fighter cover
Status: done (December 2026, [M21](implementation-plan.md#m21-loiter-and-sensing)) · Source: own ideas (four entries), air and AA planning ([plans/air-and-anti-air.md](plans/air-and-anti-air.md))
**Problem:** a side's eyes over the battle were its soldiers, its observation posts and the recon drone's one spot for 20 s. Nothing watched a road for armor, and nothing in the air fought the enemy's aircraft.
**Idea:** four abilities that watch rather than strike once: a wide, long look from high up, a short sweep that shows the armor and nothing else, a munition that waits over a road for a vehicle, and fighters that shoot down what flies over an area.
**Built:**
- **AWACS** (from the air control post): a big plane after a transport with a rotodome flies in from the air entry and circles 2,800 m up for 75 s, revealing everything within 350 m. Only SAMs reach that high; shot down, the reveal ends. Reload 3 minutes.
- **Armor radar sweep** (from the post, nothing flies): for 8 s the side sees every enemy vehicle (and gun) whose middle is within 500 m, in woods too, but not the ground or the infantry between them.
- **Loitering munition** (from the drone station): a small X-wing circles over an 80 m zone for up to 30 s and dives on the first enemy vehicle that's in it, nearest first, whether the side sees it or not (its own camera); 1,300 damage kills a tank. With none it flies home. Low and slow: the Flak tank, and even MGs, can shoot it down, also in its dive.
- **Fighter cover** (from the post): two fighters (after an F-16) circle over a 300 m area for 60 s and fire air-to-air missiles at any enemy aircraft over it, by AA's hit rules, every 5 s each. They need no radar, and fight enemy fighters too.
- New step kinds (`patrol`, `loiter`, `impact` at `place: "dive"`, a reveal's `only: "vehicles"`) and an aircraft's `weapon`. Sold in the air debug missions and, since M23, in *Skies over Linthal* and *Skies over Hochdorf*.
- Details: [plans/m21-loiter-sensing.md](plans/m21-loiter-sensing.md). Tests: `air/station_tests.rs`, `tests/abilities/watch.rs`, the content checks in `content/load/tests/stations.rs`, and on the client the looks, the icons, the sweep's effect and the way in.
**Not built yet:** jamming that stops the munition; the AWACS as a flying air search radar (it reveals the ground, it doesn't track aircraft); the commander casting the AWACS, the sweep or fighter cover (it casts the munition since [M23](#the-commanders-air-war)); a sweep of the whole map without aiming.

### Helipad, Gunship, Airlift, Paratroopers
Status: done (December 2026, [M22](implementation-plan.md#m22-helipad-helicopters-and-drops)) · Source: own ideas (two entries), design-research §B.6, §F (helicopter), air and AA planning ([plans/air-and-anti-air.md](plans/air-and-anti-air.md))
**Problem:** a reserve walked to where it was needed, or came too late. Nothing in the air stayed over a fight, and a side's force was what it had placed in prep.
**Idea:** a helicopter that fires into an area for a while, one that moves one of your squads, and a plane that drops a new one, all of which AA can shoot down.
**Built:**
- The **Helipad** (a structure, 150): both helicopters take off from it and come home to it.
- **Gunship:** hovers at the edge of a 120 m area for 30 s and fires at the enemy its side sees there, vehicles first. It wipes out a squad in the open; a Flak tank or an AA team brings it down about two times in three, an AA gun nearly always.
- **Airlift:** pick a squad on foot, then the spot. The squad waits, boards after 4 s, and comes out as hurt as it went in, under the same name. Orders given while it flies are carried out on landing. Shot down with it aboard, the whole squad is lost; a squad that left before the pickup isn't taken, and the radio says so.
- **Paratroopers** (from the air control post): a transport plane drops an assault squad (or the unit the mission names) over a 35 m area. It lands 7 s later, scattered, then gathers and takes orders. The plane can be shot down, the men on their parachutes can't.
- Helicopters fly low: machine guns, autocannons and tanks fire at them too, poorly. Sold in debug missions and, since M23, partly in the *Skies over …* missions (`?mission=river-helicopters`).
- Details: [plans/m22-helicopters-drops.md](plans/m22-helicopters-drops.md). Tests: `air/helicopter_tests.rs`, `tests/abilities/lifts.rs`, `content/load/tests/helicopters.rs`, and on the client `lift`, `chutes`, `rotors`.
**Not built yet:** a helicopter the player steers; the commander casting the airlift (it casts the other two since [M23](#the-commanders-air-war)); lifting a gun or a vehicle.

### The commander's air war
Status: done (December 2026, [M23](implementation-plan.md#m23-the-commanders-air-war-and-missions)) · Source: own idea, air and AA planning ([plans/air-and-anti-air.md](plans/air-and-anti-air.md))
**Problem:** the enemy commander flew straight over your AA every time, knew only the air strike and the drone, and sent its own AA into the assault.
**Idea:** it remembers where it saw your AA, weighs that threat along a flight, shells AA before it flies, and keeps its own AA close behind its push.
**Built:**
- It remembers the AA, the radars and the posts it has seen, and flies only where the AA it knows of is worth the risk. Otherwise it shells that AA, flies elsewhere, or waits until it has forgotten it.
- So AA out of its sight shoots down a plane or two; AA in plain sight keeps the planes away, and draws the guns.
- It casts the guided bomb and the loitering munition on vehicles and guns, the gunship, the rocket strike and the dumb bomb on groups, the cruise missile on your posts and guns; *Infiltrator* drops paratroopers behind your line.
- Its AA follows 250 m behind its pushes.
- Two new missions: *Skies over Linthal* and *Skies over Hochdorf*.
- Details: [plans/m23-air-war.md](plans/m23-air-war.md). Tests: `ai/picture/known`, `ai/threat`, `ai/call_in/air_tests.rs`, `ai/escort`.
**Not built yet:** the commander casting the AWACS, the radar sweep, fighter cover or the airlift; radio reports of its air war beyond the strikes themselves.

---

## Enemy and AI

### Mixing doctrines
Status: done (December 2026, [M17](plans/m17-commander-overhaul.md)) · Source: own idea, design-research §B.5
**Problem:** with one doctrine per mission, the enemy played the same way every time, and a new doctrine was all new code.
**Idea:** phases over time, and doctrines broken into slots (target, timing, method, support), so that mixing comes almost for free. No plain weight blending: one main doctrine plus one trait at a time.
**Built:**
- A doctrine in `content/doctrines.json` is data, one entry per slot: `target` (the scoring's weights, memory, tie), `timing` (staging, launch, an optional `bait`), `method` (`mass`, `probe`, `broad`, `pinAndFlank`, `bypass`, `feint`, `siege`, `infiltrate`), `push`, `support` (`bombard`, `airStrike`, `drone`), `traits` (`learns`, `adapts`) and `fit`. *Steamroller* and *Recon in force* are two such entries and play exactly as before.
- A mission's `attack.phases` lists doctrines in order, each `until` a wave, a time, a sector taken or a number of setbacks; a phase of several doctrines is a pool. From a pool the commander picks by `fit`: its armor, the defender's AT and MGs it has seen, whether it was shelled, its setbacks, whether its guns are ready, how many sectors it can attack, less what it played lately (`repeat`, wearing off by half with each change), with a seeded nudge within `tie`. It changes only between pushes, after `stint` of them, and the radio says why (`Changing`, with a line per reason: *"That failed. We need to try something new!"*).
- `harness battle --ai` prints, per seed, the doctrines played and why, the reports by kind and the targets, and a summary over the seeds.
- The debrief's *How the enemy fought*: how it opened, each switch and why, where its pushes failed and the gatherings it moved; the timeline marks each switch (`record.rs`: `Plays`, `Spent`, `Shifted`; `client/src/app/debriefEnemy.ts`).

### More doctrines
Status: done (December 2026, [M17](plans/m17-commander-overhaul.md)) · Source: design-research §B.5
**Idea:** *Feint*, *Infiltrator*, *Siege* and others next to *Steamroller*, each beatable by reading it.
**Built:** seven new doctrines, each a method in `crates/sim/src/ai/method/` and an entry in `content/doctrines.json`, each with its own report and map mark: [Hammer and anvil](#hammer-and-anvil), [Armored thrust](#armored-thrust), [Cooldown hunter](#cooldown-hunter), [Broad front](#broad-front), [Feint](#feint), [Siege](#siege), [Infiltrator](#infiltrator). Hochdorf keeps its three-axis *Steamroller* (`three_axes`).

### Hammer and anvil
Status: done (December 2026, [M17](plans/m17-commander-overhaul.md)) · Source: own idea
**Idea:** one group stops at the edge of a sector and keeps the line under fire without advancing; the main force hits the next sector.
**Built:** `pinAndFlank { anvil }`: the anvil (line infantry with the longest reach) holds a firing line at the edge of the best candidate bordering the hammer's target and never goes in (`Fixing`, its own mark); the hammer is a push. Tell: an attack that doesn't move forward. Counter: depth, and a reserve on the flank.

### Armored thrust
Status: done (December 2026, [M17](plans/m17-commander-overhaul.md)) · Source: own idea
**Idea:** vehicles race along the roads and bypass any sector that resists; infantry follows to clear it.
**Built:** `bypass`: the push gathers with its vehicles (`Massing` with armor); at the launch the vehicles race past the target to the deepest sector they can reach through it (`Bypassing`), while the infantry clears the target. Counter: AT teams and dragon's teeth placed deep.

### Cooldown hunter
Status: done (December 2026, [M17](plans/m17-commander-overhaul.md)) · Source: own idea
**Idea:** a showy group draws out the defender's abilities; the real attack goes in while they recharge.
**Built:** `timing.bait { share, wait }`, which any doctrine may use: at the launch a showy share goes first (`Probing`); the rest wait until a strike of the defender's lands on its soldiers, then launch while it reloads, or after `wait`. It knows only what hit it (`CommanderView::strikes_on_me`); cooldowns are public. Counter: hold your abilities and meet the bait with units.

### Broad front
Status: done (December 2026, [M17](plans/m17-commander-overhaul.md)) · Source: own idea
**Idea:** attacks every sector at once and keeps no reserve; the attack that gets furthest gets more troops.
**Built:** `broad { most }`: a push on every sector it can attack, up to `most`, in rounds; new waves go to the attack with the most capture. The radio fills with massings at once: the tell.

### Feint
Status: done (December 2026, [M17](plans/m17-commander-overhaul.md)) · Source: design-research §B.5, playtest round 1 ([False intel](ideas.md#false-intel))
**Idea:** mass openly on one sector, strike another.
**Built:** `feint { decoy, warning }`: the decoy (the showiest squads) masses openly and is reported; the main force assembles without a report. When the decoy is due it fixes its sector instead (`Fixing`), and only then is the real `Massing` reported, at least `warning` before it launches. The reports never lie, they leave things out. Tell: a massing too small for its report, and a late second one.

### Siege
Status: done (December 2026, [M17](plans/m17-commander-overhaul.md)) · Source: design-research §B.5
**Idea:** shell a sector patiently before going in.
**Built:** `siege { cracked, max }`: the push gathers, then holds a firing line (`Sieging`, its own mark) while the bombardment works the target; it goes in once the enemy seen there is down to `cracked` of the most seen, or after `max`. Counter: depth, and units out of the shelling until the assault comes.

### Infiltrator
Status: done (December 2026, [M17](plans/m17-commander-overhaul.md)) · Source: design-research §B.5
**Idea:** small groups slip through cover instead of a massed push.
**Built:** `infiltrate { squads, groups }`: groups of a few squads go carefully through forest, houses and rubble (`CommanderView::cover`) in a sector next to their goal, reported by the sector they pass, never the goal (`Infiltrating`). Counter: depth and patrols.

### Learner
Status: done (December 2026, [M17](plans/m17-commander-overhaul.md)) · Source: own idea
**Idea:** it avoids the sector that cost it most, and spreads out after being shelled.
**Built:** two traits any doctrine may have. `learns { fresh, spread }`: what it lost per sector (`ai/ledger.rs`) weighs against a target, the radio says so when that turns it away (`Avoiding`: *"North crossing too costly, try elsewhere."*), and after being shelled its staging zones are `spread` times wider. `adapts { shift, exploit }`: once a push, a gathering moves to a better target when its own was reinforced in sight (`Shifting`), and a target taken within `exploit` of the launch is pushed straight through (`Exploiting`). The commander also remembers what it saw by role (infantry, MG, AT, armor) and weighs a target's AT against its armor (`armorSafety`) and ground it hasn't tried (`fresh`).
