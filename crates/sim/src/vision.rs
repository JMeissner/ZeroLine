//! Vision: what each side sees. The only writer of the fog.
//!
//! - **Fog** is per side, on a 4 m sight grid (`SightGrid`). Each squad looks *far* from its
//!   eye (the member nearest its centroid) out to its unit's sight, by symmetric
//!   shadowcasting: walls stop it, and trees beyond the see-out. From the open it sees the
//!   tree line, not into the wood; from the fringe of a wood (`SightGrid::fringe`) it sees
//!   out, and so does every soldier standing there, from his own spot. Seeing out of a wood
//!   is easier than seeing into it.
//!   A squad with soldiers in a building also looks from each one's seat: a garrison sees
//!   out of every wall it sits at, not through the building.
//!   Near trees (`SightGrid::trees_near`) every soldier also looks *near*: out to the
//!   short sight, through trees, so soldiers in a wood see each other at close range, as
//!   the line of fire lets them shoot. Away from trees a near look adds nothing the
//!   squad's far one doesn't, so it's skipped.
//!   Squads cast over `VISION_PERIOD` ticks into the side's `next` grid (a quarter per
//!   tick, by squad slot), which then replaces `current`. Visibility lags by at most
//!   `VISION_PERIOD` ticks; the fog is state and is hashed.
//! - **Aircraft** (`air::track`): each side tracks the enemy aircraft near its squads or in
//!   range of its air search radars (plan M19), and is warned once per strike.
//! - **Towers** (a structure with `sight`, an observation post) look far from their
//!   footprint's middle for the side that built them, once they stand, over their own walls.
//!   They cast once per period, with the squads of its first tick.
//! - **Reveals** (a recon drone's effect) set every sight cell within their radius in their
//!   side's `next` grid just before the swap: no line of sight, so they see into forest and
//!   buildings (plan M9, Decision 8).
//! - **Muzzle flashes** (`flash`): a soldier who fires shows his sight cell to the enemy for
//!   `muzzleFlash`, set into its `next` grid at each swap like a reveal. A soldier hidden in
//!   a wood's fringe gets the first shots, then is fired back at.
//! - **Line of fire** between two soldiers is checked on the 2 m ground grid
//!   (`line_clear`): walls hide, trees hide beyond the short sight unless within the
//!   see-out of either soldier. It's symmetric; the fog is not. Both use the content's
//!   `sight` table, `shortSight` and `seeOut`.

mod air;
mod flash;
mod fog;
mod line;
mod shadowcast;
mod sight_grid;
mod sightlines;

use std::collections::BTreeMap;

pub use air::{Radar, cue, radars, track};
pub use flash::flash;
pub use fog::{Bits, Fog};
pub use line::line_clear;
pub use sight_grid::SightGrid;
use sightlines::Sightlines;

use crate::abilities::{EffectKind, Effects};
use crate::behavior::{Stance, Stances};
use crate::content::{Content, Sight, SightGridInfo};
use crate::core::clock::Tick;
use crate::core::events::{EventQueue, MapChanged};
use crate::core::ids::{AircraftId, StrikeId};
use crate::core::math::{Scalar, Vec2};
use crate::forces::{Agents, Rosters, Side, SquadRef, Squads};
use crate::map::{GroundKind, Map};

/// Ticks over which every squad casts once (5 Hz at 20 ticks/s).
pub const VISION_PERIOD: u32 = 4;

#[derive(Clone, Debug)]
pub struct Vision {
    sight: SightGrid,
    /// Indexed by `Side as usize`.
    fog: [Fog; 2],
    /// The muzzle flashes each side sees (indexed by `Side as usize`): a sight cell's index
    /// (`y × width + x`) and when its flash ends.
    flashes: [BTreeMap<u32, Tick>; 2],
    /// Last period's casts, to reuse where an eye hasn't moved.
    sightlines: Sightlines,
    /// The enemy aircraft each side tracks (indexed by `Side as usize`), in the order they
    /// took off (`air::track`, every tick).
    tracked: [Vec<AircraftId>; 2],
    /// The strikes each side has been warned of on the radio (plan M19), while any of their
    /// aircraft is in the air, in the order it first tracked them.
    warned: [Vec<StrikeId>; 2],
}

impl Vision {
    /// Empty fog over the map's sight grid. `init` fills it.
    pub fn new(map: &Map, content: &Content) -> Vision {
        let sight = SightGrid::new(map.ground(), content.combat());
        let fog = Fog::new(sight.width(), sight.height());
        Vision {
            fog: [fog.clone(), fog],
            sight,
            flashes: [BTreeMap::new(), BTreeMap::new()],
            sightlines: Sightlines::default(),
            tracked: [Vec::new(), Vec::new()],
            warned: [Vec::new(), Vec::new()],
        }
    }

    /// The enemy aircraft `side` tracks, in the order they took off.
    pub fn tracked(&self, side: Side) -> &[AircraftId] {
        &self.tracked[side as usize]
    }

