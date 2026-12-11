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

### Start attack button is too small
Status: open · Area: ui · Source: own
**Problem:** The *Start attack* button is small and easy to miss, though it is the main action at the end of the prep phase.
**Wanted:** A bigger button: larger hit area and text, so it reads as the primary action.

### Sight and fire radius can't be filtered by what the unit can hurt
Status: open · Area: ui / render · Source: own
**Problem:** The sight and fire radius overlays can't be switched by target type, so with many units on screen the circles pile up and you can't tell what a unit can actually hit.
**Wanted:** Checkboxes for the sight and fire radius, one per kind of target the unit can hurt: anti-infantry, AT (armor), AA (air), and so on. Only the radii of units that can hurt a ticked kind are drawn. Also a mode that shows the radii of the selected unit only.

---

## Fixed

### Map has no padding at the border
Fixed on `ft-bugfixes-1` · Area: map camera
The camera may go 48 px (`EDGE_PX`, screen px at every zoom) past each edge of the map; the fitted view and Home keep that margin (`client/src/render/camera.ts`).

### Unit selection and movement rework
Fixed on `ft-bugfixes-1` · Area: input (`client/src/tools`)
LMB selects, RMB orders.

| Input | Result |
|---|---|
| LMB on a unit | Selects that unit only |
| LMB drag | A visible selection window; selects the own units inside it (an empty window keeps the selection) |
| LMB on empty ground, no order armed | Deselects all |
| RMB click | Moves the selected units there (a zone, building or bridge as before); a group keeps its spacing; Shift assaults |
| Ctrl + RMB drag | Draws a new zone for the selected units, a strip each |
| RMB drag | Pans the camera, as before |
| LMB with Assault armed | Assaults to that point; not a selection |
| RMB with an order armed (Assault, a build line, a palette or ability tool) | Cancels it; the units stay selected |

Hold stays an instant order (the squads halt where they stand), for every selected squad.
