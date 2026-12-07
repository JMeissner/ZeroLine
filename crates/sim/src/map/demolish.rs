//! Demolition: the only writer of destructible state, and (beside `build`) of structures.
//!
//! Blasts wear things down: an impact's `structure_damage` comes off the hit points of every
//! building and standing structure (sandbags, a roadblock) it touches. A structure worn to
//! 0 is gone, and the ground under it comes back; a building worn to 0 comes down as if it
//! were blown. Bridges and minefields only go the other ways (blown; mines spent).

use crate::content::Content;
use crate::core::events::{
    Blast, BlastArea, Collapse, Demolish, EventQueue, Explosion, MapChanged,
};
use crate::core::grid::CellRect;
use crate::core::ids::{DestructibleId, StructureId};
use crate::core::math::{Scalar, Vec2, vec2};
use crate::map::{DestructibleKind, DestructibleState, Map, StructureState};
use crate::output::PresentationEvent;

/// Wears the buildings and structures down by this tick's blasts (`wear`), then destroys
/// the buildings worn to 0 and each requested bridge or building, in that order, and
/// re-derives the ground. Each one emits `MapChanged` (its area), an `Explosion` over its
/// rectangle grown by the content's margin (`combat::explode` turns it into hits), and
/// `Demolished`; a building also a `Collapse`, which kills everyone sitting in it. A request
/// for something already destroyed does nothing; `orders::apply` rejects those before they
/// get here.
pub fn demolish(
    map: &mut Map,
    content: &Content,
    requests: &EventQueue<Demolish>,
    changes: &mut EventQueue<MapChanged>,
    explosions: &mut EventQueue<Explosion>,
    collapses: &mut EventQueue<Collapse>,
    out: &mut EventQueue<PresentationEvent>,
) {
    let fallen = wear(map, content, explosions, changes);
    let blast = content.combat().demolition;
    let targets = fallen.into_iter().chain(requests.iter().map(|q| q.target));
    for target in targets {
        let Some(d) = map.find_destructible(target) else {
            continue;
        };
        if d.state == DestructibleState::Destroyed {
            continue;
        }
        let (area, kind) = (d.area, d.kind);
        // Structures standing on a bridge fall with it.
        for s in map.destroy(target, content) {
            changes.push(MapChanged {
                area: s.footprint.bounds(),
            });
        }
        changes.push(MapChanged { area });
        let (min, max) = corners(area, map.cell_size());
        let margin = vec2(blast.margin, blast.margin);
        explosions.push(Explosion {
            area: BlastArea::Rect {
                min: min - margin,
                max: max + margin,
            },
            damage: blast.damage,
            suppression: blast.suppression,
            structure_damage: 0.0,
            from: Blast::Demolition,
        });
        if matches!(kind, DestructibleKind::Building { .. }) {
            collapses.push(Collapse { min, max });
        }
        out.push(PresentationEvent::Demolished { target });
    }
}

/// Takes each blast's `structure_damage` off the hit points of every standing building and
/// standing structure it touches (not a minefield being laid: mines have no hit points), in
/// blast order. Removes the structures worn to 0 (pushing
/// `MapChanged`, and re-deriving the ground); returns the buildings worn to 0, in the order
/// they fell, for `demolish` to bring down.
fn wear(
    map: &mut Map,
    content: &Content,
    explosions: &EventQueue<Explosion>,
    changes: &mut EventQueue<MapChanged>,
) -> Vec<DestructibleId> {
    let size = map.cell_size();
    let mut fallen = Vec::new();
    let mut rederive = false;
    for e in explosions.iter().filter(|e| e.structure_damage > 0.0) {
        for (i, d) in map.destructibles.iter_mut().enumerate() {
            let DestructibleState::Intact { hp } = &mut d.state else {
                continue;
            };
            let building = matches!(d.kind, DestructibleKind::Building { .. });
            let (min, max) = corners(d.area, size);
            if !building || *hp <= 0.0 || !e.area.touches(min, max) {
                continue;
            }
            *hp = (*hp - e.structure_damage).max(0.0);
            if *hp <= 0.0 {
                fallen.extend(u16::try_from(i).ok().map(DestructibleId));
            }
        }
        let touched: Vec<StructureId> = map
            .structures
            .iter()
            .filter(|(_, s)| {
                let (min, max) = corners(s.footprint.bounds(), size);
                matches!(
                    s.state,
                    StructureState::Standing { .. } | StructureState::Site { .. }
                ) && content.structure(s.def).hp().is_some()
                    && e.area.touches(min, max)
                    && s.footprint.cells().into_iter().any(|c| {
                        let (min, max) = corners(CellRect { min: c, max: c }, size);
                        e.area.touches(min, max)
                    })
            })
            .map(|(id, _)| id)
            .collect();
        for id in touched {
            let Some(s) = map.structures.get_mut(id) else {
                continue;
            };
            let (StructureState::Standing { hp } | StructureState::Site { hp, .. }) = &mut s.state
            else {
                continue;
            };
            *hp -= e.structure_damage;
            if *hp <= 0.0
                && let Some(gone) = map.structures.remove(id)
            {
                changes.push(MapChanged {
                    area: gone.footprint.bounds(),
                });
                rederive = true;
            }
        }
    }
    if rederive {
        map.rederive(content);
    }
    fallen
}

/// The corners of a cell rectangle, m.
#[allow(clippy::cast_precision_loss)] // map sides are at most 1,536 cells
fn corners(area: CellRect, cell_size: Scalar) -> (Vec2, Vec2) {
    let min = vec2(area.min.x as Scalar, area.min.y as Scalar) * cell_size;
    let max = vec2((area.max.x + 1) as Scalar, (area.max.y + 1) as Scalar) * cell_size;
    (min, max)
}

#[cfg(test)]
mod tests;
