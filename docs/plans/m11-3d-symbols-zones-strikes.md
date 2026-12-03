# M11.3d: Own ground, the APC, zones that follow, map symbols and strike visuals

## Context

Five things to fix or add before the art pass (M11.3):

1. **Own ground is washed blue.** `TerritoryLayer` washes every sector in its holder's color (`WASH_ALPHA` 0.18), so most of the player's map sits under a blue film. The minimap already washes only enemy-held and contested sectors (`Minimap.tsx`). The editor draws its own sector washes (`editor/canvas/overlay.ts`) and doesn't use `TerritoryLayer`.
2. **The armor is an APC.** `light_armor` ("Light armor") carries an autocannon, carries no troops and is cheap. In play it acts like an APC, so that's what it should be called.
3. **Zones vanish in the battle.** M11.3c hid zones outside prep (`zonesShown` in `bridge/snapshot.ts`). In the battle, an `advance` or `assault` takes a squad out of its zone (`SquadOrder::MoveTo`/`Assault`), and the empty zone stayed behind. Hiding zones also hid the zones the player still holds, and made them unclickable as `send` targets.
4. **No symbols when zoomed out.** Zoomed out, squads are specks. On the design canvas's large maps (*V1 · large maps*, `BigMap.dc.html`), each group gets a 26 × 20 px NATO symbol: a blue rectangle for your units, a red diamond for the enemy's, a cross for infantry and an oval for armor. The symbols show below 1.4 px/m. The UI already draws these frames and marks per unit id (`ui/kit/UnitSymbol.tsx`), but the battlefield doesn't.
5. **Abilities only telegraph and explode.** `StrikeLayer` draws the warning circle and corridor, and `EffectLayer` draws the blasts. Nothing comes down: no shell, no plane and no drone. Each ability already names its look in content (`look`: `shells`, `bombs`, `drone`), and it's in the catalog.

What the code gives us:
- `SquadView` doesn't say which zone or building a squad holds.
- The Steamroller AI also gives zones to its squads (`ai/steamroller/zones.rs`) and checks `order == HoldZone { zone }` to see whether a squad is in place.
- Artillery scatter is rolled from `World.rng` at the moment of impact (`Strike::impact_point`), so no one can know beforehand where a shell will land. The air strike's bombs (`along`) fall at fixed points.
- `MissionSetup.home` gives each side's rear, the direction its shells, planes and drones come from.
- The camera's closest zoom-out is "fit". On River town (640 × 400 m) that's about 2.5–3 px/m, so the canvas's 1.4 px/m cutoff would never show a symbol there.

## Decisions

