# Making the battlefield draw faster: options

On Hochdorf at 4× the frame rate falls to 25–40 fps (20 in playtests), while the sim keeps up. This page records where a frame goes, which layer costs what, and the options, in the order to try them. Options 1 and 2 are built (December 2026): a frame costs a third of what it did, and the battle holds 60 fps at 4× ([As built](#as-built-options-1-and-2)).

## How it was measured

The built client (`client/dist`, served by `npm run preview -w client`) in headless Chromium on the GPU (`--use-angle=d3d11 --enable-gpu --ignore-gpu-blocklist`): Hochdorf's *Hold the line*, seed 42, Load example defense, the assault at 4×, the frame meter (F2) read every 10 s. 1920 × 1080, device pixel ratio 1, quality High (antialiased). The machine: Intel UHD Graphics (integrated), ANGLE on Direct3D 11. Main-thread CPU profiles through the DevTools protocol; a Chrome trace for the GPU process.

To rank the layers, a throwaway build hid layers by name (`?hide=terrain,…`), with Chromium's vsync off (`--disable-gpu-vsync --disable-frame-rate-limit`) so the frame rate shows headroom past 60.

## Where a frame goes

**The sim isn't the problem.** At 4× the worker steps 80 ticks/s at 3–7.5 ms a step (2,000–4,500 agents), within the 12.5 ms between ticks.

**The page's main thread is half idle; the GPU is full.** The trace: the GPU process's main thread is 87 % busy running WebGL commands, the page's main thread 51 %. Our layers' updates (`draw`) take about 1 ms a frame, except when the fog repaints.

| Run (1080p, the first minute of the assault) | fps |
|---|---|
| High, vsync on | 40–48 (60 is the cap) |
| Low (no antialiasing), vsync on | 60 |
| High at 960 × 540, vsync on | 60 |
| High, vsync off | 39–49 |
| … without `terrain` (the map's drawing) | **210–290** |
| … without the overlays (territory, objective, deployment, zones, approaches, intel, reach, symbols) | 54–61 |
| … without the agents, markers, vehicles, mounts, assets | 43–49 (no change) |
| … without the fog | no change, except its spikes |
| … without the map's clip mask | no change |

**The map's drawing takes about 80 % of every frame.** A frame costs 20–26 ms with it and 3.4–4.7 ms without. Hochdorf's drawing has 540 area fills, 748 strokes and 611 dashed strokes (each dash its own piece). The layer also draws 2,679 buildings, each its own `Graphics` with a fill and a stroke, and 125 labels. All of it is triangulated vector geometry, redrawn every frame with 4× multisampling. Zoomed out, the whole map is in view: thousands of small triangles, the worst case for multisampling on an integrated GPU. Low quality or a quarter of the pixels brings it back under 16.7 ms, so it is fill and multisampling, not the triangle count alone.

**The fog's repaint stalls the main thread.** On Hochdorf the veil is 3,072 × 1,660 texels (1 m per texel), 20 MB of RGBA. Whenever the fog changes, `FogVeil.paint` blurs and upsamples it on the CPU and uploads all 20 MB. In the busy minutes the frame meter shows the fog layer at 6–32 ms per frame, averaged over 10 s. It is 15 % of the main thread's profile (`upsampleColumns`, `findRanges`, `blur`, `upsampleRows`).

**Pixi rebuilds its instruction list every frame.** Something in the scene changes structure each frame, so Pixi rebuilds and re-batches the whole stage, the map's static geometry included (`_buildInstructions` 15 %, `break` 9 % of the main thread, plus `bufferSubData`). It's CPU, not the bottleneck now, but it will be once the GPU side is fixed.

**The agents cost almost nothing.** 4,500 dots in a `ParticleContainer` don't register. There's room for many more.

## Options, in the order to try them

| # | Option | Expected gain | Cost |
|---|---|---|---|
| 1 | The map's drawing as cached tiles; rarely changing layers as their own render groups | frame 20–26 → about 4–5 ms; some of the overlays' 3–5 ms; no per-frame re-batching | medium |
| 2 | The fog's veil drawn by the GPU | the 6–32 ms stalls go; 20 MB less upload and texture memory | medium |
| 3 | A ceiling on the resolution | on a 150 % display, up to 2.25× fewer pixels | small |
| 4 | A render benchmark script | keeps 1–3 honest | small |

### 1. The map in tiles, the overlays in render groups

One change to how the layers are set up ([Renderer.ts](../../client/src/render/Renderer.ts), `showMap`), in two steps, measured one at a time: the tiles first, then the render groups.

A container with `isRenderGroup: true` keeps its own instruction list, which Pixi rebuilds only when something in the group changes. The stage then splits by how often its parts change:

| Part | Drawn as | Rebuilt when |
|---|---|---|
| The map's drawing and its buildings | cached tiles, one render group | a tile comes into view or a building falls |
| The labels | `Text` over the tiles | never |
| Territory, objective, deployment, zones, approaches | each its own render group | that layer changes |
| Effects, markers, agents, vehicles, flights, overlay | the root | every frame, cheap once the rest is out |

The overlays stay out of the tiles because they change at their own pace. Territory animates a sector changing hands (its wash, capture and flash), so baked into tiles it would redraw them for seconds at every capture. Zones change whenever the player edits one, and deployment and approaches show only in the briefing and prep.

Before the render groups: find which layer changes the stage's structure every frame. A render group helps only the layers that hold still.

#### The tiles

The drawing never changes, except when a building is destroyed. Draw it once into textures and show those:

- Square tiles of 512 px at power-of-two zoom levels (as a web map does). A tile is drawn the first time it's in view, with antialiasing, into a `RenderTexture`, a few tiles per frame at most. It stays in a cache, least recently used dropped first.
- Each frame draws the visible tiles of the level just above the current zoom, as plain sprites, without multisampling. Between levels a tile is scaled down by at most half, so it stays sharp. While a level's tiles are missing, the coarser level's tiles show, scaled, for the frames it takes to draw them.
- A destroyed building redraws the tiles it overlaps, so rubble is drawn into the tiles too.
- The labels can stay `Text` objects over the tiles (already textures), so they stay sharp at any zoom.

Zoomed out, Hochdorf is about 8 tiles; zoomed in, the screen's 12–20. Pixi's `cacheAsTexture` doesn't do this: it would be one texture of the whole map, 37,000 × 20,000 px at the closest zoom.

The other option is to keep the vector drawing but without multisampling (Low quality is 60 fps). Edges then look jagged, and the cost still grows with the map.

### 2. The fog's veil drawn by the GPU

Upload the sight grid instead of the veil: one byte per sight cell, 318 KB on Hochdorf (or the 40 KB bitset). A shader does what `FogVeil` does: a two-pass Gaussian blur into a small render texture at the sight grid's resolution, then the veil's color through the soft edge (`smoothstep`) when it's drawn, with linear or bicubic filtering for the upsampling. A repaint then costs one small upload. `FogVeil`'s look carries over: σ 6 m, a 4 m edge, `FOG` and `FOG_ALPHA`.

A smaller step, if the shader waits: repaint only the band of rows whose fog changed, and upload only that band.

### 3. A ceiling on the resolution

Quality High renders at the device's pixel ratio. On a Windows laptop at 150 % scaling that's 2.25× the pixels measured here, which fits the 20 fps seen in play. A ceiling (High at most 1.5×), or lowering the resolution while the frame rate stays under 45, holds the frame rate on large displays. Option 1 makes this matter less.

### 4. A render benchmark script

The measurement above was a scratch Playwright script. As `scripts/perf-render.mjs` (like `scripts/perf.mjs` for the tick), it would print the frame meter per 10 s for a mission at 4×. With vsync off it measures the headroom, not the cap.

## What it should come to

With 1 and 2 the frame on Hochdorf should cost 4–6 ms on this GPU instead of 20–26 ms, and not stall when the fog changes. The agents and effects then take most of the frame, and they scale well.

## As built: options 1 and 2

Measured as above, the old and new builds back to back on the same machine (an hour of GPU load had warmed it; the old build's numbers are a little lower than at the top of the page).

| Hochdorf at 4×, 1080p, High | Before | After |
|---|---|---|
| fps, vsync off, minute 1 | 38–45 | 114–139 |
| Frame, vsync off | 22–27 ms | 7–9 ms |
| fps, vsync on, minutes 0–4 (the peak) | 25–48 | 58–60 |
| Fog layer, worst 10 s mean | 32 ms | 0.5 ms |
| Pixi's render (CPU), vsync on | 4–7 ms | 1.2–3 ms |
| Main thread busy | 51 % | 30 % |

- **Tiles** (`tiles.ts`, `MapTiles.ts`): 512 px, levels at 2^level px per meter; the level shown is the first at least as dense as the screen. The base level (the whole map within 2,048 px, 6 tiles on Hochdorf) is drawn when the map is shown and stays under the others while they're drawn, 4 per frame, nearest the middle first; while the level changes, the previous level's tiles stay too. Each tile is drawn into one shared multisampled texture and copied into its own (a multisampled texture per tile would take 4× the memory), with mipmaps, so a tile shrunk toward half its size keeps thin lines even. 128 tiles kept besides the base (1 MB each). A destroyed building marks its tiles stale; they're drawn again as they come into view. The labels stay `Text`.
- **Fog** (`fogVeil.ts`, `FogLayer.ts`): when the fog changes, its hidden cells go up as one RGBA texel per sight cell (1.3 MB on Hochdorf), are blurred rows then columns into a field the size of the grid, and the veil is painted from the field into a texture of 2 texels per cell (2 m; 5 MB on Hochdorf), which a sprite shows. A first version painted the veil on screen every frame: 16 reads per pixel, about 1.5 ms a frame at 1080p on this GPU, so it moved into the repaint. Painted at 2 m instead of the old 1 m, the edge looks the same (screenshots differ by a pixel along line edges, nowhere along the fog).
- **Render groups:** the terrain, structures, territory, objective, deployment, zones and approaches. Which layer made the stage rebuild every frame wasn't found; with the heavy parts out of it, rebuilding the rest no longer shows in the profile.
- **What a frame costs now:** with the map hidden the frame is 3.5–6.5 ms, with it 7–9 ms; the rest is the overlays and Pixi itself. Options 3 (a resolution ceiling for large displays) and 4 (a benchmark script) are still open.

