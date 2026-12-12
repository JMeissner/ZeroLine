//! The defense standing when the assault starts, in the setup's format (plan M10,
//! Decision 12): the client keeps the last one, and a retry places it again.

use crate::content::Content;
use crate::core::events::{Deploy, EventQueue};
use crate::core::ids::ZoneId;
use crate::core::math::Vec2;
use crate::forces::{Rosters, Side, SquadOrder, Squads};
use crate::map::{Footprint, Map, Structure};
use crate::setup::{
    Defense, DefenseLine, DefensePiece, DefensePlace, DefenseSquad, DefenseStructure, DefenseZone,
};
use crate::zones::Zones;

/// What the report is built from.
pub struct DefenseReads<'a> {
    pub side: Side,
    pub zones: &'a Zones,
    pub squads: &'a Squads,
    pub rosters: &'a Rosters,
    /// Squads bought this tick, not spawned yet.
    pub deploying: &'a EventQueue<Deploy>,
    pub map: &'a Map,
    pub content: &'a Content,
    /// The structures the mission sells: what it placed itself (an asset it gives the
    /// player) isn't the player's defense, and a retry places it again on its own.
    pub sold: &'a [crate::core::ids::StructureDefId],
}

/// `side`'s zones (in store order), squads (in store order, then those bought this tick)
/// and structures (in store order).
pub fn report_defense(r: &DefenseReads<'_>) -> Defense {
    let zone_ids: Vec<ZoneId> = r
        .zones
        .iter()
        .filter(|(_, z)| z.side == r.side)
        .map(|(id, _)| id)
        .collect();
    let zones = zone_ids
        .iter()
        .map(|&id| DefenseZone {
            area: r.zones.get(id).expect("listed above").area,
        })
        .collect();
    let place = |order: SquadOrder, centroid: Vec2| -> DefensePlace {
        match order {
            SquadOrder::HoldZone { zone, .. } => {
                let index = r
                    .zones
                    .find(zone)
                    .and_then(|id| zone_ids.iter().position(|&z| z == id));
                match index {
                    Some(i) => DefensePlace::Zone {
                        zone: u32::try_from(i).unwrap_or(u32::MAX),
                    },
                    None => DefensePlace::Point { at: centroid },
                }
            }
            SquadOrder::Garrison { building } => DefensePlace::Building {
                building: r.map.destructible(building).name.clone(),
            },
            SquadOrder::MoveTo { to } => DefensePlace::Point { at: to },
            SquadOrder::Assault { to } => DefensePlace::Assault { at: to },
            SquadOrder::Wire { bridge } => DefensePlace::Wire {
                bridge: r.map.destructible(bridge).name.clone(),
            },
            SquadOrder::Emplaced { at, toward } => DefensePlace::Emplacement { at, toward },
            SquadOrder::Hold | SquadOrder::Construct { .. } => DefensePlace::Point { at: centroid },
        }
    };
    let mut squads: Vec<DefenseSquad> = r
        .squads
        .iter()
        .filter(|(_, s)| s.side == r.side)
        .map(|(id, s)| {
            let centroid = r.rosters.get(id).map_or(Vec2::ZERO, |ro| ro.centroid);
            DefenseSquad {
                unit: r.content.unit(s.unit).id.clone(),
                to: place(s.order, centroid),
            }
        })
        .collect();
    squads.extend(
        r.deploying
            .iter()
            .filter(|d| d.side == r.side)
            .map(|d| DefenseSquad {
                unit: r.content.unit(d.unit).id.clone(),
                to: place(d.order, Vec2::ZERO),
            }),
    );
    let structures = structures(r);
    Defense {
        zones,
        squads,
        structures,
        assault: Vec::new(),
    }
}

/// `side`'s structures in store order: a fixed shape as its piece; a line once, at its first
/// piece, when all its pieces stand, and otherwise each piece left as a line of its own.
fn structures(r: &DefenseReads<'_>) -> Vec<DefenseStructure> {
    let own: Vec<&Structure> = r
        .map
        .structures()
        .iter()
        .filter(|(_, s)| s.side == r.side && r.sold.contains(&s.def))
        .map(|(_, s)| s)
        .collect();
    let mut out = Vec::new();
    for s in &own {
        let kind = r.content.structure(s.def);
        let structure = kind.id.clone();
        match s.footprint {
            Footprint::Rect(area) => {
                let size = (area.max.x - area.min.x + 1, area.max.y - area.min.y + 1);
                out.push(DefenseStructure::Piece(DefensePiece {
                    structure,
                    at: area.min,
                    turned: size != kind.size(false),
                    length: None,
                }));
            }
            Footprint::Line {
                from, to, first, ..
            } => {
                let pieces = kind.pieces(Footprint::line(from, to));
                let standing =
                    |p: &Footprint| own.iter().any(|o| o.def == s.def && o.footprint == *p);
                if pieces.iter().all(|(p, _)| standing(p)) {
                    if first == 0 {
                        out.push(DefenseStructure::Line(DefenseLine {
                            structure,
                            from,
                            to,
                        }));
                    }
                } else {
                    let cells = s.footprint.cells();
                    let (Some(&a), Some(&b)) = (cells.first(), cells.last()) else {
                        continue;
                    };
                    out.push(DefenseStructure::Line(DefenseLine {
                        structure,
                        from: a,
                        to: b,
                    }));
                }
            }
        }
    }
    out
}
