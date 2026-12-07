//! Engineers building during the assault (`Order::Construct`). `work` counts what each
//! squad on a `Construct` order puts into the site it builds next this tick, as `Work`
//! requests; `map::build`, the only writer of structures, adds them up and raises each cell
//! as its share is done.
//!
//! Each tick of the assault, each soldier of such a squad adds one tick of work if he stands
//! within `build.reach` of the next cell to build and isn't pinned, and his squad isn't
//! falling back or routed: building under fire stops, as wiring does. A site's work never
//! decays; the next squad picks up where the last stopped.

use crate::content::{CombatRules, Content};
use crate::core::events::{EventQueue, Work};
use crate::core::ids::StructureId;
use crate::core::math::Vec2;
use crate::forces::{Agent, Agents, Rosters, Squad, SquadOrder, Squads};
use crate::map::Map;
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
        let Some((site, at)) = work_site(squad, r.map, r.content) else {
            continue;
        };
        let Some(roster) = r.rosters.get(id) else {
            continue;
        };
        let working = roster
            .members
            .iter()
            .filter_map(|&m| r.agents.get(m))
            .filter(|a| at_work(a, at, combat))
            .count();
        if working > 0 {
            out.push(Work {
                site,
                ticks: u32::try_from(working).expect("squads are small"),
            });
        }
    }
}

/// The site `squad` builds on now and the centre of its next cell (m): for a squad of a unit
/// that builds, on a `Construct` order with something left to build, and not falling back
/// or routed.
pub fn work_site(squad: &Squad, map: &Map, content: &Content) -> Option<(StructureId, Vec2)> {
    let SquadOrder::Construct { from, to } = squad.order else {
        return None;
    };
    if squad.state.shaken() || !content.unit(squad.unit).builds {
        return None;
    }
    let (site, cell) = map.next_to_build(from, to, squad.side, content)?;
    Some((site, map.cell_center(cell)))
}

/// Whether a soldier works on the cell centred at `at`: within `build.reach` of it and not
/// pinned.
pub fn at_work(agent: &Agent, at: Vec2, rules: &CombatRules) -> bool {
    !rules.pinned(agent.suppression) && (agent.pos - at).length() <= rules.build.reach
}

#[cfg(test)]
mod tests;
