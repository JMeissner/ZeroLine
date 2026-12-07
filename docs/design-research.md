# ZeroLine — Design Research & Direction

> Working title: **ZeroLine** (folder name; fits "the last line of defense").
> Status: pre-production research, 2026-11-29.
> Purpose: capture why *Zombies Aren't Real* works, what changes when the enemy is an army that shoots back, and which objectives and maps fit the pivot.

---

## 0. TL;DR

- **Why *Zombies Aren't Real* (ZAR) is fun:** you build a plan as a puzzle, then watch a fast-growing threat hit it. A few scarce, costly interventions save the plan when it cracks. Losing is quick and restarting is cheap. The graphics don't matter because the simulation is the spectacle: thousands of dots, and you can read the result at a glance.
- **The biggest problem with the pivot:** zombies give you an exponential threat for free, because every victim becomes an attacker. A military enemy doesn't spread like that. We have to replace that engine. **Proposal: territory and momentum.** Ground the enemy takes gives it forward spawn points, supply and artillery coverage, so a breach snowballs the same way an infection does.
- **The second biggest problem:** the enemy shoots back and thinks. Defenses must be able to survive and be countered. The AI must **telegraph its intent** (be *legible*) more than it must be clever.
- **Keep:** the prep phase, dots, indirect command, call-in abilities, the map as the puzzle, quick restarts, score tiers, and co-op with separate budgets.
- **Objectives:** "hold until the timer ends" is the baseline. Variety comes from holding key points, fighting delaying retreats, keeping a road open, and protecting assets that power your abilities (an airfield that enables air support).
- **Maps:** fictional, handcrafted archetypes first, then a seeded generator. Every map asks the player **one clear question**: "where do you hold the river?" or "which bridge do you blow?"

---

## 1. Research basis

| Source | Type | Reliability |
|---|---|---|
| Steam store page (app 5185890) | Official | High: features, co-op model, EA roadmap |
| Jogamedev wiki page | Official | High, but only a stub (guides live on Discord) |
| GameCritix review (4/5, 2026-11-16) | Press | Medium-high |
| CixGaming first look (2026-11-23) | Press | Medium-high: has achievement stats and patch notes |
| VaporLens (Steam review clustering, 2026-11-14) | Aggregator | Medium: counts how often themes are mentioned |
| ixbt.games news, windowsmode guide | Press / SEO guide | Medium-low |
| zombies-aren-t-real fan guide/wiki | Fan site | Low; some claims contradict the official page |

**About "Infection Control":** I couldn't find a game by that name. The best-documented ancestor of this format is **Atom Zombie Smasher** (Blendo Games, 2011). In it you act as orbital command, place squads before each round, and fight zombies (purple dots) while evacuating humans (yellow dots) by helicopter. If "Infection Control" is a specific Flash or mobile game you played, add its details here. The design lessons below don't depend on it.

**Facts about ZAR (Early Access, launched 2026-11-13, $9.99, ~95% positive):**
- Bird's-eye view of a real city (built from OpenStreetMap / Overture data). Limited budget. You see where the outbreak starts.
- **Planning phase → outbreak phase.** You can still adjust during the fight. Speed controls run from 0.5x to 4x.
- Ground units: snipers, turrets, mortar squads, garrisons (placed in buildings), spikes, mine fields, C4.
- Structures: safe zones drawn with walls and gates, evacuation corridors, barricades, evacuation stations.
- Abilities (hotkeyed): paratroopers, air strike/bombers, missile, gas, gatling heli/gunship, APC, Medivac.
- Bridges have health and can be blown up. Fire spreads into parks. Hospitals have special abilities.
- **Win** when every zombie is dead. **Score** = civilians saved (minimum share per scenario; tiers up to Diamond).
- 2-player online co-op: **each player has their own budget and buildings**, plans side by side, and the victory is shared.
- Upgrades and loadout specialization between missions; mutators (Workshop rule mods); level editor; sandbox mode.
- Developer's stance: "not an incremental game. Losing is fun!" Restarting is encouraged.

---

## A. What makes ZAR's gameplay loop fun

### A.1 The loop

