# Performance on a large map: Linthal (M13)

Linthal is the second large map: 3,072 × 1,700 m, so 1,536 × 850 = 1.31 M cells, the Linth valley from Linthal to Hätzingen with hills on both sides. Its *Hold the line* mission reaches about 3,800 agents. Measured as for Hochdorf ([m13-hochdorf.md](m13-hochdorf.md)): seed 42, the example defense (103 squads, 864 soldiers), 30 s of prep, the 20-minute assault, 16 waves and 3,396 attackers.

## The tick

`npm run perf -- content/missions/linthal/hold.json --defense content/missions/linthal/hold.example.json`:

| WASM, Linthal *Hold the line* | |
|---|---|
| Setup (`Sim::new`) | 628 ms |
| Peak agents | 3,773 (minute 15) |
| Step: mean / p95 / p99 | 3.62 / 7.06 / 8.26 ms |
| Worst step | 32 ms (minute 2, 1,446 agents) |
| Ticks over 12 ms | 87 of 24,600 (0.35 %): 81 of them in the first two minutes |
| Snapshot (defender's view): mean / worst | 0.29 / 38.6 ms |

The steady tick is under a third of the budget at the peak. The spikes are the opening: the whole defense walking to its zones while the first waves and the probes ask for their flow fields, as on Hochdorf.

## Building the map

The map's slopes are a few very large hills (the valley's tiers, drawn 300 m past the map's edge). Building them showed that turning a polygon into cells tested every cell center against every edge: a large, curved hill at the contour lines' 1 m resolution cost about 20 s. `raster::cells_inside` now fills row by row (each edge's column found with the same expression, so the cells are the same for every map, which a test pins down). `harness map check` on Linthal went from 207 s to 10 s; the other maps build byte for byte as before. What's left is mostly the contour lines of the big hills, which is why Linthal keeps four tiers.
