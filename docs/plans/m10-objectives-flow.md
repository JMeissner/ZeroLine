# M10: Objectives, score and mission flow — detailed plan

## Context

M9 is built: both sides spend command points on abilities, the enemy's barrage telegraphs a push after its `Massing` report, and on the two-axis map a defense that reads the reports and shells the gathering holds both sectors in 20 of 20 seeds ([plans/m9-abilities.md](m9-abilities.md)). But no battle ever **ends**. The simulation has no idea of winning or losing: `harness battle` decides outcomes with its own rule (a side with no squad standing), River town's battles are mostly draws (M6–M9), and in the client the assault just runs on. The slice's loop, *prep → watch → intervene → lose → retry*, stops before its last two steps. Engineers can be bought but do nothing special, the bridges only fall to the debug tool, and the player can't send a squad to a point (M8 and M9 left the `advance`/`assault` tool here).

**M10 is done when** both objectives, *Hold the line* and *Delay/demolish*, can be played start to finish, restarting takes under 3 seconds, and the debrief explains the loss. `npm run check` passes.

M10 builds:

- **objectives:** the mission names one, `holdTheLine` or `demolish`. Each has win and loss rules over facts the sim already has (territory, squads, the clock, the bridges). `objectives::judge` checks them at the end of every tick of the assault
- **`Phase::Resolved`:** the first rule that holds ends the battle. The world stops there, so the field the debrief shows is the field at the moment it was decided
- **engineers wire bridges:** a new `wire` order sends engineers to a bridge. The bridge is wired once they have worked there long enough, unpinned. A new `blow` order then destroys it at the moment the player chooses. Blowing reuses M5's `map::demolish`
- **a record of the battle** (`record`): counts and dated moments (sectors taken, squads broken and destroyed, reports, strikes, bridges), kept from the tick's events
- **score and tiers:** a score from the final field (sectors held and retaken, soldiers kept, budget left, time left), with Bronze → Diamond thresholds in the mission
- **the debrief:** the outcome and its reason, the tier and how the score was made, and how it went: where the line broke first, what the reports said before it broke, what broke there. The fog lifts, and the record's moments are drawn on the frozen field
- **the squad tool:** with a squad selected, click the ground to `advance`, Shift-click to `assault`; with engineers selected, click a bridge to `wire` it
- **the screen flow:** missions → briefing → battle (prep and assault, as the snapshot says) → debrief. **Retry** is one click and goes back to prep with the last defense placed
- **a defense in the setup:** the squads, zones and structures to place at the start. Retry uses it, and so will M11's example defense
- two River town missions (`river-town.json` becomes *Hold the line*; `river-town-bridges.json` is *Delay/demolish*), snapshot v9, catalog and harness support

**Not in M10:**
- **The other objective types** (design-research §C.1: key points, defense in depth, keep the road open, protect the enabler, counter-attack, evacuation), **bonus and dynamic objectives** (§C.2) and **challenge constraints** (§C.3: no abilities, no demolitions). The two objectives are enum variants, and a third one is another variant plus its rules.
- **The Tiled `objectives` layer** (architecture §4.9 planned it for M10). Objectives name sectors and bridges, which the map already has. A marker layer comes with an objective that needs a place the map doesn't have.
- **Demolishing buildings, enemy engineers (clearing mines, pontoon bridges), defusing a charge, a fuse delay.** A charge is permanent once laid, and only bridges can be wired.
- **A replay or timeline scrubber in the debrief.** It summarizes the record over the frozen field.
- **Campaign, unlocks, saved best tiers, difficulty settings, mission modifiers** (not in the slice; saved tiers are a candidate for M12 if playtesters ask for them).
- **Pause** (the slice has 0.5x–4x and no pause).
- **Balance.** M10 checks that both missions can be won and lost with the reference defenses; M11 tunes them (Step 10).

## Status: built (2026-11-30)

Both objectives play start to finish in the client: mission list → briefing → prep → assault → debrief, Retry back in prep with the last defense in under 3 s (asserted in the e2e test; the worker frees the battle and builds a new one from the content, map and seed it holds). The debrief says why the battle was lost and where it started, and draws what broke where on the frozen field with the fog lifted. `npm run check` passes: `cargo test`, `npm test`, `npm run test:determinism` (five runs, including *Delay/demolish* to its resolution) and the e2e tests on web and Electron (15).

**Step 10, harness `battle`, seeds 1–20, to each mission's end (final content):**

| Mission | Defense | Result |
|---|---|---|
| Hold the line | spread (`river-town.defense.json`) | won 12 (Silver 5, Bronze 7) · lost 8 (West road 5, force gone 2, Church hill 1) |
| Hold the line | reads + barrage (`defense-reserve` + `respond-shells`) | won 15 (Gold 2, Silver 8, Bronze 5) · lost 5 (West road 4, force gone 1): more wins, higher tiers |
| Delay/demolish | never blow (`river-town-bridges.defense.json`) | lost 20 (Church hill 7, West road 5, force gone 4, bridges standing 4) |
| Delay/demolish | blow as soon as wired (`+ river-town-bridges.respond.json`, `"blow": "wired"`) | won 6 (Gold 5, Silver 1) · lost 14 (bridges standing 10: Town or North bridge's engineers pinned from the east bank, never wired) |

Diamond doesn't occur; Bronze, Silver and Gold do. The *recall the bridgehead, then blow* row has no reference defense on River town (see the differences: there's no bridgehead); scenario test 4 checks the trade on a test map instead.

**Bench (native):** `tick/contact/2845` 1.94 ms (budget 5 ms); `demolition/wiring/408` (a *Delay/demolish* tick with all three bridges being wired, the record and the judge on top) 0.28 ms.