```
 ┌─────────────┐   ┌──────────────┐   ┌───────────────┐   ┌──────────────┐
 │  READ MAP   │──▶│  PLAN/BUILD  │──▶│ WATCH IT PLAY │──▶│  INTERVENE   │
 │ origin,     │   │ budget-bound │   │ sim resolves  │   │ scarce, high │
 │ chokepoints │   │ commitments  │   │ thousands of  │   │ impact, with │
 └─────────────┘   └──────────────┘   │ agents        │   │ collateral   │
        ▲                             └───────┬───────┘   └──────┬───────┘
        │                                     ▼                  │
        │          ┌──────────────┐    plan holds / cracks ◀─────┘
        └──────────│ SCORE / LOSE │◀──────────┘
          restart  │ fast, legible│
          with new │ tiered score │
          insight  └──────────────┘
```

### A.2 Why the loop is fun

| # | Engine | Evidence | Design principle to keep |
|---|---|---|---|
| 1 | **Planning as a puzzle** | Reviewers call the planning phase one of the game's strongest parts, "closer to a tactical city-management puzzle than tower defense". | Thinking and doing happen at different times. Calm planning is followed by a tense payoff. |
| 2 | **Commit, then watch** | Steam tags include *Auto Battler*. You don't micro individual soldiers. | Low input count, decisions that matter. You judge the plan, not your reflexes. |
| 3 | **An exponential threat** | Every civilian a zombie catches becomes a zombie. Small leaks turn into disasters. | Early mistakes snowball. Interventions made early are worth much more than late ones. This is where the tension comes from. |
| 4 | **"When everything goes wrong"** | GameCritix: "the most enjoyable moments come when everything starts going wrong." | The best moments are recoveries. Plans must be able to *partly* fail, not just pass or fail. |
| 5 | **Scarce interventions with a cost** | Air strikes kill civilians if aimed badly. Players love "mortars, helicopters, blowing bridges, starting fires" (48 mentions). | Abilities are dramatic and powerful, but limited and with a trade-off. They're the player's "hand of god" moments. |
| 6 | **The map is the level design** | Real streets, rivers and bridges create natural chokepoints. Bridges can be destroyed. | Terrain asks the questions. You can change the terrain (blow a bridge, start a fire). |
| 7 | **Readable at a glance** | Dots and colors (purple infection, white civilians). | You can see whether you're winning in one second. Abstraction lets the simulation scale and keeps it legible. |
| 8 | **Fast failure, quick restart** | 1.5-hour sessions; "just one more go" (40 mentions); restarting is encouraged. | Short scenarios, quick resets, and every loss teaches something. |
| 9 | **Mastery comes from score, not pass/fail** | Achievement stats: 89.6% won a scenario on the first try. Only 13.5% got Diamond on every stage, 3.7% beat every campaign, 1.8% won without abilities. | Winning is easy; mastering is hard. Score tiers and challenge constraints keep the experts playing. |
| 10 | **Co-op through division of labor** | Separate budgets and buildings. Gates only in your own walls. An ownership view on Shift+V. | Each player owns something, so there's real coordination and no single-player-plus-a-spectator. |
| 11 | **A tension in the secondary goal** | Win = kill every zombie. Score = civilians saved. Abilities that kill zombies also kill civilians. | Military success and the "clean" objective pull against each other, and that's the interesting choice. |

### A.3 What players complain about (lessons for us)

| Complaint (VaporLens mentions) | Lesson for ZeroLine |
|---|---|
| Steep learning curve, no tutorial or example defense (23) | Ship a playable **example defense** in the first mission. Teach one verb per mission. |
| Clunky controls, camera (23) | Orders should be drag-to-draw *zones* and lines, not precise clicks. Keep the camera simple (2D top-down, no rotation needed). |
| Want more control over heli/APC behavior | Give abilities a few simple *modes* (patrol / hold / follow a line), not full unit control. |
| Performance drops with large crowds (18+10+10) | Budget for the simulation from day one: data-oriented agents, flow-field pathing, GPU-instanced rendering. |
| Co-op bugs (24) | Pick the networking model early (see §B.8) and test co-op continuously. |
| Not enough content or bosses (21) | Variety in enemy doctrine and objectives matters more than a long unit list. |
| AI-written UI text disliked (17; 35 of 98 negative reviews mention AI) | Keep UI text short and written by hand. |
| Civilians wandered into danger (fixed in patches) | Agents must react *believably* to danger (flee, panic, take cover), or the simulation feels dumb. |

