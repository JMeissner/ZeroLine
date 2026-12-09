//! Terrain kinds, and the ground grid derived from terrain, destructibles and structures.

use serde::{Deserialize, Serialize};

use crate::core::grid::{Cell, Grid};
use crate::core::ids::{DestructibleId, StructureId};
use crate::map::destructibles::{Destructible, DestructibleKind, DestructibleState};

/// The base terrain of a cell: what's there when nothing stands on it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "ts", derive(tsify::Tsify))]
#[repr(u8)]
pub enum Terrain {
    Open = 0,
    Road = 1,
    Forest = 2,
    Water = 3,
    Ford = 4,
    Hill = 5,
}

impl Terrain {
    pub const ALL: [Terrain; 6] = [
        Terrain::Open,
        Terrain::Road,
        Terrain::Forest,
        Terrain::Water,
        Terrain::Ford,
        Terrain::Hill,
    ];

    /// The name used in map files (`"open"`, `"road"`, …).
    pub fn name(self) -> &'static str {
        match self {
            Terrain::Open => "open",
            Terrain::Road => "road",
            Terrain::Forest => "forest",
            Terrain::Water => "water",
            Terrain::Ford => "ford",
            Terrain::Hill => "hill",
        }
    }

    pub fn from_name(name: &str) -> Option<Terrain> {
        Terrain::ALL.into_iter().find(|t| t.name() == name)
    }
}

/// What actually covers a cell right now. Derived from the terrain, the destructibles' state
/// and the structures; never stored on its own. Movement cost, sight and cover derive from
/// it (M3, M4).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Ground {
    Terrain(Terrain),
    Bridge(DestructibleId),
    Building(DestructibleId),
    /// What a destroyed building leaves.
    Rubble,
    /// A structure that changes the ground (sandbags, a roadblock): `kind` is its ground.
    Structure {
        id: StructureId,
        kind: GroundKind,
    },
}

impl Ground {
    /// Whether a soldier can walk here. Content-free, so the map validator can use it;
    /// movement classes (content) decide what each kind of unit can enter.
    pub fn walkable(self) -> bool {
        !matches!(self, Ground::Terrain(Terrain::Water) | Ground::Building(_))
    }

    /// The kind of ground, without the destructible's ID. Movement costs are per kind.
    pub fn kind(self) -> GroundKind {
        match self {
            Ground::Terrain(Terrain::Open) => GroundKind::Open,
            Ground::Terrain(Terrain::Road) => GroundKind::Road,
            Ground::Terrain(Terrain::Forest) => GroundKind::Forest,
            Ground::Terrain(Terrain::Water) => GroundKind::Water,
            Ground::Terrain(Terrain::Ford) => GroundKind::Ford,
            Ground::Terrain(Terrain::Hill) => GroundKind::Hill,
            Ground::Bridge(_) => GroundKind::Bridge,
            Ground::Rubble => GroundKind::Rubble,
            Ground::Building(_) => GroundKind::Building,
            Ground::Structure { kind, .. } => kind,
        }
    }
}

/// `Ground` without its IDs: what a movement class gives a cost for.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
#[repr(u8)]
pub enum GroundKind {
    Open = 0,
    Road = 1,
    Forest = 2,
    Water = 3,
    Ford = 4,
    Hill = 5,
    Bridge = 6,
    Rubble = 7,
    Building = 8,
    Sandbags = 9,
    Roadblock = 10,
    Trench = 11,
    /// A building that gives a side an ability (plan M15): a gun's pit, a drone station, an
    /// air control post.
    Post = 12,
    /// Dragon's teeth: concrete blocks that stop vehicles; infantry walks between them.
    Teeth = 13,
    /// Barbed wire: infantry nearly stops at it; a vehicle flattens it.
    BarbedWire = 14,
}

impl GroundKind {
    pub const COUNT: usize = 15;
    pub const ALL: [GroundKind; GroundKind::COUNT] = [
        GroundKind::Open,
        GroundKind::Road,
        GroundKind::Forest,
        GroundKind::Water,
        GroundKind::Ford,
        GroundKind::Hill,
        GroundKind::Bridge,
        GroundKind::Rubble,
        GroundKind::Building,
        GroundKind::Sandbags,
        GroundKind::Roadblock,
        GroundKind::Trench,
        GroundKind::Post,
        GroundKind::Teeth,
        GroundKind::BarbedWire,
    ];

    /// The name used in content files and messages (`"ford"`, `"bridge"`, …).
    pub fn name(self) -> &'static str {
        match self {
            GroundKind::Open => "open",
            GroundKind::Road => "road",
            GroundKind::Forest => "forest",
            GroundKind::Water => "water",
            GroundKind::Ford => "ford",
            GroundKind::Hill => "hill",
            GroundKind::Bridge => "bridge",
            GroundKind::Rubble => "rubble",
            GroundKind::Building => "building",
            GroundKind::Sandbags => "sandbags",
            GroundKind::Roadblock => "roadblock",
            GroundKind::Trench => "trench",
            GroundKind::Post => "post",
            GroundKind::Teeth => "teeth",
            GroundKind::BarbedWire => "barbed_wire",
        }
    }

    pub fn from_name(name: &str) -> Option<GroundKind> {
        GroundKind::ALL.into_iter().find(|k| k.name() == name)
    }

    pub fn index(self) -> usize {
        self as usize
    }
}

