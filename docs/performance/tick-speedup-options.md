# Making the tick faster on large maps: options

Large maps (1.3 M cells and more) with 5,000 agents or more bring the tick near its budget: 12 ms in WASM, or 12.5 ms between ticks at 4×. This page asks three questions: where a tick on Hochdorf goes, what work the tick does that it doesn't need to, and whether the pipeline can run on several threads. It ends with options, in the order to try them. Options 1–3, A and B are built (December 2026): see *As built* at the end for what changed and what each measured.

See [m13-hochdorf.md](m13-hochdorf.md) for the map, the mission and the fixes already made (flow fields built in slices, escape fields repaired locally, crossable borders from a list).

## How it was measured

```
cargo run -p harness --release --features profile -- profile --content content --mission content/missions/hochdorf/hold.json --defense content/missions/hochdorf/hold.example.json --seeds 42..42
```

Seed 42, Hochdorf's *Hold the line* with its example defense: 42,600 ticks (35 minutes), up to 4,520 agents. Native, i7-8700K, one thread.

The machine was busy during this run (another cargo build held the build lock at the start). The mean tick was 6.4 ms, against 4.3 ms in the M13 measurement, so read the times below as high; the shares match M13's. Several of the worst ticks (33–41 ms) were in systems that are otherwise flat: `move_agents` took 34 ms in one tick and about 1 ms in the others. That's most likely the process being descheduled, not the code. Profile again on a quiet machine before chasing them.

## Where a tick goes

| System | Share | Mean per tick | Grows with |
|---|---|---|---|
| `vision::update` | 28 % | 1.82 ms | squads and seated soldiers × sight area |
| `movement::move_agents` | 16 % | 1.05 ms | agents |
| `behavior::steer` | 13 % | 0.85 ms | agents |
| `behavior::update_agents` | 12 % | 0.79 ms | agents, buildings |
| `behavior::update_squads` | 12 % | 0.75 ms | squads, buildings |
| `movement::flow_fields::update` | 8 % | 0.49 ms | map cells (fixed work per tick) |
| `spatial::rebuild` | 6 % | 0.38 ms | map area |
| the other 21 systems | 4 % | | |

Seven systems take 96 % of the tick. Most of that grows with the agents. Some of it grows with the map, or repeats work whose result hasn't changed.

## Work the tick doesn't need

### 1. The spatial hash clears a map-sized grid every tick

`SpatialHash` has one bucket per cell over the whole map. The cell is the widest separation query: two of the largest bodies plus the gap, 2 × 1.5 + 0.3 = 3.3 m (the vehicles set it). On Hochdorf that's about 470,000 buckets. Every `rebuild` clears them, turns the counts into offsets, and copies the offsets: three passes over about 1.9 MB, to sort about 4,500 entries. `rosters::rebuild` does similar work per agent and costs 0.05 ms, against the hash's 0.38 ms, so most of the hash's cost is the map.

Ways out: larger cells (about 8 m gives 6× fewer buckets, and each query checks a few more entries), or sort the entries by cell index and find a row's entries by binary search, with no grid at all. Either changes the order in which `separation` adds up its neighbors, so the rounding changes: state hashes and replays change, behavior doesn't.

### 2. Occupancy twice, arrivals three times

- `Occupancy::new` runs in `update_squads` and again in `update_agents`. Each run allocates a `Vec<bool>` of seats for every destructible: 2,679 on Hochdorf, so about 5,400 small allocations per tick. Seat offsets fixed at map load and one flat array would need none; buildings without soldiers could be skipped.
- `Arrivals::new` runs in `update_squads` and in `steer`, and `arrival::shares` in `update_agents`. As far as the code shows, their inputs don't change in between: orders are applied at the start of the tick, rosters rebuilt at the end, zones change only through orders, and the shares read neither squad states nor positions. Built once in `pipeline.rs` after `orders::apply` and passed to the three systems, the result is the same. (Check that `Arrivals`' slots don't read the squad state before moving it.)

How much of `update_squads`' 0.75 ms these take isn't measured; a `profile::span!` around each would tell.

### 3. Vision recasts sight that hasn't changed

The fog is rebuilt from nothing every `VISION_PERIOD` (4 ticks): `next` is cleared, every squad casts into it, and it replaces `current`. A squad that stands still casts the same shape every time. Most squads stand still: the defense at its posts, garrisons (one eye per seated soldier, deduplicated by sight cell), and attackers stopped in contact. With 150 m of sight a cast has a radius of 37 sight cells and visits about 4,300 of them, each with a `blocks` lookup.

