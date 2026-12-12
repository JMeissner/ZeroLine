# M23: The commander's air war and missions

## Context

The last of the air milestones ([air-and-anti-air.md](air-and-anti-air.md)). M18–M22 put aircraft, AA, radars and ten air abilities in the game, but the enemy commander only ever cast the air strike and the recon drone, flew both straight over any AA, and sent its own AA into the assault with the riflemen. M23 makes the air war two-sided, and brings it into missions for the first time.

M23 in the [implementation plan](../implementation-plan.md#m23-the-commanders-air-war-and-missions). Done when the commander loses fewer aircraft to AA it has seen than to AA it hasn't, the chosen missions hold their balance targets, and `npm run check` passes.

## Decided with the user

| Topic | Decision |
|---|---|
| Which missions get air and AA | Linthal and Hochdorf. River town's missions, the tutorial and the practice field stay as they are |
| How | **A new mission beside each** (`linthal/air`, `hochdorf/air`), on the same map. The `hold` missions stay byte-identical |

## Decisions

### 1. What the commander knows (`ai/picture/known.rs`)
- The picture gains the enemy's **anti-air** (which unit, where, how many shooters, when seen last) and its **buildings** worth a strike (any an ability is cast from, and radars).
- Only what its side sees. AA that fires gives itself away through the muzzle flash, like any gun, so "it was shot at from there" needs no rule of its own.
- AA is remembered for the doctrine's `support.air.memory`, or until the commander sees its spot without it. A building is remembered until it's seen gone, or until the commander has thrown more at it than it withstands.
- "Anti-air" is derived: a weapon that reaches 1,000 m high. Machine guns, autocannons and tank guns aren't.

### 2. The risk of a flight (`ai/threat.rs`)
- The share of an aircraft's health the known AA would take along its way: reach, rate of fire and chance to hit are public content. Over the doctrine's `support.air.risk`, it doesn't fly.
- It then tries an air strike along five other headings, then its other strikes, then waits.
- A SAM battery is taken to have a radar until the commander has seen one. From then on only the radars it takes to be standing count: knocking them out opens the sky.
- Derived at every decision, never stored.

### 3. What it casts (`ai/call_in.rs`, `ai/call_in/aim.rs`)
One cast a decision at most, in this order:
1. **Suppress:** the worst AA (or its radar) that keeps a wanted strike on the ground, shelled.
2. **Bombard**, as before.
3. **A strike from the air:** `precision` (guided bomb, loitering munition) at the heaviest vehicle or gun, `strafe` (gunship, rocket strike, dumb bomb) at the densest group, then the air strike.
4. **Hunt:** the cruise missile at known buildings, a radar first.
5. **Drop:** paratroopers behind a sector it goes through. Only *Infiltrator* has it; each squad that lands is a group of its own.
6. **Drone**, not over AA it knows.

With no AA known and only the old abilities granted, this is exactly the old order, so shipped missions don't change.

### 4. The escort (`ai/escort.rs`)
- AA units don't go in. They stand `standoff` (250 m) behind a gathering, then follow that far behind the push's main body, on ground their side holds, spread over the pushes that are on.
- The methods never see them (`escort::line`), so it works the same for all eight.

### 5. Content
- Every doctrine gets `push.escort` and the new `support` slots. Its character shows in `support.air.risk`: *Armored thrust* 0.7, *Siege* 0.25.
- *Skies over Linthal* and *Skies over Hochdorf*: `hold` with an attacker's air control posts, drone station, helipad and air entry, a Flak tank and a SAM carrier in some waves, and for the player the five AA units, the radar, the helipad, more air abilities and a larger budget. Each has an example defense and its own tiers.

## Tests
- `ai/picture/known/tests.rs`: only what's seen, follows what moves, forgets, two teams are two, buildings struck and gone.
- `ai/threat/tests.rs`: nearer costs more, a pair shares the fire, the radar rule, the worst first.
- `ai/call_in/air_tests.rs`: each cast, waiting, suppressing, the drop. `mod slow`: the done criterion.
- `ai/escort/tests.rs`: behind the push, never assaulting, never a push on its own.
- `content/load/tests/doctrines.rs`: each slot's ability must fit it.

## As built (2026-12-12)

**What differs from the overview:**
- **The escort is its own module,** not a role inside a push: the methods don't know it, so a race past the target or a group of infiltrators never takes the AA along. It stands 250 m back; at 150 m every SAM carrier was lost.
- **Missiles fear AA too.** At first a cruise missile flew regardless, at AA as well as at buildings: about a hundred a battle over Hochdorf, nearly all shot down. Now they go where the AA leaves a gap.
- **The commander reckons with a radar it hasn't seen.** Radars stand in the rear, and without this rule it kept flying into SAM batteries.
- **An unspent budget scores nothing in the two new missions** (`score.per.budget` 0). With the other missions' 1 point each, buying no AA at all scored higher on Linthal than the example.
- **It doesn't cast** the AWACS, the radar sweep, fighter cover or the airlift, and the paratroopers come only with *Infiltrator*, which no shipped mission plays.
- **Two fixes in the client,** because these are the first missions for players with more than three abilities: the ability bar wraps into a second row instead of running under the radio, and the radar and the helipad have their icons in the build list.

**Checked: the shipped missions play identically.** `harness battle --ledger` on *Hold the line* (seeds 1–8), *Delay and demolish*, *Hold Linthal* and *Hold Hochdorf* (seeds 1–4): byte-identical to the build before M23.

**The done criterion.** With a SAM carrier in plain sight, the commander flies nothing and loses nothing in twelve minutes; with the same carrier behind a forest, it loses bombers (`ai/call_in/air_tests.rs`). In a whole battle, *Skies over Linthal* with the example (bomber, jet and gunship sorties, downed over sorties):

| Commander | Seeds | Crewed sorties a battle | Downed |
|---|---|---|---|
| As shipped (`risk` 0.5) | 1–40 | 18 | 516 of 718 (72%) |
| Flies regardless (`risk` 10) | 1–24 | 33 | 597 of 781 (76%) |

So it loses half as many aircraft a battle, mostly because it flies half as often. What it still loses, it loses to AA it hadn't seen, or had forgotten.

**The missions:**

| Mission | Defense | Won | Soldiers the strikes killed, a battle (barrage aside) |
|---|---|---|---|
| Skies over Linthal | example | 26 of 40 | 71 |
| | `hold`'s example (no AA) | 23 of 40 | 193 |
| Skies over Hochdorf | example | 29 of 32 | 74 |
| | `hold`'s example (no AA) | 20 of 24 | 182 |

Tiers from the example's wins: Silver at the median, Gold at the top quarter, Platinum at the top tenth, Diamond beyond what it reached.

**Open:** on Linthal the AA in the example saves soldiers but barely more battles than no AA. A second air control post for the enemy made the mission too hard (4 of 12 won, with AA or without).

**Performance:** *Skies over Hochdorf* (seed 42, native): 3.1 ms per tick on average at up to 5,020 agents, of it the commander 0.12 ms (0.09 ms in *Hold Hochdorf*). Its worst decision took 7 ms (5 ms there).

**Seen in the game:** the mission list with six missions, both briefings' way into prep with the example loaded, and the start of both assaults. No battle was played through by hand.

`test:fast`'s tests, lint, `test:determinism` (with a new run, `debug/river-town-air`) and `check:missions` pass. `setup::tests::river_town` has two failing tests that failed before M23 too: they expect River town's old budget and command points.

**For the user to run:** `test:river`, `test:slow`, `test:e2e`.
