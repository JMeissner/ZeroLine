//! *Recon in force*, one rule each, on the two-axis map through the full pipeline: probes at
//! both crossings, the strike where they met least, and probing again once it's over.

use super::*;
use crate::ai::{Commander, Effort, Intel, Push, Report};
use crate::content::{ContentDef, MethodDef};
use crate::forces::{Side, SquadOrder, SquadRef};
use crate::output::{PresentationEvent, View};
use crate::testing::{TestWorld, at, step, two_axis};
use crate::world::World;

const NORTH: SectorId = SectorId(1);
const SOUTH: SectorId = SectorId(3);
const SECOND: u32 = 20;

/// The commander's reports with their ticks, and its rejected commands.
#[derive(Default)]
struct Log {
    reports: Vec<(u32, Report)>,
    rejected: Vec<String>,
}

impl Log {
    fn probing(&self) -> Vec<(u32, SectorId)> {
        self.reports
            .iter()
            .filter_map(|&(t, r)| match r {
                Report::Probing { sector } => Some((t, sector)),
                _ => None,
            })
            .collect()
    }

    fn massing(&self) -> Vec<(u32, SectorId)> {
        self.reports
            .iter()
            .filter_map(|&(t, r)| match r {
                Report::Massing { sector, .. } => Some((t, sector)),
                _ => None,
            })
            .collect()
    }

    fn attacking(&self) -> Vec<(u32, SectorId)> {
        self.reports
            .iter()
            .filter_map(|&(t, r)| match r {
                Report::Attacking { sector } => Some((t, sector)),
                _ => None,
            })
            .collect()
    }
}

