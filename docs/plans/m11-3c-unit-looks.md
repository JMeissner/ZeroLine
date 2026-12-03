# M11.3c: Unit markers, vehicle sprites and the massing marker

## Context

Three things on the battlefield read badly before the art pass (M11.3):

1. **Every soldier is the same dot.** `AgentLayer` draws one round texture for every agent, tinted by side and visual state (`render/dots.ts`) and sized by the unit's `radius`. Every infantry unit has `radius: 0.4`, so you can't tell an MG team from a rifle squad or an AT team. The light armor is just a bigger dot (1.5 m).
2. **Armor has no visible facing.** The sim already keeps a `heading` per agent (`forces/agents.rs`). `behavior::steer::turn` turns it toward the wanted velocity, at one rate for every unit (`movement.json` `steering.turnRate: 4.0` rad/s, about 230°/s). The heading isn't in the snapshot, though. A hull sprite would also snap around at foot-soldier speed and swing at every small slot correction. `Combat.aims` knows each soldier's target (`Aim::Engaging { target }`), so where a turret points can be worked out from it.
3. **The massing warning is out of place.** `IntelLayer` draws a broad, translucent, pulsing, dashed arrow in meters (shaft 10 m, head 26 m), and a 20 m ring at the staging point. Its size is in meters, so it grows with zoom: the shaft is 27 px wide at the whole-map zoom (about 2.7 px/m on River town) and 120 px at the closest zoom. Every other mark on the map is drawn in screen pixels: strike telegraphs (`StrikeLayer`), labels and approach arrows. The arrow doesn't match the flat map style either. The same arrow is drawn for an attack, and `DebriefLayer` draws massing marks as well.

   *Assumption:* the "massing warning icon" in *Hold the line* is this arrow and ring, the only massing mark drawn in play.

## Decisions

1. **The client decides how a unit looks.** The client knows each agent's unit already: the agent's squad slot gives its squad, the squad gives its unit index, and the catalog gives the unit's id. A table in `render/unitLooks.ts`, keyed by unit id, gives the look. A unit not in the table, such as a new one, is drawn as a plain dot. Content doesn't change.
2. **Foot troops stay dots.** A dot keeps its color, size and visual states (`DOT_STATE`). The rifle squad is the default infantry and has no marker. Every other infantry type gets a small dark silhouette of its weapon or tool just above the dot, side on and pointing right:
   - **MG team:** a long gun on a bipod, with two short legs under the barrel.
   - **AT team:** a long, thick, straight tube with a small sight bump on top.
   - **Assault squad:** a short submachine gun with a straight magazine pointing down.
   - **Engineers:** a spade, with a thin handle, a D-grip at the back and a broad blade at the front. It's the engineer's tool, and it's the only silhouette that isn't a gun.

   Each silhouette has a different outline, so they're told apart even at a few pixels. MG and AT are long; one has legs and one is a plain tube. The assault squad's gun is short with one stub down. The spade is thin with a wide end. None of them rotate, and each is small enough not to cover the dots around it.
3. **Each vehicle type gets its own sprite.** It has a hull rotated by heading and a turret rotated by bearing. The APC or tank art later replaces the placeholder textures, not the code.
4. **The turret snaps to its target.** There's no traverse rate and no new system. The bearing is derived when the snapshot is packed (code rule 2: it's derived, so it isn't stored): toward the aimed target while engaging, otherwise the hull's heading. Fire doesn't change.
5. **The hull turns at its movement class's rate.** `turnRate` moves from `steering` to each movement class (foot 4.0, vehicle about 1.5 rad/s, so a 180° turn takes about 2 s). A vehicle holds its heading when the speed it wants is below a small threshold, so slot corrections don't swing it around.
6. **The massing marker matches the map's other marks.** It's drawn in screen pixels with a thin line, and it uses a military assembly-area outline instead of a broad translucent arrow.

---

## Step 1: The hull turns at its class's rate (sim)

- **Content:** `movement.json` drops `steering.turnRate`. Each class gets `turnRate` (foot 4.0, vehicle 1.5) and `holdSpeed` (m/s; foot 0, vehicle 0.3). Below `holdSpeed` the agent keeps its heading and moves along the wanted velocity directly. A vehicle inching to its slot creeps; it doesn't pivot. Update `content/README.md` and the loader (`content/load.rs`, positive and non-negative checks), and hash the new values (`output/hash.rs`).
- **`behavior/steer.rs`:** `turn` takes the class's `max_turn` and `hold_speed` (from `Plan.class`, which is already there) instead of the global one.
- **Spawn heading:** check that `forces::spawn` faces a new agent into the map along its entry. If it doesn't, set it to face from the entry toward the first destination, so a column doesn't start sideways.
- **Tests (`behavior/steer/tests.rs`):**
  - A vehicle turns at most `vehicle.turnRate × TICK_SECONDS` per tick, and a foot soldier at his class's rate.
  - A vehicle with a want below `holdSpeed` keeps its heading.
