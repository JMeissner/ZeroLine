# M24–M28: Reinforcements, the command post and FOBs

> The overview for five milestones. Each one gets its own detailed plan (`m24-….md` and so on) when work on it starts. This document fixes the decisions and the model they share.

## Context

Everything a defense will ever have is bought in prep. Once the assault starts, losses are final, and the only spending left is on abilities. Abilities no longer cost anything: every ability costs 0 command points, because abilities now come from assets (M15). Command points still exist in `economy.rs`, in `UseAbility`'s spend and in the top bar's pips, but they do nothing.

[Reinforcements in the assault](../ideas.md#reinforcements-in-the-assault) was dropped from M9 because a deploy would compete with abilities for the same points. That conflict is gone. [Command post](../ideas.md#command-post) and the FOB from [Logistics](../ideas.md#logistics) were waiting for a reason to exist on the map.

The goal: a new currency, **Supplies**, earned by killing enemies. The player spends it in the assault on fresh squads and on refilling worn ones. Each side has a **command post** at the objective, and losing it loses the mission. Up to two **FOBs** bring reinforcements closer to the front. The attacker earns and spends Supplies too, which gives endless mode its economy.

## Decided with the user

| Topic | Decision |
|---|---|
| Currency | A new one, **Supplies**. Command points are removed: abilities come from units and structures on the map |
| Prep budget | Unspent prep budget carries over 1:1 as the starting Supplies |
| Income | Kills. Each enemy soldier killed pays a share of its unit's cost (cost ÷ squad size × the mission's `bounty`). A vehicle pays its share when destroyed. Harder units pay more without a table |
| Command post | Placed by the mission, inside a sector the objective keeps. Can't be moved. **Destroyed means the mission is lost** |
| Buying | Click the command post, click a FOB, or open the recruitment menu (top bar or a key). Pick a unit with LMB, then LMB a point on the map, or drag a zone with LMB as in prep |
| Arrival | **Instant**: the squad spawns at the moment it's bought and walks or drives to its destination |
| Where it spawns | At the **active FOB nearest its destination** (by path). With no active FOB, at the command post |
| What's sold | The units the mission sells in prep, at their prep cost. Mission limits apply |
| FOB in prep | Placed in the deployment area like any structure. At most 2 per map |
| FOB in the assault | Engineers build one while fewer than 2 stand. It costs Supplies when the site is laid out, then the engineers' time |
| FOB in a lost sector | It still stands, but it's **inactive**: nothing spawns there while the enemy holds its sector. Retaking the sector brings it back. Only blasts destroy it |
| Extras | **Replacements** (refill an understrength squad), **limits and cooldowns** on buying, and the **FOB as a rally point** |
| Enemy AI | It **targets both**: it scores seen FOBs as targets (raids, shelling), and the command post is the end goal of its push. New radio lines |
| Attacker | **Earns and spends Supplies in this plan.** Its commander buys squads at its entries through a doctrine slot. This is the groundwork for endless mode |
| Missions | **All at once.** Every mission gets a command post in M24, and each milestone keeps them all working. M28 is the balance pass |
| Name | **Supplies** |

## Decided by default (say if wrong)

These were not asked. Each is a sensible default that can be changed before its milestone starts.

| Topic | Default |
|---|---|
| Score | The `budget` term becomes `supplies`: points per Supplies left at the end. It keeps its current weight of 1 until M28 retunes the tiers. Kills already feed Supplies, so the term also rewards killing |
| Who killed it | The bounty goes to the side opposite the dead soldier's side, whatever the cause: shot, blast, mine, crash. Friendly fire pays nothing. The dead soldier's own side earns nothing |
| Routed off the map | A squad that routs off the map pays nothing. Only deaths pay |
| How the command post dies | Like every structure: blasts wear down its `hp` (artillery, bombs, a crash). Infantry takes it by taking its sector, and on `holdTheLine` and `demolish` that already loses the mission |
| The attacker's base | The attacker has no command post or FOB. Its "base" is its entries: a bought squad spawns at the entry nearest its destination. The rules are written per side, so a mission could give it a command post later |
| Spawning under fire | A squad spawns at the FOB even if enemies are near it. The sector rule ("inactive while lost") is the only gate |
| Replacements, which units | Foot squads and the crews of served or emplaced guns. Not vehicles: a lost tank is gone |
| Replacement price | Cost ÷ squad size per missing soldier, rounded up |
| Squads alive | A per-side cap (`maxSquads`, mission data) on how many squads may stand at once. It protects the 3,000-agent tick budget |
| Selling back | No selling back in the assault, as today |