fn run_until(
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

/// The shipped *Recon in force*, changed by `tune`.
fn recon(c: &mut ContentDef, tune: impl FnOnce(&mut crate::content::DoctrineDef)) {
    let d = c
        .doctrines
        .iter_mut()
        .find(|d| d.id == "recon_in_force")
        .expect("shipped");
    tune(d);
}

/// The two-axis map, the attacker holding the east bank under *Recon in force*, one wave of
/// `wave` arriving at the east entry when the assault starts; `defend` places defenders.
fn world(
    wave: &[(&str, u32)],
    tune: impl FnOnce(&mut crate::content::DoctrineDef),
    defend: impl FnOnce(TestWorld) -> TestWorld,
) -> World {
    let groups: Vec<(&str, u32, SquadOrder)> = wave
        .iter()
        .map(|&(u, n)| (u, n, SquadOrder::Hold))
        .collect();
    let w = TestWorld::shipped()
        .map(two_axis('='))
        .attacker_holds(&['E', 'F'])
        .doctrine("recon_in_force")
        .tune(|c| recon(c, tune))
        .waves(600.0, &[&groups]);
    defend(w).build()
}

fn effort(w: &World) -> &Effort {
    match &w.commander {
        Commander::Commanded { doctrine, .. } => doctrine.effort(),
        Commander::Scripted => panic!("not recon in force"),
    }
}

/// Two MG teams on the west end of the north bridge, facing it.
fn north_held(w: TestWorld) -> TestWorld {
    let team = |y: Scalar| {
        [
            at(176.0, y),
            at(178.0, y + 2.0),
            at(176.0, y + 4.0),
            at(178.0, y + 6.0),
        ]
    };
    w.squad("mg_team", Side::Defender, SquadOrder::Hold, &team(36.0))
        .squad("mg_team", Side::Defender, SquadOrder::Hold, &team(52.0))
}

#[test]
fn it_probes_the_best_candidates_with_line_infantry_and_assembles_the_rest() {
    let mut w = world(&[("rifle_squad", 5), ("apc", 1)], |_| {}, |w| w);
    let mut log = Log::default();
    assert!(run_until(&mut w, &mut log, 3 * SECOND, |_, l| !l
        .probing()
        .is_empty()));
    let probing = log.probing();
    let mut targets: Vec<SectorId> = probing.iter().map(|p| p.1).collect();
    targets.sort();
    assert_eq!(targets, [NORTH, SOUTH]);
    let Effort::Probing {
        probes, assembly, ..
    } = effort(&w).clone()
    else {
        panic!("{:?}", effort(&w));
    };
    // Six squads: probes take at most three, two at the first, one at the second; no armor.
    let sizes: Vec<usize> = probes.iter().map(|p| p.squads.len()).collect();
    assert_eq!(sizes, [2, 1]);
    for p in &probes {
        let goal = w.map.rally_point(p.target);
        for &s in &p.squads {
            let squad = w
                .forces
                .squads
                .get(w.forces.squads.find(s).expect("alive"))
                .expect("alive");
            assert_eq!(squad.order, SquadOrder::Assault { to: goal });
            assert_eq!(w.content.unit(squad.unit).id, "rifle_squad");
        }
    }
    // The rest (the APC among them) hold one zone around the assembly point, the staging
    // point of their own sector nearest the probes'.
    run_until(&mut w, &mut log, 2 * SECOND, |_, _| false);
    let rest: Vec<SquadOrder> = w
        .forces
        .squads
        .iter()
        .filter(|(id, s)| {
            s.side == Side::Attacker
                && !probes.iter().any(|p| p.squads.contains(&SquadRef::of(*id)))
        })
        .map(|(_, s)| s.order)
        .collect();
    assert_eq!(rest.len(), 3);
    assert!(
        rest.iter()
            .all(|o| matches!(o, SquadOrder::HoldZone { .. })),
        "{rest:?}"
    );
    assert!(
        [
            w.map.staging_point(SectorId(4)),
            w.map.staging_point(SectorId(2))
        ]
        .contains(&assembly)
    );
    // The radio has it; the snapshot's intel doesn't.
    for side in Side::BOTH {
        assert_eq!(
            crate::output::snapshot(&w, View::of(side)).intel(),
            Intel::Quiet
        );
    }
    assert!(log.rejected.is_empty(), "{:?}", log.rejected);
}

#[test]
fn it_strikes_where_the_probes_met_least_with_everything() {
    // Time enough for both probes to get their answer.
    let patient = |d: &mut crate::content::DoctrineDef| {
        if let MethodDef::Probe { time, .. } = &mut d.method {
            *time = 300.0;
        }
    };
    let mut w = world(&[("rifle_squad", 6)], patient, north_held);
    let mut log = Log::default();
    assert!(run_until(&mut w, &mut log, 400 * SECOND, |_, l| !l
        .attacking()
        .is_empty()));
    let massing = log.massing();
    assert_eq!(massing.len(), 1, "{:?}", log.reports);
    assert_eq!(massing[0].1, SOUTH, "{:?}", log.reports);
    assert!(massing[0].0 > log.probing()[0].0);
    assert_eq!(log.attacking()[0].1, SOUTH);
    // Massive: once the strike bites, everyone still standing goes in, latecomers too.
    let committed = |_: &World, l: &Log| {
        l.reports
            .iter()
            .any(|(_, r)| matches!(r, Report::ReserveCommitted { .. }))
    };
    assert!(
        run_until(&mut w, &mut log, 300 * SECOND, committed),
        "{:?}",
        log.reports
    );
    let goal = w.map.rally_point(SOUTH);
    let orders: Vec<SquadOrder> = w
        .forces
        .squads
        .iter()
        .filter(|(_, s)| s.side == Side::Attacker && !s.state.shaken())
        .map(|(_, s)| s.order)
        .collect();
    assert!(
        orders
            .iter()
            .all(|o| *o == SquadOrder::Assault { to: goal }),
        "{orders:?}"
    );
    assert!(log.rejected.is_empty(), "{:?}", log.rejected);
}

#[test]
fn probing_ends_at_its_time_when_some_probe_has_no_answer_yet() {
    let mut w = world(
        &[("rifle_squad", 6)],
        |d| {
            if let MethodDef::Probe { time, .. } = &mut d.method {
                *time = 20.0;
            }
        },
        |w| w,
    );
    let mut log = Log::default();
    assert!(run_until(&mut w, &mut log, 60 * SECOND, |_, l| !l
        .massing()
        .is_empty()));
    let (probed, _) = log.probing()[0];
    let (massed, _) = log.massing()[0];
    assert_eq!(massed - probed, 20 * SECOND);
    assert!(matches!(
        effort(&w),
        Effort::Pushing(Push::Gathering { .. })
    ));
}

#[test]
fn once_the_strike_is_over_it_probes_again() {
    let mut w = world(&[("rifle_squad", 6)], |d| d.push.attack.max = 10.0, |w| w);
    let mut log = Log::default();
    let regrouped = |_: &World, l: &Log| {
        l.reports
            .iter()
            .any(|(_, r)| matches!(r, Report::Regrouping { .. }))
    };
    assert!(run_until(&mut w, &mut log, 400 * SECOND, regrouped));
    let (spent, _) = *log
        .reports
        .iter()
        .find(|(_, r)| matches!(r, Report::Regrouping { .. }))
        .expect("regrouped");
    // The same decision sends new probes.
    assert!(
        log.probing().iter().any(|&(t, _)| t == spent),
        "{:?}",
        log.reports
    );
    assert!(matches!(effort(&w), Effort::Probing { .. }));
    assert!(log.rejected.is_empty(), "{:?}", log.rejected);
}

#[test]
fn with_one_squad_it_strikes_without_probing() {
    let mut w = world(&[("rifle_squad", 1)], |_| {}, |w| w);
    let mut log = Log::default();
    assert!(run_until(&mut w, &mut log, 3 * SECOND, |_, l| !l
        .massing()
        .is_empty()));
    assert_eq!(log.probing(), []);
    assert!(matches!(
        effort(&w),
        Effort::Pushing(Push::Gathering { .. })
    ));
}

#[test]
fn each_front_probes_and_strikes_with_its_own_squads_at_its_own_targets() {
    use crate::core::ids::FrontId;
    use crate::mission::{FrontRule, Fronts};
    // A second entry on the east bank's north end, its own front, open from the start (the
    // attacker holds the sector that opens it).
    let map = two_axis('=').entry("North east", at(358.0, 40.0));
    let groups: Vec<(&str, u32, SquadOrder)> = vec![("rifle_squad", 4, SquadOrder::Hold)];
    let mut w = TestWorld::shipped()
        .map(map)
        .attacker_holds(&['E', 'F'])
        .doctrine("recon_in_force")
        .waves(600.0, &[&groups])
        .build();
    let mut flank = w.mission.waves[0].groups[0];
    flank.entry = 1;
    flank.front = FrontId(1);
    w.mission.waves[0].groups.push(flank);
    w.mission.fronts = vec![FrontRule { opens: SectorId(2) }];
    w.fronts = Fronts::new(&w.mission);
    w.commander = Commander::new(&w.mission, &w.content, &w.map, 7);
    let mut log = Log::default();
    assert!(run_until(&mut w, &mut log, 3 * SECOND, |_, l| l
        .probing()
        .len()
        >= 2));
    let Commander::Commanded { doctrine, .. } = &w.commander else {
        panic!("recon");
    };
    let efforts = doctrine.efforts().to_vec();
    assert_eq!(efforts.len(), 2);
    let (Effort::Probing { probes: a, .. }, Effort::Probing { probes: b, .. }) =
        (&efforts[0], &efforts[1])
    else {
        panic!("{efforts:?}");
    };
    // Never the same target; each probe's squads from its own front.
    let targets: Vec<SectorId> = a.iter().chain(b).map(|p| p.target).collect();
    let mut unique = targets.clone();
    unique.sort();
    unique.dedup();
    assert_eq!(unique.len(), targets.len(), "{targets:?}");
    for (front, probes) in [(FrontId::MAIN, a), (FrontId(1), b)] {
        for p in probes {
            for &s in &p.squads {
                let id = w.forces.squads.find(s).expect("alive");
                assert_eq!(w.forces.squads.get(id).expect("alive").front, front);
            }
        }
    }
    assert!(log.rejected.is_empty(), "{:?}", log.rejected);
}

#[test]
fn it_feels_forward_from_its_own_ground_only() {
    // The attacker holds the east bank and North; its squads stand in North. From there
    // South is sideways (as many steps from the defender's home in R as North), R forward;
    // South also borders F, ground with no squads of its own.
    let squad = |x: Scalar, y: Scalar| -> Vec<Vec2> {
        (0..10u8)
            .map(|i| at(x + Scalar::from(i % 5) * 2.0, y + Scalar::from(i / 5) * 2.0))
            .collect()
    };
    let mut t = TestWorld::shipped()
        .map(two_axis('='))
        .attacker_holds(&['E', 'F', 'N'])
        .home(Side::Defender, at(50.0, 200.0))
        .doctrine("recon_in_force");
    // Eight squads: room for more than one probe.
    for k in 0..8u8 {
        let (x, y) = (
            140.0 + 12.0 * Scalar::from(k % 4),
            50.0 + 10.0 * Scalar::from(k / 4),
        );
        t = t.squad(
            "rifle_squad",
            Side::Attacker,
            SquadOrder::Hold,
            &squad(x, y),
        );
    }
    let mut w = t.build();
    let mut log = Log::default();
    assert!(run_until(&mut w, &mut log, 3 * SECOND, |_, l| !l
        .probing()
        .is_empty()));
    let targets: Vec<SectorId> = log.probing().iter().map(|p| p.1).collect();
    assert_eq!(targets, [SectorId(0)], "{:?}", log.reports);
    assert!(log.rejected.is_empty(), "{:?}", log.rejected);
}