/// A structure's mark on the ground: its cells and the kind of ground it makes there.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Stamp {
    pub id: StructureId,
    pub cells: Vec<Cell>,
    pub kind: GroundKind,
}

/// The ground grid: the terrain, with each destructible stamped over its area, then each
/// structure that changes the ground. A destroyed bridge stamps nothing, so the water under
/// it shows through.
pub fn derive_ground(
    terrain: &Grid<Terrain>,
    destructibles: &[Destructible],
    stamps: &[Stamp],
) -> Grid<Ground> {
    let mut ground = Grid::new(
        terrain.width(),
        terrain.height(),
        terrain.cell_size(),
        Ground::Rubble,
    );
    for (g, &t) in ground.as_mut_slice().iter_mut().zip(terrain.as_slice()) {
        *g = Ground::Terrain(t);
    }
    for (i, d) in destructibles.iter().enumerate() {
        let id = DestructibleId(u16::try_from(i).expect("at most u16::MAX destructibles"));
        let stamp = match (d.kind, d.state) {
            (DestructibleKind::Bridge, DestructibleState::Intact { .. }) => Ground::Bridge(id),
            (DestructibleKind::Bridge, DestructibleState::Destroyed) => continue,
            (DestructibleKind::Building { .. }, DestructibleState::Intact { .. }) => {
                Ground::Building(id)
            }
            (DestructibleKind::Building { .. }, DestructibleState::Destroyed) => Ground::Rubble,
        };
        for y in d.area.min.y..=d.area.max.y {
            for x in d.area.min.x..=d.area.max.x {
                *ground.get_mut(Cell { x, y }) = stamp;
            }
        }
    }
    for s in stamps {
        for &cell in &s.cells {
            *ground.get_mut(cell) = Ground::Structure {
                id: s.id,
                kind: s.kind,
            };
        }
    }
    ground
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::core::grid::CellRect;

    fn strip() -> Grid<Terrain> {
        // . ~ ~ .
        let mut g = Grid::new(4, 1, 2.0, Terrain::Open);
        *g.get_mut(Cell { x: 1, y: 0 }) = Terrain::Water;
        *g.get_mut(Cell { x: 2, y: 0 }) = Terrain::Water;
        g
    }

    fn rect(x0: u32, x1: u32) -> CellRect {
        CellRect {
            min: Cell { x: x0, y: 0 },
            max: Cell { x: x1, y: 0 },
        }
    }

    fn destructible(
        kind: DestructibleKind,
        area: CellRect,
        state: DestructibleState,
    ) -> Destructible {
        Destructible {
            kind,
            name: "D".into(),
            area,
            state,
        }
    }

    fn row(g: &Grid<Ground>) -> Vec<Ground> {
        g.as_slice().to_vec()
    }

    #[test]
    fn names_round_trip() {
        for t in Terrain::ALL {
            assert_eq!(Terrain::from_name(t.name()), Some(t));
        }
        assert_eq!(Terrain::from_name("lava"), None);
    }

    #[test]
    fn an_intact_bridge_covers_the_water_and_a_destroyed_one_shows_it() {
        let intact = destructible(
            DestructibleKind::Bridge,
            rect(1, 2),
            DestructibleState::Intact { hp: 10.0 },
        );
        let id = DestructibleId(0);
        let ground = derive_ground(&strip(), std::slice::from_ref(&intact), &[]);
        assert_eq!(
            row(&ground),
            [
                Ground::Terrain(Terrain::Open),
                Ground::Bridge(id),
                Ground::Bridge(id),
                Ground::Terrain(Terrain::Open)
            ]
        );
        assert!(row(&ground).iter().all(|g| g.walkable()));

        let destroyed = Destructible {
            state: DestructibleState::Destroyed,
            ..intact
        };
        let ground = derive_ground(&strip(), &[destroyed], &[]);
        assert_eq!(row(&ground), row(&derive_ground(&strip(), &[], &[])));
        assert!(!ground.get(Cell { x: 1, y: 0 }).walkable());
    }

    #[test]
    fn a_building_blocks_until_it_becomes_rubble() {
        let kind = DestructibleKind::Building { capacity: 4 };
        let intact = destructible(kind, rect(3, 3), DestructibleState::Intact { hp: 1.0 });
        let ground = derive_ground(&strip(), &[intact], &[]);
        assert_eq!(
            *ground.get(Cell { x: 3, y: 0 }),
            Ground::Building(DestructibleId(0))
        );
        assert!(!ground.get(Cell { x: 3, y: 0 }).walkable());

        let destroyed = destructible(kind, rect(3, 3), DestructibleState::Destroyed);
        let ground = derive_ground(&strip(), &[destroyed], &[]);
        assert_eq!(*ground.get(Cell { x: 3, y: 0 }), Ground::Rubble);
        assert!(ground.get(Cell { x: 3, y: 0 }).walkable());
    }
}