## The model

### Supplies: `crates/sim/src/supplies.rs` (replaces `economy.rs`)
- `Supplies { stock: PerSide<u32>, earned: PerSide<u32>, spent: PerSide<u32> }`. `stock` is written only through `spend`, `refund` (prep only) and `earn`. `earned` and `spent` are facts for the ledger and the debrief.
- The prep budget *is* the defender's stock. Prep spends and refunds it, and when the assault starts nothing has to move. In prep the UI calls it "Budget", in the assault "Supplies". The attacker starts from `mission.supplies.attacker.start`.
- `supplies::earn` runs after `forces::despawn_dead`. It reads the tick's deaths (the same data `Killed` carries: the victim's side and unit) and adds the bounty. It keeps the fractional remainder per side as a fact (`toward: PerSide<Scalar>`), so 0.4 × 85 ÷ 9 doesn't round away.
- **Removed:** `CommandPoints`, `economy::accrue`, `mission.abilities.<side>.points`, `UseAbility`'s spend, `AbilityDef.cost`, the snapshot's command section, the top bar's CP pips, and the ability bar's "N command points".

### Mission data
```json
"commandPost": { "at": { "x": 140, "y": 205 } },
"supplies": {
  "bounty": 0.4,
  "maxSquads": { "defender": 60, "attacker": 120 },
  "attacker": { "start": 0 }
},
"start": { "...": "...", "limits": { "fob": 2, "tank": 2 } }
```
- `commandPost` is required, and `harness mission check` checks that it stands on buildable ground inside a sector the objective keeps. `mission new` writes one into the starter at the first kept sector's rally point. The editor's `MissionForm` places it by click.
- The existing `start.limits` means **at most N standing at once**, in both phases. In prep it counts the squads or structures bought. In the assault it counts what stands. That makes "2 FOBs per map" a plain `"fob": 2`.
- A unit's buy cooldown is unit data (`units.json`: `"recruit": { "cooldown": 20 }`, default 0). The mission can override it per unit with `--set`.

### Bases: `crates/sim/src/bases.rs`
A base is a place a side's reinforcements come from. Bases are derived, not stored (code rule 2):
- **Command post**: a structure `command_post` in `structures.json` (`"base": "command"`, high `hp`, not sold in prep). The mission places it at load, the same way the attacker's artillery gun is placed today (`abilities.attacker.assets`).
- **FOB**: a structure `fob` (`"base": "forward"`, sold in prep, `work` for the assault, `assaultCost` in Supplies).
- `bases::active(side)` returns the side's built, standing command post and FOBs whose sector the side holds. FOBs come first. `bases::source(side, class, to)` returns the active FOB nearest `to` by path for that movement class (one search per buy, which is rare). With no active FOB it returns the command post. For a side without a command post, it returns the entry nearest `to`.
- `objectives::check` loses the mission when the player's command post is gone (a new `LossReason::CommandPost`, shown in the debrief and in the harness's `lost:` line).