---

## B. Fit and gap analysis: from zombies to an opposing military

### B.1 Element mapping

| ZAR element | Verdict | ZeroLine version |
|---|---|---|
| Prep phase with budget | **Keep** | Same, plus an **intel** layer (see B.4) |
| Overview, dots, no unit micro | **Keep** | Dots for infantry; slightly larger shapes for vehicles; tracer lines for fire |
| Call-in abilities | **Keep, expand** | Air strike, helicopter, paratroopers, artillery, drones… **and the enemy has its own** |
| Zombies spread by infection | **Replace** | **Territory and momentum** (B.2) |
| Melee zombies | **Replace** | Ranged enemy with cover, suppression and morale (B.3) |
| Mindless horde | **Replace** | A **legible AI commander** with doctrines (B.5) |
| Win = kill every zombie | **Replace** | Objective-based (Section C); "destroy every enemy" becomes rare |
| Civilians = score | **Adapt (optional)** | Bonus objective, collateral-damage penalty, evacuation missions |
| Safe zones, walls, gates | **Adapt** | Fortified positions, trenches, roadblocks, minefields, gated evacuation routes |
| Blowing bridges, fire | **Keep** | Central: terrain denial is the defender's main tool |
| Garrisons in buildings | **Keep** | Very important: buildings become strongpoints. Losing one gives the enemy a foothold. |
| Upgrades between missions | **Keep** | Doctrine and loadout unlocks. Not incremental power creep. |
| Co-op with separate budgets | **Keep** | Each player commands a sector or a branch (B.8) |
| Mutators, Workshop | **Keep (later)** | Mission modifiers (weather, night, electronic warfare) |
| Real-world maps | **Drop** | Handcrafted fictional maps, then generated ones (Section D) |

### B.2 Replacing the infection engine (the most important change)

The infection is what makes ZAR tense: **every leak grows**. Without it, an attack is just a fixed number of enemies hitting your wall. That gives you a tower-defense attrition curve, which is predictable and flat.

**Proposal: territory and momentum.** The map is divided into **sectors**: blocks, a hill, a district, a bridgehead. Each sector has an owner, shown as a color wash over the map that replaces the purple infection.

When the enemy takes a sector, it gains:
1. A **forward rally point**, so reinforcements arrive faster and closer.
2. **Supply**, so units nearby regain ammo and morale.
3. **Observation**, so enemy artillery and air strikes can target what that sector sees.
4. **Momentum**, a global attacker meter that speeds up the enemy's next wave and its ability cooldowns.

The result is the same snowball as an infection. A breach that isn't sealed gets worse over time, and taking a sector back early is worth far more than doing it late. The player reads the state of the battle from **how the front line moves**, not from counting units.

Optional reinforcing loops:
- **Overrun buildings and equipment:** the enemy can man captured turrets or garrisons, so a lost strongpoint fights against you.
- **Routing:** broken defenders flee and can spread panic to nearby units through a morale cascade. That gives you a contagion-like spread among your own troops.
- **Civilians caught in the fighting:** enemy-held sectors trap civilians, which pressures you to counter-attack.

### B.3 An enemy that fires back

Zombies are melee and mindless, so static defenses always work. A ranged enemy changes how fights are shaped:

| Topic | Problem | Approach |
|---|---|---|
| **Range and line of sight** | The enemy can outrange your turrets. | Buildings, forests and hills block line of sight. Simple 2D raycasts or visibility grids. Range bands per unit class. |
| **Attrition** | Your defenses wear down. | Defenses have HP and **ammo**. Resupply lines or a supply ability become a real resource. |
| **Suppression** | Fights where only HP matters look flat. | Incoming fire suppresses (slower, less accurate). Suppressed dots huddle, which you can read visually. |
| **Morale** | Units fighting to the last dot feels robotic and drags out battles. | Squads break and retreat at a threshold. Routing dots stream backward, so you see the line collapsing. |
| **Counterplay** | The player needs answers to enemy tools. | A rock-paper-scissors table: AA vs. enemy helicopters, counter-battery vs. artillery, AT vs. armor, smoke vs. snipers. |
| **Readability** | Hundreds of projectiles make visual noise. | Draw short tracer lines and muzzle flashes only. Show artillery impacts as expanding rings, with warning circles before they land. |

