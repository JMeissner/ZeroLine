# Performance on a large map: Hochdorf (M13)

Hochdorf is the first large map: 3,072 × 1,660 m, so 1,536 × 830 = 1.27 M cells (River town has 64,000). Its *Hold the line* mission reaches about 4,500 agents. This page records what that costs per tick, what was slow, why, and what changed.

## How it was measured

- **WASM** (what the browser's worker runs): `npm run perf -- content/missions/hochdorf/hold.json --defense content/missions/hochdorf/hold.example.json` (`scripts/perf.mjs`) runs the whole mission in Node from the built `sim.wasm`. It places the example defense, preps for 30 s, then runs the 35-minute assault. Each tick it times the step and the defender's snapshot (what the client draws). `--scale 2` doubles every wave, for the stress test.
- **Native, per system:** `cargo run -p harness --release --features profile -- profile …` (same arguments as `battle`) times each system of `pipeline.rs`, through `sim::profile::span!`. The `profile` feature is off in every other build, and nothing in the simulation reads it. The output lists the totals and the worst ticks, each with its three most expensive systems.
- **Setup:** seed 42; Hochdorf's example defense (125 squads, 925 soldiers, 23 structures); 16 waves, 3,820 attackers. Few soldiers die, so the count climbs to the peak and stays there.
- **Machine:** Intel i7-8700K (3.7 GHz, 12 threads), Windows 10, Node 26. The tick runs on one thread.

Budget (architecture §7): a tick takes at most 12 ms in WASM at 3,000 agents, so the game can run at 4× (80 ticks/s).

## Results

| WASM, Hochdorf *Hold the line* | Before | After |
|---|---|---|
| Setup (`Sim::new`) | 4,946 ms | 390 ms |
| Peak agents | 4,532 | 4,546 |
| Step: mean / p95 / p99 | 4.54 / 5.51 / 6.18 ms | 4.54 / 6.61 / 7.36 ms |
| Step at the peak (minutes 20–35): mean | 5.0–5.5 ms | 4.8–6.0 ms |
| Worst step | 212 ms | 44 ms (one tick); otherwise ≤ 17 ms |
| Ticks over 12 ms | 216 of 42,600 (0.51 %) | 24 (0.06 %): 19 of them in prep, while the whole defense deploys at once |
| Snapshot (defender's view): mean / worst | 0.28 / 5.8 ms | 0.24 / 5.0 ms |

The steady tick was never the problem. At 4,500 agents it costs under half the budget, scaling about linearly with agents, as on River town. The problem was spikes of 50–210 ms, a few hundred times per battle. A 200 ms tick freezes the battle for four ticks at 1×; at 4× the clock falls behind.

**Where a steady tick goes** (native, after; the share of 42,600 ticks):

| System | Share | Mean per tick |
|---|---|---|
| `vision::update` | 26 % | 1.09 ms |
| `movement::move_agents` | 23 % | 0.98 ms |
| `behavior::steer` | 13 % | 0.53 ms |
| `behavior::update_agents` | 11 % | 0.45 ms |
| `behavior::update_squads` | 10 % | 0.43 ms |
| `movement::flow_fields::update` | 9 % | 0.39 ms |
| `spatial::rebuild` | 6 % | 0.24 ms |
| everything else | 3 % | |

Native and WASM costs are about the same here (4.3 and 4.5 ms mean).

### Stress: twice the waves

`--scale 2`: 7,640 attackers in 16 waves, plus the 925 defenders. WASM, after the fixes:

| Time | Agents | Step mean | p95 | Worst | Ticks over 12 ms |
|---|---|---|---|---|---|
| 0–2 min (prep, wave 1) | 2,133 | 3.5 ms | 4.5 ms | 15.7 ms | 22 |
| 8–10 min | 5,741 | 5.4 ms | 5.8 ms | 8.4 ms | 0 |
| 12–14 min | 7,907 | 7.2 ms | 7.9 ms | 10.9 ms | 0 |
| 18–20 min (the peak, the fighting) | 8,220 | 11.5 ms | 13.9 ms | 20.2 ms | 569 |
| 32–34 min | 8,136 | 7.8 ms | 8.8 ms | 11.3 ms | 0 |

Peak 8,350 agents; over the whole battle the step averages 7.8 ms (p95 11.7, p99 13.0, worst 22 ms), and 3.3 % of ticks are over budget, all in the minutes of heavy fighting. The steady tick costs about 1.1–1.4 ms per thousand agents. The budget holds up to about 7,000–8,000 agents, more than twice the 3,000 it was set for; past that, the tick is linear in agents (vision, movement, steering) rather than in the map's size.

## The causes, and the fixes

### 1. Flow fields built in one tick (the 50–210 ms spikes)

**Cause.** A flow field is a search over every cell of the map (Dial's algorithm). On River town that's 64,000 cells and about 2 ms; on Hochdorf 1.27 M cells and 40–50 ms native. A field was built in the tick a squad first needed it, so two or three new orders (or a wave whose squads head for new zones) meant a 100–150 ms tick. The worst ticks were all `movement::flow_fields::update`.

**Fix.** A field is now built with a fixed amount of work per tick (`WORK_PER_TICK`: 60,000 cells, about 4 ms), one at a time: first the fields a squad is waiting for, in key order, then the stale ones, most-used first. `flow_field::Build` is the same algorithm, but it can stop after any cell and carry on next tick, and the order it visits cells in doesn't depend on where the work was cut. A field built in slices is identical to one built at once (a test checks this), so replays stay deterministic. Finishing a build costs nothing, because the field keeps the build's padded arrays. Starting one costs one pass over the grid, so a start that doesn't fit in the rest of the tick waits for the next.

**What it costs.** On Hochdorf a new field takes about a second of game time. A squad given a new order waits that long before it moves, and longer if several fields are queued. A squad whose field went stale keeps following the old one. On River town a field still takes about a tick.

### 2. Escape fields rebuilt on every map change (30 ms per change)

**Cause.** Each movement class has an escape field (how to get off ground it can't stand on), built by a breadth-first search over the whole map. Every `MapChanged` that touched a class rebuilt it from scratch: a sandbag built, a building falling, a bridge blown. That's about 15 ms per class on Hochdorf.

**Fix.** `Escape::repair` recomputes only within 16 cells of the change. It searches from the passable cells there and from the ring of cells around that window. A ring cell's distance can't have changed if it's under 16: a nearer passable cell would have to lie on its way, inside the window. If a ring cell is further than that (deep water), the whole field is built again. The result equals a full build (a test checks both cases).

### 3. Crossable borders rescanned over the whole grid (42 ms per change)

**Cause.** `territory::update` recomputed which sector borders can be crossed after every map change. It scanned all 1.27 M cells three times: once for walking, once for each movement class.

**Fix.** `Sectors` lists the touching cell pairs once at load (the sector grid never changes, about 15,000 pairs on Hochdorf), and crossability checks only those. 42 ms → under 0.5 ms.

### 4. Setup (5 s)

**Cause.** `Sim::new` built the flow fields for every squad of the placed defense at once: 48 zones, each a full-map field.

**Fix.** It now does one tick's worth of building, like any tick (fix 1). The rest follows in the first seconds of prep. 4.9 s → 0.4 s.

### In the browser

The built client played the mission in headless Chromium: missions, briefing, prep, the example defense, then the assault at top speed. It kept up about 41 ticks/s (about 2×) at 2,500–3,000 agents, with no errors. Headless Chromium draws with a software renderer, so this measures the drawing more than the simulation, which needs about 5 ms a tick (200 ticks/s). The frame rate on a real GPU at the peak is still to be measured in a playtest.

## Still open

Field latency, field memory and stale churn are answered by paths in chunks (December 2026): see [tick-speedup-options.md](tick-speedup-options.md), *As built*.

- **Field latency on large maps.** One field takes about a second; when many are needed at once (the defense deploying, a large wave), the last squad waits longer. Ways out: build several fields together for squads with nearby goals; stop a field's search once it has reached every squad that needs it; or a coarser field over sectors with a fine one near the goal.
- **Field memory.** A field takes 5 bytes per cell: 6.4 MB on Hochdorf. With about 60 fields at the peak, that's a few hundred MB of WASM memory. A u16 cost (enough for these distances) would make it 3 bytes per cell.
- **Stale churn.** Any change in the cost of a cell (a sandbag built or destroyed) makes every field of that class stale, wherever it is. On Hochdorf that's dozens of full-map rebuilds per change. Spread over ticks it no longer spikes, but it keeps `flow_fields::update` at about 9 % of the tick and delays new fields. A field only needs a rebuild if the change lies within its reach (a cost below the changed cells' cost).
- **Prep start.** 19 ticks over budget in the first two minutes, from starting the defense's builds back to back. That's in prep, before the battle, at 1×.