### Orders: `orders/recruit.rs`
- `Order::Recruit { unit, to: Place }`, in the assault only. It checks the unit is sold, the limit, the cooldown, `maxSquads`, and Supplies. It spends the Supplies, records the cooldown as a fact (`recruited_at: PerSide<Vec<Tick>>` per unit, so "cooling" is derived), and pushes a `Deploy` with `from: Spawn::At(source)`.
- `Place` gets `Point { at }` (go there and hold), next to `Zone`, `NewZone`, `Building` and `Emplacement`. The player's click and the AI's buy both use it.
- `forces::deploy` learns `Spawn::OnTarget` (prep, as today) and `Spawn::At(point)`. With `At`, the squad spawns in a flood around the point and walks to its target like any order. An emplaced gun bought in the assault is towed: it walks to its emplacement, then sets up.
- `Order::Refill { squad }`: replacements. It spawns the missing soldiers at the source nearest the squad as a new squad of the same unit with a new order, `SquadOrder::Join { squad }`. When they reach it, `forces::merge` moves the agents into the old squad, keeping its `SquadRef`, and removes the empty one. If the target squad dies first, the replacements become a squad of their own that holds where they stand. The rosters rebuild every tick, so the merge needs no derived fix-up.
- `Construct` with a structure that has an `assaultCost` charges it when the site is laid out. `RemoveStructure` on that site before any work is done refunds it. The standing limit counts sites too, so engineers can't lay out a third FOB.

### Rally and morale
- `territory::rally_pick` adds the side's active bases as candidates. A routed or falling-back squad goes to the nearest of its sector rally points and its active FOBs and command post.
- `morale/support.rs`: a squad within `combat.json`'s `base.rallyRadius` of an active base rallies faster (`base.rallyBonus`). It's derived each tick from position, not stored.

