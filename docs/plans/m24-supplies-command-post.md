# M24: Supplies and the command post

## Context

The first of the five milestones in [reinforcements-and-bases.md](reinforcements-and-bases.md), which fixes the decisions and the model they share. M24 adds the currency and the place it's spent: kills pay **Supplies**, the player buys fresh squads with them during the assault, and the squads come from the **command post**. Losing the command post loses the mission. FOBs (M25), replacements (M26), the enemy commander's side (M27) and the balance (M28) come later.

M24 in the [implementation plan](../implementation-plan.md#m24-supplies-and-the-command-post). Done when a squad can be bought in the assault in every mission, the command post's loss ends the mission, no trace of command points is left, and `npm run check` passes.

## Decisions

The overview's decisions hold. These are the ones it left open.

### 1. Supplies (`supplies.rs`, replaces `economy.rs`)
- One stock per side. Prep draws on it with `pay` and `refund` ("Not enough budget: …"), the assault with `spend` ("Not enough Supplies: …"). `earned` and `spent` count only the assault, so a battle's line reads `S D 340 +820 −760`.
- `supplies::earn` reads the tick's `Killed` events after `forces::despawn_dead`, as `record::note` does: that also catches soldiers lost in a helicopter.
- **Friendly fire:** a soldier killed by his own side's ability or shell pays nobody. Every other death pays the other side: shots, mines, blown bridges and crashes (somebody shot that aircraft down).
- The fraction of a bounty that isn't a whole point yet is kept per side.

### 2. The command post
- `commandPost.at` is its **middle, in meters**, like `home`. The editor sets it with a click.
- Required for a mission with an objective (losing it only means something there); any other may have one. Inside a sector the objective keeps, or without an objective, one the player holds. On ground it may stand on, checked by the setup (so by `mission check` too).
- A `command_post` (`"base": "command"` in `structures.json`) can't be for sale, sold back or limited. It isn't part of the player's defense: not in "placed", not in a reported defense.
- `LossReason::CommandPost` is checked first: when the post and a kept sector fall in the same tick, the post is the reason.

### 3. Buying (`orders/recruit.rs`, `bases.rs`)
- `Order::Recruit { unit, to: Place }`. Checked in this order: phase, for sale, place, base, limit, cooldown, squads standing, Supplies.
- The squad spawns on free cells next to the command post, on the side toward its destination, and walks there. It faces the way it's going.
- `bases::source` is the one place that says where a side's squads come from. A side without a command post uses the map's entry nearest the destination (the attacker, for M27).
- `Place::Point` works for every order that takes a place.
- `start.limits` takes units too: at most that many standing, in prep and in the assault.
- `maxSquads` limits only buying in the assault. A prep defense over it stands, but nothing can be added.

### 4. A gun bought in the assault is towed
- Its order is `Emplaced` from the start. Until it's on its point it's `Advancing`, can be shot at, and doesn't fire. There it turns to the way it faces and is planted for good.
- Derived, not stored: "planted" is an emplaced unit that isn't `Advancing`. Guns placed in prep stand on their point from the first tick, so nothing changes for them.
- The emplaced units' `speed` was never read before. It's now how fast they're towed: 1.2 m/s.
- No second gun within a body's width of another's point: it could never reach it.

### 5. The snapshot (v17)
- The header's `budget` is now `supplies` (the viewer's stock, in both phases), and the command points' word is replaced by `suppliesEarned`, `suppliesSpent` and a `recruitCount`.
- A `recruit` section: per unit for sale, the ticks until it can be bought again and how many squads of it stand.
- The client finds the command post among the structures by its catalog `base`. The bases' `active` flag comes with M25, the first base that can be inactive.