What an eye sees is a function of its side, its sight cell, its radius and the sight grid. Kept as a bit window of (2r + 1)² bits (about 700 bytes), it can be ORed into `next` row by row (75 rows of a few words) instead of cast again. The cache entry stays valid until a `MapChanged` touches its window; entries not used in a period are dropped. About 1,000 cached eyes take about 1 MB. The fog it produces is identical, so the state hash doesn't change.

### 4. Every map change makes every flow field of its class stale

Already in M13's "Still open": a sandbag built anywhere makes every field of that movement class stale, so dozens of full-map fields are rebuilt in slices, keeping `flow_fields::update` at 8 % of the tick and delaying new fields. A field only needs rebuilding if the change lies within its reach: if the cost the field has at the changed cells is less than what is left of its search, or simply if the changed area lies inside the field's reached region.

## Can the pipeline run on several threads?

### What can be split

Inside systems, not between them. Running whole systems side by side gains little (most of them depend on the one before) and breaks the rule that `pipeline.rs` reads as the tick, top to bottom.

| System | Split by | Same result in any order? |
|---|---|---|
| `move_agents` | agent | yes: it reads start-of-tick positions from the spatial hash and writes only its own agent; its doc comment already says so |
| `steer` | agent (plans built first) | yes: each agent reads its squad's plan and writes itself |
| `vision::update` | eye | yes, if each thread fills its own bits and they're ORed together: OR doesn't care about order |
| `update_squads` | squad | yes, if each squad returns its next state and events, and they're applied in squad order |
| `flow_fields::update` | field | yes: fields are independent (several built at once) |
| `update_agents` | — | no: claiming seats and cover posts depends on who goes first |
| `combat::fire` | — | no: every shot draws from `World.rng` in turn (2 % of the tick; leave it) |

That's about 70 % of the tick. By Amdahl's law: about 2.1× faster on 4 threads, about 2.6× on 8. Determinism holds if every split loop writes only its own slot and every merge is in a fixed order (or order-free, like OR). A `parallel` feature with a serial fallback, and a test that both give the same state hash every tick, keeps it honest.

### What it costs

- **Native and Electron:** rayon behind the feature. Electron can either serve the page with the headers below, or run the native sim (a Node addon in a worker thread); `test:determinism` already holds native and WASM to the same hashes.
- **The browser:** WASM threads need `SharedArrayBuffer`, which needs the page cross-origin isolated (COOP/COEP headers). The architecture avoided that on purpose ([architecture.md](../architecture.md), Transport: "works on any host, including itch.io"). They also need a nightly toolchain that builds `std` with atomics and bulk memory, and `wasm-bindgen-rayon` to start the thread pool from the worker. This is a decision about where the game is hosted, not only a code change.

## Options, in the order to try them

| # | Option | Expected gain | Cost | Replays |
|---|---|---|---|---|
| 1 | Occupancy and arrivals once per tick; no map-sized grid in the spatial hash | 0.5–0.8 ms per tick (8–12 %) | small | the spatial hash change moves hashes; the rest doesn't |
| 2 | Cache the sight of eyes that haven't moved (§3) | vision from 1.8 to 0.5–0.8 ms | medium | unchanged (identical fog) |
| 3 | Build the WASM with SIMD (`-C target-feature=+simd128` in `scripts/build-wasm.mjs`) | unknown, perhaps 0–15 %; one build and `npm run perf` to find out | trivial | should be unchanged; `test:determinism` checks |
| 4 | Rebuild only the flow fields a change can reach (§4) | most of the 8 %, and shorter waits for new fields | medium | unchanged |
| 5 | Threads inside the hot systems, behind a `parallel` feature | 2–2.6× on what's left | large, and the hosting question above; desktop first | unchanged if done as described |

Options 1–3 together should take 30–40 % off the tick without changing how the game plays. Measure after each.

## Beyond Hochdorf: larger maps, more agents, a deeper simulation

The options above make today's tick cheaper. Today's sim keeps up: in the browser at 4× it steps 80 ticks/s at 3–7.5 ms per step on Hochdorf (December 2026, [render-speedup-options.md](render-speedup-options.md)); the frame rate is lost in the drawing. Maps several times larger, 10,000 agents and more, and more work per agent need changes in how the work grows. Two things grow:

- **With the agents:** vision, movement, steering, behavior. Threads and doing less per agent (B, C) help here.
- **With the map's cells:** flow fields (5 bytes per cell per field, a full-map search per field), the spatial hash, escape fields, the fog. On a map four times Hochdorf's area, 60 fields would take 1.5 GB, and a field would take 4 s to build. Splitting the map into chunks (A) helps here.

