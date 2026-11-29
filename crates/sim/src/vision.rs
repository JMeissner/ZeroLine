//! Vision: what each side sees. The only writer of the fog.
//!
//! - **Fog** is per side, on a 4 m sight grid (`SightGrid`). Each squad looks from its eye
//!   (the member nearest its centroid) out to its unit's sight, by symmetric shadowcasting.
//!   A squad with soldiers in a building also looks from each one's seat: a garrison sees
//!   out of every wall it sits at, not through the building.
//!   Squads cast over `VISION_PERIOD` ticks into the side's `next` grid (a quarter per
//!   tick, by squad slot), which then replaces `current`. Visibility lags by at most
//!   `VISION_PERIOD` ticks; the fog is state and is hashed.
//! - **Line of fire** between two soldiers is checked on the 2 m ground grid
//!   (`line_clear`). Both use the content's `blocksSight` table.

mod fog;
mod line;
mod shadowcast;
mod sight_grid;

pub use fog::{Bits, Fog};
pub use line::line_clear;
pub use sight_grid::SightGrid;

use crate::behavior::{Stance, Stances};
use crate::content::{Content, SightGridInfo};
use crate::core::clock::Tick;
use crate::core::events::{EventQueue, MapChanged};
use crate::core::math::{Scalar, Vec2};
use crate::forces::{Rosters, Side, SquadRef, Squads};
use crate::map::{GroundKind, Map};

/// Ticks over which every squad casts once (5 Hz at 20 ticks/s).
pub const VISION_PERIOD: u32 = 4;

#[derive(Clone, Debug)]
pub struct Vision {
    sight: SightGrid,
    /// Indexed by `Side as usize`.
    fog: [Fog; 2],
}

impl Vision {
    /// Empty fog over the map's sight grid. `init` fills it.
    pub fn new(map: &Map, content: &Content) -> Vision {
        let sight = SightGrid::new(map.ground(), content.combat());
        let fog = Fog::new(sight.width(), sight.height());
        Vision {
            fog: [fog.clone(), fog],
            sight,
        }
    }

    /// Whether `side` sees the spot `pos`. (Its own soldiers it always knows about; that's
    /// for the caller to decide.)
    pub fn sees(&self, side: Side, pos: Vec2) -> bool {
        let c = self.sight.cell_of(pos);
        #[allow(clippy::cast_possible_wrap)] // sight grids are at most 512 cells a side
        self.fog[side as usize].current.get(c.x as i32, c.y as i32)
    }

    /// A side's fog: `current` is what it sees, `next` is being filled.
    pub fn fog(&self, side: Side) -> &Fog {
        &self.fog[side as usize]
    }

    pub fn sight_grid(&self) -> &SightGrid {
        &self.sight
    }

    pub fn info(&self) -> SightGridInfo {
        SightGridInfo {
            width: self.sight.width(),
            height: self.sight.height(),
            cell_size: self.sight.cell_size(),
        }
    }
}

/// One tick of vision: patch the sight grid where the map changed, let this tick's quarter
/// of the squads cast into `next`, and swap on the last tick of the period.
#[allow(clippy::too_many_arguments)] // the stores vision reads, spelled out (architecture §3)
pub fn update(
    vision: &mut Vision,
    map: &Map,
    squads: &Squads,
    rosters: &Rosters,
    stances: &Stances,
    content: &Content,
    changes: &EventQueue<MapChanged>,
    clock: Tick,
) {
    for change in changes {
        vision
            .sight
            .patch(map.ground(), content.combat(), change.area);
    }
    let phase = clock.0 % VISION_PERIOD;
    let eyes = Eyes {
        map,
        squads,
        rosters,
        stances,
        content,
    };
    cast_squads(vision, &eyes, Some(phase));
    if phase == VISION_PERIOD - 1 {
        for fog in &mut vision.fog {
            fog.swap();
        }
    }
}

/// Fills `current` from every squad at once, so the first tick already has fog.
pub fn init(
    vision: &mut Vision,
    map: &Map,
    squads: &Squads,
    rosters: &Rosters,
    stances: &Stances,
    content: &Content,
) {
    let eyes = Eyes {
        map,
        squads,
        rosters,
        stances,
        content,
    };
    cast_squads(vision, &eyes, None);
    for fog in &mut vision.fog {
        fog.swap();
    }
}

/// What the eyes are cast from.
struct Eyes<'a> {
    map: &'a Map,
    squads: &'a Squads,
    rosters: &'a Rosters,
    stances: &'a Stances,
    content: &'a Content,
}

/// Casts every squad whose slot falls in `phase` (or all of them) into its side's `next`.
fn cast_squads(vision: &mut Vision, from: &Eyes<'_>, phase: Option<u32>) {
    let Eyes {
        map,
        squads,
        rosters,
        stances,
        content,
    } = *from;
    let Vision { sight, fog } = vision;
    // Eyes in the same sight cell with the same reach see the same: cast each once.
    let mut eyes: Vec<Eye> = Vec::new();
    for (id, squad) in squads.iter() {
        if phase.is_some_and(|p| SquadRef::of(id).index % VISION_PERIOD != p) {
            continue;
        }
        let Some(roster) = rosters.get(id) else {
            continue;
        };
        let unit = content.unit(squad.unit);
        let bonus = if map.ground_kind_at(roster.eye) == Some(GroundKind::Hill) {
            content.combat().hill.sight
        } else {
            1.0
        };
        eyes.push(Eye::new(sight, squad.side, roster.eye, unit.sight * bonus));
        for &m in roster.members {
            if let Stance::Seated { building, seat } = stances.get(m)
                && let Some(&cell) = map.seats(building).get(usize::from(seat))
            {
                let at = map.cell_center(cell);
                eyes.push(Eye::new(sight, squad.side, at, unit.sight));
            }
        }
    }
    eyes.sort_unstable();
    eyes.dedup();
    for eye in eyes {
        let next = &mut fog[eye.side as usize].next;
        shadowcast::cast(
            (eye.x, eye.y),
            eye.radius,
            |x, y| sight.blocks(x, y),
            |x, y| next.set(x, y),
        );
    }
}

/// Where a squad looks from, in sight cells, and how far.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
struct Eye {
    side: Side,
    x: i32,
    y: i32,
    radius: i32,
}

impl Eye {
    #[allow(clippy::cast_possible_truncation, clippy::cast_possible_wrap)]
    fn new(sight: &SightGrid, side: Side, at: Vec2, range: Scalar) -> Eye {
        let c = sight.cell_of(at);
        Eye {
            side,
            x: c.x as i32,
            y: c.y as i32,
            radius: (range / sight.cell_size()) as i32,
        }
    }
}

#[cfg(test)]
mod tests;
