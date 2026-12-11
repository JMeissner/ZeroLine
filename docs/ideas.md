# ZeroLine — Ideas

> A place to collect and sort ideas for after the playtest (M14 in [implementation-plan.md](implementation-plan.md)).
> An idea here is not a commitment. When one is picked, it becomes a milestone in the plan and its entry here links to it.
> When one is built, it moves to [implemented-ideas.md](implemented-ideas.md).

---

## How to use this

Write each idea as a short entry under its area:

```
### Name of the idea
Status: new · Size: S · Source: playtest 2 / own idea / design-research §X
**Problem:** what's missing or what hurts today (one or two sentences).
**Idea:** what would change.
**Notes:** open questions, links, what it depends on.
```

- **Status:** `new` (just written down) → `considered` (thought through) → `picked` (in the plan, with a link) or `parked` (not now, says why). A built idea moves to [implemented-ideas.md](implemented-ideas.md).
- **Size:** `S` (days), `M` (one or two weeks), `L` (a milestone or more).
- **Source:** where it came from. A playtest finding counts for more than a guess.

The [Next up](#next-up) list at the end holds the few ideas you'd do first, in order.

---

## Playtest findings

What playtesters said or did, in their words, before it becomes an idea. One line each, with the tester and the map. Fixed findings move to [implemented-ideas.md](implemented-ideas.md#playtest-findings).

First round (December 2026, tester 1, River town). Still open:
- "Should Intel also report false things?" → not yet: see [False intel](#false-intel).

---

## Gameplay and rules

### Ammo and reloading
Status: parked · Size: M · Source: [implementation-plan.md, Dropped](implementation-plan.md#ammo--reloading)
**Idea:** limited ammo per soldier, refilled by supply and a resupply ability.
**Notes:** revisit if fights drag on or defenses never wear down. How the ammo gets there: [Logistics](#logistics).

#### Logistics
Status: new · Size: L · Source: own idea, design-research §B.2 (supply), §B.3 (attrition), §B.6 (resupply helicopter), §C.1 (protect the enabler)
**Problem:** ammo alone only makes a defense run dry. Today the artillery gun's 5 barrages are all it will ever fire, and "supplied" (M7) only speeds up rallying. Nothing has to reach the front, so there's nothing to protect behind it and nothing to cut off.
**Idea:** everything that fires or is used up draws from a stock, and the stock is carried there. It runs on its own: the player builds the network and sets priorities, the trucks and helicopters do the rest.
- **What needs supplies:** squads (ammo), artillery guns (shells), AT teams and AT guns (rockets, rounds), vehicles (ammo, and fuel later), the drone station and air control post (sorties). Engineers need materials to build or wire during the battle. A gun that's resupplied can keep firing past its 5 barrages.
- **The network:**
  - **Base:** set by the mission at the side's home or an entry. It never runs out, and it's where every chain starts.
  - **Depot:** placed in prep, in the rear. Holds a large stock, filled from the base. Losing it hurts the whole sector, and the enemy commander scores it as a target (*Infiltrator*).
  - **FOB:** placed in prep, near the line. Holds a small stock, filled from a depot, and resupplies squads and guns within its radius directly. Close to the fight, so the first thing to be overrun.
- **The carriers:**
  - **Trucks:** drive the roads between base, depots and FOBs, and from FOBs to guns. Cheap and carry the most, but slow and easy to ambush. A blown bridge or a lost sector cuts their route, and they drive around it if they can.
  - **Helicopters:** fly straight from a depot or FOB with a helipad. Fast, carry little, AA can shoot them down. They reach a cut-off pocket that trucks can't.
  - **Airdrops:** a plane from the map's air entry drops crates at a spot. No route needed, but the crates scatter and can land in enemy ground, where they're lost or taken. The last resort for an encircled position.
- **On its own:** each consumer holds a stock with a threshold. Below it, it asks for supplies. Each tick the dispatcher answers the open requests in priority order from the nearest node with stock and a free carrier: trucks if the route is open, a helicopter if not, an airdrop if neither. The player only places depots and FOBs, sets a priority per depot or sector ("guns first", "North crossing first"), and can mark a road closed. No order per truck.
- **Both sides:** the enemy has the same network from its entries, and its guns are resupplied by convoys through the fog. Ambushing a convoy or shelling a depot silences its artillery for a while. This replaces the fixed ammo dial of the enemy's guns.
**Notes:**
- Depends on [Ammo and reloading](#ammo-and-reloading) for squads; guns and the other assets could come first, since they already count `fired` (M15).
- Store facts, derive the rest: a gun keeps `fired` and adds `delivered`, and "ammo left" is `count + delivered − fired`. A node's stock is written only by the logistics system; consumers ask through an event (`EventQueue<SupplyRequest>`), and a carrier is an entity with a load and a route, not a flag on the node. Dispatch walks requests and carriers in slot order (no `HashMap` iteration).
- Rules stay data: stock sizes, thresholds, loads, speeds and radii in `content/logistics.json`; the base per mission; no `if mission == …`. Priorities and closed roads are `Command`s, so the AI can set them too.
- Should M7's `supplied` become "a FOB or depot can reach it", or stay the border search? One meaning would be easier to read.
- Per-soldier ammo at 3,000 agents: a stock per squad, split when firing, may be cheaper than one per soldier. Check with `harness profile`.
- Readability: routes as faint lines, trucks and helicopters on the map, stock pips on depots, FOBs and guns, a mark on squads low on ammo, and a radio line when a convoy is lost or a route is cut.
- Open: does everything start full at the assault? Can trucks be captured, or only destroyed? Is a lost depot's stock destroyed or taken (a snowball for the attacker)? Does the base have a throughput limit, so the network, not the base, is the bottleneck?
- Overlaps: the resupply drop in [More abilities](#more-abilities) becomes the airdrop carrier; [Airlift](#airlift) shares the helicopter; a supply drop off target is one of the [Dynamic secondary objectives](#dynamic-secondary-objectives).

### Reinforcements in the assault
Status: picked ([M24–M28](plans/reinforcements-and-bases.md)) · Size: M · Source: [implementation-plan.md, Dropped](implementation-plan.md#reinforcements-in-the-assault)
**Idea:** spend command points on a fresh squad at an own rally point.
**Notes:** revisit if defenses run dry before the last wave.

### Dynamic secondary objectives
Status: new · Size: M · Source: design-research §C.2
**Idea:** mid-mission events (enemy artillery spotted, a supply drop off target, an exposed officer) that give the watch phase extra decisions.

### Challenge constraints
Status: new · Size: S · Source: design-research §C.3
**Idea:** optional rules for the score: no abilities, no demolitions, no structures.

### Planned fallback lines
Status: new · Size: M · Source: own idea
**Problem:** a squad that breaks runs off on its own. Defending in depth depends on luck, not on the plan.
**Idea:** in prep, give each zone a fallback position. Squads that break run there instead, and rally faster.
**Notes:** goes with [Hold at all costs](#hold-at-all-costs). Shown in prep as an arrow from the zone to its fallback. Does the enemy's push follow them there?

### Pre-registered fire
Status: new · Size: S · Source: own idea
**Idea:** in prep, mark up to three spots. Artillery fired at a marked spot lands faster and more tightly.
**Notes:** rewards reading the attack routes before the battle. Ties into the [Intel report in prep](#intel-report-in-prep). Applied when a strike is cast: shorter `Delay`, smaller scatter.

### Veterancy within a mission
Status: new · Size: M · Source: own idea
**Problem:** pulling a battered squad back to keep it alive pays off too little today.
**Idea:** squads that survive a wave get a little better aim and morale.
**Notes:** what counts: surviving a wave, kills, time under fire? Shown as a mark on the squad. Across missions only in a [campaign](#campaign-fail-forward).

### Counter-battery
Status: new · Size: M · Source: own idea, design-research §C.2
**Idea:** enemy guns show their position on the map for a few seconds each time they fire. A drone plus a barrage there silences them for a while.
**Notes:** spends scarce abilities on their artillery instead of their infantry. The enemy's guns now stand on the map ([Abilities come from assets](implemented-ideas.md#abilities-come-from-assets-on-the-map)); what's missing is that firing reveals them. Could be one of the [Dynamic secondary objectives](#dynamic-secondary-objectives).

### Craters
Status: new · Size: S · Source: own idea
**Idea:** every big impact leaves a crater that gives cover. The battlefield changes the longer you shell it.
**Notes:** shelling a field in front of your line also gives the enemy cover to advance through. A new kind of ground (`crater`) written by impacts above some damage. How long do craters last, and how many can one cell take? Drawn as a mark on the ground.

---

## Units, structures and abilities

### Smoke
Status: parked · Size: S · Source: [implementation-plan.md, Dropped](implementation-plan.md#smoke)
**Idea:** an effect that blocks sight and fire, for the player and for the enemy's push.

### More abilities
Status: new · Size: M each · Source: design-research §F
**Idea:** helicopter, resupply drop (now a carrier in [Logistics](#logistics)). Paratroopers and the APC reserve have their own entries: [Paratroopers](#paratroopers), [Fast reaction force](#fast-reaction-force).
**Notes:** the helicopter is picked: a Gunship and a Transport helicopter (Airlift), cast from a Helipad, in [M22](implementation-plan.md#m22-helipad-helicopters-and-drops). A controllable attack helicopter (a squad that flies) comes after [M18–M23](plans/air-and-anti-air.md).

### Cooldowns per unit type, then pick the weapon
Status: new · Size: M · Source: own idea
**Problem:** every ability has its own cooldown, so a fighter jet's dumb bomb and its guided bomb are two separate timers, and the player has a long list of abilities to scan. Nothing says "the jet is away", and there's no way to group related abilities.
**Idea:** the cooldown belongs to the unit type that delivers the ability: Attack jet, Fighter jet, Bomber, and so on. The player first clicks the unit type, then, with a second click, picks the weapon it carries (rocket strike, guided bomb, dumb bomb). Casting any of its weapons starts one cooldown for the whole type, so the player chooses which weapon to spend the sortie on.
**Notes:**
- The same shape fits other abilities: smoke, scatterable mines and illumination artillery could be weapons of one artillery or support type, with one shared cooldown.
- Shared cooldown means choice instead of more buttons. The values (cooldown per type, which weapons a type carries, any per-weapon extra delay) go in `content/` as data. Whether a cooldown is a fact on the type (`ready_at`) and "ready" is derived follows the code rules.
- Fits the [strike family](implementation-plan.md#m20-the-strike-family) (rocket strike, guided bomb, dumb bomb, cruise missile), which share the air entry already. Does a shot-down aircraft lengthen the cooldown of its type, now that AA exists?
- UI: a first row of unit types with a cooldown ring, a second row of weapons that opens on click. Needs to stay fast to use during the assault: could a hotkey per type open its weapons?
- Open: does the enemy commander use the same types and cooldowns? Probably yes, since the AI issues the same `Command`s.
- Ability upgrades per type are the hook for the [Tech tree](#tech-tree).

### Paratroopers
Status: picked ([M22](implementation-plan.md#m22-helipad-helicopters-and-drops)) · Size: M · Source: own idea, design-research §B.6
**Idea:** an ability that drops a number of paratroopers at a chosen spot. Once they land they are a real squad, the same as one placed in prep, and they take orders.
**Notes:** needs a new effect primitive that spawns a squad (after a `Delay` for the flight). Scatter on landing; a squad that lands alone can be cut off and wiped out (design-research §B.6). Can they be shot while they come down? The enemy gets it too (*Infiltrator* doctrine: drops behind your lines).

### Fast reaction force
Status: new · Size: M · Source: own idea, design-research §B.6 (reserve deploy)
**Idea:** an ability that drives a force to a chosen spot in vehicles such as [Humvees](implemented-ideas.md#humvee). The vehicles are fast, but AT teams can destroy them on the way.
**Notes:** depends on the Humvee and on infantry riding in vehicles (mount, drive, dismount). Where does it come from: a map edge, an own rally point? Does it drive by road and the shortest route, or along a path the player draws? What happens to the riders when a vehicle is hit?

### Incendiary strike
Status: new · Size: M · Source: own idea, design-research §A.2 (players love starting fires)
**Idea:** sets forest on fire. Fire spreads from cell to cell with the wind, blocks movement and sight, then burns out into open ground.
**Notes:** closes the forest infiltration route, but afterwards that ground is open for good, for both sides. Fire is a temporary condition, so an entity with a lifetime per burning area, not a flag on the cell. Spreading draws from `World.rng`. Wind per mission, or random from the seed?

### Jamming
Status: new · Size: M · Source: own idea, design-research §B.6, §C.4 (electronic warfare)
**Idea:** for 30 seconds the enemy commander gets no reports and can't send new orders. Waves already moving keep going, but nothing new joins them.
**Notes:** timing is everything. Use it just as they mass, and the attack arrives in pieces. The enemy can jam you too: your abilities are delayed.

### Hold at all costs
Status: new · Size: S · Source: own idea
**Idea:** all squads in one sector can't break for 40 seconds. When it ends, they take extra suppression.
**Notes:** buys time now and costs you later. Goes with [Planned fallback lines](#planned-fallback-lines). The "can't break" is an effect with an end time, not a flag on the squad.

### Scatterable mines
Status: new · Size: M · Source: own idea
**Idea:** a strike that drops a minefield during the battle.
**Notes:** closes a breach the moment you see it, at a high cost. The minefield already exists as a structure: this is the same `mines` effect cast as an ability, with fewer charges than one laid in prep. Do the mines show for the enemy?

### Precision bridge strike
Status: new · Size: S · Source: own idea
**Idea:** destroys a bridge without wiring it first. Expensive, with a long delay.
**Notes:** a way out when your engineers died before they could wire it. Wiring in prep stays the cheap option. Reuses the bridge demolition; only the trigger is new.

### Fighter cover
Status: picked ([M21](implementation-plan.md#m21-loiter-and-sensing)) · Size: M · Source: own idea
**Idea:** for 60 seconds, enemy air abilities over one area are intercepted.
**Notes:** the defensive answer to enemy helicopters and paratroopers. Its timing has to be read off the enemy's tells. An effect with an area and an end time that enemy air abilities check when they arrive. Needs enemy abilities that fly.

### AWACS
Status: picked ([M21](implementation-plan.md#m21-loiter-and-sensing)) · Size: M · Source: own idea
**Idea:** a plane that circles over an area for longer than the recon drone and sees much farther. Long reload. It needs a flight control building (the [air control post](implemented-ideas.md#abilities-come-from-assets-on-the-map) or one of its own).
**Notes:** the big-picture sight: the drone looks at one spot, the AWACS shows a whole front for a minute or more. It's a `reveal` effect with a larger radius and an end time, as in the drone, only longer and wider. Now that [AA](implemented-ideas.md#aa-team-flak-tank-sam-carrier-aa-gun) exists, it can be shot down more easily than a drone, and then the sight and the cooldown are lost. Is its circle fixed on the spot the player picks, or does it fly a path?

### Stealth bomber
Status: new · Size: M · Source: own idea
**Idea:** an F-117-style bomber that drops one or two guided munitions on a hard target such as a SAM launcher or a radar. Very costly, with a very long cooldown. Radar can't see it and SAMs can't track it.
**Notes:**
- It's the answer to what the other strikes can't reach: the enemy's AA and radar, which would shoot down a [Guided bomb](#guided-bomb) or [Rocket strike](#rocket-strike) on the way in. Use it to open a corridor before the real air strike.
- It reuses the guided bomb's primitive, an `Impact` that picks its target when it falls, restricted to structures and AA (`"place": "largest"` doesn't fit; this one picks by kind). One or two munitions are two `Impact`s.
- Being unseen is data on the aircraft, not a flag set by the mission: a `stealth` value that radar sensing and AA targeting check against. Do SAMs get no lock at all, or only a lock from close range, so AA that stands right under the flight path can still react?
- The price is the cooldown and the cost, set in `content/`. As a bomber it shares its cooldown with the type, as in [Cooldowns per unit type](#cooldowns-per-unit-type-then-pick-the-weapon). Does it have a weapon choice, such as one big or two small munitions?
- Enemy side: the commander's air war ([SEAD](#the-commanders-air-war-sead)) could use one to take out the player's AA and radars before the main strike. Then the counter has to be something other than AA: spotting it by a unit that sees it (the air control post or an AWACS?), or fighter cover.
- Shows on the map only when it releases, with a short line to the target, so the player can see what was hit.

### Loitering munition
Status: picked ([M21](implementation-plan.md#m21-loiter-and-sensing)) · Size: M · Source: own idea
**Idea:** circles over an area for 30 seconds and dives onto the first vehicle it sees. AA can shoot it down, and jamming stops it.
**Notes:** the AT strike as an ability. It needs a target that shows up during those 30 seconds. Close to the [FPV drone team](#fpv-drone-team): the drone team stays on the map, this one is cast from anywhere.

### Airlift
Status: picked ([M22](implementation-plan.md#m22-helipad-helicopters-and-drops)) · Size: M · Source: own idea
**Idea:** a helicopter moves one of your own squads, an AT team for example, to a spot. It doesn't create a new squad. AA can shoot down the helicopter.
**Notes:** shifting your reserve fast is strong, but you're betting a whole squad against the enemy's AA. Shares the ride (mount, fly, dismount) with the [Fast reaction force](#fast-reaction-force) and [Paratroopers](#paratroopers). What happens to the squad when the helicopter is shot down?

### Armor radar sweep
Status: picked ([M21](implementation-plan.md#m21-loiter-and-sensing)) · Size: S · Source: own idea
**Idea:** for a few seconds, shows every enemy vehicle on the map, but not infantry.
**Notes:** cheaper than the recon drone and wider, but blind to the infantry that's coming with the tanks. A `reveal` effect filtered by movement class.

### Guided shell
Status: new · Size: S · Source: own idea
**Idea:** a single artillery shell that hits exactly where you aim, with a small area and a long delay. It's one of the few ways to kill a [Bunker](#bunker) or an [AT gun](implemented-ideas.md#at-gun).
**Notes:** precision against volume. It's the opposite of the barrage. Only content: one `impact` with `"place": "center"`, which exists already. Killing a bunker also needs structure damage per weapon, as in the Bunker entry.

### ATGM carrier
Status: new · Size: M · Source: own idea
**Idea:** a vehicle that fires guided AT missiles from far away, best from a spot covered at the front. Thin armor.
**Notes:** it outranges tanks, but artillery and infantry kill it. It needs a good position and an escort. Missiles are slow: a target that moves out of sight before the hit is missed?

### Mine-clearing vehicle
Status: new · Size: M · Source: own idea
**Idea:** an enemy vehicle that fires a line charge to clear a lane through minefields and [Barbed wire](implemented-ideas.md#barbed-wire).
**Notes:** the clearest tell there is: when it appears, the real push comes there. Your AT must kill it before it reaches your mines. The commander needs to know where your mines are (seen or guessed) to send it.

### Motorcycle scouts
Status: new · Size: S · Source: own idea
**Idea:** fast, fragile enemy recon.
**Notes:** they're how [Enemy recon before the assault](#enemy-recon-before-the-assault) would arrive. A single MG in the right spot keeps your line hidden.

### Bridge layer
Status: new · Size: S · Source: own idea
**Idea:** an enemy vehicle that lays a short bridge in seconds. It's the fast version of the [Enemy combat engineers](#enemy-combat-engineers)' pontoon.
**Notes:** the river is only safe if you kill it on the way to the bank. Needs the same "new ground during the battle, routes update" as the pontoon.

### Wrecks
Status: new · Size: S · Source: own idea
**Idea:** a destroyed vehicle leaves a wreck that blocks the road and gives cover.
**Notes:** the classic ambush: kill the first vehicle in a column on a narrow road and the rest are stuck. The same idea as [Craters](#craters) and rubble: a new kind of ground written when a vehicle dies. Can engineers or a tank push it aside?

### Smoke dischargers
Status: new · Size: S · Source: own idea
**Idea:** the first time an AT shot hits a tank, it pops smoke and backs out.
**Notes:** one AT team isn't enough. You need two, or AT plus an MG to keep the smoke from covering an advance. Needs [Smoke](#smoke) as an effect first. "Has it popped smoke yet" is a fact on the vehicle (charges left), not a flag.

### Crew bail-out
Status: new · Size: S · Source: own idea
**Idea:** when a vehicle is destroyed, its crew climbs out as a small infantry squad.
**Notes:** readability and drama. The same mechanism lets the APC's riders and the [Fast reaction force](#fast-reaction-force) survive a hit. Crew squads have poor morale and should head home.

### FPV drone team
Status: new · Size: M · Source: own idea
**Idea:** sends drones that hunt vehicles at long range. Each team has a few drones per wave and needs a quiet moment to launch the next one.
**Notes:** an AT option that doesn't need to stand in front of the tank. It's helpless if infantry reaches it. A drone is a small flying entity with a lifetime, not a weapon with a long range. Counted per wave: does it reset when a new wave arrives?

### Bunker
Status: new · Size: M · Source: own idea, design-research §F
**Idea:** a structure that rifle fire and artillery can't harm. Only tanks and air strikes can destroy it. The squad inside sees less (a narrow firing slit).
**Notes:** needs a way for weapons to say what they can damage (a per-weapon value against structures, or armor on the structure). Is it a garrison like a building, with squads moving in and out? Sight could be a cone facing a direction set when it's placed.

### Decoys
Status: new · Size: S · Source: own idea
**Idea:** cheap fake sandbag positions and dummy tanks. The enemy commander sees them as real defenders, so it scores targets and aims its shelling at them.
**Notes:** this works on the AI's fog-filtered `CommanderView`: you fool it instead of outshooting it. Does a recon pass by the enemy see through them? A decoy is unmasked once enemy infantry gets close.

### Aid station
Status: new · Size: M · Source: own idea, design-research §1 (Medivac)
**Idea:** squads that broke and retreat near it recover faster, and some of their wounded come back.
**Notes:** where you put it decides where your line can recover. If the enemy breaks through there, you lose it. "Wounded" doesn't exist yet: start with faster rallying only.

### Demolition charge on a building
Status: new · Size: S · Source: own idea
**Idea:** engineers rig a house in prep. When you blow it, it collapses into rubble that blocks the street.
**Notes:** you trade good cover for a blocked road, like the bridges, but in town. Reuses the bridge wiring and `demolition` from `combat.json`, and rubble, which is impassable today. The rubble must reach past the house into the street, or it blocks nothing new.

### Foxholes
Status: new · Size: S · Source: own idea
**Idea:** quick, cheap holes dug for one squad. They protect against blasts but give little cover against direct fire.
**Notes:** today, sandbags give `blastCover: 0`. So you'd pick between sandbags against rifles and foxholes against artillery, depending on what the doctrine does. A new kind of ground with its own `cover` and `blastCover` in `combat.json`.

### Camouflage
Status: new · Size: S · Source: own idea
**Idea:** a net over a position. The enemy can't see the squad under it until it fires for the first time.
**Notes:** the enemy commander only knows what its side has seen (`CommanderView`), so a camouflaged MG isn't part of its target scoring until it opens fire. Goes well with [Decoys](#decoys). Seen from how close: does infantry walking past spot it?

### Command post
Status: picked ([M24](plans/reinforcements-and-bases.md), as the base reinforcements come from; losing it loses the mission) · Size: M · Source: own idea
**Idea:** while it stands, your abilities recharge faster. The enemy commander scores it as a target.
**Notes:** hide it deep and it's safe but far from the fight. Either way, it gives the enemy something to aim for besides ground. Only one per mission? Losing it could also cost command points.

### Fortified building
Status: new · Size: S · Source: own idea, design-research §F (garrisoned building)
**Idea:** engineers reinforce a house in prep: more cover, more hit points, a narrower field of fire.
**Notes:** it makes a few houses strongpoints, and the enemy will flatten them first. The cost could depend on the house's size.

---

## Enemy and AI

### False intel
Status: considered · Size: M · Source: playtest, round 1 (tester 1, River town)
**Problem:** every radio report is true (`ai.rs`: `Report`, "Always true"). Once a player knows that, a `Massing` report is a sure answer, not a read.
**Idea:** two ways, both data rather than `if mission == …`:
1. ***Feint* doctrine:** the commander masses openly on one sector and reports it, then strikes another. Its lies are part of its plan, as [m8-enemy-commander.md](plans/m8-enemy-commander.md) already intends ("*Feint* later reports falsely").
2. **"Unreliable intel" mission modifier:** some reports, from a seeded roll, name a wrong sector. It's applied at load and shown in the briefing, so the player knows not to trust every line.
**Notes:** *Feint* is built ([implemented](implemented-ideas.md#feint), M17), but honest: it misleads only by leaving its main force out of the radio until a late, minimum warning. A report that lies is still open. The player must be able to tell, or it's only noise. Give a lie a tell: a mass seen on the map that doesn't match the report, or a confidence on the line ("likely", "confirmed"). Start with *Feint* (see [More doctrines](implemented-ideas.md#more-doctrines)); *Steamroller* stays honest, so the first missions teach reading reports before they can lie.

### The commander's air war (SEAD)
Status: picked ([M23](implementation-plan.md#m23-the-commanders-air-war-and-missions)) · Size: M · Source: own idea, air and AA planning ([plans/air-and-anti-air.md](plans/air-and-anti-air.md))
**Idea:** the enemy commander remembers where it saw your AA and where it was fired on. It weighs that threat along an air ability's flight path, shells AA and radars before it flies, and keeps its own AA vehicles close behind its push.

### Enemy combat engineers
Status: new · Size: M · Source: own idea, design-research §B.6
**Problem:** a blown bridge is a final answer: the enemy has no way back over the river there.
**Idea:** enemy engineers clear minefields and roadblocks, and they can lay a pontoon bridge across the river.
**Notes:** you have to watch for engineers and kill them before the crossing is built. The commander needs to score "build a crossing here" as a target. A pontoon bridge is new ground made during the battle, so routes must update.

### Enemy recon before the assault
Status: new · Size: M · Source: own idea, design-research §B.5 (reacts to scouting)
**Idea:** in the last minute of prep, enemy scouts probe your line. What they see becomes the commander's starting picture of you.
**Notes:** kill the scouts and the first wave attacks blind. Let them through and they see your real line. Today the commander's picture starts empty. Goes with [Camouflage](#camouflage) and [Decoys](#decoys). The player needs to be able to give orders while the scouts come in: does prep get a short live phase?

---

## Maps and missions

### Intel report in prep
Status: new · Size: M · Source: design-research §B.4
**Idea:** likely attack axes with a confidence, and recon you can buy with budget to firm them up. Makes feints possible.

### Mission modifiers
Status: new · Size: M · Source: design-research §C.4
**Idea:** night, storm, electronic warfare, mud, elite enemies, low or high budget, applied to the content at load.

### Civilians and evacuation
Status: new · Size: L · Source: design-research §B.7, §C.1
**Idea:** an optional civilian layer: a collateral penalty in the score and an evacuation objective.

### Map generator
Status: new · Size: L · Source: design-research §D.4

### Real places from OpenStreetMap
Status: new · Size: L · Source: own idea
**Problem:** every map is drawn by hand in the editor, which takes long, and real towns are hard to trace well.
**Idea:** in the map editor, pick a real place on a map and an area around it. The editor fetches its OpenStreetMap data and turns roads, rivers, forests, fields, houses and bridges into a map source (`maps-src/*.map.json`), ready to edit, add sectors and entries to, and build.
**Notes:** OSM has no heights: hills need elevation data from elsewhere (SRTM, Copernicus DEM) turned into hills or contours. Too much detail for the game: simplify shapes, merge small houses, drop paths. Sectors, entries and missions stay by hand. OSM data is ODbL: a map made from it must credit OpenStreetMap. Fetch from the Overpass API, or read an exported `.osm` file to work offline.

---

## Modes and progression

### Campaign: fail forward
Status: new · Size: L · Source: design-research §C.5
**Idea:** linked missions along a front. A lost mission continues at the next fallback line with less.

### Endless mode
Status: new · Size: L · Source: own idea
**Problem:** a mission ends after its last wave. There's no mode where you play until you can't hold any more.
**Idea:** waves keep coming with no last wave, until the defense falls. Two ways to build it:
1. **Shrinking and growing map:** when the last held sector is lost, the map grows procedurally around the fallen ground and you fall back to the new part, until a last stand.
2. **Fixed map, changing directions:** the map stays as it was at the start. You hold a base or town, and the enemy attacks from different directions each wave. Each kill earns points to buy new units, so you can strengthen the defense after every wave. New units start at the base and must travel to the position you assign.
**Notes:**
- Option 2 is the cheaper one: no new map, only waves with changing entries and a points income. Option 1 needs a [Map generator](#map-generator) and a map that can grow during a mission, which the sim doesn't allow today.
- The points are a reinforcement system, the same one that is parked in [Reinforcements in the assault](#reinforcements-in-the-assault). Revisit that entry with this one. Points per kill is a fact in the sim; what you can buy is data. Does the price go up with the wave, so a snowball is not free?
- Travel time is the cost of a late decision: a squad bought now stands in place only when it has walked there, so you have to read the next entry and buy early.
- The enemy needs waves without an end: strength grows with the wave number, and the commander picks the entry. **Groundwork built (M17):** `attack.generate` draws a mission's waves from a seed (a fixed number of them, so far), the commander picks each wave's entry from those a group allows and changes doctrine from a pool by situation ([Mixing doctrines](implemented-ideas.md#mixing-doctrines)); `content/debug/river-town-endless.json` is the test mission. Still open: no last wave, points, and an objective that ends only on a loss.
- Score: waves survived and kills, not medals for a held time. Needs an objective that ends only on a loss, and a [Saved best tiers](#saved-best-tiers)-like record for the best wave.
- Does a lost sector stay lost? In option 2, can the player retake it, or is the base all that is left?

### Co-op
Status: new · Size: L · Source: design-research §B.8
**Idea:** two players against the AI.
**Notes:**
- **Planning on the map during prep:** both players can draw on the map (lines, arrows, areas) and delete their own drawings, and place planning symbols for units, friendly and enemy. These symbols look clearly different from the in-game APP-6 symbols (for example hand-drawn, in a marker color), so a plan never reads as an order: a planning symbol is where a unit *should* go, an APP-6 symbol is where a unit *is* or has been ordered.
- The planning marks are not game state: they never become `Command`s and the sim never sees them. They only travel between the two players.

### Tech tree
Status: new · Size: L · Source: own idea
**Idea:** meta progression across missions: ability upgrades are unlocked in a tech tree, per unit type. For example a bomber gets a shorter cooldown, an extra weapon or a larger blast radius.
**Notes:**
- Built on [Cooldowns per unit type](#cooldowns-per-unit-type-then-pick-the-weapon): upgrades change a type's cooldown or weapon list, so they're data, applied at load like a mission modifier, not `if upgrade == …` in systems.
- Needs a place to keep what's unlocked and what's been earned (points from medals or kills?). That is the same save as [Saved best tiers](#saved-best-tiers) and goes with a [campaign](#campaign-fail-forward).
- Open: are upgrades permanent or picked per mission? Can the player respec? Do missions that were balanced for the base abilities need a cap on upgrades, so the score tiers still mean something?

### Saved best tiers
Status: new · Size: S · Source: [plans/m10-objectives-flow.md](plans/m10-objectives-flow.md)
**Idea:** mission select remembers the best medal per mission.

### Map editor for players
Status: new · Size: M · Source: design-research §D.4
**Idea:** ship the editor so players can make and share maps.

---

## UI and readability

### "Try next" in the debrief
Status: new · Size: M · Source: [plans/m11-1-menus-ui.md](plans/m11-1-menus-ui.md)
**Idea:** advice after a loss, from which unit types broke and where the enemy crossed.
**Notes:** needs facts the record doesn't keep yet.

### Unit counts and a casualty report
Status: new · Size: M · Source: own idea
**Problem:** during prep and the assault you can't see at a glance how much of your force is left, and the end screen doesn't say what the fight cost either side.
**Idea:**
- **Counter in prep and assault:** a number for how many friendly units are on the map, always visible.
- **Casualty statistic on the end screen:** how many enemies were killed and how many friendlies were lost, by unit type, as a table and as a line graph over time, friendly in blue and enemy in red.
**Notes:**
- The line graph needs a sample of both sides' losses per time step (say every few seconds), so the record has to keep a series, not only totals. Same gap as in ["Try next" in the debrief](#try-next-in-the-debrief): the record doesn't keep these facts yet.
- Decide what a "unit" is: soldiers, squads or vehicles? Probably soldiers in the table and the counter, with squads and vehicles as their own rows. Do broken squads that ran off count as lost?
- The sim already counts kills per unit type for `harness battle --ledger`; the end screen could use the same facts.
- Readability: colours must not be the only difference between the two lines (the table labels them too).

### Station a squad by clicking its cover
Status: new · Size: S · Source: playtest (players try this every time)
**Problem:** players select a squad and then click a trench or sandbags, expecting the squad to take that position. Today that does nothing, so they have to place the squad by hand next to the cover.
**Idea:** in prep, with a squad selected, clicking a trench or sandbag structure stations the squad there. It moves into the cover and holds it, as if the player had placed it on the spot.
**Notes:**
- It's the same `Command` as placing or moving a squad, with the position taken from the structure. The UI only sends the command; the tool picks the spot.
- Open: where in a long trench or a row of sandbags does the squad stand, and facing which way? Probably the point nearest to the squad, facing the way the cover faces.
- Open: what if the cover is full, or the squad is a type that can't use it (a vehicle)? Show a refusal and the reason, don't fail silently.
- Readability: highlight the structure under the cursor while a squad is selected, so it's clear the click will do something. Related: [Planned fallback lines](#planned-fallback-lines), which also ties squads to positions in prep.

### Debug panel in release builds
Status: new · Size: S · Source: [plans/m6-prep-orders.md](plans/m6-prep-orders.md)
**Idea:** decide whether release builds keep the debug orders.

---

## Art and audio

- …

---

## Tools and tech

- …

---

## Next up

1. …