1. **Own ground has no wash.** A sector the viewer's side holds (the defender's, in the `all` view, as for flags) gets no wash. Enemy-held sectors keep theirs. The capture progress, the flash when a sector changes hands, the front line and the borders stay. The editor is unchanged.
2. **`light_armor` becomes `apc`, named "APC".** The id changes too, not only the name, so content, tests and the ledger all say the same thing. There's no alias: every mission is in the repo, and `mission check --all` names any that's left. Where "light armor" means the armor class (`armor: 1`), the wording stays.
3. **A zone follows its squad.** When the player orders a squad that holds a zone to a point, the zone moves there and the squad holds it at its new place. The zone stays put when the point is in a building or in another zone. Those clicks already `send` the squad there. This is a new order, **`relocate`**, sent by the select tool. `advance` and `assault` don't change, so the AI and the harness's defense and respond files behave exactly as before.
   - **Only holder:** the zone itself moves. Its ref and size stay the same.
   - **Shared zone** (engineers and an MG team in one zone): the squad leaving gets a new zone the size of its share (each side at least the content's minimum), and the others keep the old one.
   - **Shift-click (assault):** the squad goes through fire to the moved zone, then holds it. `HoldZone` gets an `approach` (`Advance` | `Assault`), and a plain `send` uses `Advance`.
4. **Zones show in every phase again.** In the assault, a zone with no squads left is hidden. That can happen after a `send` elsewhere or when its squads die. Prep stays as it is.
5. **Map symbols follow APP-6 where it has one.**
   - Rifle squad: infantry (a cross).
   - AT team: anti-armour (an inverted V).
   - Engineers: the engineer mark.
   - APC: mechanized infantry (the cross and the armour oval).
   - MG team: infantry with APP-6D's "heavy weapon" modifier. Check the glyph against MIL-STD-2525D during Step 6.
   - Assault squad: APP-6 has no symbol for it, so it keeps the current mark (a cross with a bar on top).
   - A unit not in the table gets the cross if it moves on foot and the oval if it's a vehicle.

   One table in a new `client/src/content/unitSymbols.ts` feeds both the UI and the battlefield.
6. **Symbols stack by post.** An own zone's or building's squads form one group, drawn as one symbol per unit type in a vertical stack. A type with more than one squad there shows a small count. Squads not in a zone or building, and visible enemy squads, are grouped by screen distance. Symbols show below about 4 px/m, so River town's whole-map view has them. They stay the same size on screen. Dots stay. The silhouettes above the dots hide while symbols show.
7. **Clicking a symbol selects a squad,** as clicking the squad does. If a stack entry holds several squads, each click selects the next one. Enemy symbols aren't clickable. A click there works as a click on the ground.
8. **Impacts are known just before they land.** Each strike gets its own seed at cast (one draw from `World.rng`). Scatter is drawn from `Rng::new(seed, index)`, so where each impact lands is a pure function of the strike and its index. The snapshot lists the impacts landing in the next 1.5 s. This is derived at pack time and not stored. A shell or bomb can then be drawn coming down onto the exact spot of its blast. This changes the random stream, so the outcome on a given seed changes. Balance should stay the same.
9. **Flights are client-only and come from the caster's home.** Shells streak in over the last ~0.6 s before landing. One plane flies the air strike's line, over each bomb as it falls. A drone flies in during the recon's delay, circles while its reveal lasts and then flies out. Planes and drones are drawn above the fog.

---

## Step 1: No wash on own ground (client)

- **`render/territory.ts`:** add `washAlpha(sector, viewer, now)`. It returns 0 for a sector `flagSide(viewer)` holds, and otherwise `WASH_ALPHA` (pulsing while contested, as now).
- **Own sector under attack:** when an own sector is contested, its capture layer (in the taker's color) carries the pulse. Below `CONTESTED_ALPHA` (new, about 0.08) of progress it pulses at that floor, so a fight on your ground still reads before any progress shows.
- **`TerritoryLayer.drawSector`** uses it, and the palette comment is updated. The minimap, debrief and editor don't change.
- **Tests (`territory.test.ts`):** an own sector has no wash in each view; an enemy sector keeps it; an own contested sector pulses on the capture layer.
- **Run:** `test:fast`, `test:e2e`.

## Step 2: The APC

- **Content:** in `units.json`, `light_armor` becomes `{ "id": "apc", "name": "APC", … }` with its numbers unchanged. Also rename it in:
  - `content/missions/river-town.json`, `river-town-bridges.json`, `starter.json` and `practice-field/hold-the-farm.json`
  - `content/debug/river-battle.json`, `river-crossing.json` and `river-town-axis-*.json`
- **Code and tests:**
  - Rust: `forces/spawn.rs`, `behavior/arrival.rs`, `content/catalog.rs` and `load/tests.rs`, the `combat`, `orders`, `setup` and `ai` tests, and `tests/{abilities,armor,commander,matchups,prep}.rs` and `tests/river_town.rs`.
  - Client: `unitLooks.ts`, `UnitSymbol.tsx`, and the `unitLooks`, `vehicles`, `wrecks`, `hud` and `connectSim` tests. Expected text becomes "APC destroyed" and "APC broke".
- **Leave alone:** the armor class's wording (`armor: 1`, "light armor" in content/README's field table and in the generated docs) and "Armor massing".
- **Check:** `grep -ri "light_armor\|light armor"` finds only the armor-class wording.
- **Run:** `test:fast`, `test:slow`, `test:river`, `check:missions`, `test:e2e`.

## Step 3: A squad's post in the snapshot

- **Layout (`output/snapshot.rs`):** the squad record grows from 32 to 36 bytes with a new word, `post`:
  - kind in bits 0–7: 0 none, 1 zone, 2 building
  - bits 8–31: the zone's ref index or the destructible's index
  - own squads only; 0 for an enemy's

  It's derived at pack time from the order (`HoldZone`, `Garrison`), so nothing new is stored and the state hash doesn't change. Update the layout table and `SquadLayout`.
- **Client (`bridge/snapshot.ts`):** `SquadView.post: { kind: 'none' } | { kind: 'zone'; index: number } | { kind: 'building'; building: number }`.
- **Tests:** a Rust pack test (a zone holder, a garrison, an advancing squad, an enemy squad) and the decoding in `snapshot.test.ts`.
- **Run:** `npm run build:wasm`, `test:fast`, `test:determinism`, `test:e2e`.

## Step 4: Zones that follow (sim)

- **`forces/squads.rs`:** `SquadOrder::HoldZone { zone, approach: Approach }` with `enum Approach { Advance, Assault }`.
  - `send`, `deploy`, the setup's defense and the AI use `Advance`.
  - `behavior/state.rs` maps `HoldZone` with `Assault` to `Assaulting` until the squad has arrived, then to holding, as now.
  - Check the other `HoldZone` arms (`stances.rs`, `destination.rs`, `status.rs`, `arrival.rs`); most already use `..`.
- **`orders/command.rs`:** add `Order::Relocate { squad, to: Vec2, approach: Approach }`: "Send an own squad that holds a zone to a point, and its zone with it."
- **`orders/squads.rs` `relocate`** (keep the file under 400 lines; split zone orders into `orders/zones.rs` if needed):
  1. The squad is own and holds a zone `z`. Otherwise reject it: "Not holding a zone".
  2. Run `check_point(to, …)` as `advance` does.
  3. Reject it if `to` lies in a building or in another own zone. The client sends `send` there, and the check keeps a command log honest.
  4. The new area is centered on `to`'s cell and moved inside the map. If the squad is `z`'s only holder, the area is `z`'s size. Otherwise it's its share's size (`zones::shares_of`), with each side at least `orders.zone.minSide`.
  5. It must pass the same checks as a new zone (`check(Place::NewZone)`): its shape, the deployment area in prep, and ground to stand on. If it fails, reject the order with that check's message.
  6. If the squad is the only holder, `zones` changes `z`'s area in place (one writer, `orders`), keeping the same `ZoneRef`. Otherwise it inserts a new zone. The squad's order becomes `HoldZone { zone, approach }`.
- **Hash (`output/hash.rs`):** hash the `approach`.
- **Tests (`orders/tests.rs`):**
  - An only holder's zone moves and keeps its ref.
  - A shared zone gives the leaving squad a new zone of its share's size, and the other squad's zone stays.
  - Points in a building or another zone are rejected.
  - At the map edge the zone is moved inside the map.
  - In prep, a zone outside the deployment area is rejected.
  - `Assault` gives `Assaulting` until the squad arrives.
  - `advance` on a zone holder still leaves the zone, as before.
- **Balance check:** `harness battle` on *Hold the line* and the bridges mission with the example defense and its respond file, seeds 1..20, before and after. Nothing should move, since neither file sends `relocate`.
- **Run:** `npm run build:wasm`, `test:fast`, `test:slow`, `test:river`, `check:missions`, `test:determinism`.

## Step 5: Zones in the battle (client)

- **`zonesShown`:** every zone in prep. In the assault and after it, the zones with at least one squad. Update the comment in `ZoneLayer` ("in prep only") and in `SelectTool`. `ToolHost` then hands the tool zones in the battle again, so a click on a zone `send`s there.
- **`SelectTool`:** when the selected squad's `post` is a zone and the click is on open ground, it sends `relocate { squad, to, approach }` instead of `advance`/`assault`. Shift or the armed Assault picks `Assault`. Buildings, zones and bridges don't change.
- **Preview:** the order arrow also outlines where the zone will go when the squad is its only holder (`zone.squads === 1`). The outline comes from `relocatedArea(area, to, cellSize, mapSize)` in `tools/geometry.ts`, which centers and moves it inside the map as the sim does. It's red where the area can't go: outside the deployment area in prep. A shared zone shows only the arrow, because its share's size depends on squad sizes the tool doesn't track.
- **Tests (`tools.test.ts`):**
  - A zone holder's click on the ground gives `relocate`, and with Shift `approach: 'assault'`.
  - On a building or zone it gives `send`.
  - A squad without a zone still gives `advance`.
  - `relocatedArea` at the map edge.
- **e2e:** a canvas `data-zones` attribute (zones drawn). The flow test checks that zones are still drawn after the assault starts.
- **Run:** `test:fast`, `test:e2e`.

## Step 6: One symbol table (client)

- **New `client/src/content/unitSymbols.ts`** (the folder CLAUDE.md already lists): the frames (own: rectangle; enemy: diamond, as the canvas has them) and each unit's mark as SVG path data, keyed by unit id, following Decision 5. `markOf(unitId, movement)` gives the fallback. It imports only `bridge` types.
- **Dependency rule (`client/.dependency-cruiser.cjs`):** `content` imports nothing but `bridge`. `render`, `ui` and `tools` may import it.
- **Glyphs:** check the MG team's heavy-weapon modifier and the mechanized-infantry mark against MIL-STD-2525D's land-unit appendix (the JCS PDF). Note the source in the file's header.
- **`ui/kit/UnitSymbol.tsx`** draws from the table, and its own `MARKS` go.
- **Tests:** every unit in `content/units.json` has an entry, so a new unit gets its symbol on purpose. Unknown foot and vehicle ids fall back to the cross and the oval.
- **Run:** `npm run lint`, `test:fast`.

## Step 7: Map symbols when zoomed out

- **Pure part, new `render/symbols.ts`:** `symbolStacks(squads, zones, catalog, camera, viewer)` returns the stacks.
  - **Groups:**
    - Own squads by `post` (one group per zone or building).
    - The rest per side, clustered greedily in squad order when their screen distance is below `SYMBOL_CLUSTER_PX` (24).
  - **Each stack:**
    - The anchor is the mean centroid of the group's squads.
    - Each entry is one unit type, in catalog order, with its side, its squads' refs in store order and their count.
    - Its boxes are in screen px: 26 × 20 each, 2 px apart, the stack centered on the anchor.
  - `symbolsOn(zoom)`: true below `SYMBOL_ZOOM` (4 px/m), with a fade between 3.6 and 4.4 px/m. The fade gives an alpha.
- **New `render/SymbolLayer.ts`**, above `VehicleLayer`:
  - Textures are made from Graphics at startup: one per mark, side and selected, drawn from `content/unitSymbols.ts`. The colors are the canvas's (`SYMBOL_FILL`, `SYMBOL_EDGE` per side in `palette.ts`), and a selected squad's symbol is darker.
  - Sprites are pooled at the anchors, scaled `1 / zoom`. A count over 1 is a small label at the frame's right.
  - While symbols show, `MarkerLayer` hides its silhouettes. Dots and vehicles stay.
- **Clicking:**
  - `ToolHost` (in `app`, which may import `render`) computes the same stacks while symbols are on. It puts the own entries' boxes, in meters, in the tool context as `symbols: { box, squads: SquadRef[] }[]`.
  - `SelectTool` checks them before squads.
    - A click in a box selects its first squad.
    - Another click on the same box selects the next squad, and so on in a cycle.
    - With a squad selected, a click on an own symbol selects that squad. It doesn't send an order.
- **Tests:**
  - `symbols.test.ts`: grouping by zone and building, one entry per type with counts, catalog order, clustering of loose and enemy squads, the threshold and fade, and the boxes.
  - `tools.test.ts`: a symbol click selects, and repeated clicks cycle.
- **e2e:** zoom out fully on River town. The canvas's `data-symbols` is above 0, and clicking a symbol selects a squad.
- **Run:** `test:fast`, `test:e2e`.

## Step 8: Impacts known ahead (sim)

- **`abilities/strike.rs`:** `Strike` gains `seed: u64`, drawn once from `World.rng` at cast (`abilities.rs`). `impact_point` draws `scatter` from `Rng::new(seed, index)`, not the shared rng, so it's pure in the strike and the index. `Strike` stays `Copy`.
- **`Strike::impacts_between(ability, from_tick, to_tick)`:** each impact's tick and point, from the ability's beats. `beat.rs` uses the same function, so the beats and the snapshot can't disagree.
- **Snapshot:** a new section, `incoming`, of 16-byte records: the strike's index in the strikes section, x and y (f32), and the ticks until it lands. It holds every impact landing within `INCOMING_TICKS` (30, i.e. 1.5 s) for every strike in flight. The header gains its count. It's visible in every view, as the strike's telegraph is. The window is short enough that it tells the player nothing they can act on. Client: `IncomingView` in `abilitySections.ts`.
- **Hash:** hash the strike's seed.
- **Tests:**
  - `impact_point` gives the same point for the same seed and index.
  - An artillery strike's packed `incoming` matches the `Blast` events' points when those ticks come.
  - The air strike's bombs land along the line as before.
- **Balance check:** `harness battle` on both River town missions with the example defense, seeds 1..20, before and after. The new stream moves single seeds, but the win and loss counts should hold. If they don't, look before tuning.
- **Run:** `npm run build:wasm`, `test:fast`, `test:slow`, `test:river`, `test:determinism`.

## Step 9: Shells, the plane and the drone (client)

- **Pure part, new `render/flights.ts`:** positions over time, and the drone's life as a discriminated union. `Renderer` passes it `MissionSetup.home`.
- **Shells (`look: shells`):** for each `incoming` impact, in its last `SHELL_MS` (600 ms):
  - A small dark shell (about 6 × 2 px) with a short light streak slides down a steep line from the caster's home side onto the point.
  - A shadow dot grows at the point.
  - It ends at the impact, and the existing blast takes over.
  - Time comes from the render clock against the snapshot's tick, as the tracers do.
- **Plane (`look: bombs`):** one per air strike, flying the strike's line.
  - Its speed is the line's length over the landing time (`firstInTicks` to `endInTicks`), so it's over each bomb as the bomb falls.
  - It enters from the map edge and leaves past the other one. It keeps flying for a few seconds after the strike record ends.
  - Its bombs use the shell drawing, falling from where the plane was.
  - It's a top-down silhouette texture made from Graphics, at least 28 px on screen, with an offset shadow.
- **Drone (`look: drone`),** tracked across frames:
  - `{ phase: 'inbound' }`: from the caster's home, or the map edge in that direction, to the strike's point, arriving as the delay ends.
  - `{ phase: 'orbit' }`: circling the reveal's center at about 0.4 × its radius while the viewer's reveal there lasts.
  - `{ phase: 'outbound'; since }`: flying back toward home for about 4 s, then gone.
  - The strike and its reveal are matched by side and point.
  - The viewer doesn't see an enemy's reveal, so an enemy drone circles for the reveal's seconds from the catalog. If the catalog's ability lacks them, add `revealSeconds`. River town's attacker has no drone.
- **`FlightLayer`:** shells go under the blasts, beside `StrikeLayer`. The plane and drone go above `FogLayer`, since they fly over it.
- **Palette:** `SHELL`, `AIRCRAFT`, `AIRCRAFT_SHADOW`, and the sizes in px.
- **Tests (`flights.test.ts`):**
  - A shell's position along its line by fraction of `SHELL_MS`.
  - The plane is over impact *i* at its tick.
  - The drone goes inbound → orbit → outbound → gone, including when the reveal ends early.
  - The entry point is clamped to the map edge.
- **e2e:** a canvas `data-flights` attribute. `expectAbilities` casts the drone and the air strike and checks it's above 0.
- **Run:** `test:fast`, `test:e2e`.

## Step 10: Docs

- `docs/architecture.md`, as-built notes:
  - the squad's `post` word and the `incoming` section
  - `relocate` and `Approach`
  - the strike seed
  - `client/src/content`, `SymbolLayer` and the symbol stacks
  - `FlightLayer`
  - zones in every phase
- `content/README.md`: the APC.
- `docs/implementation-plan.md`: mark M11.3d done.

---

## Not in this milestone

- **Moving a whole zone with all its squads at once.** Selection is one squad. Revisit with multi-select.
- **Erasing a zone the moment its last squad leaves or dies.** In the battle it's hidden instead. Revisit if hidden zones get in the way.
- **Echelon marks** (• •• •••) **and unit designations** on the symbols.
- **Sound** for shells, planes and drones (M11.4) and **final art** for them (M11.3).

## Done when

- The player's own sectors have no wash in play, and enemy-held ones do. The editor still washes every sector.
- The armor is called APC everywhere, and its id is `apc`. Both River town missions still meet their targets.
- In the battle, a squad ordered from its zone to open ground takes the zone with it. A squad sharing a zone gets its own. Zones with squads are drawn and clickable in every phase.
- Zoomed out on River town, each group of squads shows a NATO symbol stack. Each unit type has its own symbol, and clicking one selects that squad.
- Artillery shells come down onto their blasts, a plane flies the air strike's line over its bombs, and the recon drone flies in, circles while its reveal lasts and flies out.
- `npm run check` passes.