    /// The strikes `side` has been warned of, while any of their aircraft flies.
    pub fn warned(&self, side: Side) -> &[StrikeId] {
        &self.warned[side as usize]
    }

    /// Whether `side` knows where aircraft `id` of `of` is: its own, or one it tracks.
    pub fn knows_aircraft(&self, side: Side, of: Side, id: AircraftId) -> bool {
        of == side || self.tracked(side).contains(&id)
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

    /// The muzzle flashes `side` sees: a sight cell's index and when its flash ends.
    pub fn flashes(&self, side: Side) -> &BTreeMap<u32, Tick> {
        &self.flashes[side as usize]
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
/// of the squads cast into `next`, and on the last tick of the period add the reveals and
/// swap.
#[allow(clippy::too_many_arguments)] // the stores vision reads, spelled out (architecture §3)
pub fn update(
    vision: &mut Vision,
    map: &Map,
    squads: &Squads,
    agents: &Agents,
    rosters: &Rosters,
    stances: &Stances,
    content: &Content,
    effects: &Effects,
    changes: &EventQueue<MapChanged>,
    clock: Tick,
) {
    for change in changes {
        let patched = vision
            .sight
            .patch(map.ground(), content.combat(), change.area);
        vision.sightlines.forget(patched);
    }
    let phase = clock.0 % VISION_PERIOD;
    let eyes = Eyes {
        map,
        squads,
        agents,
        rosters,
        stances,
        content,
    };
    cast_squads(vision, &eyes, Some(phase), clock);
    if phase == 0 {
        cast_towers(vision, map, content, clock);
    }
    if phase == VISION_PERIOD - 1 {
        vision.sightlines.prune(clock);
        reveal(vision, effects);
        flash::show(vision, clock);
        for fog in &mut vision.fog {
            fog.swap();
        }
    }
}

/// Sets every sight cell whose center is within a reveal in its side's `next`.
#[allow(clippy::cast_possible_truncation, clippy::cast_possible_wrap)] // sight grids are small
#[allow(clippy::cast_precision_loss)]
fn reveal(vision: &mut Vision, effects: &Effects) {
    let Vision { sight, fog, .. } = vision;
    let size = sight.cell_size();
    for (_, effect) in effects.iter() {
        let EffectKind::Reveal { at, radius } = effect.kind;
        let next = &mut fog[effect.side as usize].next;
        let (lo, hi) = (
            sight.cell_of(at - crate::core::math::vec2(radius, radius)),
            sight.cell_of(at + crate::core::math::vec2(radius, radius)),
        );
        for y in lo.y..=hi.y {
            for x in lo.x..=hi.x {
                let center =
                    crate::core::math::vec2((x as Scalar + 0.5) * size, (y as Scalar + 0.5) * size);
                if (center - at).length_squared() <= radius * radius {
                    next.set(x as i32, y as i32);
                }
            }
        }
    }
}

/// Fills `current` from every squad at once, so the first tick already has fog.
pub fn init(
    vision: &mut Vision,
    map: &Map,
    squads: &Squads,
    agents: &Agents,
    rosters: &Rosters,
    stances: &Stances,
    content: &Content,
) {
    let eyes = Eyes {
        map,
        squads,
        agents,
        rosters,
        stances,
        content,
    };
    cast_squads(vision, &eyes, None, Tick(0));
    cast_towers(vision, map, content, Tick(0));
    for fog in &mut vision.fog {
        fog.swap();
    }
}

/// Casts every standing structure that sees (an observation post) into its side's `next`,
/// from its footprint's middle, out to its sight (farther on a hill, as a squad's eye).
fn cast_towers(vision: &mut Vision, map: &Map, content: &Content, now: Tick) {
    let Vision {
        sight,
        fog,
        sightlines,
        ..
    } = vision;
    for (_, s) in map.structures().iter() {
        let Some(range) = content.structure(s.def).sight else {
            continue;
        };
        if !s.standing() {
            continue;
        }
        let at = map.footprint_center(&s.footprint);
        let on_hill = map
            .cell_at(at)
            .is_some_and(|c| map.bare_ground(c) == GroundKind::Hill);
        let bonus = if on_hill {
            content.combat().hill.sight
        } else {
            1.0
        };
        let eye = Eye {
            looks: Looks::Tower,
            ..Eye::far(sight, s.side, at, range * bonus)
        };
        sightlines.reveal(eye, sight, &mut fog[eye.side as usize].next, now);
    }
}

/// The sight cells (`SightGrid`'s 4 m cells) one soldier at `at` sees out to `range` m, with
/// its ground's bonus as a squad's (a hill sees farther), and near trees through them out to
/// the short sight: the map editor's Sight tool. The same casts as the fog, on `sight`,
/// built once per map.
#[allow(
    clippy::cast_possible_truncation,
    clippy::cast_possible_wrap,
    clippy::cast_sign_loss
)]
pub fn seen_from(
    sight: &SightGrid,
    map: &Map,
    content: &Content,
    at: Vec2,
    range: Scalar,
) -> Vec<crate::core::grid::Cell> {
    let bonus = if map.ground_kind_at(at) == Some(GroundKind::Hill) {
        content.combat().hill.sight
    } else {
        1.0
    };
    let far = Eye::far(sight, Side::Defender, at, range * bonus);
    let near = Eye::near(sight, Side::Defender, at, range);
    let (w, h) = (sight.width() as i32, sight.height() as i32);
    let mut out = Vec::new();
    for eye in std::iter::once(far).chain(near) {
        eye.cast(sight, |x, y| {
            if x >= 0 && y >= 0 && x < w && y < h {
                out.push(crate::core::grid::Cell {
                    x: x as u32,
                    y: y as u32,
                });
            }
        });
    }
    out.sort_by_key(|c| (c.y, c.x));
    out.dedup();
    out
}

/// What the eyes are cast from.
struct Eyes<'a> {
    map: &'a Map,
    squads: &'a Squads,
    agents: &'a Agents,
    rosters: &'a Rosters,
    stances: &'a Stances,
    content: &'a Content,
}