- **Balance check:** `harness battle` on *Hold the line* and the bridges mission with the example defense, seeds 1..20, before and after. If the win and loss counts move noticeably, tune `turnRate` with `harness sweep` before going on.
- **Run:** `test:fast`, `test:slow`, `test:river`, `test:determinism`.

## Step 2: Heading and bearing in the snapshot

- **Layout (`output/snapshot.rs`):** the agent record grows from 20 to 24 bytes, adding one word `facing` at offset 20: heading in bits 0–15 and bearing in bits 16–31, each as a u16 fraction of a full turn. Update the layout table in the module doc. `AgentLayout` gains `facing`. At 3,000 agents that's 12 KB more per snapshot.
- **Pack (`output/snapshot/pack.rs`):**
  - `Sources` gains `combat: &Combat`.
  - The bearing is the angle from the agent to its target while `Aim::Engaging { target }` and the target is alive, otherwise the heading.
  - A helper `angle_word(radians) -> u16` does the packing, tested at 0, τ−ε and across the wrap.
  - Nothing new is stored, so the state hash doesn't change.
- **Fog:** facing goes wherever the agent goes (it's as visible as its position).
- **Client (`bridge/snapshot.ts`):** `AgentFields.facing`, plus `headingOf(word)` and `bearingOf(word)` decoders in radians.
- **No angle interpolation.** The hull turns at most about 4° per tick, so a 20 Hz step isn't visible. The turret snaps by design.
- **Tests:** a Rust pack test (a vehicle engaging a target off its heading packs that bearing; with no target it packs the heading) and the decoding in `snapshot.test.ts`.
- **Run:** `npm run build:wasm`, `test:fast`, `test:determinism`, `test:e2e`.

## Step 3: Unit looks (client)

- **New `render/unitLooks.ts`:** a discriminated union, and a table keyed by unit id:
  ```ts
  type UnitLook =
    | { kind: 'dot' }
    | { kind: 'dot'; marker: 'mg' | 'launcher' | 'smg' | 'spade' }
    | { kind: 'vehicle'; hull: HullLook; turret: TurretLook | undefined };
  const UNIT_LOOKS: Record<string, UnitLook> = {
    mg_team: { kind: 'dot', marker: 'mg' },
    at_team: { kind: 'dot', marker: 'launcher' },
    assault_squad: { kind: 'dot', marker: 'smg' },
    engineers: { kind: 'dot', marker: 'spade' },
    light_armor: { kind: 'vehicle', hull: …, turret: … },
  };
  ```
  `lookOf(unitId)` returns the entry, or `{ kind: 'dot' }` for any unit not in the table.
- **`lookBySlot(snapshot, catalog)`:** squad slot → look, rebuilt once per snapshot as `AgentLayer.scalesOf` does for scales. `AgentLayer`, `MarkerLayer` and `VehicleLayer` all read it, so the lookup is in one place.
- **Tests (`unitLooks.test.ts`):**
  - MG, AT, assault and engineers get their markers, and the rifle squad is plain.
  - An unknown id is a plain dot.
  - Every content unit with `movement: vehicle` that has a table entry is a `vehicle` look.
  - A `vehicle`-movement unit without an entry falls back to a plain dot, so the game still draws it.

## Step 4: Infantry markers

- **New `render/MarkerLayer.ts`**, above `AgentLayer`:
  - A `ParticleContainer` with one particle for each agent whose look has a marker.
  - Its texture is a four-frame atlas generated from Graphics at startup: the MG on its bipod, the launcher tube, the submachine gun and the spade. Each is drawn white so it can be tinted, in the proportions of the concept image, at the same height. Width varies: the MG and the launcher are full width, the submachine gun about 0.6 of it and the spade about 0.8.
  - `dynamicProperties`: `position` and `uvs`, because a particle's frame changes when its agent index changes unit.
- **Placement:**
  - The marker is centered horizontally on the dot, its bottom edge just above the dot's top. It follows the dot's interpolated position (the shared `interpolate` output, so it's computed once per frame).
  - It's as wide as about 1.6 × the dot and as tall as about 0.5 × the dot. It scales with the dot, so a pinned soldier's marker shrinks with him.
- **Color:** `MARKER` in `palette.ts`, the map's ink (`INK`) at full opacity. It doesn't change with side or state. The dot carries those.
- **Pure part:** `markerPlacement(dotScale, look)` returns the offset and scale. It's tested.
- **Run:** `test:fast`, `test:e2e`.

## Step 5: Vehicle sprites

- **`AgentLayer`** gives agents whose look is `vehicle` no particle (they keep their slot in the particle list, scaled to 0, so indices stay aligned).
- **New `render/VehicleLayer.ts`**, above `MarkerLayer`. It keeps one `Container` per vehicle agent, rebuilt to the current count each frame as the particles are, with two `Sprite`s:
  - **Hull:** rotated by the heading, at the interpolated position. Its length is 2 × radius and its width about 0.6 × that.
  - **Turret:** rotated by the bearing, at the look's pivot on the hull.
  - Both are tinted by `dotLook` (side, visual state, selected), so a routing vehicle washes out as a dot does.
- **Placeholder textures (`HullLook`, `TurretLook`):** generated from Graphics.
  - Hull: a rounded rectangle with a darker band at the front, so the direction reads even without a turret.
  - Turret: a circle with a barrel along +x.

  An APC or tank texture later is an image file and a changed entry in `UNIT_LOOKS`. A vehicle without a turret leaves `turret` out.
- **Selection and picking** still use positions, so nothing changes. Check that the selection ring sizes from the radius as before.
- **Renderer:** add `MarkerLayer` and `VehicleLayer` in `Renderer.ts`'s order after `AgentLayer`, and pass both the catalog.
- **Tests:** in a render test, a vehicle's hull rotation equals its decoded heading and its turret's its bearing. A unit without a look entry is still drawn by `AgentLayer`.
- **Run:** `test:fast`, `test:e2e`.

## Step 6: The massing marker

Redraw `IntelLayer` in the language of `StrikeLayer` and the labels: line widths and sizes in screen px (`1 / camera.zoom`), flat color, no alpha pulse on large areas.

- **Massing:**
  - **At the staging point:** an assembly-area outline (the map symbol for a unit gathering) in the attacker's red. It's a dashed ellipse, about 36 × 24 px, 2 px wide, its long axis across the arrow's line.
  - **Label:** "Massing", or "Armor massing" when `intel.armor`, beside the outline, in the sector-label font with the light halo (`LABEL_HALO`), as approach labels are.
  - **Arrow:** a thin dashed line (2 px) from the outline's edge to the target sector's nearest edge, with a small chevron head (10 px). Its dashes move slowly toward the target, which replaces the alpha pulse.
  - **New report:** the label and outline pop (scale 1.2 → 1 over 600 ms) instead of an alpha flash.
- **Attacking:** the same line solid, 3 px, with a filled chevron head, fading out as now (`attackFade`). The reserve's line is 2 px in `INTEL_RESERVE`.
- **Off screen:** while the staging point is outside the view, a small red chevron sits at the view's edge pointing at it.
- **Pure parts (`render/intel.ts`):** the ellipse's dashes, the chevron polygon in px, the dash offset over time and the edge-pointer position (clamped to the view with a margin), each tested.
- **Debrief:** `DebriefLayer`'s `push` mark draws the same thin arrow from the shared helpers.
- **Palette:** `INTEL_ALPHA` and `INTEL_FLASH_ALPHA` go. Add `INTEL_LINE_PX` and `INTEL_HEAD_PX` beside the strike sizes.
- **e2e:** the radio's `data-intel` stays, so the existing intel test still passes.
- **Run:** `test:fast`, `test:e2e`, `test:river`.

## Step 7: Docs

- `docs/architecture.md`, as-built notes for:
  - the per-class turn rate and `holdSpeed`
  - the snapshot's `facing` word and the bearing derived at pack time
  - `unitLooks`, `MarkerLayer` and `VehicleLayer`, and the plain-dot fallback
- `content/README.md`: the class `turnRate` and `holdSpeed`.
- `docs/implementation-plan.md`: mark M11.3c done.

---

## Not in this milestone

- **A turret that turns at a rate, and fire limited by it.** Revisit with the armor's balance pass if snapping looks wrong once real vehicle art is in.
- **Reversing vehicles** (backing up a short way instead of turning around). Revisit if tanks pirouette at their slots despite `holdSpeed`.
- **Final art** for the markers and vehicles. It comes with the art pass (M11.3).

## Done when

- The MG team, AT team, assault squad and engineers are told apart from each other and from a plain rifle squad by their markers, without selecting them. Every foot soldier is still a dot, and a unit missing from the look table is drawn as a plain dot.
- The light armor is drawn as a hull that points where it drives and turns at a believable rate, and its turret points at its target (or ahead). Both come from the snapshot.
- The massing and attack marks keep the same size on screen at every zoom and sit with the map's other marks.
- *Hold the line* and the bridges mission still meet their win and loss targets with the slower vehicle turn, and `npm run check` passes.