The defender's advantages must be clear and strong:
- **Preparation:** fortifications, minefields, pre-registered artillery zones (cheap, accurate fire on squares you marked during prep).
- **Knowledge of the terrain:** cover and line of sight favor whoever set up first.
- **Interior lines:** short paths to move reserves.

The attacker's advantages: **numbers, initiative** (it chooses where to attack), and **momentum** (B.2).

### B.4 Intel and fog of war: a new part of the prep phase

ZAR shows you where the outbreak starts. For a military enemy, *where the attack comes from* is the most interesting unknown. That gives the prep phase a new dimension:

- At the start you get an **intel report**: likely attack axes shown with confidence (e.g. "north road: high, river ford: medium, forest: unknown").
- You can spend budget on **recon** (a drone pass, scouts, a listening post) to firm up the forecast. That's a real trade-off: knowledge vs. bayonets.
- During battle, sectors you don't see are fogged. Enemies are revealed by line of sight, recon abilities, and sound pings (artillery fire reveals the battery's rough position).
- Enemy **deception doctrines** (feints) only work if intel isn't perfect.

Reading the intel and hedging against uncertainty adds a strong layer to the puzzle that zombies can't provide.

### B.5 An enemy that thinks: the AI

A mindless horde is easy to simulate. A thinking enemy is the main technical and design risk. Recommended structure, in three layers:

| Layer | Responsibility | Technique |
|---|---|---|
| **Strategic (commander)** | Picks attack axes, timing, and how many reserves to commit. Reacts to scouting. | Utility scoring over sectors (weakness, value, distance). Personality weights per doctrine. Re-evaluates every N seconds. |
| **Operational (platoon/company)** | Moves groups between sectors. Assaults, flanks, holds what it captured. | Simple state machines: *advance → contact → suppress → assault → consolidate*. Uses the sector graph. |
| **Tactical (dot or squad)** | Shoot, take cover, retreat, panic. | Steering, flow fields toward goals, local cover search, morale checks. |

**Legibility matters more than cleverness.** The player should be able to *see the AI's intent and react*. That's part of the fun:
- **Telegraph** big moves: a staging area fills up, an artillery pre-bombardment hits a sector, there's a smoke screen before the assault, and radio-chatter text appears ("Enemy armor massing at grid D4").
- Give each enemy commander a recognizable **doctrine/personality**:
  - *Steamroller*: massed frontal waves, artillery-heavy.
  - *Probe-and-exploit*: small probing attacks, then commits everything at the weakest point.
  - *Feint*: an obvious attack on one axis, the real one on another.
  - *Infiltrator*: light units and paratroopers deep behind your lines; goes after your support assets.
  - *Siege*: slow and methodical; counter-battery and attrition before it assaults.
- The enemy should be **beatable by reading it**. A defense that has worked out the doctrine should win cleanly.

Difficulty comes from enemy budget, reinforcement rate, and how quickly the AI reacts, **not** from cheating vision.

### B.6 Abilities on both sides

Player abilities (examples, each limited by cooldown or charges, and costing budget or command points):

| Ability | Effect | Risk / trade-off |
|---|---|---|
| Air strike (line) | Destroys everything along a drawn line | Friendly fire, civilian collateral, needs air superiority |
| Artillery barrage (area) | Suppresses or destroys an area after a delay | Delay; the enemy may move out; reveals your battery |
| Attack helicopter | Patrols a drawn route, shreds infantry | Vulnerable to enemy AA |
| Paratroopers | Drops a squad anywhere | Scatter; can be isolated and wiped out |
| Recon drone | Reveals an area for a time | Costs a charge you could have used for firepower |
| Smoke | Blocks line of sight | Blocks your own fire too |
| Demolition (bridge/building) | Changes the map permanently | Can't be undone; may cut off your own retreat |
| Reserve deploy (APC) | Fast reinforcement to a point | Pulls a reserve you might need later |
| Medevac / resupply | Restores ammo and morale in an area | Slow; the helicopter can be shot down |

