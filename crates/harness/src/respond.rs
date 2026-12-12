//! `harness battle --respond <file>`: a defense that reads the enemy commander's reports. On
//! each `Massing`, every living reserve squad is sent to the zone of the sector it names
//! (if the file has one); with `barrage`, that ability is cast at the report's staging point
//! as soon as the defender can (ready, and the points to pay): an area ability on the point,
//! a line ability (the air strike) from it toward the sector it names. The player's
//! commands, through the public API, nothing more.
//!
//! With `"blow": "wired"`, it blows each bridge the defender has wired as soon as it's
//! wired.
//!
//! ```json
//! { "reserve": [ { "index": 14, "version": 1 }, … ],
//!   "zones": { "North crossing": { "index": 9, "version": 1 }, "Old town": …, … },
//!   "barrage": "artillery_barrage", "blow": "wired" }
//! ```
//!
//! The refs are the ones the defense log's commands make (deterministic: squads and zones
//! get refs in the order they're bought and drawn).

use std::collections::BTreeMap;

use serde::Deserialize;
use sim::ai::Report;
use sim::core::math::Vec2;
use sim::forces::{Side, SquadRef};
use sim::zones::ZoneRef;
use sim::{Command, Order, Place, Sim, Target, View};

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Respond {
    pub reserve: Vec<SquadRef>,
    /// Sector name → the zone the reserve goes to when that sector is named.
    pub zones: BTreeMap<String, ZoneRef>,
    /// An ability id cast at each `Massing`'s staging point, once the defender can.
    #[serde(default)]
    pub barrage: Option<String>,
    /// When to blow the bridges the defender wires.
    #[serde(default)]
    pub blow: Blow,
}

/// When `--respond` blows a bridge.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Blow {
    /// Never: the command log blows them, or nobody does.
    #[default]
    Never,
    /// As soon as the defender has wired it.
    Wired,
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

impl Respond {
    /// The barrage at `at` if the defender can cast it now (ready, and the points to pay);
    /// a line runs from `at` toward `sector`'s rally point.
    pub fn shell(&self, sim: &Sim, at: Vec2, sector: sim::core::ids::SectorId) -> Option<Command> {
        let id = self.barrage.as_deref()?;
        let content = sim.content();
        let ability = content.ability_id(id)?;
        let snapshot = sim.snapshot(View::of(Side::Defender));
        let ready = snapshot
            .abilities()
            .any(|a| a.def == ability.0 && a.ready == 0);
        let affordable = sim.command_points(Side::Defender) >= content.ability(ability).cost;
        let target = match content.ability(ability).target {
            sim::content::TargetDef::Area { .. } => Target::Point { at },
            sim::content::TargetDef::Line { .. } => Target::Line {
                from: at,
                toward: sim.map().rally_point(sector),
            },
            // A helicopter moving a squad shells nothing.
            sim::content::TargetDef::Lift { .. } => return None,
        };
        (ready && affordable).then(|| Command::new(Order::UseAbility { ability, target }))
    }
}

impl Respond {
    /// `blow` for every standing bridge the defender has wired, if the file says so.
    pub fn blow(&self, sim: &Sim) -> Vec<Command> {
        if self.blow == Blow::Never || !matches!(sim.phase(), sim::Phase::Assault { .. }) {
            return Vec::new();
        }
        let rules = sim.content().combat().wire;
        sim.map()
            .destructibles()
            .iter()
            .enumerate()
            .filter(|(_, d)| {
                d.kind == sim::map::DestructibleKind::Bridge
                    && d.state != sim::map::DestructibleState::Destroyed
            })
            .filter_map(|(i, _)| u16::try_from(i).ok().map(sim::core::ids::DestructibleId))
            .filter(|&b| sim.charges().wired(Side::Defender, b, &rules))
            .map(|bridge| Command::new(Order::Blow { bridge }))
            .collect()
    }
}

/// The reports as a timeline: `P Mill 3s · M Old town 12s · A 48s · R 71s · G 90s ·
/// C Steamroller (setbacks) 95s` (a probe at a sector, massing on a sector, the push going
/// in, the reserve committed, regrouping, a change of doctrine and why; `F` an anvil
/// fixing a sector, `B` vehicles bypassing toward one, `S` a siege of one, `I` a group
/// infiltrating through one, `X` avoiding one that cost too much, `H` shifting to one, `E`
/// exploiting a breakthrough toward one), seconds of the assault.
pub fn timeline(sim: &Sim, reports: &[(u32, Report)]) -> String {
    let name = |s: sim::core::ids::SectorId| sim.map().sectors.get(s).name.clone();
    let parts: Vec<String> = reports
        .iter()
        .map(|(t, r)| match r {
            Report::Probing { sector } => format!("P {} {t}s", name(*sector)),
            Report::Massing { sector, armor, .. } => {
                let armor = if *armor { " (armor)" } else { "" };
                format!("M {}{armor} {t}s", name(*sector))
            }
            Report::Attacking { .. } => format!("A {t}s"),
            Report::ReserveCommitted { .. } => format!("R {t}s"),
            Report::Regrouping { .. } => format!("G {t}s"),
            Report::Avoiding { sector } => format!("X {} {t}s", name(*sector)),
            Report::Shifting { to, .. } => format!("H {} {t}s", name(*to)),
            Report::Exploiting { sector } => format!("E {} {t}s", name(*sector)),
            Report::Fixing { sector } => format!("F {} {t}s", name(*sector)),
            Report::Column { entry } => {
                let entry = sim
                    .map()
                    .entries
                    .get(usize::from(*entry))
                    .map_or("?", |e| e.name.as_str());
                format!("K {entry} {t}s")
            }
            Report::Bypassing { sector } => format!("B {} {t}s", name(*sector)),
            Report::Sieging { sector } => format!("S {} {t}s", name(*sector)),
            Report::Infiltrating { through } => format!("I {} {t}s", name(*through)),
            Report::Changing { doctrine, why, .. } => {
                let doctrine = &sim.content().doctrine(*doctrine).name;
                format!("C {doctrine} ({why:?}) {t}s")
            }
        })
        .collect();
    if parts.is_empty() {
        "no reports".into()
    } else {
        parts.join(" · ")
    }
}
