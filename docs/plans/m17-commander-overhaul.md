# M17: Enemy commander overhaul (doctrines as building blocks)

## Context

The enemy today is two hand-coded doctrines:
- *Steamroller* (`ai/steamroller.rs`). Hochdorf's `broad_front` is *Steamroller* on 3 axes.
- *Recon in force* (`ai/recon.rs`).

Each is its own state machine over the shared push (`ai/push.rs`), `scoring`, `bombard` and `support`. A mission names one doctrine for the whole battle. Beyond that:
- The commander's memory (`Picture`) counts only soldiers per sector. It doesn't know unit types, its own losses, or what shelled it.
- Artillery is its only ability, and it can't choose wave entries.
- The state hash covers only *Steamroller*'s first push.

The goal is an enemy that chooses well, behaves differently by situation, and stays readable ([design-research §B.5](../design-research.md): "legibility matters more than cleverness"). It is the groundwork for [Endless mode](../ideas.md#endless-mode). It builds [More doctrines](../ideas.md#more-doctrines), [Mixing doctrines](../ideas.md#mixing-doctrines) and the doctrines listed below them.

M17 in the [implementation plan](../implementation-plan.md#m17-enemy-commander-overhaul).

## Decisions (with the user, 2026-12-10)

1. **Phases and pools.** A mission lists doctrine phases in order, and the last phase may be a pool. With a pool, the commander picks the next method at each new push, by situation (fog-fair, seeded). A switch happens only between pushes. `"doctrine": "…"` stays valid as one phase.
2. **Reports are always true.** A *Feint* misleads only by leaving things out. The decoy's `Massing` is reported early. The real force assembles out of sight, and its `Massing` comes late, but at least `warning` before it launches.
3. **It thinks, fog-fair.**
   - It knows unit types (what it saw, by role).
   - It remembers pain: its losses per sector (the *Learner*).
   - It watches the defender's strikes, the ones that hit it; cooldowns are public (the *Cooldown hunter*).
   - It adapts mid-push: one announced shift when its target is visibly reinforced, and it pushes on through a sector that fell fast.
4. **New tools:** the enemy's recon drone and air strike, and the commander picks each wave's entry from the mission's list. No smoke.
5. **Readability:**
   - New report kinds with their own marks on the map.
   - Radio lines with personality: terse intercepts, not explanations (*"Attack on North crossing failed! We need to try something new!"*).
   - A debrief section, *How the enemy fought*.
   - No intel report in prep (for now).
6. **The first batch of doctrines:** *Hammer and anvil*, *Armored thrust*, *Feint*, *Cooldown hunter*, *Infiltrator*, *Siege*, *Broad front* (the real one, which replaces Hochdorf's three-axis *Steamroller*).
7. **Refactor first, same behavior.** The existing doctrines are rebuilt from the blocks and play exactly as before over the same seeds. New behavior comes in opt-in, per doctrine.
8. **Endless groundwork:** a seeded wave generator and an endless test mission, so the harness can check that the enemy stays varied over 20+ waves. A commander identity (named personalities) is decided later, but a profile must be possible as data.

**Rules for every step:**
- At most one method and one trait are active per effort.
- A method is never swapped in the middle of a push, except for the single announced *adapt* shift.
- Every `Massing` is followed by `Attacking` or `Fixing` on the same sector.
- No `if mission == …` in the AI. The AI only issues `Command`s.

## Design

### A doctrine is data: slots (`content/doctrines.json`)

```jsonc
{ "id": "hammer_and_anvil", "name": "Hammer and anvil",
  "target":  { "weights": { "weakness": 0.3, "depth": 0.3, "reach": 0.3, "persistence": 0.6 },
               "memory": 60, "tie": 0.1 },
  "timing":  { "kind": "mass", "staging": { "min": 30, "max": 120, "size": 40 }, "launch": 0.8 },
  "method":  { "kind": "pinAndFlank", "anvil": 0.3 },
  "support": { "bombard": { … }, "drone": { … }, "airStrike": { … } },
  "traits":  { "learns": { … }, "adapts": { … } },
  "fit":     { "base": 0.2, … },
  "reserve": 0.25, "commit": { "capture": 0.4 }, "spent": 0.35, "attack": { "max": 240 },
  "fireSupport": { … }, "period": 1 }
```

- **`target`:** the scoring's weights and memory.
  - New terms (`cost`, `armorThreat`) default to 0.
  - `reach: "beyond"` (*Armored thrust*) adds candidates two steps out.
- **`timing`:**
  - `mass`: today's rule.
  - `bait`: a showy share goes first. The main force launches once the strikes it suffered are estimated to be recharging, or after `wait`.
- **`method`:** `push { axes }` (today's *Steamroller*), `probe { … }` (today's *Recon in force*), `broad`, `pinAndFlank`, `bypass`, `feint`, `infiltrate`, `siege`.
- **`support`:** `bombard` (today's), `drone`, `airStrike`. At most one cast per decision.
- **`traits`:** `learns`, `adapts`. Both are off unless given.
- **`fit`:** how much the doctrine likes each situation feature, used when it's in a pool.

### Runtime (`crates/sim/src/ai/`)

- **The commander:** `Commander::{Scripted, Commanded { rng, doctrine: Commanded }}`.
  - `Commanded` holds the plan (phases or pool), the efforts (one per axis or front) and the memory.
  - `trait Doctrine` stays: the commanded one and the tests' fake are its two implementations.
- **Effort:** `enum Effort { Waiting, Probing{…}, Pushing(Push), … }`, one variant per method state. Each method's transitions live in `ai/method/<name>.rs`.
- **Memory** (`picture.rs` grows into it):
  - what it saw per sector, by role (infantry, MG, AT, armor);
  - its own losses per sector;
  - the strikes that hit its soldiers.
- **Wave entries:** a wave group's `from` may list several entries. The commander decides `lead` seconds ahead and reports `Column{entry}`. `mission/waves.rs::reinforce` reads that choice and doesn't write it.

### Reports and the map

- **New `Report` kinds:** `Fixing`, `Bypassing`, `Infiltrating{through}` (the sector they pass through, never the target), `Sieging`, `BroadFront`, `Setback`, `Shifting{from, to}`, `Exploiting`, `Column{entry}`.
- **The snapshot's intel** becomes a list of marks, so both an anvil and a hammer, or a decoy and the main force, show.
- **Radio:** the client has several hand-written lines per kind (`client/src/app/intelText.ts`).
- **Debrief:** `record.rs` keeps the doctrine chosen and why, for *How the enemy fought*.

### Wave generator

`attack.generate` replaces `waves`. Wave *n* is a pure function of the definition, the seed and *n*. That needs no new state and has no last wave. Points, and an objective that ends only on a loss, are out of scope.

## Order of work

Each step is one commit. Run `test:fast` and `lint` every time.

0. This plan, and M17 in the implementation plan.
1. **Golden baseline:** `harness battle` over seeds 1..20 on River town (example defense and `--respond`), Hochdorf and Linthal, with `--ledger`.
2. **Refactor, same behavior:**
   - The slot schema.
   - `Commander::Commanded` with `Effort`.
   - `push` and `probe` taken from today's code.
   - A hash that covers every effort.
   - **Gate:** the goldens are identical.
3. **Memory and scoring:** roles, pain, strikes suffered, and the typed scoring terms, with weights 0 so the goldens hold.
4. **Phases and pool:** the mission's `doctrines`, `fit`, the snapshot's intel marks, the new reports, radio lines and map marks.
5. **Methods, batch 1:** *Hammer and anvil*, *Armored thrust*, *Broad front* (on Hochdorf, retuned).
6. **Methods, batch 2:** *Feint*, *Cooldown hunter*, *Siege*, *Infiltrator*.
7. **Traits:** `learns`, `adapts`.
8. **Support and entries:** drone, air strike, wave entries.
9. **Wave generator,** the endless test mission, `harness battle --ai`, and the debrief section.
10. **Docs:** architecture §4.7, the content README, the ideas moved to implemented-ideas, and CLAUDE.md.

## Verification

- **Steps 2 and 3:** the golden battle outputs are byte-identical. The user runs `test:determinism` (the hash layout changes), `test:river` and `test:slow`.
- **Each new method** gets unit tests with `TestWorld`: its transitions, and every command accepted. It also gets a slow test that its reports are true. A defense that reads them must hold more seeds than a spread defense, as in `tests/commander/reading.rs`.
- **The endless test mission** over 20+ waves (`harness battle --ai`): the methods vary, every pick has a reason, and the targets spread.
- `harness profile` on Hochdorf keeps the tick within 12 ms.
- **Client:** screenshots of the marks and the radio lines. `test:e2e` for the snapshot and the debrief.
