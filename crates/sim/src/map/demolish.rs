//! Demolition: the only writer of destructible state.

use crate::core::events::{Demolish, EventQueue, MapChanged};
use crate::map::{DestructibleState, Map};
use crate::output::PresentationEvent;

/// Destroys each requested bridge or building, in request order, and re-derives the ground.
/// Each one emits `MapChanged` (its area) and `Demolished`. A request for something already
/// destroyed does nothing; `orders::apply` rejects those before they get here.
pub fn demolish(
    map: &mut Map,
    requests: &EventQueue<Demolish>,
    changes: &mut EventQueue<MapChanged>,
    out: &mut EventQueue<PresentationEvent>,
) {
    for &Demolish { target } in requests {
        let Some(d) = map.find_destructible(target) else {
            continue;
        };
        if d.state == DestructibleState::Destroyed {
            continue;
        }
        let area = d.area;
        map.destroy(target);
        changes.push(MapChanged { area });
        out.push(PresentationEvent::Demolished { target });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::core::grid::Cell;
    use crate::core::ids::DestructibleId;
    use crate::map::{Ground, Terrain};
    use crate::testing::{TestMap, rect};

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
        let mut requests = EventQueue::default();
        for &t in targets {
            requests.push(Demolish {
                target: DestructibleId(t),
            });
        }
        let mut changes = EventQueue::default();
        let mut out = EventQueue::default();
        demolish(map, &requests, &mut changes, &mut out);
        (changes.drain().collect(), out.drain().collect())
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
