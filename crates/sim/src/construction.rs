//! Engineers building during the assault (`Order::Construct`). `work` counts what each
//! squad on a `Construct` order puts into the site it builds next this tick, as `Work`
//! requests; `map::build`, the only writer of structures, adds them up and raises each cell
//! as its share is done.
//!
//! Each tick of the assault, each soldier of such a squad adds one tick of work if he stands
//! within `build.reach` of the next cell to build and isn't pinned, and his squad isn't
//! falling back or routed: building under fire stops, as wiring does. A site's work never
//! decays; the next squad picks up where the last stopped.

use crate::content::Content;
use crate::core::events::{EventQueue, Work};
use crate::forces::{Agents, Rosters, SquadOrder, Squads};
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
        let SquadOrder::Construct { from, to } = squad.order else {
            continue;
        };
        if squad.state.shaken() || !r.content.unit(squad.unit).builds {
            continue;
        }
        let Some((site, cell)) = r.map.next_to_build(from, to, squad.side) else {
            continue;
        };
        let Some(roster) = r.rosters.get(id) else {
            continue;
        };
        let at = r.map.cell_center(cell);
        let working = roster
            .members
            .iter()
            .filter_map(|&m| r.agents.get(m))
            .filter(|a| {
                !combat.pinned(a.suppression) && (a.pos - at).length() <= combat.build.reach
            })
            .count();
        if working > 0 {
            out.push(Work {
                site,
                ticks: u32::try_from(working).expect("squads are small"),
            });
        }
    }
}

#[cfg(test)]
mod tests;
