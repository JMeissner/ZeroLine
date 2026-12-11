# ZeroLine — Bugs & Issues

> Open bugs and usability issues found in play. One entry each, newest last within its area.
> A fixed entry moves to [Fixed](#fixed) with the commit or milestone that fixed it. Ideas for new features go in [ideas.md](ideas.md).

```
### Short name
Status: open · Area: map / input / ui · Source: playtest / own
**Problem:** what hurts today.
**Wanted:** what it should do instead.
```

- **Status:** `open` → `in progress` → fixed (moves to [Fixed](#fixed)).

---

## Open

### Map has no padding at the border
Status: open · Area: map camera · Source: own
**Problem:** The camera stops exactly at the map's edge, so the map's border lies on the display border. Zoomed in or out, the player can't move the map any further, and things at the edge are hard to see and to click.
**Wanted:** A small padding around the map, so the camera can go a bit past the edge on every side, at any zoom. The border no longer has to sit on the display border.

### Unit selection and movement rework
Status: open · Area: input (`client/src/tools`) · Source: own
**Problem:** Selecting and moving units don't have a clear split between the mouse buttons.
**Wanted:** LMB selects, RMB moves, and an armed order takes LMB for its target.

| Input | Result |
|---|---|
| LMB on a unit | Selects that unit |
| LMB drag | Draws a visible selection window; selects the units inside it |
| LMB on another unit, no order armed | Selects the new unit instead of the current one |
| LMB on empty ground, no order armed | Deselects all units |
| RMB on the ground | Moves the selected units there |
| LMB with an order armed (Attack, Hold, Build for engineers) | Places the order at that point; it is not a selection |

Sub-points:
1. **Selection window.** Visible while dragging (a rectangle on the battlefield layer); on release it selects every unit inside it.
2. **Movement on RMB.** Moving is no longer done with LMB. The tool still sends the same `Command`s as today; only the trigger changes.
3. **Armed orders.** While an order is armed, LMB places it. Open question: what RMB does then (cancel the order, or move as usual).
4. **Deselect.** A click on empty space deselects all, but a drag that ends on empty space is a selection window, not a deselect.

### Start attack button is too small
Status: open · Area: ui · Source: own
**Problem:** The *Start attack* button is small and easy to miss, though it is the main action at the end of the prep phase.
**Wanted:** A bigger button: larger hit area and text, so it reads as the primary action.

---

## Fixed

Nothing yet.