Enemy abilities mirror these: artillery, air strikes, helicopter assaults, paratroopers behind your lines, electronic warfare (jams your recon or delays your abilities for a time), smoke, engineers who repair or bridge rivers.
**Counters must exist:** AA emplacements reduce or deny enemy air; counter-battery radar reveals enemy artillery; your interceptor ability shoots down their helicopters. Every enemy ability should be **telegraphed** (an aircraft icon on approach, a whistle sound, a warning circle) so the player can react.

### B.7 Civilians (optional layer)

- **Off by default** in pure military missions. **On** as a modifier or for specific mission types.
- Uses: an evacuation-corridor objective, a collateral-damage score penalty, "civilians trapped in enemy-held sectors" (pressure to counter-attack), and a hospital or shelter as a protected asset.
- This keeps ZAR's "power vs. collateral" tension as a dial, not as the core of the game.

### B.8 Co-op (2 players vs. AI)

ZAR's model (separate budgets, shared victory) is right. Two ways to split the game in ZeroLine:

1. **Sector split** (the default): each player owns one flank or district. A shared seam between them (e.g. the central bridge) forces them to coordinate. The AI can **target the seam**, which is a natural difficulty lever.
2. **Role split** (variety mode): one player is *ground* (fortifications, squads) and the other is *support* (artillery, air, recon, logistics). This creates a lot of dependency and talking.

Rules that help: either player can draw on a **shared reserve pool**; players can **ping and mark** the map; **ownership coloring** shows who owns what; the AI scales with player count (budget and number of axes).

**Network model:** two players and a large simulation means either *deterministic lockstep* (only orders are sent; needs a deterministic sim with fixed-point maths or careful floats) or *host-authoritative* (the host simulates and streams compressed state). For 2 players, **host-authoritative with snapshot interpolation** is simpler to build and debug. Lockstep scales better to huge agent counts. Decide early (see Open questions).

### B.9 Scale and technical implications

- Target: **2,000–10,000 agents** (both sides plus civilians) at 60 FPS. ZAR's performance complaints show this is a real risk.
- Data-oriented simulation (ECS or structure-of-arrays), spatial hashing for neighbor and target queries, **flow fields** per goal or sector instead of per-agent A*, a fixed simulation tick (e.g. 20 Hz) separate from rendering, and GPU-instanced dots.
- Line of sight on a coarse grid (cells blocked by buildings or forest) is good enough and cheap.
- Keep the simulation headless-testable: run AI-vs-scripted-defense battles in CI to balance and to catch regressions.

---

## C. Possible objectives

### C.1 Primary objective types

| Objective | Description | What makes it interesting | Variants / links |
|---|---|---|---|
| **Hold the line (timer)** | Survive until reinforcements arrive or the attack ends (N waves or T minutes). | The baseline. Clean and easy to understand. Pacing comes from waves that keep getting bigger. | Countdown that shortens when you complete bonus objectives |
| **Key points** | Hold at least X of Y marked points. Losing points drains a shared "line integrity" meter. | Forces you to choose which points to give up. Lets you fight "losing slowly" and come back. | Points that move during the mission; points with different value |
| **Defense in depth** | 2–3 fallback lines. Lose line 1, fall back to line 2. Score = time bought and casualties taken. | Fighting retreats are dramatic, and failing partway is part of the design. | Demolishing bridges behind you as you retreat |
| **Keep the road open** | A supply or evacuation route must stay passable for N convoys. | Defending a *line*, not a point. The enemy can cut it anywhere. | Escort the convoy yourself; convoys carry reinforcements |
| **Protect the enabler** | Defend an airfield, radar or artillery park. **Losing it disables or weakens a whole ability category.** | Ties objectives to your tools. The enemy *Infiltrator* doctrine goes after these. | Forward airstrip, comms tower (ability cooldowns), supply depot (ammo) |
| **Delay / demolish** | Hold a bridgehead until engineers have wired the bridge, then blow it. | A clear climax. Choosing *when* to blow it (with your own units still across?) is the fun decision. | Several bridges; blow one but keep another open for retreat |
| **Hold, then counter-attack** | Phase 1: survive the assault. Phase 2: retake lost sectors before the enemy digs in. | Flips the player's role late in the mission. Uses the territory system directly. | Momentum determines how dug-in the enemy is in phase 2 |
| **Last stand / HQ defense** | Protect the HQ or a VIP. The mission is lost if it falls. | Simple and high-stakes. Good for finales. | VIP must be evacuated by helicopter at the end |
| **Evacuation** (civilian-focused) | Get X% of civilians through a corridor to an extraction point while holding. | The ZAR-like mode. Includes the collateral trade-off. | Civilians appear in waves; enemy shelling on the corridor |
| **Rescue / extraction** | A downed pilot or cut-off squad must be reached and pulled out. | A short, sharp objective that comes up in the middle of a mission. | Usually a dynamic secondary objective |

