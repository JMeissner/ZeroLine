//! Engineers building during the assault (`Order::Construct`). `work` counts what each
//! squad on a `Construct` order puts into the site it builds next this tick, as `Work`
//! requests; `map::build`, the only writer of structures, adds them up and raises each cell
//! as its share is done.
//!
//! Each tick of the assault, each soldier of such a squad adds one tick of work if he stands
//! within `build.reach` of where it's built (`WorkPlace`) and isn't pinned, and his squad
//! isn't falling back or routed: building under fire stops, as wiring does. A site's work
//! never decays; the next squad picks up where the last stopped.

use crate::content::{CombatRules, Content};
use crate::core::events::{EventQueue, Work};
use crate::core::ids::StructureId;
use crate::core::math::{Scalar, Vec2, vec2};
use crate::forces::{Agent, Agents, Rosters, Squad, SquadOrder, Squads};
use crate::map::{CellArea, Footprint, Map};
use crate::mission::Phase;

/// What `work` reads.
pub struct Reads<'a> {
    pub squads: &'a Squads,
    pub rosters: &'a Rosters,
    pub agents: &'a Agents,
    pub map: &'a Map,
    pub content: &'a Content,
    pub phase: Phase,
}

/// Pushes this tick's work on each site, squad by squad in store order. Nothing outside the
/// assault.
pub fn work(r: &Reads<'_>, out: &mut EventQueue<Work>) {
    if !matches!(r.phase, Phase::Assault { .. }) {
        return;
    }
    let combat = r.content.combat();
    for (id, squad) in r.squads.iter() {
        let Some((site, place)) = work_site(squad, r.map, r.content) else {
            continue;
        };
        let Some(roster) = r.rosters.get(id) else {
            continue;
        };
        let working = roster
            .members
            .iter()
            .filter_map(|&m| r.agents.get(m))
            .filter(|a| at_work(a, place, combat))
            .count();
        if working > 0 {
            out.push(Work {
                site,
                ticks: u32::try_from(working).expect("squads are small"),
            });
        }
    }
}

/// Where engineers work on a site, in m: a line is built in order along it, at its next
/// cell (`min == max`, that cell's centre); a fixed shape (a minefield) anywhere on it, as
/// the squad spreads over the field (its cells still go down in order).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct WorkPlace {
    min: Vec2,
    max: Vec2,
}

impl WorkPlace {
    /// How far `p` is from it (0 on it).
    pub fn distance(self, p: Vec2) -> Scalar {
        let nearest = vec2(
            p.x.clamp(self.min.x, self.max.x),
            p.y.clamp(self.min.y, self.max.y),
        );
        (p - nearest).length()
    }
}

/// The site `squad` builds on now and where on it it works: for a squad of a unit that
/// builds, on a `Construct` order with something left to build, and not falling back or
/// routed.
pub fn work_site(squad: &Squad, map: &Map, content: &Content) -> Option<(StructureId, WorkPlace)> {
    let SquadOrder::Construct { from, to } = squad.order else {
        return None;
    };
    if squad.state.shaken() || !content.unit(squad.unit).builds {
        return None;
    }
    let (site, cell) = map.next_to_build(from, to, squad.side, content)?;
    let place = match map.structure(site)?.footprint {
        Footprint::Rect(r) => {
            let (min, max) = crate::zones::bounds(
                CellArea {
                    x: r.min.x,
                    y: r.min.y,
                    width: r.max.x - r.min.x + 1,
                    height: r.max.y - r.min.y + 1,
                },
                map.cell_size(),
            );
            WorkPlace { min, max }
        }
        Footprint::Line { .. } => {
            let at = map.cell_center(cell);
            WorkPlace { min: at, max: at }
        }
    };
    Some((site, place))
}

/// Whether a soldier works on `place`: within `build.reach` of it and not pinned.
pub fn at_work(agent: &Agent, place: WorkPlace, rules: &CombatRules) -> bool {
    !rules.pinned(agent.suppression) && place.distance(agent.pos) <= rules.build.reach
}

#[cfg(test)]
mod tests;
