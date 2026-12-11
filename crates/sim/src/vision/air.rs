//! Which enemy aircraft each side tracks (plans M18, M19): those within `air.sight` (on the
//! ground, m) of one of its squads' middles, or within the range of one of its standing air
//! search radars. AA fires only at what its side tracks, and the snapshot shows a side only
//! those. Rebuilt every tick, in the order they took off.
//!
//! The first time a side tracks an aircraft of a strike, it's warned once, on the radio
//! (`AircraftSpotted`): which kind, where, and which way it flies. A strike is remembered as
//! warned of while any of its aircraft is in the air.

use crate::air::Air;
use crate::content::{Content, Cue};
use crate::core::events::EventQueue;
use crate::core::math::{Scalar, Vec2};
use crate::forces::{Rosters, Side, Squads};
use crate::map::Map;
use crate::output::PresentationEvent;
use crate::vision::Vision;

/// A standing air search radar: whose, where (its footprint's middle) and how far it
/// reaches (m, on the ground).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Radar {
    pub side: Side,
    pub at: Vec2,
    pub range: Scalar,
}

/// Every standing air search radar, in store order.
pub fn radars(map: &Map, content: &Content) -> Vec<Radar> {
    map.structures()
        .iter()
        .filter(|(_, s)| s.standing())
        .filter_map(|(_, s)| {
            let range = content.structure(s.def).radar?;
            Some(Radar {
                side: s.side,
                at: map.footprint_center(&s.footprint),
                range,
            })
        })
        .collect()
}

/// Whether one of `side`'s radars covers `pos`.
pub fn cue(radars: &[Radar], side: Side, pos: Vec2) -> Cue {
    let covered = radars
        .iter()
        .any(|r| r.side == side && (r.at - pos).length_squared() <= r.range * r.range);
    if covered { Cue::Radar } else { Cue::Alone }
}

/// The aircraft each side tracks this tick, and a warning for each strike it sees for the
/// first time.
pub fn track(
    vision: &mut Vision,
    air: &Air,
    map: &Map,
    squads: &Squads,
    rosters: &Rosters,
    content: &Content,
    events: &mut EventQueue<PresentationEvent>,
) {
    let sight = content.air().sight;
    let radars = if air.is_empty() {
        Vec::new()
    } else {
        radars(map, content)
    };
    for side in Side::BOTH {
        let Vision {
            tracked, warned, ..
        } = vision;
        let (tracked, warned) = (&mut tracked[side as usize], &mut warned[side as usize]);
        tracked.clear();
        warned.retain(|&strike| air.iter().any(|(_, a)| a.strike == strike));
        for (id, a) in air.iter().filter(|(_, a)| a.side != side) {
            let near_squad = squads.iter().any(|(sid, s)| {
                s.side == side
                    && rosters
                        .get(sid)
                        .is_some_and(|r| (r.centroid - a.pos).length() <= sight + r.extent)
            });
            if !near_squad && cue(&radars, side, a.pos) == Cue::Alone {
                continue;
            }
            tracked.push(id);
            if !warned.contains(&a.strike) {
                warned.push(a.strike);
                events.push(PresentationEvent::AircraftSpotted {
                    at: a.pos,
                    heading: a.heading,
                    aircraft: a.def.0,
                    side: a.side,
                    by: side,
                });
            }
        }
    }
}
