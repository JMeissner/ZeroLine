# ZeroLine — Ideas

> A place to collect and sort ideas for after the playtest (M14 in [implementation-plan.md](implementation-plan.md)).
> An idea here is not a commitment. When one is picked, it becomes a milestone in the plan and its entry here links to it.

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

- **Status:** `new` (just written down) → `considered` (thought through) → `picked` (in the plan, with a link) or `parked` (not now, says why).
- **Size:** `S` (days), `M` (one or two weeks), `L` (a milestone or more).
- **Source:** where it came from. A playtest finding counts for more than a guess.

The [Next up](#next-up) list at the end holds the few ideas you'd do first, in order.

---

## Playtest findings

What playtesters said or did, in their words, before it becomes an idea. One line each, with the tester and the map.

First round (December 2026, tester 1, River town). Everything but false intel is fixed in the same round:
- "Intel would be nicer under the map, so you see it all at a glance." → Intel sits under the minimap.
- "Stats for the troops, or a short description. What do the Engineers do?" → the card next to the build panel: role, numbers, Effective against, Weaknesses.
- "Can sandbags be placed by dragging?" → sandbags and roadblocks are lines, dragged and paid per length.
- "Should Intel also report false things?" → not yet: see [False intel](#false-intel).
- "When do troops stop moving?" → the squad panel says why under each status.
- "The Blow button should be at the bridge, not in the side panel." → Blow sits on the map at the wired bridge.
- A picked unit put itself away while moving the map: a right-drag pan counted as a right click. Now only a right click or Esc puts it away.

---

## Gameplay and rules

### Ammo and reloading
Status: parked · Size: M · Source: [implementation-plan.md, Dropped](implementation-plan.md#ammo--reloading)
**Idea:** limited ammo per soldier, refilled by supply and a resupply ability.
**Notes:** revisit if fights drag on or defenses never wear down.

### Reinforcements in the assault
Status: parked · Size: M · Source: [implementation-plan.md, Dropped](implementation-plan.md#reinforcements-in-the-assault)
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
**Notes:** spends scarce abilities on their artillery instead of their infantry. Needs enemy artillery that stands on the map, not only an ability. Could be one of the [Dynamic secondary objectives](#dynamic-secondary-objectives).

### Craters
Status: new · Size: S · Source: own idea
**Idea:** every big impact leaves a crater that gives cover. The battlefield changes the longer you shell it.
**Notes:** shelling a field in front of your line also gives the enemy cover to advance through. A new kind of ground (`crater`) written by impacts above some damage. How long do craters last, and how many can one cell take? Drawn as a mark on the ground.

### Abilities come from assets on the map
Status: new · Size: L · Source: own idea
**Problem:** abilities come from nowhere. Nothing on the map can stop them, so the only counter to an enemy barrage is to be somewhere else.
**Idea:** each ability comes from a real asset on the map: artillery guns placed in prep, an airfield, a drone team for the recon drone. An ability can only be cast when one of its assets is:
1. **in range** of the target, and
2. **ready**: not reloading or rearming.

That adds a layer of countering. Find the enemy's airfield and bomb it, and their air strikes stop, so they have to put AA around it. [Counter-battery](#counter-battery) gets a real target on the map to shell.
**Notes:**
- Many existing ideas fit into it: [Counter-battery](#counter-battery), [Rocket launcher truck](#rocket-launcher-truck) (an asset that moves after firing), [AA team](#aa-team) and [SPAAG](#spaag) (to guard an asset), [Command post](#command-post), [Forward observer](#forward-observer) (an asset that sees for the guns), [Fighter cover](#fighter-cover), [Decoys](#decoys) (fake guns), [Camouflage](#camouflage) (hiding the guns).
- The cooldown moves from the ability to the asset: more guns, more barrages. Ready is stored as a fact (`ready_at: Tick`), and "reloading" is derived from it. A destroyed asset is gone; a damaged one could rearm slower.
- Range forces a choice: guns near the front reach deep but are easy to find and hit, guns far back are safe but reach less.
- Where are the big assets? An airfield doesn't fit on a small map. It could stand off the map with a marked spot at the edge (a flight path, an approach the AA can cover), or be a smaller asset such as a helipad.
- Costs: does placing an asset cost prep budget and each cast cost command points, or only one of them?
- The enemy gets the same rules. Its assets are hidden by fog until found, by your recon drone or scouts, as yours are by its [Enemy recon before the assault](#enemy-recon-before-the-assault). The commander needs to score your assets as targets and guard its own.
- Readability: show each ability's assets and their range when you pick it, and a ready timer per asset.

### Asymmetric sight in forest
Status: new · Size: M · Source: own idea
**Problem:** sight through trees is symmetric: within `shortSight` (25 m), a soldier in the open sees one in the wood exactly when the wood sees him. A wood gives no edge to whoever holds it.
**Idea:** seeing into a wood is harder than seeing out of it. A soldier in the trees sees the open ground in front of him at full range, while one in the open sees only a short way in.
**Notes:** today's fog and line of fire are symmetric on purpose (shadowcasting, the Bresenham line walked from the lower cell), so "A shoots B" and "B shoots A" always agree. Asymmetry could count only the trees on the target's side of the line, near the target, as hiding him, or give the trees' own cover a concealment part. Combat must then accept a shooter who sees a target that doesn't see him back. Tuned against [the woods-edge matchup](../crates/sim/src/tests/matchups.rs).

---

## Units, structures and abilities

### Smoke
Status: parked · Size: S · Source: [implementation-plan.md, Dropped](implementation-plan.md#smoke)
**Idea:** an effect that blocks sight and fire, for the player and for the enemy's push.

### More abilities
Status: new · Size: M each · Source: design-research §F
**Idea:** helicopter, resupply drop. Paratroopers and the APC reserve have their own entries: [Paratroopers](#paratroopers), [Fast reaction force](#fast-reaction-force).

### Paratroopers
Status: new · Size: M · Source: own idea, design-research §B.6
**Idea:** an ability that drops a number of paratroopers at a chosen spot. Once they land they are a real squad, the same as one placed in prep, and they take orders.
**Notes:** needs a new effect primitive that spawns a squad (after a `Delay` for the flight). Scatter on landing; a squad that lands alone can be cut off and wiped out (design-research §B.6). Can they be shot while they come down? The enemy gets it too (*Infiltrator* doctrine: drops behind your lines).

### Fast reaction force
Status: new · Size: M · Source: own idea, design-research §B.6 (reserve deploy)
**Idea:** an ability that drives a force to a chosen spot in vehicles such as [Humvees](#humvee). The vehicles are fast, but AT teams can destroy them on the way.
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
Status: new · Size: M · Source: own idea
**Idea:** for 60 seconds, enemy air abilities over one area are intercepted.
**Notes:** the defensive answer to enemy helicopters and paratroopers. Its timing has to be read off the enemy's tells. An effect with an area and an end time that enemy air abilities check when they arrive. Needs enemy abilities that fly.

### Loitering munition
Status: new · Size: M · Source: own idea
**Idea:** circles over an area for 30 seconds and dives onto the first vehicle it sees. AA can shoot it down, and jamming stops it.
**Notes:** the AT strike as an ability. It needs a target that shows up during those 30 seconds. Close to the [FPV drone team](#fpv-drone-team): the drone team stays on the map, this one is cast from anywhere.

### Airlift
Status: new · Size: M · Source: own idea
**Idea:** a helicopter moves one of your own squads, an AT team for example, to a spot. It doesn't create a new squad. AA can shoot down the helicopter.
**Notes:** shifting your reserve fast is strong, but you're betting a whole squad against the enemy's AA. Shares the ride (mount, fly, dismount) with the [Fast reaction force](#fast-reaction-force) and [Paratroopers](#paratroopers). What happens to the squad when the helicopter is shot down?

### Armor radar sweep
Status: new · Size: S · Source: own idea
**Idea:** for a few seconds, shows every enemy vehicle on the map, but not infantry.
**Notes:** cheaper than the recon drone and wider, but blind to the infantry that's coming with the tanks. A `reveal` effect filtered by movement class.

### Guided shell
Status: new · Size: S · Source: own idea
**Idea:** a single artillery shell that hits exactly where you aim, with a small area and a long delay. It's one of the few ways to kill a [Bunker](#bunker) or an [AT gun](#at-gun).
**Notes:** precision against volume. It's the opposite of the barrage. Only content: one `impact` with `"place": "center"`, which exists already. Killing a bunker also needs structure damage per weapon, as in the Bunker entry.

### Tank
Status: new · Size: M · Source: own idea
**Idea:** a heavy vehicle with a main gun whose shells hit an area. More armor than the APC (`armor` above 1): rifles and MGs can't hurt it, only AT teams, mines, air strikes and other tanks.
**Notes:** player unit, enemy unit or both? Gives AT teams, minefields, roadblocks and [Dragon's teeth](#dragons-teeth) a clear target. Needs a turret sprite like the APC (M11.3c).

### Humvee
Status: new · Size: S · Source: own idea
**Idea:** a lightly armored vehicle with an MG. It's fast, but rifle fire can destroy it (`armor: 0`, more health than a soldier).
**Notes:** carries the [Fast reaction force](#fast-reaction-force). A cheaper, faster, weaker option next to the APC.

### SPAAG
Status: new · Size: M · Source: own idea
**Idea:** a self-propelled AA gun. Fast-firing guns that shred helicopters and drones, and infantry in the open as well. Thin armor.
**Notes:** for the enemy, it protects its push from your air strikes, so you must kill it with AT or artillery first. That gives your air abilities a counter. As an enemy unit, the commander needs to keep it close to its push.

### ATGM carrier
Status: new · Size: M · Source: own idea
**Idea:** a vehicle that fires guided AT missiles from far away, best from a spot covered at the front. Thin armor.
**Notes:** it outranges tanks, but artillery and infantry kill it. It needs a good position and an escort. Missiles are slow: a target that moves out of sight before the hit is missed?

### Mine-clearing vehicle
Status: new · Size: M · Source: own idea
**Idea:** an enemy vehicle that fires a line charge to clear a lane through minefields and [Barbed wire](#barbed-wire).
**Notes:** the clearest tell there is: when it appears, the real push comes there. Your AT must kill it before it reaches your mines. The commander needs to know where your mines are (seen or guessed) to send it.

### Rocket launcher truck
Status: new · Size: M · Source: own idea
**Idea:** fires a heavy salvo, then drives off before you can strike back ("shoot and scoot").
**Notes:** [Counter-battery](#counter-battery) becomes a race: recon drone up in advance, strike ready. An enemy unit that stands on the map, not only an ability.

### Motorcycle scouts
Status: new · Size: S · Source: own idea
**Idea:** fast, fragile enemy recon.
**Notes:** they're how [Enemy recon before the assault](#enemy-recon-before-the-assault) would arrive. A single MG in the right spot keeps your line hidden.

### AT gun
Status: new · Size: S · Source: own idea
**Idea:** a towed gun placed in prep that can't move once placed. Long AT range, and a shield at the front.
**Notes:** the strongest AT there is, in one direction only. Flank it or shell it. Its facing is set when it's placed, like the [Bunker](#bunker)'s sight cone. A unit that can't move, or a structure with a crew?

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

### Mortar team
Status: new · Size: M · Source: design-research §F
**Idea:** a small team that fires in an arc over cover, houses and forest, onto targets that it or another squad can see. Shells hit an area and suppress.
**Notes:** has a minimum range, and the shells take time to land. Does it pick its own targets, or does the player aim it like an ability? Close to the artillery barrage: what makes it different (it's on the map, it can be overrun, no cooldown)?

### Sniper team
Status: new · Size: S · Source: own idea, design-research §F
**Idea:** two soldiers with long range who pick off the enemy squad leader or MG gunner first. That hurts the squad's morale more than its numbers. Once spotted, they die fast.
**Notes:** placed well, one sniper slows a whole axis; in the open they're wasted points. Squads have no leader or gunner role today: either add one, or let a sniper hit add more suppression to the squad.

### Forward observer
Status: new · Size: M · Source: own idea
**Idea:** a small team with no real weapon. Abilities cast at a spot the observer can see land faster and spread less. If the observer dies, your strikes there become slow and inaccurate.
**Notes:** abilities then depend on where your units stand. The enemy commander can score observers as targets. Overlaps with [Pre-registered fire](#pre-registered-fire): pick one, or let them add up?

### Militia
Status: new · Size: S · Source: own idea
**Idea:** large, cheap squads with poor aim and morale that break early.
**Notes:** bodies are cheap but they break fast. They're good for holding a town while your good squads hold the key points. Bad in the open. Only content: a new unit in `units.json`.

### AA team
Status: new · Size: S · Source: own idea, design-research §F (AA gun)
**Idea:** shoots at enemy helicopters, paratrooper transports and air strikes. Each plane it fires at may abort, or its bombs land off target.
**Notes:** the enemy's abilities become something you can prepare against. Points spent on AA don't shoot infantry. Needs enemy abilities that fly (air strike, paratroopers, helicopter) and a way for an ability to be hit on its way in.

### FPV drone team
Status: new · Size: M · Source: own idea
**Idea:** sends drones that hunt vehicles at long range. Each team has a few drones per wave and needs a quiet moment to launch the next one.
**Notes:** an AT option that doesn't need to stand in front of the tank. It's helpless if infantry reaches it. A drone is a small flying entity with a lifetime, not a weapon with a long range. Counted per wave: does it reset when a new wave arrives?

### Bunker
Status: new · Size: M · Source: own idea, design-research §F
**Idea:** a structure that rifle fire and artillery can't harm. Only tanks and air strikes can destroy it. The squad inside sees less (a narrow firing slit).
**Notes:** needs a way for weapons to say what they can damage (a per-weapon value against structures, or armor on the structure). Is it a garrison like a building, with squads moving in and out? Sight could be a cone facing a direction set when it's placed.

### Trenches
Status: new · Size: L · Source: own idea, design-research §B.1, §F
**Idea:** trenches that steer explosions. When a shell lands in a trench, the blast travels along it. A straight trench carries the blast further along its length. Where a trench turns at an angle to its next part, that turn stops the blast. Zig-zag trenches are safer, but each one takes longer to dig for the same width of front.
**Notes:** the player draws a trench as a line of segments (engineers dig it in prep?). A blast spreads along its segment to both ends and continues into the next segment only if the angle between them is small, with less damage the further it goes. Cover from direct fire as with sandbags. Angles through `core/math.rs` for determinism. How does it look and read on screen?

### Dragon's teeth
Status: new · Size: S · Source: own idea
**Idea:** concrete blocks that stop tanks and vehicles. Infantry walks through.
**Notes:** the roadblock already stops vehicles but slows infantry (2.5×). Dragon's teeth would slow infantry less, give little cover and be hard to destroy (artillery can't hurt them, engineers can clear them). Cheaper per meter than a roadblock, to close a whole field and not only a road.

### Barbed wire
Status: new · Size: S · Source: own idea
**Idea:** infantry nearly stops at it, but vehicles drive straight over and flatten it.
**Notes:** the mirror image of [Dragon's teeth](#dragons-teeth). A mixed attack forces you to use both. A new kind of ground with a high cost for foot and that a vehicle crossing destroys. "Wire" already means rigging a bridge for demolition, so name the ground `barbed_wire`.

### Decoys
Status: new · Size: S · Source: own idea
**Idea:** cheap fake sandbag positions and dummy tanks. The enemy commander sees them as real defenders, so it scores targets and aims its shelling at them.
**Notes:** this works on the AI's fog-filtered `CommanderView`: you fool it instead of outshooting it. Does a recon pass by the enemy see through them? A decoy is unmasked once enemy infantry gets close.

### Observation post
Status: new · Size: S · Source: own idea
**Idea:** a tower that sees further and spots the enemy gathering earlier, so you get the massing report sooner. The enemy shells it first.
**Notes:** needs a squad inside, or does it see on its own? Sight bonus like hills (`combat.json` `hill.sight`).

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
Status: new · Size: M · Source: own idea
**Idea:** while it stands, your abilities recharge faster. The enemy commander scores it as a target.
**Notes:** hide it deep and it's safe but far from the fight. Either way, it gives the enemy something to aim for besides ground. Only one per mission? Losing it could also cost command points.

### Fortified building
Status: new · Size: S · Source: own idea, design-research §F (garrisoned building)
**Idea:** engineers reinforce a house in prep: more cover, more hit points, a narrower field of fire.
**Notes:** it makes a few houses strongpoints, and the enemy will flatten them first. The cost could depend on the house's size.

---

## Enemy and AI

### More doctrines
Status: new · Size: L · Source: design-research §B.5
**Idea:** *Probe-and-exploit*, *Feint*, *Infiltrator*, *Siege* next to *Steamroller*. Each one is beatable by reading it.
**Notes:** more doctrines below: [Hammer and anvil](#hammer-and-anvil), [Armored thrust](#armored-thrust), [Cooldown hunter](#cooldown-hunter), [Broad front](#broad-front), [Learner](#learner). How to combine them: [Mixing doctrines](#mixing-doctrines).

### Hammer and anvil
Status: new · Size: M · Source: own idea
**Idea:** one group stops at the edge of a sector and keeps your line under fire without advancing. The main force swings around to the next sector and hits it from the flank.
**Notes:** *tell:* an attack that doesn't move forward. *Counter:* defend in depth, and keep a reserve on the flank, not the front. Needs the commander to run two groups with different jobs at once.

### Armored thrust
Status: new · Size: M · Source: own idea
**Idea:** vehicles race along the roads and bypass any sector that resists. Infantry follows later to clear what was bypassed.
**Notes:** *tell:* vehicles gathering at road entries. *Counter:* AT teams and [Dragon's teeth](#dragons-teeth) placed deep, not only at the front. In scoring: high `depth`, low `weakness`, and candidates beyond the next sector, which today's scoring doesn't allow. Needs the [Tank](#tank) or more vehicles.

### Cooldown hunter
Status: new · Size: M · Source: own idea
**Idea:** sends a showy group to draw out your abilities, then attacks for real while they recharge.
**Notes:** *tell:* gathering that's too loud and too obvious. *Counter:* hold your abilities back, and use units, not strikes, against the bait. It doesn't cheat: it only knows what it suffered (it was shelled 20 seconds ago), and cooldowns are public, as in `abilities.json`.

### Broad front
Status: new · Size: M · Source: own idea
**Idea:** attacks every sector at once and keeps no reserve. Whichever attack gets furthest gets more troops.
**Notes:** *tell:* pressure everywhere at the same time. *Counter:* MGs and area abilities; a thin line breaks. It's an all-in attack, so surviving the first push means winning. Close to *Probe-and-exploit*, but it commits everything from the start.

### Learner
Status: new · Size: M · Source: own idea
**Idea:** between waves it changes its own scoring based on what hurt it. It avoids the sector that cost it most, and spreads its squads out after being shelled.
**Notes:** *tell:* the radio says so ("North crossing too costly, shifting south"). *Counter:* defend differently in each wave, or set up a trap it walks into on purpose. For later missions. Its weights then live in the commander's state, not only in `doctrines.json`.

### Mixing doctrines
Status: new · Size: S (phases), L (building blocks) · Source: own idea, design-research §B.5
**Problem:** with one doctrine per mission, the enemy plays the same way every time, and a new doctrine is all new code.
**Idea:** two steps:
- **Phases over time (S):** the mission lists doctrines in order, for example *Probe-and-exploit* until wave 2, then *Steamroller*. A radio report announces each switch, so the player can tell.
- **Building blocks (L):** break a doctrine into slots. **Target:** the scoring weights. **Timing:** when to launch (mass threshold, after your abilities are spent). **Method:** frontal, pin-and-flank or bypass. **Support:** shelling, smoke, jamming, paratroopers. A doctrine becomes data that picks one of each, as abilities are built from effect primitives, and "Steamroller with Infiltrator support" is one line of content.
**Notes:** do phases first, and use building blocks as the structure for each new doctrine, so mixing comes almost for free. *Steamroller* would be split into these pieces. Avoid plain weight blending: a 50/50 mix of two doctrines has no clear tell, and the player can no longer read it. Readability rule for any mix: at most one main doctrine plus one trait at a time, and the [Intel report in prep](#intel-report-in-prep) names them, possibly with a confidence ("likely Feint, 70%"). Mission-specific choices are data the mission loads, never `if mission == …` in the AI.

### False intel
Status: considered · Size: M · Source: playtest, round 1 (tester 1, River town)
**Problem:** every radio report is true (`ai.rs`: `Report`, "Always true"). Once a player knows that, a `Massing` report is a sure answer, not a read.
**Idea:** two ways, both data rather than `if mission == …`:
1. ***Feint* doctrine:** the commander masses openly on one sector and reports it, then strikes another. Its lies are part of its plan, as [m8-enemy-commander.md](plans/m8-enemy-commander.md) already intends ("*Feint* later reports falsely").
2. **"Unreliable intel" mission modifier:** some reports, from a seeded roll, name a wrong sector. It's applied at load and shown in the briefing, so the player knows not to trust every line.
**Notes:** the player must be able to tell, or it's only noise. Give a lie a tell: a mass seen on the map that doesn't match the report, or a confidence on the line ("likely", "confirmed"). Start with *Feint* (see [More doctrines](#more-doctrines)); *Steamroller* stays honest, so the first missions teach reading reports before they can lie.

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
- The enemy needs waves without an end: strength grows with the wave number, and the commander picks the entry (a doctrine such as [Broad front](#broad-front) or a new one). The wave list becomes a function, or the mission generates its waves from a seed. No `if mission == …` in the AI.
- Score: waves survived and kills, not medals for a held time. Needs an objective that ends only on a loss, and a [Saved best tiers](#saved-best-tiers)-like record for the best wave.
- Does a lost sector stay lost? In option 2, can the player retake it, or is the base all that is left?

### Co-op
Status: new · Size: L · Source: design-research §B.8
**Idea:** two players against the AI.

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
