# Performance on a large map: Linthal (M13)

Linthal is the second large map: 2,048 × 1,134 m, so 1,024 × 567 = 0.58 M cells, the Linth valley from Hätzingen down to Linthal with hills on both sides and closing it past Linthal. Its *Hold the line* mission reaches about 4,000 agents. Measured as for Hochdorf ([m13-hochdorf.md](m13-hochdorf.md)): seed 42, the example defense (85 squads, 708 soldiers), 30 s of prep, the 21½-minute assault, 22 waves on two fronts.

## The tick

`npm run perf -- content/missions/linthal/hold.json --defense content/missions/linthal/hold.example.json`:

| WASM, Linthal *Hold the line* | |
|---|---|
| Setup (`Sim::new`) | 208 ms |
| Peak agents | 4,009 (minute 17) |
| Step: mean / p95 / p99 | 2.92 / 5.13 / 6.48 ms |
| Worst step | 14 ms (the first tick, as the whole defense deploys) |
| Ticks over 12 ms | 1 of 26,400 |
| Snapshot (defender's view): mean / worst | 0.19 / 7.1 ms |

The steady tick is under half the budget at the peak; the map has under half the cells of Hochdorf's, so flow fields and vision cost less.

## Building the map

The map's slopes are a few very large hills (the valley's tiers, drawn a few hundred meters past the map's edge). Building them showed that turning a polygon into cells tested every cell center against every edge: a large, curved hill at the contour lines' 1 m resolution cost about 20 s. `raster::cells_inside` now fills row by row (each edge's column found with the same expression, so the cells are the same for every map, which a test pins down). `harness map check` on the first, 3 km Linthal went from 207 s to 10 s; the other maps build byte for byte as before. What's left is mostly the contour lines of the big hills, which is why Linthal keeps four tiers; at 2 km it checks in about 3 s.
