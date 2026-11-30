//! Demolition: the only writer of destructible state.

use crate::content::Content;
use crate::core::events::{Demolish, EventQueue, Explosion, MapChanged};
use crate::core::grid::CellRect;
use crate::core::math::{Scalar, vec2};
use crate::map::{DestructibleState, Map};
use crate::output::PresentationEvent;

/// Destroys each requested bridge or building, in request order, and re-derives the ground.
/// Each one emits `MapChanged` (its area), an `Explosion` that covers its area plus the
/// content's margin (`combat::explode` turns it into hits), and `Demolished`. A request for
/// something already destroyed does nothing; `orders::apply` rejects those before they get
/// here.
pub fn demolish(
    map: &mut Map,
    content: &Content,
    requests: &EventQueue<Demolish>,
    changes: &mut EventQueue<MapChanged>,
    explosions: &mut EventQueue<Explosion>,
    out: &mut EventQueue<PresentationEvent>,
) {
    let blast = content.combat().demolition;
    for &Demolish { target } in requests {
        let Some(d) = map.find_destructible(target) else {
            continue;
        };
        if d.state == DestructibleState::Destroyed {
            continue;
        }
        let area = d.area;
        // Structures standing on a bridge fall with it.
        for s in map.destroy(target, content) {
            changes.push(MapChanged { area: s.area });
        }
        changes.push(MapChanged { area });
        let (at, radius) = circle(area, map.cell_size());
        explosions.push(Explosion {
            at,
            radius: radius + blast.margin,
            damage: blast.damage,
            suppression: blast.suppression,
        });
        out.push(PresentationEvent::Demolished { target });
    }
}

/// The center of a cell rectangle and the radius that covers it, m.
#[allow(clippy::cast_precision_loss)] // map sides are at most 1,024 cells
fn circle(area: CellRect, cell_size: Scalar) -> (crate::core::math::Vec2, Scalar) {
    let min = vec2(area.min.x as Scalar, area.min.y as Scalar) * cell_size;
    let max = vec2((area.max.x + 1) as Scalar, (area.max.y + 1) as Scalar) * cell_size;
    ((min + max) * 0.5, (max - min).length() * 0.5)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::core::grid::Cell;
    use crate::core::ids::DestructibleId;
    use crate::map::{Ground, Terrain};
    use crate::testing::{TestMap, rect, shipped_content};

    /// `B1` spans the river at row 1, `B2` at row 3; a house stands on the east bank.
    fn map() -> Map {
        let def = TestMap::rows(&["..~~..", "..~~..", "..~~..", "..~~..", "......"])
            .bridge("B1", rect(1, 1, 4, 1))
            .bridge("B2", rect(1, 3, 4, 1))
            .building("House", rect(5, 4, 1, 1), 2)
            .build();
        Map::load(&def).unwrap()
    }

    fn run(map: &mut Map, targets: &[u16]) -> (Vec<MapChanged>, Vec<PresentationEvent>) {
        let (changes, _, out) = run_all(map, targets);
        (changes, out)
    }

    fn run_all(
        map: &mut Map,
        targets: &[u16],
    ) -> (Vec<MapChanged>, Vec<Explosion>, Vec<PresentationEvent>) {
        let mut requests = EventQueue::default();
        for &t in targets {
            requests.push(Demolish {
                target: DestructibleId(t),
            });
        }
        let mut changes = EventQueue::default();
        let mut explosions = EventQueue::default();
        let mut out = EventQueue::default();
        demolish(
            map,
            &shipped_content(),
            &requests,
            &mut changes,
            &mut explosions,
            &mut out,
        );
        (
            changes.drain().collect(),
            explosions.drain().collect(),
            out.drain().collect(),
        )
    }

    #[test]
    fn a_demolition_is_a_blast_over_its_area() {
        let mut map = map();
        let (_, explosions, _) = run_all(&mut map, &[0]);
        // B1 covers cells (1..=4, 1): 8 × 2 m, centered at (6, 3).
        let blast = shipped_content().combat().demolition;
        assert_eq!(explosions.len(), 1);
        let e = explosions[0];
        assert_eq!(e.at, vec2(6.0, 3.0));
        let half_diagonal = vec2(8.0, 2.0).length() * 0.5;
        assert!((e.radius - (half_diagonal + blast.margin)).abs() < 1e-5);
        assert!((e.damage - blast.damage).abs() < 1e-6);
    }

    #[test]
    fn a_blown_bridge_turns_to_water() {
        let mut map = map();
        let (changes, out) = run(&mut map, &[0]);
        assert_eq!(
            *map.ground().get(Cell { x: 2, y: 1 }),
            Ground::Terrain(Terrain::Water)
        );
        assert_eq!(
            *map.ground().get(Cell { x: 1, y: 1 }),
            Ground::Terrain(Terrain::Open)
        );
        assert_eq!(
            *map.ground().get(Cell { x: 2, y: 3 }),
            Ground::Bridge(DestructibleId(1))
        );
        assert_eq!(
            map.destructible(DestructibleId(0)).state,
            DestructibleState::Destroyed
        );
        assert_eq!(
            changes,
            [MapChanged {
                area: map.destructible(DestructibleId(0)).area
            }]
        );
        assert_eq!(
            out,
            [PresentationEvent::Demolished {
                target: DestructibleId(0)
            }]
        );
    }

    #[test]
    fn a_blown_building_turns_to_rubble() {
        let mut map = map();
        run(&mut map, &[2]);
        assert_eq!(*map.ground().get(Cell { x: 5, y: 4 }), Ground::Rubble);
    }

    #[test]
    fn requests_are_applied_in_order_and_only_once() {
        let mut map = map();
        let (changes, out) = run(&mut map, &[1, 0, 1]);
        assert_eq!(changes.len(), 2);
        assert_eq!(
            out,
            [
                PresentationEvent::Demolished {
                    target: DestructibleId(1)
                },
                PresentationEvent::Demolished {
                    target: DestructibleId(0)
                },
            ]
        );
        assert_eq!(
            *map.ground().get(Cell { x: 2, y: 3 }),
            Ground::Terrain(Terrain::Water)
        );
    }
}
