//! `harness battle --respond <file>`: a defense that reads the enemy commander's reports. On
//! each `Massing`, every living reserve squad is sent to the zone of the sector it names
//! (if the file has one): the player's commands, through the public API, nothing more.
//!
//! ```json
//! { "reserve": [ { "index": 14, "version": 1 }, … ],
//!   "zones": { "North crossing": { "index": 9, "version": 1 }, "Old town": …, … } }
//! ```
//!
//! The refs are the ones the defense log's commands make (deterministic: squads and zones
//! get refs in the order they're bought and drawn).

use std::collections::BTreeMap;

use serde::Deserialize;
use sim::ai::Report;
use sim::forces::SquadRef;
use sim::zones::ZoneRef;
use sim::{Command, Order, Place, Sim};

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Respond {
    pub reserve: Vec<SquadRef>,
    /// Sector name → the zone the reserve goes to when that sector is named.
    pub zones: BTreeMap<String, ZoneRef>,
}

impl Respond {
    /// The commands answering `report`: none unless it's a `Massing` on a sector with a zone.
    pub fn answer(&self, sim: &Sim, report: &Report) -> Vec<Command> {
        let Report::Massing { sector, .. } = report else {
            return Vec::new();
        };
        let name = &sim.map().sectors.get(*sector).name;
        let Some(&zone) = self.zones.get(name) else {
            return Vec::new();
        };
        self.reserve
            .iter()
            .filter(|&&squad| sim.forces().squads.find(squad).is_some())
            .map(|&squad| {
                Command::new(Order::Send {
                    squad,
                    to: Place::Zone { zone },
                })
            })
            .collect()
    }
}

/// The reports as a timeline: `M Old town 12s · A 48s · R 71s · G 90s` (massing on a
/// sector, the push going in, the reserve committed, regrouping), seconds of the assault.
pub fn timeline(sim: &Sim, reports: &[(u32, Report)]) -> String {
    let name = |s: sim::core::ids::SectorId| sim.map().sectors.get(s).name.clone();
    let parts: Vec<String> = reports
        .iter()
        .map(|(t, r)| match r {
            Report::Massing { sector, armor, .. } => {
                let armor = if *armor { " (armor)" } else { "" };
                format!("M {}{armor} {t}s", name(*sector))
            }
            Report::Attacking { .. } => format!("A {t}s"),
            Report::ReserveCommitted { .. } => format!("R {t}s"),
            Report::Regrouping => format!("G {t}s"),
        })
        .collect();
    if parts.is_empty() {
        "no reports".into()
    } else {
        parts.join(" · ")
    }
}