### C.2 Dynamic secondary objectives (mid-mission events)

These give the "commit and watch" phase a few decisions that come up mid-mission:
- **Intel intercept:** "Enemy artillery spotted at grid F2. Destroy it within 90 s for a bonus."
- **Defectors or civilians at risk:** a group needs an escort.
- **Supply drop landed off-target:** recover it before the enemy does.
- **Enemy officer exposed:** strike them and the enemy's coordination drops for a time.
- **A downed pilot** after you lose a helicopter.

### C.3 Score layer (mastery, as in ZAR's tiers)

The primary objective decides **win or lose**. Score tiers (Bronze → Diamond) come from:
- Your casualties, budget left over, time held or remaining.
- Sectors lost (and taken back).
- Civilian collateral (if the modifier is on).
- Bonus objectives completed.
- **Challenge constraints:** no abilities, no demolitions, no structures at all (ZAR's 1.8%-without-abilities achievement shows that hardcore players want these).

### C.4 Mission modifiers (the equivalent of mutators)

Night (shorter sight range, flares become an ability), storm (no air support), electronic warfare (ability delays), fog, mud (vehicles slowed), enemy elite units, low budget / high budget, "everything is fortified" (the enemy brings engineers), double enemy waves with half HP.

### C.5 Campaign structure idea: fail forward

Linked missions along an advancing front. **If you lose a mission, the campaign continues** at the next fallback line (worse position, fewer assets). If you win, you get bonus budget or unlocks. That fits "losing is fun" and the "ZeroLine" theme (the last line). A campaign ends when you hold the final line or it falls.

---

## D. Maps: fun over realism

### D.1 Principles

1. **One clear question per map.** "Where do you hold the river?", "Which of three bridges do you blow?", "Do you defend the town or the hill above it?"
2. **2–4 approach axes.** One axis is a lane; five are chaos. Give each axis its own character (fast road, slow forest, river ford).
3. **Terrain gives the player tools.** Every feature should change what you can do (table below).
4. **Readable at a glance.** Flat colors and clear shapes: blue water, green forest, gray buildings, brown hills with contour lines.
5. **Modest size.** Missions of 10–20 minutes. The whole battlefield readable at one or two zoom levels.
6. **Asymmetry is good.** Defenders get the good positions; attackers get more ways in.

### D.2 Terrain features

| Feature | Gameplay effect |
|---|---|
| River | Blocks movement except at bridges and fords. The main chokepoint generator. |
| Bridge | Destroyable (demolition, air strike). Enemy engineers can build pontoon bridges, which makes them a target. |
| Ford | Slow crossing; units in the water are exposed. A sneaky axis. |
| Forest | Blocks line of sight, gives concealment, slows vehicles. Infiltration axis. Its holder sees out from the fringe while the open sees only the tree line, until he fires. |
| Hill / ridge | Extends sight and range for whoever holds it. A natural key point. |
| Buildings | Garrisonable strongpoints; block line of sight; their walls shield the garrison from blasts. Shells and bombs wear them down (or they are blown) into rubble: open to sight, an obstacle on foot that vehicles drive over slowly, never garrisoned; the garrison dies in the collapse. |
| Roads | Vehicles move faster; convoy routes; easy to predict. |
| Open fields | Kill zones; good for minefields. |
| Fields that can burn | Fire as area denial (keeps ZAR's fire mechanic). |
| Special buildings | Hospital (medevac buff), radio tower (cuts ability cooldowns), depot (resupply), airstrip (enables air support). |

### D.3 Map archetypes (starter set)

| Archetype | The question it asks | Typical objective |
|---|---|---|
| **River town** (3 bridges, a ford) | Which crossings do you defend, and which do you blow? | Delay / demolish |
| **Mountain pass** | One narrow valley plus a hidden goat path. Do you cover the flank? | Hold the line |
| **Coastal port** | Beach landings plus inland paratroopers. Where do you put reserves? | Protect the enabler (harbor) |
| **Crossroads village** | 4 roads meet; the enemy can come from anywhere. How do you read the intel? | Key points |
| **Airfield** | A wide open field plus a perimeter fence. Defending a large object. | Protect the enabler |
| **Ridge line** | Three hills. Lose one and the others can be shelled. | Key points + counter-attack |
| **City district** | Dense blocks, garrison-heavy, close-quarters fighting. | Evacuation (civilian modifier) |
| **Island causeway** | One long causeway; a choke so extreme the enemy must use air or naval drops. | Last stand |
| **Forest outpost** | Bad line of sight everywhere. Recon matters. | Hold until extraction |

### D.4 How maps are made

1. **Phase 1, handcrafted:** a tile- or vector-based editor (roads, rivers, buildings, forest polygons, sectors, spawn axes, objectives). Build a few great maps first and learn what makes them work.
2. **Phase 2, generated from templates:** a template defines the "question" (e.g. *river with N crossings*). A seeded generator fills in roads, buildings and forest under constraints (number of axes, chokepoint widths, sector sizes). Shareable seeds; daily challenge seeds with leaderboards.
3. **Phase 3, Workshop/editor:** expose the editor to players later. ZAR's community made many maps, which shows the demand.

Sectors should be **authored or generated together with the map**. They define the territory system (B.2) and the AI's reasoning graph (B.5).

---

## E. Proposed core loop and design pillars for ZeroLine

### Pillars
1. **Command, don't control.** You draw positions, lines and zones. Dots carry out the plan.
2. **Every leak grows.** Territory and momentum make early responses decisive.
3. **Read the enemy.** Legible doctrines, telegraphed moves, uncertain intel.
4. **Terrain is your weapon.** Blow it, burn it, hold it.
5. **Losing is part of the story.** Short missions, partial failures, a fail-forward campaign.
6. **Dots, at scale.** Thousands of agents; readable in one second.

### Mission flow
```
BRIEFING (objective + intel forecast)
   → PREP (budget: fortify, place squads, recon, pre-register artillery, set fallback lines)
   → ASSAULT (AI commander executes doctrine; waves + enemy abilities)
       ↺ player: abilities, reserve deploys, line adjustments, dynamic objectives
   → RESOLUTION (win/lose by primary objective; score tier)
   → DEBRIEF (what broke, where; unlock/doctrine choice) → next mission / retry
```

### What the player does, by phase
- **Prep (no time pressure, or a soft timer in co-op):** place defenses, draw **zones** for squads to hold, draw **fallback lines**, mark **artillery zones**, spend on **recon**.
- **Assault:** trigger abilities, move reserves, change zone postures (*hold to the last / delay and fall back / counter-attack when the enemy is weak*), react to dynamic objectives. Speed controls from 0.5x to 4x, plus **pause-and-plan** in single player.

---

## F. Starter content sketch (enough for a vertical slice)

**Player ground units:** rifle squad, MG team (suppression), sniper (long range, line-of-sight dependent), AT team, mortar team, engineers (mines, demolitions, repair). **Structures:** sandbag positions, trenches, bunker, minefield, roadblock, AA gun, turret, garrisoned building.

**Enemy units:** rifle squads, assault squads (fast, short-range), MG/support, light armor (needs AT), heavy armor (needs air or mines), engineers (clear mines, build bridges), recon (reveals your positions for their artillery), mobile artillery (off-map or rear, must be found).

**Abilities (the player starts with 3):** artillery barrage, recon drone, air strike. Unlock later: helicopter, paratroopers, smoke, APC reserve, resupply drop.

**Enemy commander doctrines for the slice:** *Steamroller* and *Probe-and-exploit*.

---

## G. Suggested MVP / vertical slice

Goal: prove that **"prep → watch → intervene"** is fun against a **shooting enemy**, using dots.

1. One map (*River town*), handcrafted, with about 8 sectors.
2. Simulation: 1,000–3,000 agents, line of sight on a grid, suppression and morale, flow-field movement.
3. Territory system with forward rally points (B.2).
4. 4 player units, 3 structures, 3 abilities; 3 enemy unit types; 1 doctrine with telegraphing.
5. Objectives: *Hold the line* + *Delay/demolish*.
6. Score tiers + quick restart.
7. **Not in the slice:** co-op, civilians, campaign, generator, editor.

**What makes the slice a success:** playtesters lose, understand *why* from the visuals alone, and want to retry with a different plan.

Co-op comes second, but **the networking model should be chosen before building the simulation** (determinism has to be designed in from the start).

---

## H. Open questions (for you)

1. **Engine/tech:** Godot 4 (C# or GDExtension for the simulation), Unity (DOTS), or a code-first engine (Bevy/Rust, MonoGame)? The simulation-at-scale requirement and the deterministic-co-op choice should drive this.
2. **Lockstep vs. host-authoritative co-op** (B.8). Lockstep is harder but scales to more agents.
3. **Pause in single player:** a full active pause (more strategic) or speed controls only (more tense)?
4. **Command budget:** abilities paid from the same money as units, or a separate *command points* resource that builds up during battle?
5. **Setting tone:** generic modern, near-future, or a stylized fictional world (fictional nations, color-coded factions)? Fictional keeps it apolitical and gives freedom for fun over realism.
6. **Campaign or skirmish first:** a fail-forward campaign (C.5), or a skirmish/scenario list like ZAR's Early Access?

---

## G. Decisions from me

1. **Engine/tech:** Godot 4 (C# or GDExtension for the simulation), Unity (DOTS), or a code-first engine (Bevy/Rust, MonoGame)? The simulation-at-scale requirement and the deterministic-co-op choice should drive this. -> Will be decided in the architecture phase
2. **Lockstep vs. host-authoritative co-op** (B.8). Lockstep is harder but scales to more agents. -> Coop will be considered but not part of the first MVP
3. **Pause in single player:** a full active pause (more strategic) or speed controls only (more tense)? -> Speed controls only
4. **Command budget:** abilities paid from the same money as units, or a separate *command points* resource that builds up during battle? -> Command points
5. **Setting tone:** generic modern, near-future, or a stylized fictional world (fictional nations, color-coded factions)? Fictional keeps it apolitical and gives freedom for fun over realism. -> Generic modern
6. **Campaign or skirmish first:** a fail-forward campaign (C.5), or a skirmish/scenario list like ZAR's Early Access? -> Skirmish first for the MVP/Vertical Slice

---

## Sources

- [Zombies Aren't Real — Steam store page](https://store.steampowered.com/app/5185890/Zombies_Arent_Real/)
- [Jogamedev — Zombies Aren't Real wiki page](https://jogamedev.com/zombies-arent-real-wiki.html)
- [GameCritix — Zombies Aren't Real review](https://gamecritix.co.uk/zombies-arent-real-review/)
- [CixGaming — Zombies Aren't Real first look](https://cixgaming.com/articles/zombies-arent-real-first-look/)
- [VaporLens — Steam review sentiment analysis](https://vaporlens.app/app/5185890/zombies_arent_real)
- [ixbt.games — launch news](https://ixbt.games/en/news/2026/11/15/v-steam-vysla-minimalisticnaia-strategiia-o-borbe-s-ordoi-zombi-ona-privlekla-tysiaci-igrokov-i-polucila-kraine-polozitelnye-otzyvy.html)
- [windowsmode — Zombies Aren't Real guide](https://www.windowsmode.com/?p=50093)
- [Fan beginner guide (unofficial, low reliability)](https://zombies-aren-t-real.github.io/beginner-guide/)
- [Atom Zombie Smasher — MobyGames](https://www.mobygames.com/game/52106)
