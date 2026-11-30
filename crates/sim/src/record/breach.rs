//! The breach: the story of the first sector the player lost (plan M10, Decision 9), from
//! the record alone. The client writes the words.

use serde::Serialize;

use crate::core::ids::SectorId;
use crate::forces::Side;
use crate::map::Map;
use crate::record::{Moment, Record};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "ts", derive(tsify::Tsify))]
pub struct Breach {
    pub sector: SectorId,
    /// The tick it was taken.
    pub taken: u32,
    /// The tick the enemy commander's first `Massing` report named it, if one did before.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub reported: Option<u32>,
    /// The player's squads that broke in it before it fell.
    pub broke: u32,
    /// The player's squads destroyed in it before it fell.
    pub destroyed: u32,
    /// The enemy strikes that landed in it before it fell.
    pub strikes: u32,
}

/// The first sector of `player`'s the enemy took, and what led there; `None` if none fell.
pub fn breach(record: &Record, map: &Map, player: Side) -> Option<Breach> {
    let enemy = player.other();
    let moments = record.moments();
    let (taken, sector) = moments.iter().find_map(|t| match t.moment {
        Moment::SectorTaken { sector, by } if by == enemy => Some((t.tick, sector)),
        _ => None,
    })?;
    let before = moments.iter().filter(|t| t.tick <= taken);
    let inside = |at| map.sectors.sector_at(at) == sector;
    let mut b = Breach {
        sector,
        taken,
        reported: None,
        broke: 0,
        destroyed: 0,
        strikes: 0,
    };
    for t in before {
        match t.moment {
            Moment::Massing { sector: s, .. } if s == sector && b.reported.is_none() => {
                b.reported = Some(t.tick);
            }
            Moment::SquadBroke { side, at, .. } if side == player && inside(at) => b.broke += 1,
            Moment::SquadDestroyed { side, at, .. } if side == player && inside(at) => {
                b.destroyed += 1;
            }
            Moment::Strike { side, at, .. } if side == enemy && inside(at) => b.strikes += 1,
            _ => {}
        }
    }
    Some(b)
}