**Differences from the plan:**
- **`kept` counts from home, not from supply.** M7's supply makes every starting sector supplied by itself, so soldiers in a defender starting sector cut off by a blown bridge would count as kept. `kept` is own soldiers alive in a held sector the player can walk to from its home sector through held sectors over crossable borders (`Territory::connected`).
- **No bridgehead in *Delay/demolish*.** The Main road entry lies inside East suburb, so a defender-held East suburb is taken by the first wave 20 s into the assault. Both missions use M9's territory; the briefing says the enemy comes over all three bridges.
- **`keep` is the rear in both missions** (West road, Church hill). With the three crossings as `keep`, Steamroller took one in 2:40–7:30 in every seed (M9's defenses lose two or three sectors), before any bridge could matter.
- **`wire.work` is 360 engineer-seconds, not 240** (a full squad: one minute). At 240 the engineers next to the bridges finished at 0:40, before the first push arrived, and every win was Diamond. At 360 the static log wins when the first push doesn't land on the bridge still being wired.
- **Tiers:** *Hold the line* 1,600 / 2,100 / 2,800 / 3,400; *Delay/demolish* 5,000 / 5,600 / 6,000 / 6,400 (its wins end early, so `secondsLeft` dominates; M11 tunes the weights).
- **A wiring squad goes to the bridge's end nearer its side's home,** not nearer the squad: the destination stays put while the squad moves (flow fields are keyed by goal), and for the defender it's the friendly bank.
- **A `blow` takes effect in the same tick** (`map::demolish` runs after `orders`), as `debugDemolish` always did; the `bridgesDown` win comes in that tick.
- **The blast kills engineers at the bridge's end.** A demolition is a circle over the bridge's rectangle plus the margin, so on a long bridge it reaches the cell past each end. Blowing a bridge with the engineers still beside it costs them; the e2e `river-wire` mission gives the player a rifle squad too, so it isn't lost (`force gone`) in the tick it's won. M11 decides whether to pull engineers back, or shape the blast to the bridge.
- **Client:** one `ui/Screens.tsx` holds `MissionList`, `Briefing`, `Debrief` and `ObjectivePanel`. The objective panel is top center (the debug panel is top left). The store has no `defense` (the flow keeps the last one; nothing shows it) and no separate `charges` (they're in `objective`). The tool host puts the deploy and build tools away when the assault starts (a deploy click in the assault was a refused order). `?mission=` opens any mission; the list shows the two River town missions.
- **Tests:** scenario 4 (the demolition decision) runs without an enemy wave, over 3 seeds; scenario 6 (the breach on the two-axis map) isn't built: the breach has unit tests (first loss, the `Massing` before it, only the player's squads in it) and scenario 2 checks it names the lost sector and its tick through the pipeline. The determinism run blows at fixed ticks (`river-town-bridges.blows.json`; a blow before the bridge is wired is rejected, as expected).
- **Not done:** the manual play-through of both missions at 1x and 2x (Order of work, 5) and its questions are open.

---

## Decisions

1. **The mission names one objective.** It's an optional block, so the debug missions have none and never end on their own:
   ```json
   "objective": { "kind": "holdTheLine", "keep": ["West road", "Church hill"], "seconds": 600 }
   "objective": { "kind": "demolish", "bridges": ["North bridge", "Town bridge", "Mill bridge"],
                  "keep": ["North crossing", "Old town", "Mill quarter"], "seconds": 600 }
   ```
   - `keep` names the sectors that must not fall. They are a subset of the player's starting sectors. Losing another sector costs score, not the game. That's design-research §A's "winning is easy; mastering is hard": the slice's defenses lose 2–3 sectors on River town (M9's table), and a loss at the first sector would make every battle a loss.
   - `seconds` counts from the start of the assault. For *Hold the line* it's how long to hold. For *Delay/demolish* it's the deadline for the bridges.
   - `bridges` names the targets: destructibles of kind bridge.
   - An objective is written from the defender's side. A mission with an objective must have `player: defender`.
   - The mission also gains `briefing: { name, text }` (short, hand-written) and `score` (Decision 8).

2. **Win and loss rules.** At the end of each tick of the assault, `objectives::judge` checks the rules. **Losses are checked first**, so a tick where the last bridge falls and a kept sector is taken is a loss.

   | Objective | Lost when | Won when |
   |---|---|---|
   | both | the attacker holds a `keep` sector (`sectorLost { sector }`) | every wave has arrived and the attacker has no squad standing (`attackSpent`) |
   | both | the player has no squad standing (`forceGone`) | |
   | `holdTheLine` | | `seconds` of the assault have passed (`held`) |
   | `demolish` | `seconds` have passed and a target still stands (`bridgesStanding`) | every target is destroyed (`bridgesDown`) |

   - **Standing** is the harness's rule: not routed. A defense whose every squad has broken at once has collapsed, and a world that stops can't wait to see whether one rallies.
   - **"Holds"** is M7's `Control::holder` after capture, not presence. A sector being contested isn't lost yet.
   - A target destroyed by anything counts, the debug tool included. Abilities don't damage bridges (M9), so in play that means a `blow`.
   - `bridgesDown` ends the mission the moment the last target falls. That's the climax design-research §C.1 asks for, and it makes the choice of *when* the whole decision: blow early and leave the bridgehead behind, or wait for it and risk the crossing (Decision 8 prices both).

3. **`Phase::Resolved` stops the world.**
   ```rust
   pub enum Phase { Prep, Assault { since: Tick }, Resolved { since: Tick, at: Tick, outcome: Outcome } }
   pub enum Outcome { Won(WinReason), Lost(LossReason) }
   pub enum WinReason { Held, AttackSpent, BridgesDown }
   pub enum LossReason { SectorLost { sector: SectorId }, ForceGone, BridgesStanding }
   ```
   - `since` is the assault's start, kept so that "held 7:40" is derivable.
   - **Once resolved, `pipeline::step` runs only `orders::apply` and `output::collect`**: no other system runs and the clock doesn't advance. That's the only phase check in the pipeline, and it replaces one in every system (waves, the commander, command points, wiring, strikes in flight). Because the world is frozen, the score and the debrief stay derivable from it (code rule 2), and the field behind the debrief is the field at the moment the battle was decided.
   - `orders` rejects everything once resolved, debug orders included: `The battle is over`. A command sent after the end is rejected, not dropped (architecture §5: rejections never fail silently).
   - A mission without an objective never resolves.

4. **Engineers wire bridges.** A new order for an own squad of a unit that `wires` (a unit capability in `units.json`, true for engineers only):
   ```rust
   Order::Wire { squad: SquadRef, bridge: DestructibleId }      // SquadOrder::Wire { bridge }
   ```
   - **Where they go:** the bridge's nearer end, meaning the land just past the end of its long side that's closer to the squad (`behavior::destination`). There they hold, in a formation around that point, like a squad sent to a point.
   - **What counts as work:** each tick of the assault, each soldier works if the squad's order is `Wire` on this bridge, the soldier stands within `reach` of the bridge's rectangle, isn't pinned (`suppression ≥ pinned`), and the squad isn't falling back or routed. Each working soldier adds one tick of work.
   - **Wired** is derived: `work ≥ wire.work` (engineer-seconds, in `combat.json` next to `demolition`). First guess: 240, so a full squad of six takes 40 s. Casualties slow the work and suppression stops it, so an enemy that reaches the bridge, or shells it, stops the wiring. That's readable at a glance.
   - Work counts only in the assault. The order is accepted in prep (send the engineers ahead), but prep has no clock, and wiring in prep would make the climax free.
   - Work never decays. A half-wired bridge stays half-wired, and the next engineer squad picks up where the last stopped.
   - Any bridge, in any mission. Blowing a bridge is the defender's main tool (design-research §B, D.3: "which crossings do you defend, and which do you blow?"), and in *Hold the line* it's a choice, not the objective.
   - Checks (in this order): phase (`The battle is over`), own squad, `Engineers can wire bridges, Rifle squad can't`, a bridge (`Only bridges can be wired`), standing (`North bridge is already down`). The squad's order is replaced like any `send`.
   - A new event `wired { bridge, side }` goes to the wiring side (the radio line says `Town bridge wired`).

5. **The player blows a wired bridge when they choose.**
   ```rust
   Order::Blow { bridge: DestructibleId }
   ```
   - Checks: the assault (`The assault hasn't started` / `The battle is over`), a bridge, standing, wired by the sender's side (`Town bridge isn't wired yet: 45%`).
   - Accepted, it pushes M5's `Demolish { target }`. `map::demolish` destroys the bridge, the structures on it fall with it, its blast hits everyone on and near it, `MapChanged` rebuilds the flow fields, and M7's borders stop being crossable. Nothing new downstream: the commander's push is `cut` (M8) and regathers.
   - It's detonated remotely: the engineers needn't be alive. There's no fuse; the blast is the event.
   - `debugDemolish` stays for the debug tool and the tests.

6. **One writer for each new piece of state.**

   | State | Owner (only writer) | Others change it via |
   |---|---|---|
   | Charges (work per side and bridge) | `demolition::wire` | — (reads squads, rosters, stances, the map) |
   | The record | `record::note` | — (reads the tick's presentation events) |
   | The phase | `mission` (`start_assault`, `resolve`) | `StartAssault` from `orders`; `Verdict { outcome }` from `objectives::judge` |
   | A squad's `Wire` order | `orders` | — |

   `Charges` is `PerSide<Vec<Duration>>`, indexed by destructible (0 for buildings). It's per side, so that a mission where the player attacks still checks the right side.

7. **The record keeps what the debrief and the score need, and nothing else.** `record::note(&mut record, &events.out, clock)` runs after every system that reports, before `output::collect`, and reads the tick's events:
   - **Counts:** soldiers per side at the assault's start and arrived with each wave (`waveArrived`), sectors lost and retaken (`sectorTaken` of a defender starting sector by the attacker / back by the defender), command points spent and strikes per side (`strikeCalled`), bridges blown (`demolished`).
   - **Moments:** `(tick, Moment)` with `Moment::{ SectorTaken { sector, by }, SquadBroke { side, unit, at }, SquadDestroyed { side, unit, at }, Massing { sector, at }, Attacking { sector }, Strike { side, ability, at }, Wired { bridge }, Blown { bridge }, Wave { wave } }`. River town makes a few hundred at most.
   - `squadDestroyed` gains `at` (where its last soldier fell) and `squadBroke` and `squadDestroyed` gain `unit`, so that the record doesn't need the squads store after they're gone.
   - The record is hashed (counts, moment count, last moment): the score depends on it.

8. **Score: only a win has one.** It's computed from the frozen world and the record, by `score::card`:

   | Term | Counts | First guess per unit |
   |---|---|---|
   | `held` | the player's starting sectors it holds at the end | 400 |
   | `retaken` | sectors retaken during the battle | 200 |
   | `kept` | own soldiers alive, standing in a sector the player holds and that's supplied (M7) | 10 |
   | `budget` | prep budget left unspent | 1 |
   | `secondsLeft` | `seconds` minus the time the win took (0 for `held`) | 5 |

   - **`kept` is what prices the bridgehead.** Soldiers left across a blown bridge stand in a sector that's unsupplied, or held by the enemy, so they don't count. Bringing 30 soldiers back is worth 300, or 60 seconds. That trade is the demolition decision, in numbers.
   - The mission sets the weights and the tier thresholds: `"score": { "per": { … }, "tiers": { "silver": 1800, "gold": 2400, "platinum": 3000, "diamond": 3400 } }`. Bronze is any win. Difficulty belongs to the mission (M9 Decision 1). The first guesses mean roughly: Silver has lost two sectors and kept most of its soldiers; Diamond held all five and kept nine in ten. M11 tunes them.
   - **A loss has no score and no tier.** The debrief shows how long the line held and why it fell. Losing is part of the story; a loss with 2,000 points would blur that.
   - The card lists each term with its count and points, so the debrief shows how the score was made.

9. **The debrief explains the loss.** The sim supplies the facts and the client writes the words.
   - **`missionResolved { result }`** goes to everyone, once, from `mission::resolve`: the outcome, the time held, the score card (on a win), the record's counts and moments, and **the breach**.
   - **The breach** is the story of the first sector the player lost (`None` if none fell): the sector, when it was taken, when the commander's `Massing` report first named it (if it did), the own squads that broke or were destroyed in it, and the enemy strikes that landed in it, all from the record. `breach(record, map)` is a small pure function with its own tests.
   - **The fog lifts.** On `missionResolved` the client switches its view to `All` (a view choice, not game state). The debrief then shows where the enemy really was, including the push the player never saw.
   - **What broke and where, on the field.** A `DebriefLayer` draws the record's moments on the frozen field: own squads broken (a ring) and destroyed (a cross) at their spot, with the time; sectors lost, numbered in order; each push as an arrow from its staging point to its target, with the report's time; enemy strikes as faint circles.
   - **The panel:** `Lost: Church hill fell at 7:40` / `Won: held until 10:00 · Gold`; then *How it went*: `It started at Old town. The enemy massed there from 2:10 and took it at 3:05. Three of your squads broke there; enemy artillery hit it twice.` (`app/debriefText.ts`); on a win, the score card. Then **Retry** and **Missions**.

10. **The squad tool is the select tool, extended.** With an own squad selected:
    - a click on open ground (not a zone, a building or a bridge) sends `advance` to that point;
    - a Shift-click sends `assault` (WASD pan the camera, so no letter key);
    - engineers: a click on a standing bridge sends `wire`;
    - a click on a zone or building, or a drag, still sends `send` (M6).

    `Tool.onPointerDown` and `onPointerUp` gain `{ shift }`. The preview is an arrow from the squad's centroid to the pointer: the side color for advance, a chevroned red one for assault, and the bridge outlined for wire (`Shape { kind: 'order', from, to, order }`). In prep the hint is `blocked` outside the deployment area, as for zones. The debug `MoveSquadTool` goes: the select tool does the same thing through a real order. The debug demolish tool stays.

11. **The screen flow is one union in `app/`:**
    ```ts
    type Screen =
      | { kind: 'loading' }
      | { kind: 'missions' }
      | { kind: 'briefing'; mission: MissionId }
      | { kind: 'battle'; mission: MissionId }        // prep or assault: the snapshot says which
      | { kind: 'debrief'; mission: MissionId; result: MissionResult }
      | { kind: 'failed'; message: string };
    ```
    - **Missions:** the two River town missions, as cards (name, objective in one line).
    - **Briefing:** the mission's name and text, the objective in one line, the enemy (`Steamroller`, its waves), the budget and the abilities. The battlefield is already loaded behind it, with the `keep` sectors outlined and the target bridges marked. **To prep** goes on.
    - **Battle:** as in M9. The phase comes from the snapshot. An `ObjectivePanel` (top left in the assault) shows the objective and its clock (`Hold West road and Church hill · 6:12 left`) and, for each bridge with any work on it, its state: `wiring 45%`, `wired` with a **Blow** button, or `down`. A **Restart** button on the assault bar does what Retry does.
    - **Debrief:** after `missionResolved`, over the frozen field.
    - `?mission=<id>` opens that mission's briefing. The debug missions (no objective) go straight to battle, as now.

12. **Retry keeps the defense. The setup can carry one.** "Want to retry with a different plan" means the plan should still be there to change.
    ```json
    "start": { "kind": "prep", …,
      "defense": {
        "zones": [ { "area": { "x": 185, "y": 20, "width": 2, "height": 14 } } ],
        "squads": [ { "unit": "rifle_squad", "to": { "kind": "zone", "zone": 0 } },
                    { "unit": "rifle_squad", "to": { "kind": "building", "building": "Town hall" } },
                    { "unit": "rifle_squad", "to": { "kind": "point", "at": { "x": 300, "y": 190 } } },
                    { "unit": "engineers",   "to": { "kind": "wire", "bridge": "Town bridge" } } ],
        "structures": [ { "structure": "sandbags", "at": { "x": 186, "y": 20 }, "turned": true } ] } }
    ```
    - The setup places it before the first tick, **through the same checks as `deploy` and `build`**, and pays for it from the budget. A defense the player couldn't have bought is a setup error that names the entry (`setup.start.defense.squads[3]: Outside your deployment area`). Everything in it can be sold back in prep, as if the player had bought it.
    - **At the assault's start the sim reports the defense standing then:** a new event `defense { defense }` goes to the player's side, built from the zones, the squads' orders and the structures. The client keeps the last one, and Retry starts a new sim with the same setup plus that defense.
    - M11's "example defense in the first mission" is this block in `river-town.json`, with no further code.
    - The harness keeps its command logs. A log and the defense it builds give the same zones, squads and structures (Step 2's test).

13. **Restart takes under 3 seconds because almost nothing restarts.** The worker gets a `restart { mission }` message. It frees the old `SimHandle` and builds a new one from the content and map it already holds: no new WASM, no new map, no new renderer. The client resets the per-battle state (store: news, radio, intel, strikes, the result; layers: interpolation, effects, intel, strikes, the debrief marks; the tool: back to select) and keeps the terrain and the camera. Measured from the click to the prep panel with the defense placed, in the e2e test (budget 3 s; expected well under 1 s).

14. **The pipeline.** Two new systems and one request at the end, and an early return at the top:
    ```
    if phase is Resolved: orders::apply (all rejected), output::collect; no tick
    ai::decide … territory::update            as in M9
                                              (orders: + wire, blow → Demolish requests)
                                              (mission::start_assault: + the defense event)
    demolition::wire                          work on each bridge, in the assault; Wired
    record::note                              counts and moments from this tick's events
    objectives::judge                         the rules (Decision 2) → Verdict
    mission::resolve                          Verdict → Phase::Resolved; MissionResolved (score, breach)
    output::collect                           as in M9
    ```
    - `demolition::wire` runs after movement and `territory::update`, so it reads where the engineers stand now.
    - `objectives::judge` reads this tick's territory, so a sector taken this tick is lost this tick.
    - `blow` is applied in the next tick's `map::demolish`, like `debugDemolish`. A `bridgesDown` win comes in the tick the blast happens.

15. **Snapshot v9.**
    - **Header (92 → 100 bytes):**
      - The phase code gains 2 (resolved).
      - The objective word: outcome bits 0–7 (0 none, 1 won, 2 lost), reason bits 8–15 (the `WinReason`/`LossReason` index), the lost sector bits 16–31.
      - Ticks left on the objective's clock (u32; `u32::MAX` without an objective, in prep, or once resolved).
    - **Destructible state word:** bits 1–7 carry the viewer's side's work on the bridge × 127 / `wire.work`, capped at 127 (127 = wired). It's 0 for buildings, for `All`, and once destroyed.
    - **New orders:** `wire { squad, bridge }`, `blow { bridge }`.
    - **New events:** `wired { bridge, side }` (the side's), `defense { defense }` (the player's), `missionResolved { result }` (everyone). `squadBroke` gains `unit`; `squadDestroyed` gains `unit` and `at`.
    - **Catalog:** `mission.name`, `mission.briefing`, `mission.objective` (`{ kind, seconds, keep: sector indices, bridges: destructible indices }` or none), `mission.score` (`per`, `tiers`); each unit's `wires`.

16. **Two River town missions, first guesses** (Step 10 checks them; M11 tunes them):

    | | `river-town.json` *Hold the line* | `river-town-bridges.json` *Delay/demolish* |
    |---|---|---|
    | Objective | hold `West road`, `Church hill` for 600 s | blow all three bridges by 600 s; keep `North crossing`, `Old town`, `Mill quarter` |
    | Territory | as now | as now, plus `East suburb` for the defender (the bridgehead across Town bridge) |
    | Deploy | as now | as now, plus `East suburb` |
    | Attack, abilities, budget | as in M9 | the same |
    | Tiers (silver / gold / platinum / diamond) | 1,800 / 2,400 / 3,000 / 3,400 | 2,600 / 3,200 / 3,800 / 4,400 |

    - In *Hold the line*, losing a crossing sector costs 400 and doesn't end the battle; the line is the two rear sectors, the defender's home and the church on its hill.
    - In *Delay/demolish*, *Steamroller*'s first push most likely goes into the bridgehead (adjacent, held by few): it buys the engineers their time. All three bridges are targets and each takes 40 s of a full squad's work, so the player buys two or three engineer squads, or wires them one after another while the line holds. Blowing at 5:00 adds 1,500 (`secondsLeft`).

---

## Step 1: Content and setup (`content/`, `setup.rs`, `setup/objective.rs`, `mission.rs`)

- `units.json`: `wires` (default false; true for `engineers`). `combat.json`: `wire: { work, reach }` next to `demolition`.
- `MissionSetup` gains `briefing`, `objective` (default: none) and `score` (required with an objective). `Mission` stores the objective with names resolved: `Objective::{ HoldTheLine { keep: Vec<SectorId>, seconds: Duration }, Demolish { bridges: Vec<DestructibleId>, keep, seconds } }`.
- **Validation:**

  | Check | Example message |
  |---|---|
  | an objective needs `player: defender`, `start.kind: prep` and an attack (at least one wave; otherwise the attack is spent on the first tick) | `setup.objective: an objective needs the player to defend` |
  | `keep` names exist, are the defender's starting sectors, and there's at least one; no duplicates | `setup.objective.keep[1]: "East fields" isn't the defender's at the start` |
  | `bridges` exist, are bridges, at least one, no duplicates | `setup.objective.bridges[0]: "Town hall" is a building, not a bridge` |
  | `seconds` 60–3,600 | `setup.objective.seconds must be between 60 and 3600, got 30` |
  | `score.per` values 0–10,000; tiers rising | `setup.score.tiers: gold (2000) must be more than silver (2400)` |
  | `briefing.name` not empty, at most 40 characters; `text` at most 400 | `setup.briefing.text is 512 characters, more than 400` |
  | `wire.work` 1–10,000; `reach` 1–30 m | `combat.wire.reach must be between 1 and 30, got 0` |

- Migrate `content/missions/river-town.json` and add `river-town-bridges.json` (Decision 16). The debug missions don't change.
- `TestWorld`: `.objective(Objective::…)`, `.score(…)`.

Tests: each message; the shipped missions validate; a mission without the block has no objective; the generated `.d.ts` has `ObjectiveDef`.

## Step 2: A defense in the setup (`setup/defense.rs`)

- `Prep.defense` (default empty), Decision 12's format; names resolved (buildings and bridges by name, units and structures by id).
- `World::new` places it before the first tick by running its entries as `deploy`, `send` and `build` commands through `orders::apply` and `forces::deploy`, in the file's order. A rejected entry becomes a `SetupError` naming the entry and the reason. Zones come first, then squads, then structures.
- `mission::start_assault` builds `Defense` from the zones (areas), the squads (unit, and their order as a `to`: zone index, building, point, wire) and the structures, and pushes `Defense { defense }`.

Tests:
- The River town defense log, played in prep, and the defense it reports, placed by a new setup: the same zones, squads per zone, garrisons, structures and budget left.
- A defense over budget, outside the deployment area or on water: one error each, naming the entry.
- Everything placed by the defense sells back in prep.
- A defense with a `wire` entry: the engineers walk to the bridge in prep and do no work until the assault.

## Step 3: Wiring and blowing (`orders/demolition.rs`, `demolition.rs`, `behavior/destination.rs`)

- `Order::Wire` and `Order::Blow`, and `SquadOrder::Wire { bridge }`, with Decisions 4 and 5's checks in order. `orders::Reads` gains the charges (read-only).
- `behavior::destination` for `Wire`: the bridge's nearer end (`map::bridge_ends(bridge) -> [Vec2; 2]`, from its rectangle and long side). The squad holds there, as an advance does when it arrives.
- `demolition::wire(&mut charges, &squads, &rosters, &stances, &agents, &map, &content, phase, &mut out)`: Decision 4's rule, in squad slot order; `Wired` the tick work crosses `wire.work`.

Tests (small `TestMap`s with one bridge):
- Each rejection message, in order; nothing changes on a rejection.
- A full squad of engineers at the bridge wires it in `work / 6` s, to the tick; a squad down to three soldiers in twice that.
- No work in prep, while pinned, while falling back or routed, from outside `reach`, from a rifle squad, or on another bridge.
- Work stays after the engineers die, and a second squad finishes it.
- `blow` before wired says `isn't wired yet: 45%`; after it, the bridge is down in the next tick and soldiers on it take the blast; `blow` twice says `already down`.
- The flow fields route round a blown bridge, and the borders it carried stop being crossable (M3 and M7, unchanged).

## Step 4: The record (`record.rs`)

- `Record { start, arrived, lost, retaken, spent, strikes, blown, moments }` (Decision 7) and `note`.
- Events: `squadBroke` gains `unit`; `squadDestroyed` gains `unit` and `at` (`forces::despawn_dead` knows where the last soldier fell).

Tests: each event lands as its count and moment; a sector taken twice by the attacker and once back counts lost 2, retaken 1; moments are in tick order; a debug mission's record fills the same way.

## Step 5: Objectives and resolution (`objectives.rs`, `mission.rs`, `pipeline.rs`)

- `objectives::judge(&mission, phase, &territory, &squads, &map, waves, clock, &mut verdicts)`: Decision 2's table, losses first; nothing in prep, nothing without an objective.
- `mission::resolve(&mut phase, &verdicts, …, &mut out)`: the phase, then `MissionResolved` with the result (Step 6).
- `pipeline::step` returns at once when resolved (Decision 3). `orders` rejects everything with `The battle is over`.

Tests (one rule each, hand-built `TestWorld`s):
- `holdTheLine` resolves `Won(Held)` exactly `seconds` after the assault's start, not a tick earlier.
- A keep sector taken: `Lost(SectorLost)` that tick, naming the sector; another sector taken: nothing.
- The last own squad routed or destroyed: `Lost(ForceGone)`; one squad routed and one standing: nothing.
- The last wave arrived and every attacker routed or dead: `Won(AttackSpent)`; before the last wave: nothing.
- `demolish`: the last target down `Won(BridgesDown)`; a keep sector taken in the same tick: `Lost`; the deadline with a bridge standing: `Lost(BridgesStanding)`.
- Once resolved, ten more steps change nothing: the same `state_hash`, the same tick, no events but rejections; every order is rejected with `The battle is over`.

## Step 6: Score and breach (`score.rs`, `record/breach.rs`)

- `score::card(&mission, &record, &territory, &forces, &rosters, &map, economy.budget, held_for) -> ScoreCard { terms: Vec<Term { kind, count, points }>, total, tier }`.
- `breach(&record, &map) -> Option<Breach { sector, taken, reported, broke, destroyed, strikes }>`.
- `MissionResult { outcome, held: Duration, card: Option<ScoreCard>, breach, counts, moments }`.

Tests:
- Each term from a hand-built end state; a soldier across a blown bridge isn't `kept`; tiers at and around each threshold; a loss has no card.
- The breach names the first defender sector the attacker took, the first `Massing` that named it before that (none if no report did), and counts only the own squads that broke or died inside it before it fell.

## Step 7: Output, hash, snapshot, catalog

- `World` gains `charges` and `record`; `Events` gains `verdicts`.
- **`state_hash`** adds the phase's outcome and `at`, the charges and the record (Decision 7).
- **Per-viewer events:** `wired` to its side; `defense` to the player's; `missionResolved` to everyone.
- **Snapshot v9** (Decision 15). Tests: golden bytes; the layout matches the pack; the wiring bits count up for the wiring side only; the header's outcome and ticks left; `All` shows no wiring.
- **`catalog()`** gains Decision 15's fields.
- **`Sim::result() -> Option<MissionResult>`** (derived from the frozen world) and `Sim::charges()` serve the harness and tests.

## Step 8: Scenario tests (the done criterion, in code)

**Objectives** (`crates/sim/src/tests/objectives.rs`, small `TestMap`s through the full pipeline, 20 seeds where there's randomness):

| # | Setup | Expected |
|---|---|---|
| 1 | **Held.** A strong defense, a weak attack, `holdTheLine` 120 s | `Won(Held)` at exactly 120 s in 20 of 20 seeds; the card's `held` and `kept` match the field |
| 2 | **Line broken.** No defense in the kept sector, a rifle wave toward it | `Lost(SectorLost)` the tick its capture completes |
| 3 | **Wire under fire.** Engineers wiring a bridge, an enemy MG team on the far bank in range | wiring stalls while they're pinned and finishes later, or never; the same engineers unopposed finish in `work / 6` s |
| 4 | **The demolition decision.** A bridgehead of two rifle squads across a wired bridge, a wave coming; (a) blow at once, (b) recall the bridgehead, blow when it's across | both win in ≥ 18 of 20 seeds; (b) scores more `kept` and less `secondsLeft` than (a) in every seed where both win |
| 5 | **Too late.** The same, never blown | `Lost(SectorLost)` or `Lost(BridgesStanding)` in 20 of 20 |
| 6 | **The breach.** The two-axis map from M8, the *spread* defense (b) that loses | the breach names the first sector the record shows taken and the `Massing` before it, in every lost seed |
| 7 | **The world stops.** Any resolved battle | Step 5's frozen-world test through the public API |

**River town** (`crates/sim/tests/river_objectives.rs`, public API, shipped content and maps):
1. **Hold the line resolves.** With the M7 defense log, every seed of 1–10 resolves within 600 s of the assault (no draws).
2. **Delay/demolish can be won.** With `river-town-bridges.defense.json` (two engineer squads wiring North and Town bridge, one wiring Mill bridge, blows at fixed ticks after each is wired), `Won(BridgesDown)` in at least one seed of 1–10.
3. **The defense round-trips.** The defense reported at the assault's start, placed by a new setup, started at once and reported again, is the same defense, for both missions' defense logs. (The battles themselves differ: in the retry the squads start in their places instead of walking there through prep, so the hashes aren't compared.)
4. **Deterministic.** The same seed and log: the same `state_hash` every tick, and the same result.

M4–M9's scenarios keep passing: their missions have no objective, so they never resolve.

## Step 9: `sim-wasm`, harness, determinism, bench

- **`SimHandle`:** the catalog gets Step 7's fields; `result()` for tests.
- **Harness `battle`:**
  - The outcome is the sim's: each line prints `won: held 600 s · Gold 2,610` or `lost: Church hill 7:40 · breach Old town 3:05 (massing 2:10), 3 broke`. A mission without an objective keeps the harness's old rule (no squad standing).
  - The summary counts wins by tier and losses by reason: `won 13 (Diamond 1, Gold 4, Silver 5, Bronze 3) · lost 7 (Church hill 4, West road 2, force gone 1) · unresolved 0`.
  - `--seconds` defaults to the objective's `seconds` plus 10.
  - `--respond` files may say `"blow": "wired"`: blow each bridge the defender has wired as soon as it's wired (the player's commands, through the public API).
- **`test:determinism`:** add `river-town-bridges` with its defense log (wire and blow). The River town run now resolves; the comparison runs to its end.
- **Bench:** `demolition::wire` with three bridges being wired, and `record::note` on the contact tick. The contact tick stays within budget.

## Step 10: Tuning pass

`harness battle`, seeds 1–20, to each mission's end:

| Mission | Defense | Expect |
|---|---|---|
| Hold the line | spread (`river-town.defense.json`) | both outcomes |
| Hold the line | reads + barrage (`defense-reserve` + `respond-shells`) | more wins and a higher mean tier than spread |
| Delay/demolish | never blow | lost in 20 of 20 |
| Delay/demolish | blow as soon as wired (`"blow": "wired"`) | won in most seeds; low `kept` |
| Delay/demolish | recall the bridgehead, then blow | won in most; more `kept`, less `secondsLeft` |

Tune `keep`, `seconds` and `wire.work` first, then the tier thresholds so that Bronze through Gold all occur with these defenses and Diamond doesn't. Write the table in this plan's status. This is a check that both missions work, not balance (M11).

## Step 11: Client: protocol, snapshot v9, store, worker

- `bridge/snapshot.ts` decodes v9: the outcome, ticks left, the wiring bits. Tests: hand-packed v9 buffers.
- `protocol.ts` takes `Wire`, `Blow`, `Defense`, `MissionResult`, `ObjectiveDef`, the new events and the catalog's fields from the generated types.
- **Worker:** `restart { mission }` (Decision 13); `ready` and the first snapshot follow, as after `init`.
- `app/start.ts` bundles `river-town-bridges.json`; `MISSIONS` gets an id and the briefing per mission.
- The store gains `screen` (Decision 11; set only by `app/`), `objective` (`{ text, secondsLeft }`), `charges` (per bridge: `{ name, progress, state }`), `result`, and `defense` (the last one reported).

## Step 12: Client: screens, panel, layers, tool

**UI** (`ui/`):
- `MissionList`, `Briefing` and `Debrief`: plain panels over the battlefield. Text: `app/briefingText.ts` (the objective in one line from the catalog) and `app/debriefText.ts` (the outcome line and *How it went* from the result and the map's names).
- `ObjectivePanel` (top left, in the assault): the objective and its clock; each bridge with work on it, with its state and a **Blow** button when wired (it sends `blow`).
- The assault bar gains **Restart**. The radio line gains `Town bridge wired`.

**Rendering** (`render/`):
- `ObjectiveLayer` (over the territory): the `keep` sectors' outline in a heavy dashed line; each target bridge marked, with a ring filling with its wiring progress, pulsing once wired. In the briefing, prep and assault.
- `DebriefLayer` (on top, only in the debrief): Decision 9's marks. The geometry (the marks' placement, the push arrows) lives in `render/debrief.ts`, tested without Pixi.
- The canvas carries `data-outcome` and `data-wired` for the e2e tests.

**Tool:** `SelectTool` gains Decision 10's clicks; `Tool` gains `{ shift }` on pointer events; `MoveSquadTool` and its debug button go.

**App:** `app/flow.ts` holds the `Screen` transitions: `missions → briefing` (choose), `briefing → battle` (To prep), `battle → debrief` (the `missionResolved` event; the view switches to `All`), `debrief → battle` (Retry: `restart` with the defense, the view back to the player's), `debrief → missions`. Restart in the assault is `battle → battle` the same way.

Tests: each screen transition against `FakeSimClient`; Retry sends `restart` with the last defense; the tool's commands for a click, a Shift-click and an engineer's click on a bridge, and none for a non-engineer's click on a bridge (advance instead); `debriefText` for each outcome and a breach with and without a report; `briefingText`; the panel's Blow button appears only when wired.

## Step 13: e2e and docs

- **e2e** (web and Electron):
  - *Flow:* open the app: the mission list; choose *Hold the line*: the briefing; **To prep**: the prep panel. M8's defense bought through the UI, as before.
  - *Lose and retry:* a debug mission, `content/debug/river-hold.json` (*Hold the line* on River town: `keep: ["North crossing"]`, `seconds` 90, a scripted wave, no doctrine, assaulting North crossing's rally point from North road). Buy one rifle squad for West road, start, 4x: the debrief says `Lost: North crossing fell at …` and names the breach. **Retry**: the prep panel with the rifle squad placed, **in under 3 s** from the click.
  - *Win:* `content/debug/river-hold-quiet.json`, the same with a wave that advances to the east bank and stops there. Buy one rifle squad, start, 4x: `Won: held until 1:00` and a tier.
  - *Demolish:* `content/debug/river-wire.json` (a `demolish` objective on North bridge only, `seconds` 300; engineers placed near it by the setup's defense; a wave that stays on the east edge). At 4x: select the engineers, click North bridge: the panel shows `wiring`, then `wired`; **Blow**: the bridge is down and the debrief says `Won`.
  - *Advance:* select a rifle squad in the assault, click open ground: its target is there (through the canvas's `data-` attributes).
  - *Prep*, *Commander*, *Abilities*, *Breach*: as in M9, now through the mission list and the briefing.
- **Docs:**
  - architecture:
    - §2.4: the setup's `objective`, `score`, `briefing` and `defense`
    - §3: the pipeline as built
    - §4.3: owners (charges, record, phase)
    - §4.4: `Phase::Resolved` as built
    - §4.9: drop the `objectives` layer from the table (Decision 1)
    - §5: snapshot v9, `wire`, `blow`, the new events
    - §6: the screen union, `ObjectivePanel`, `ObjectiveLayer`, `DebriefLayer`, the select tool's orders, restart
  - `content/README.md`: the mission's `objective`, `score`, `briefing` and `defense`; `wires`; `combat.wire`; the win and loss rules
  - the implementation plan: M10's entry links this plan

---

## Order of work

1. Steps 1–2: content, setup, the defense in the setup. Every mission still runs, `cargo test` is green.
2. Steps 3–5: wiring and blowing, the record, objectives and resolution. Then scenario tests 1–3 and 5.
3. Step 6, then scenario tests 4, 6 and 7. **Test 4 is the demolition decision in code: does waiting for the bridgehead pay in `kept` and cost in `secondsLeft`?** If one option dominates in every seed, change the score's weights before going on.
4. Step 7, the River town tests, then Steps 9 and 10: WASM, harness, determinism, bench, the tuning check. Run `test:determinism` before any client work.
5. Steps 11–12. **Play both missions at 1x and 2x, start to finish, and lose on purpose.**
   - Does the briefing say in one look what to hold or blow?
   - Do you know why you lost from the debrief, before reading the text? Does the text agree?
   - Is Retry fast enough that you retry without thinking about it?
   - Is choosing when to blow a real choice, or obvious?
   - Do you find advance and Shift-click assault without being told?
6. Step 13, then `npm run check`.
7. Fill in this plan's status (numbers, differences from the plan) and update the docs.

## Risks

| Risk | Mitigation |
|---|---|
| River town's defenses always lose (they lose 2–3 sectors today) | `keep` is the rear, not the crossings; Step 10 asks for both outcomes and tunes `keep` and `seconds` first |
| *Hold the line* is a wait: the attack is spent long before 10:00 | `attackSpent` ends it early, with `secondsLeft` |
| Blowing every bridge at once makes *Hold the line* trivial (only the ford is left) | It costs the engineers' time under fire and loses nothing in score, so it may be the dominant plan; Step 10's table shows it, and M11 decides (fewer bridges wireable, a cost, or a longer `work`) |
| The demolition decision is obvious (always wait, or never) | Scenario test 4 and Step 10 compare both; the `kept`/`secondsLeft` weights are the lever |
| Freezing the world hides the last seconds the player wants to watch | The resolving tick is the moment that decided it, and the debrief draws what led there; revisit after M12's playtest |
| The debrief's breach blames the wrong sector (a sector retaken and lost again) | The breach is the first loss, by tick; *How it went* lists every loss after it, in order |
| The defense in the setup drifts from what the orders allow | It goes through `orders::apply` itself, not a copy of its checks; Step 2's log-vs-defense test |
| Restart leaks state between battles (the store, layers, the worker) | One reset per layer and store slice, tested; the e2e retry checks the radio, strikes and debrief marks are gone |
| Wiring checks per soldier make the tick slow | Only `Wire` squads are looked at (a few), once per tick; benched |
| Determinism: the early return or the record differ between native and WASM | Both are hashed; `test:determinism` runs both missions to their resolution |

---

## Files created or changed (representative)

**Rust:**
- core and world: `crates/sim/src/{lib,world,pipeline,setup,mission}.rs`, `crates/sim/src/setup/{objective,defense}.rs`, `crates/sim/src/core/events.rs`
- content: `crates/sim/src/content/{defs,load,catalog}.rs`
- systems: `crates/sim/src/{demolition,record,objectives,score}.rs`, `crates/sim/src/record/breach.rs`, `crates/sim/src/orders.rs`, `crates/sim/src/orders/demolition.rs`, `crates/sim/src/behavior/destination.rs`, `crates/sim/src/forces/squads.rs`, `crates/sim/src/forces.rs`, `crates/sim/src/map.rs`
- output: `crates/sim/src/output/{events,audience,hash}.rs`, `crates/sim/src/output/snapshot/{pack,read}.rs`, `crates/sim/src/output/snapshot.rs`
- tests and bench: `crates/sim/src/tests/objectives.rs`, `crates/sim/tests/river_objectives.rs`, `crates/sim/benches/tick.rs`
- wasm and harness: `crates/sim-wasm/src/lib.rs`, `crates/harness/src/{main,battle,respond}.rs`

**Content:** `content/{units,combat}.json`, `content/missions/{river-town,river-town-bridges,river-town-bridges.defense}.json`, `content/debug/{river-hold,river-hold-quiet,river-wire}.json`, `content/README.md`.

**Client:**
- bridge: `client/src/bridge/{protocol,snapshot,testSnapshots,FakeSimClient,SimClient,WorkerSimClient}.ts`
- worker: `client/src/worker/sim.worker.ts`
- app: `client/src/app/{start,flow,connectSim,ToolHost,briefingText,debriefText}.ts`
- render: `client/src/render/{ObjectiveLayer,DebriefLayer,debrief,Renderer,palette}.ts`
- tools: `client/src/tools/{SelectTool,Tool}.ts` (`MoveSquadTool.ts` removed)
- state: `client/src/state/store.ts`
- ui: `client/src/ui/{App,MissionList,Briefing,Debrief,ObjectivePanel,AssaultBar,DebugPanel,RadioLine}.tsx`
- plus tests next to each

**Scripts, tests and docs:** `scripts/determinism.mjs`, `e2e/{web.spec,electron.spec,expectFlow,expectDebrief,expectWire}.ts` (and the existing `expect*.ts` through the new flow), `docs/architecture.md`, `docs/implementation-plan.md`.

## Verification

1. `cargo test --workspace`: setup, defense, wiring, record, objective, score and breach tests pass, including the seven objective scenarios, the River town objective tests and every M4–M9 scenario.
2. `npm run test:determinism`: hashes match for river-crossing, both River town missions to their resolution, the abilities log and river-breach.
3. `cargo bench`: the contact tick stays within budget, native and WASM.
4. `harness battle` on both missions (Step 10's table): every battle resolves; both outcomes occur in *Hold the line*; in *Delay/demolish* never blowing always loses and the two blowing plans trade `kept` for `secondsLeft`.
5. `npm run dev`: the mission list; *Hold the line*: the briefing outlines West road and Church hill; **To prep**; build a defense; start. The panel counts down. Lose a crossing: the battle goes on. Lose Church hill: the field stops, the fog lifts, the debrief says `Lost: Church hill fell at …`, marks where your squads broke, and tells how it started. **Retry**: prep, with your defense, in about a second.
6. *Delay/demolish*: select engineers, click Town bridge: an arrow, then they walk there; in the assault the panel shows `wiring 30%…`; under fire it stalls. `wired`: **Blow**. The bridge goes up with whatever stands on it, and once the last target is down: `Won` with a tier, and fewer points if the bridgehead was left behind.
7. Select a rifle squad in the assault: click open ground (it advances), Shift-click (it assaults, without stopping).
8. Break `content/missions/river-town.json` by hand (`"keep": ["East fields"]`, a tier lower than the one before it, a defense outside the deployment area): the app shows the sim's error, and nothing moves.
9. `npm run check` passes.