### 6. Client
- **Supplies:** "Supplies 340" in the Recruit panel's head, over the prices, with "+N" batched per second. It stays in view when the panel is folded.
- **Recruit panel:** prep's Build panel, in its place on the left, with the same rows (`PaletteRow`) and the same card beside it. No structures: none can be bought in the assault (engineers build them from the squad panel). A row adds its cooldown, and the reason as its title when it can't be bought. It starts folded to its head; a click on that or `R` unfolds it, and so does a click on the command post. Esc only puts the picked unit away.
- **Mission panel:** under the minimap, the mission's name and objective (with the bridges being wired), the sectors and the enemy's momentum in one panel. They were three, and the objective's stood where Recruit is now.
- `DeployTool` gets a phase: in the assault the same gestures give `recruit`, a click on open ground is a point, and the deployment area doesn't matter. It stays armed after a buy, as in prep.
- **Map:** the command post's look and its headquarters symbol, a ring pulse where a squad spawns, and a dashed line to its destination while it's on its way.

### 7. Harness
- `S D <stock> +<earned> −<spent> · A …` instead of `CP …`, and the strikes on their own. `--ledger` gets `bought` and `bounty` (the Supplies its kills earned) per unit.
- A defense file may have `"assault": [{ "at": 120, "command": { … } }]`: seconds after the assault starts, in the format of a command log. The sim ignores it; the harness plays it.

### 8. Content
- Every mission gets a command post in a kept sector behind the line, `bounty` 0.4 and `maxSquads`. First guesses; M28 tunes them.
- `score.per.budget` becomes `score.per.supplies` with the same weight. Kills now feed it, so scores rise until M28 sets new tiers.
- First recruit cooldowns per unit in `units.json`.

## Tests
- `supplies/tests.rs`: the bounty's share, the remainder, friendly fire, the carry-over.
- `orders/tests/recruit.rs`: phase, sale, limits, cooldown, cap, funds, where it spawns, the attacker's entry, the towed gun.
- `objectives/tests.rs`: the command post's loss. `setup/tests`: each check of `commandPost` and `supplies`.
- Snapshot and hash; the client's Supplies, Recruit panel, assault `DeployTool` and base click.

## As built (2026-12-12)

**What differs from the overview:**
- **A command post is required with an objective,** not for every mission. Without one, its loss has no meaning. Every shipped and debug mission has one all the same.
- **No recruiting in the tutorial yet.** The button, the key and the panel stay away there until M28 writes the lesson.
- **The command post has 3,000 hit points,** about two and a half air strikes or fifteen barrages. A first guess: no battle here has had it destroyed.
- **The attacker earns Supplies but doesn't spend them** (M27). `recruit` already works for it: its squads come in at the entry nearest their target.
- **The sounds came along:** a blip on the radio when a squad reports in, a soft tick when kills pay.

**Checked: the battles play as before.** With nobody recruiting, the command post changes no outcome (example defenses, before and after):

| Mission | Seeds | Won before | Won after | Supplies earned a battle (D / A) |
|---|---|---|---|---|
| Hold the line | 1–20 | 14 | 14 | 1,089 / 408 |
| Hold Linthal | 1–8 | 5 | 5 | 2,956 / 2,576 |
| Skies over Linthal | 1–8 | 7 | 7 | |
| Hold Hochdorf | 1–6 | 6 | 6 | |
| Skies over Hochdorf | 1–6 | 6 | 6 | |

**Recruiting matters, and doesn't snowball.** *Hold the line* with the example and a purchase about every 25 s: 16 of 20 won instead of 14, 1,520 Supplies earned and 1,430 spent a battle.

**Medals are too easy until M28.** Bounties count as Supplies left, so where `score.per.supplies` is 1, nearly every win of the example is now Diamond (*Hold the line*: 10 of 14, before none). The two *Skies over …* missions weigh it 0 and keep their tiers.

**Seen in the game:** *Hold the line* (the carry-over, the panel from a click on the command post, a squad sent to a point and one to a zone, cooldowns, the ring and the dashed way, the command post up close, "+N"), *Skies over Linthal* with its 14 units for sale at 1600 × 900, and the editor's mission mode.

`test:fast`, lint, `test:determinism` (its *Hold the line* run now recruits a squad and a towed gun) and `mission check --all` pass, and so do the River town tests for the missions, prep, abilities and the tutorial.

**For the user to run:** `test:river` in full, `test:slow`, `test:e2e`.
