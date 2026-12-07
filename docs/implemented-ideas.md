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

### AT mines
Status: done (December 2026) · Source: own idea
**Problem:** the only minefield went off under anyone. There was no way to close a road to vehicles without closing it to infantry, and nothing to answer armor once the assault had started.
**Idea:** anti-tank mines that only vehicles set off. Bought in prep, and laid by engineers during the assault.
**Built:**
- `at_mines`: a 12 × 8 m field (cost 60) of 3 mines with a 700-damage blast, enough for an APC; infantry walk over it. The `mines` effect's `triggeredBy` lists the movement classes that set a field off; the minefield has both.
- Engineers can lay it during the assault, for free, like a trench (15 soldier-seconds a cell, about a minute for a full squad). The field arms only when its last cell is down; blasts don't wear down a field being laid. Engineers build fixed shapes too now, not only lines.
- Fewer, bigger amber dots than the minefield; the card says who sets it off. The ledger counts kills per mine structure.
- In every *Hold the line* mission (not the tutorial). Tests: `combat/mines.rs`, `construction/tests.rs`.
