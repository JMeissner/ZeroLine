//! What the doctrines' scenario tests share: the two-axis map with the attacker on the east
//! bank under one doctrine, and a log of what the commander said and what was refused.

use crate::ai::{Commander, Effort, Report};
use crate::content::ContentDef;
use crate::core::ids::SectorId;
use crate::forces::{Side, SquadOrder, SquadRef};
use crate::output::PresentationEvent;
use crate::testing::{TestWorld, step, two_axis};
use crate::world::World;

pub const SECOND: u32 = 20;
/// The two-axis map's sectors.
pub const REAR: SectorId = SectorId(0);
pub const NORTH: SectorId = SectorId(1);
pub const SOUTH: SectorId = SectorId(3);

/// The commander's reports with their ticks, and its rejected commands.
#[derive(Default)]
pub struct Log {
    pub reports: Vec<(u32, Report)>,
    pub rejected: Vec<String>,
}

impl Log {
    /// The reports `pick` keeps, with their ticks.
    pub fn of<T>(&self, pick: impl Fn(&Report) -> Option<T>) -> Vec<(u32, T)> {
        self.reports
            .iter()
            .filter_map(|(t, r)| pick(r).map(|x| (*t, x)))
            .collect()
    }

    pub fn massing(&self) -> Vec<(u32, SectorId)> {
        self.of(|r| match r {
            Report::Massing { sector, .. } => Some(*sector),
            _ => None,
        })
    }

    pub fn attacking(&self) -> Vec<(u32, SectorId)> {
        self.of(|r| match r {
            Report::Attacking { sector } => Some(*sector),
            _ => None,
        })
    }
}

/// Steps `w` until `done` holds or `ticks` pass, logging; whether `done` held.
pub fn run_until(
    w: &mut World,
    log: &mut Log,
    ticks: u32,
    done: impl Fn(&World, &Log) -> bool,
) -> bool {
    for _ in 0..ticks {
        let tick = w.clock.0;
        for e in step(w, &[]).events {
            match e {
                PresentationEvent::Intel { report } => log.reports.push((tick, report)),
                PresentationEvent::CommanderRejected { reason, command } => {
                    log.rejected.push(format!("{reason}: {command:?}"));
                }
                _ => {}
            }
        }
        if done(w, log) {
            return true;
        }
    }
    false
}

/// The two-axis map, the attacker holding the east bank under `doctrine` (changed by
/// `tune`), waves of `wave` every `interval` s at the east entry, the first when the
/// assault starts.
pub fn world(
    doctrine: &str,
    waves: &[&[(&str, u32)]],
    interval: f32,
    tune: impl FnOnce(&mut ContentDef),
) -> TestWorld {
    let groups: Vec<Vec<(&str, u32, SquadOrder)>> = waves
        .iter()
        .map(|wave| {
            wave.iter()
                .map(|&(u, n)| (u, n, SquadOrder::Hold))
                .collect()
        })
        .collect();
    let groups: Vec<&[(&str, u32, SquadOrder)]> = groups.iter().map(Vec::as_slice).collect();
    TestWorld::shipped()
        .map(two_axis('='))
        .attacker_holds(&['E', 'F'])
        .doctrine(doctrine)
        .tune(tune)
        .waves(interval, &groups)
}

/// The commander's efforts.
pub fn efforts(w: &World) -> Vec<Effort> {
    match &w.commander {
        Commander::Commanded { doctrine, .. } => doctrine.efforts().to_vec(),
        Commander::Scripted => panic!("scripted"),
    }
}

/// Every attacker squad's ref, unit id and order.
pub fn attackers(w: &World) -> Vec<(SquadRef, String, SquadOrder)> {
    w.forces
        .squads
        .iter()
        .filter(|(_, s)| s.side == Side::Attacker)
        .map(|(id, s)| (SquadRef::of(id), w.content.unit(s.unit).id.clone(), s.order))
        .collect()
}
