//! The defense standing when the assault starts, in the setup's format (plan M10,
//! Decision 12): the client keeps the last one, and a retry places it again.

use crate::content::{Content, StructureShape};
use crate::core::events::{Deploy, EventQueue};
use crate::core::ids::ZoneId;
use crate::core::math::Vec2;
use crate::forces::{Rosters, Side, SquadOrder, Squads};
use crate::map::Map;
use crate::setup::{Defense, DefensePlace, DefenseSquad, DefenseStructure, DefenseZone};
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
            SquadOrder::Hold => DefensePlace::Point { at: centroid },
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
    let structures = r
        .map
        .structures()
        .iter()
        .filter(|(_, s)| s.side == r.side)
        .map(|(_, s)| {
            let kind = r.content.structure(s.def);
            let width = s.area.max.x - s.area.min.x + 1;
            let height = s.area.max.y - s.area.min.y + 1;
            let (turned, length) = match kind.shape {
                StructureShape::Fixed { .. } => ((width, height) != kind.size(false), None),
                StructureShape::Line { length, .. } => {
                    let long = width.max(height);
                    (height > width, (long != length.default).then_some(long))
                }
            };
            DefenseStructure {
                structure: kind.id.clone(),
                at: s.area.min,
                turned,
                length,
            }
        })
        .collect();
    Defense {
        zones,
        squads,
        structures,
    }
}