### A. Paths in chunks

Split the map into chunks (for example 32 × 32 cells, 64 m) and link neighboring chunks where their shared edge can be crossed. A goal gets a coarse field over the chunks (a few thousand nodes, not a million cells), and a fine field only in the chunks its squads stand in or pass through, built when a squad first enters them. A squad follows the fine field where there is one, else the coarse field toward the next chunk.

- Build time and memory grow with the chunks in use, not with the map: a squad given a new order moves in the next tick, not a second later (M13's "field latency").
- A map change makes stale only the fine fields of the chunks it touches, and the coarse field if it changes whether a chunk edge can be crossed (§4 above, solved by the structure).
- Paths differ slightly from today's exact fields: a path through two chunks may be a little longer. Hashes and replays change, and balance needs checking (`test:slow`, `test:river`).

The escape fields and the fog can be stored per chunk in the same way: only chunks with something in them are allocated and cleared.

### B. Level of detail over time

Most agents are in no hurry: the defense at its posts, garrisons, reserves, columns marching far from any enemy. An agent whose squad has no enemy within sight plus a margin could steer and update behavior every second or fourth tick, staggered by agent index (each tick a quarter of them), and move every tick on the last velocity. Squads in contact stay at every tick. The schedule is fixed by the tick and the index, so it stays deterministic. The gain depends on how many agents are out of contact. In *Hold the line* that's most of the attackers on their way in and much of the defense, so perhaps 30–50 % off `steer` and `update_agents` in a typical minute; a span counting the agents skipped would show it. Behavior changes a little (reactions up to 3 ticks later out of contact), so balance needs checking.

### C. Threads: by agent, not by region

The table above splits the hot systems by agent (or eye, or field): each thread writes only its own slots and merges in a fixed order, so the result doesn't depend on the number of threads. Splitting the map into regions with a thread each looks natural but isn't needed. Agents cross region borders, shots and sight reach across them, and the merge at the borders is where determinism breaks. Regions pay off for memory (A), not for threads.

Where threads run:

1. **Desktop first:** the sim native in Electron, as a Node addon (napi-rs) in a worker thread, with rayon behind the `parallel` feature. Native code also gets the CPU's own SIMD, and needs no cross-origin isolation. `test:determinism` already holds native and WASM to the same hashes.
2. **The browser later:** WASM threads (`SharedArrayBuffer`) need cross-origin isolation, a nightly toolchain and `wasm-bindgen-rayon`. Whether the hosts the game ships to can send the isolation headers has to be checked first (itch.io has an opt-in setting for `SharedArrayBuffer`, to be confirmed).

### In order

1. Options 1–3 above: cheap, no change in play.
2. A, paths in chunks: what makes larger maps possible at all (memory, field latency).
3. B, level of detail over time: more agents per millisecond, and room for more work per agent.
4. C, threads, desktop first: 2–2.6× on what's left; with A and B in place, a parallel split has less to split.

## Frame pacing in the worker

Separate from what a tick costs. At 4× the worker has 12.5 ms per tick, and at the peak of this run the worst tick of most minutes was 14–17 ms. When a step runs long the schedule falls behind, the next wake-up runs several ticks at once (up to `MAX_CATCH_UP`, 8), and snapshots arrive in bursts. The worker already measures `stepMs`. If it lowered the effective speed while `stepMs` stays above the tick interval, and the clock showed it (`4× (limited)`), the battle would run steadily slower instead of stuttering at the chosen speed.

## As built (December 2026)

Options 1–3, A (paths in chunks) and B (out of contact, less often) are in. Measured as above: Hochdorf's *Hold the line*, seed 42, its example defense, native, one thread, one run each on a quiet machine.

| Native, Hochdorf | Before | 1 + 2 | + A | + A + B (now) |
|---|---|---|---|---|
| Mean tick | 6.44 ms | 3.07 ms | 3.29 ms | 2.85 ms |
| Setup (`Sim::new`) | 189 ms | 189 ms | 500 ms | 514 ms |
| `vision::update` | 2.61 ms | 0.23 ms | 0.22 ms | 0.22 ms |
| `behavior::steer` | 0.64 ms | 0.32 ms | 0.43 ms | 0.31 ms |
| `behavior::update_agents` | 0.65 ms | 0.26 ms | 0.24 ms | 0.20 ms |
| `behavior::update_squads` + `arrivals` | 0.50 ms | 0.34 ms | 0.32 ms | 0.33 ms |
| `movement::flow_fields::update` | 0.55 ms | 0.54 ms | 0.62 ms | 0.27 ms |
| `spatial::rebuild` | 0.28 ms | 0.11 ms | 0.11 ms | 0.12 ms |
| Worst tick | 29.9 ms | 10.2 ms | 16.2 ms (tick 0) | 13.3 ms |

The "+ A" column is A before its last two fixes (plans kept when a change only makes ways cheaper; a plan's work counted in full); the last column has them. In WASM (`npm run perf`) the whole mission now steps at 3.38 ms mean (p95 4.5, p99 8.2), 7 ticks over 12 ms of 42,600; M13 measured 4.54 ms.

**1. Occupancy, arrivals, the spatial hash.** `Arrivals` is built once in `pipeline.rs` before `update_squads` and lent to it, `update_agents` and `steer`; after `update_squads` its slots are made again only if a squad's objective changed (it broke or rallied), and shares follow orders, which don't change mid-tick. `Occupancy` has entries only for buildings someone sits in. The spatial hash sorts its entries by cell and keeps one offset per row, no map-sized grid; the visit order is the same as before, so the sums are too. No replay changed.

**2. Kept sight** (`vision::sightlines`): as proposed. The largest single gain: vision went from 40 % of the tick to 8 %. The fog is identical; a test runs two worlds side by side, one forgetting every cast, through a move and a blown house.

**3. SIMD** (`scripts/build-wasm.mjs`, `--no-simd` to compare): no measurable gain, 3.37 against 3.38 ms mean, with the same agents minute by minute. `test:determinism` passes on the SIMD build. It costs nothing to keep (every current browser and Node have simd128); it can go if a target lacks it.

**A. Paths in chunks** (`movement::chunks`, `crossings`, `route`; architecture §4.8). Maps up to 65,536 cells are one chunk, so River town's fields are the exact whole-map fields of before: its battles are identical with B turned off (`harness battle` over seeds 1–8 against the old build). On Hochdorf, chunks are 16 × 16 cells: measuring both classes' crossings took 0.7 s at load with 32-cell chunks, 0.5 s with 16, and 0.3 s once a chunk of one ground skips the search. What A brings is not tick time but what M13 left open:
- *Field latency.* A new order's plan is a search over about 21,000 nodes (about 2 ms), and the fine fields where its squad stands take a fraction of a millisecond each: the squad moves the next tick, not a second later.
- *Memory.* A route keeps fine fields only where its squads are and are heading (a test squad crossing a 50-chunk map never had more than 4), 1.6 KB each, instead of 6.4 MB per field.
- *Stale churn.* A change makes stale only the fine fields round it, and plans only when a crossing came or went or a way within a chunk got dearer. Replans took 8 ms over the whole battle.
- *Paths.* A route can't loop and reaches the goal from every cell the exact field does (tests walk every cell of test maps at several chunk sizes); it's at most 4 % longer on open ground and about 12 % round water, in the worst cell.
- *Cost.* Setup is about 0.3 s more on Hochdorf (each class's crossings, measured over every chunk; 8-way distance where a chunk is all one ground). Steering reads a chunk's field per cell, a little dearer than one field.

**B. Out of contact, less often** (`behavior::Cadence`, `behavior.json`'s `outOfContact: { every: 4, margin: 50 }`). As proposed, plus: a squad whose order or state changed this tick is in contact for that tick, so it reacts at once (a new order, arriving, breaking); and a soldier who steers every 4 ticks turns 4 ticks' worth at once. `steer` −28 %, `update_agents` −18 %, for 0.07 ms of contact checks (each pair of enemy squads once). Weapons with long reach keep most of the front in contact (rockets 450 m), so the gain is mostly on the way in and in reserve. It changes play a little: River town's eight seeds keep 5 wins and 3 losses, with different medals. `every: 1` turns it off.

**Still open.**
- `behavior::arrivals` (0.28 ms) rebuilds every holder's share and slots each tick from inputs that rarely change; kept between ticks and redone on a change of orders, rosters or the map, it would be nearly free.
- A tick where a large map change re-measures many chunks, or a plan coincides with fine builds, can still take 9–10 ms in `flow_fields::update` (one tick in the run, 13.3 ms in all; every other tick but the first stayed under 12 ms).
- `move_agents` is now the largest system (28 %): threads (C) are what's left for it.
- Balance after B: `test:slow`, `test:river`, `test:balance`.