### The enemy commander
- `CommanderView` gets the enemy's bases it has seen (a FOB is seen like any structure; the command post's position is known from the start, the way the mission's `home` is today).
- Scoring (`ai/scoring.rs`): a sector holding a seen FOB scores a new `fob` term. The command post's sector gets the `goal` term the target slot already uses for `home`. `bombard` prefers a seen FOB over ground.
- **Buying** (new `ai/call_in/recruit.rs`): a new doctrine slot `recruit` in `doctrines.json`. It says what to buy (unit weights), when (`onSetback`, `topUp` a push below N squads, `hold` a reserve until the stock reaches N), and where (the current push's staging point). The commander issues `Recruit` like any command, from its own Supplies.
- New report kinds and radio lines: "FOB North under fire", "FOB North lost", "Command post hit", and on the attacker's side "Enemy reinforcements at Main road" when the defender sees a bought squad arrive.

### Tick order (`pipeline.rs`)
1. `orders::apply`: `Recruit`, `Refill` and `Construct` spend Supplies and push `Deploy` events.
2. `forces::deploy` (as today): it also handles `Spawn::At` and `Join` squads.
3. …the tick as today…
4. `forces::despawn_dead` (as today).
5. **`supplies::earn`** (new, right after): the bounties of the tick's deaths.
6. **`forces::merge`** (new, after `movement::move_agents`): replacements that reached their squad join it.
7. `objectives::check`: the command post's loss.

`economy::accrue` goes. Supplies, the cooldown facts and the `toward` remainders go into the state hash (`output/hash/`). The snapshot gets the viewer's own Supplies (stock, earned, spent), each unit's cooldown and limit, and the bases with an `active` flag derived at pack time.

## Milestones

### M24: Supplies and the command post
- `supplies.rs` replaces `economy.rs`. Command points are removed (sim, snapshot, harness, client, tutorial text, `content/README.md`).
- The prep budget carries over. Kills earn bounties. The score's `budget` term becomes `supplies`.
- The `command_post` structure. `mission.commandPost`, checked and written by `harness mission`. `LossReason::CommandPost`. **Every mission and every debug mission gets a command post** (inside a kept sector, behind the line).
- `Order::Recruit` with `Place::Point`/`Zone`/`NewZone`/`Building`/`Emplacement`, spawning at the command post. Cooldowns, limits, `maxSquads`.
- Client: the top bar shows "Supplies 340" (with "+12" ticking up on kills) in place of the CP pips. A **Recruit** panel with the prep cards, each showing cost, cooldown and limit. It opens from the top bar, the `R` key, or a click on the command post. Picking a card arms the `DeployTool` in assault mode: click a point or drag a zone, as in prep. A spawn flash at the base, and a dashed line from the base to the destination while the squad is on its way.
- Harness: `battle` lines end with `S D 340 +820 −760 · A …` (stock, earned, spent). `--ledger` gets per-unit rows for bought squads and bounty earned. A defense file (`*.example.json`) may hold assault commands with a time (`{ "at": 120, "command": … }`).
- The editor: `MissionForm` places the command post.
- Tests: `supplies/tests.rs` (bounty share, the remainder, friendly fire pays nothing, the carry-over), `orders/tests/recruit.rs` (phase, limits, cooldown, cap, funds, spawn point), and `objectives` (the command post's loss).

### M25: FOBs
- The `fob` structure: sold in prep (limit 2), `assaultCost`, `work`. `bases::active`, `bases::source` by path. "Inactive while its sector is lost" is derived.
- Engineers build FOBs in the assault (`Construct` charges `assaultCost`, and the standing limit counts sites).
- Rally: bases join `rally_pick`, and the rally bonus applies near an active base.
- Client: the FOB look, a crossed-out mark and a grey tint while inactive. A click on a FOB opens the Recruit panel. The armed tool previews which base the squad would come from (a line from it to the pointer). Radio lines for a FOB under fire and a FOB lost.
- Tests: `bases/tests.rs` (nearest by path, not straight-line, across a river; inactive in a lost sector and active again when it's retaken; fallback to the command post), `construction` (the FOB charge and the third FOB refused), and the rally pick.

### M26: Replacements
- `Order::Refill`, `SquadOrder::Join`, `forces::merge`, and the price per missing soldier.
- Client: the `SquadPanel` gets **Refill (+3, 30)**, disabled with a reason ("Vehicles can't be refilled", "Not enough Supplies"). A multi-selection refills all that can be. The joining group is drawn with its squad's colour and a thin line to it.
- Tests: the merge keeps the `SquadRef`, its zone and its order; a dead target leaves a squad of its own; emplaced crews refill; vehicles are refused.

### M27: The commander, bases and Supplies
- `CommanderView` sees bases. The `fob` and `goal` scoring terms. `bombard` prefers a seen FOB.
- The attacker earns Supplies, and the `recruit` doctrine slot buys at entries. Existing doctrines get a `recruit` slot, and *Steamroller* and *Recon in force* keep a none-or-small one so they play as before.
- `content/debug/river-town-endless.json` runs on generated waves plus the commander's buys. That is endless mode's economy, minus the menu around it.
- The new reports and radio lines, on both sides. `--ai` prints the commander's buys.
- Tests: `ai/call_in/tests` (when it buys, what, and where), scoring with a seen FOB, and the endless debug mission over 20+ waves staying within the tick budget (`mod slow`).

### M28: Missions and balance
- Per mission: `bounty`, `maxSquads`, limits and cooldowns, the attacker's starting Supplies and `recruit` slots, and the command post's spot checked by play. Tune with `harness battle` and `sweep` (`--vary mission.supplies.bounty=0.2,0.3,0.4`), then set the tiers.
- Example defenses gain a few timed `Recruit`s, so `--defense` keeps measuring a played defense.
- The tutorial: the budget card says what's left carries over. A new lesson in the watch phase recruits one squad from the command post.
- Docs: `content/README.md`, `implemented-ideas.md` (Reinforcements, Command post, FOB), and the ideas' statuses.

## Looks

| Thing | Look |
|---|---|
| Command post | A 4×4 compound: a sandbagged bunker with a radio mast, an antenna dish and a flag in the side's colour. Zoomed out, APP-6's headquarters symbol (a flagstaff) |
| FOB | A 3×3 cluster: two tents, crates under a camouflage net and a short mast. Zoomed out, APP-6's supply point symbol. Inactive: greyed, with a crossed mark |
| Spawn | A short ring pulse at the base when a squad appears there |
| On the way | A dashed line from the base to the destination while a bought squad walks there. A thin line from a joining group to its squad |
| Supplies | A crate icon and a number in the Recruit panel's head. "+N" rises briefly on each bounty, batched per second so a barrage doesn't flicker |
| Recruit panel | Prep's Build panel with only the units, on the left: each with its cost, its cooldown, "1/2" for limited units, and greyed out with a reason when it can't be bought. Folds to its head, as the assault starts |

Sounds: a radio blip on spawn, and a "supplies" tick batched with the "+N". In `content/sounds.json` and `tools/sounds/generate.py`.

## Files

- **Sim:** new `supplies.rs` (replaces `economy.rs`), `bases.rs`, `orders/recruit.rs`, `forces/merge.rs`, `ai/call_in/recruit.rs`. Changed: `pipeline.rs`, `world.rs`, `forces/deploy.rs`, `forces/squads.rs` (`Join`), `orders/command.rs` (`Recruit`, `Refill`, `Place::Point`), `orders/construct.rs`, `orders/abilities.rs` (no spend), `objectives.rs` (`LossReason::CommandPost`, the score term), `territory/places.rs`, `morale/support.rs`, `content/structures.rs` (`base`, `assaultCost`), `content/defs` (`recruit`), `setup/` (`commandPost`, `supplies`), `ai/view`, `ai/scoring.rs`, `content/doctrines.rs`, `record.rs`, `output/hash/`, `output/snapshot/pack/`.
- **Content:** `structures.json` (`command_post`, `fob`), `units.json` (`recruit.cooldown`), `abilities.json` (no `cost`), `doctrines.json` (`recruit` slots), `combat.json` (`base.rallyRadius`, `base.rallyBonus`), every mission in `content/missions/` and `content/debug/`, `tutorial.json`, `README.md`, `mission.schema.json`.
- **Client:** `bridge/` (types from tsify), `state/store.ts` (Supplies, bases, cooldowns), `ui/hud/TopBar.tsx`, a new `ui/hud/RecruitPanel.tsx`, `ui/hud/SquadPanel.tsx`, `ui/hud/AbilityBar.tsx`, `tools/DeployTool.ts` (assault mode), `tools/SelectTool.ts` (a click on a base), `render/` (base looks, the spawn pulse, the lines), `audio/`, `app/debriefText.ts`, `ui/debrief/`, and the tutorial's script and fixture. The editor's `MissionForm` and its overlay.
- **Harness:** the Supplies part of each line, the ledger rows, timed commands in defense files, and `mission check`/`new` for `commandPost`.

Reused: `forces::deploy` and `spawn`'s flood, the prep `DeployTool` and its cards, M15's mission-placed structures, `construction::work`, `territory::rally_pick`, `start.limits`, and `ai/call_in` as the pattern for buying.

## Verification

- Every step: `npm run test:fast` and `npm run lint`. Each new system gets unit tests with a `TestWorld`, as listed per milestone. Battles of seconds or more go in `mod slow`.
- Harness: `battle --ledger` shows Supplies earned and spent per side and per unit. `sweep --vary mission.supplies.bounty=…` finds a bounty where buying matters but doesn't snowball.
- `harness profile` on the endless debug mission with both sides buying keeps the tick within 12 ms at `maxSquads`.
- For the user to run: `test:determinism` (new orders, new systems in the tick, the hash), `test:river` and `check:missions` (every mission gets a command post and Supplies), `test:slow` (combat flow changes with reinforcements), and `test:e2e` (the top bar, the Recruit panel, the assault `DeployTool`, the tutorial).
- In the game: play River town, recruit from the command post and from a FOB, lose a FOB's sector and see it go inactive, refill a squad, and lose the command post to a barrage. Take screenshots of each.
- `npm run check` passes.

## Open, for later

- [Logistics](../ideas.md#logistics) can grow out of this: a FOB as a supply node, and trucks carrying the reinforcements instead of instant spawns.
- Endless mode's menu, its score and its run-to-run progression. M27 gives it only the economy.
- An attacker command post (a mission where the player attacks).
- Bounty for routing a squad off the map, or for taking a sector.