/// Casts every squad whose slot falls in `phase` (or all of them) into its side's `next`.
fn cast_squads(vision: &mut Vision, from: &Eyes<'_>, phase: Option<u32>, now: Tick) {
    let Eyes {
        map,
        squads,
        agents,
        rosters,
        stances,
        content,
    } = *from;
    let Vision {
        sight,
        fog,
        sightlines,
        ..
    } = vision;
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
        eyes.push(Eye::far(sight, squad.side, roster.eye, unit.sight * bonus));
        for &m in roster.members {
            let seat = match stances.get(m) {
                Stance::Seated { building, seat } => map.seats(building).get(usize::from(seat)),
                _ => None,
            };
            let at = if let Some(&cell) = seat {
                let at = map.cell_center(cell);
                eyes.push(Eye::far(sight, squad.side, at, unit.sight));
                at
            } else if let Some(agent) = agents.get(m) {
                // In the fringe of a wood, he sees out from where he stands.
                if sight.fringe(sight.cell_of(agent.pos)) {
                    eyes.push(Eye::far(sight, squad.side, agent.pos, unit.sight));
                }
                agent.pos
            } else {
                continue;
            };
            eyes.extend(Eye::near(sight, squad.side, at, unit.sight));
        }
    }
    eyes.sort_unstable();
    eyes.dedup();
    for eye in eyes {
        sightlines.reveal(eye, sight, &mut fog[eye.side as usize].next, now);
    }
}

/// Where a soldier looks from, in sight cells, how far, and through what.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
struct Eye {
    side: Side,
    x: i32,
    y: i32,
    radius: i32,
    looks: Looks,
}

/// Which cells stop an eye's cast.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum Looks {
    /// Walls, and trees beyond the see-out: from the open it sees the tree line, not into
    /// the wood; from the fringe of a wood it sees out through the trees round it.
    Far,
    /// Walls only: it sees through trees, out to the short sight.
    Near,
    /// As `Far`, but over its own walls: nothing in the cells next to it stops it (a tower
    /// standing on ground that blocks sight).
    Tower,
}

impl Eye {
    /// Looking out to `range` m.
    #[allow(clippy::cast_possible_truncation, clippy::cast_possible_wrap)]
    fn far(sight: &SightGrid, side: Side, at: Vec2, range: Scalar) -> Eye {
        let c = sight.cell_of(at);
        Eye {
            side,
            x: c.x as i32,
            y: c.y as i32,
            radius: (range / sight.cell_size()) as i32,
            looks: Looks::Far,
        }
    }

    /// Looking through trees out to the short sight (rounded up to whole cells, so the fog
    /// doesn't hide what the line of fire allows), but no farther than `range` m. Only near
    /// trees: elsewhere it would see nothing the squad's far eye doesn't.
    #[allow(clippy::cast_possible_truncation, clippy::cast_possible_wrap)]
    fn near(sight: &SightGrid, side: Side, at: Vec2, range: Scalar) -> Option<Eye> {
        let c = sight.cell_of(at);
        sight.trees_near(c).then(|| Eye {
            side,
            x: c.x as i32,
            y: c.y as i32,
            radius: sight.short_reach().min((range / sight.cell_size()) as i32),
            looks: Looks::Near,
        })
    }

    fn cast(self, sight: &SightGrid, reveal: impl FnMut(i32, i32)) {
        let see_out2 = sight.see_out2();
        let stops = |x: i32, y: i32| {
            let (dx, dy) = (x - self.x, y - self.y);
            if self.looks == Looks::Tower && dx.abs() <= 1 && dy.abs() <= 1 {
                return false;
            }
            match sight.sight(x, y) {
                Sight::Clear => false,
                Sight::Short => self.looks != Looks::Near && dx * dx + dy * dy > see_out2,
                Sight::Blocked => true,
            }
        };
        shadowcast::cast((self.x, self.y), self.radius, stops, reveal);
    }
}

#[cfg(test)]
mod tests;
