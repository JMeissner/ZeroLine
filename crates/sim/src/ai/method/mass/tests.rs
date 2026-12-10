//! *Steamroller*'s push, one rule each, on the two-axis map through the full pipeline.

use super::*;
use crate::ai::{Commander, Effort, Intel, Push, Report, Reserve};
use crate::content::ContentDef;
use crate::core::ids::DestructibleId;
use crate::forces::Side;
use crate::forces::SquadRef;
use crate::orders::Order;
use crate::output::{PresentationEvent, View};
use crate::testing::{TestWorld, at, refresh, step, two_axis};
use crate::world::World;
use crate::zones::ZoneRef;

const NORTH: SectorId = SectorId(1);
const SOUTH: SectorId = SectorId(3);
/// The entry is 154 m from either staging point: about 110 s on foot.
const SECOND: u32 = 20;

/// What a run reported: the commander's reports with their ticks, and its rejected commands.
#[derive(Default)]
struct Log {
    reports: Vec<(u32, Report)>,
    rejected: Vec<String>,
}

impl Log {
    fn massing(&self) -> Vec<(u32, SectorId, Vec2)> {
        self.reports
            .iter()
            .filter_map(|&(t, r)| match r {
                Report::Massing { sector, at, .. } => Some((t, sector, at)),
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

    fn count(&self, kind: fn(&Report) -> bool) -> usize {
        self.reports.iter().filter(|(_, r)| kind(r)).count()
    }
}

/// Steps `w` until `done` holds or `ticks` pass; returns whether `done` held.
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

fn run(w: &mut World, log: &mut Log, ticks: u32) {
    run_until(w, log, ticks, |_, _| false);
}

/// The two-axis map, the attacker holding the east bank, *Steamroller* commanding one wave of
/// `wave` (all holding), arriving at the east entry when the assault starts.
fn world(wave: &[(&str, u32)], tune: impl FnOnce(&mut ContentDef)) -> TestWorld {
    let groups: Vec<(&str, u32, SquadOrder)> = wave
        .iter()
        .map(|&(u, n)| (u, n, SquadOrder::Hold))
        .collect();
    TestWorld::shipped()
        .map(two_axis('='))
        .attacker_holds(&['E', 'F'])
        .doctrine("steamroller")
        .tune(tune)
        .waves(600.0, &[&groups])
}

/// The first axis's effort.
fn push(w: &World) -> Effort {
    match &w.commander {
        Commander::Commanded { doctrine, .. } => doctrine.effort().clone(),
        Commander::Scripted => panic!("not a steamroller"),
    }
}

fn attackers(w: &World) -> Vec<(SquadRef, crate::core::ids::UnitDefId, SquadOrder)> {
    w.forces
        .squads
        .iter()
        .filter(|(_, s)| s.side == Side::Attacker)
        .map(|(id, s)| (SquadRef::of(id), s.unit, s.order))
        .collect()
}

#[test]
fn it_waits_for_a_squad_then_masses_once_and_sends_everyone_to_one_zone() {
    let mut w = world(&[("rifle_squad", 3)], |_| {}).build();
    let mut log = Log::default();
    run(&mut w, &mut log, 1);
    // It decided before the first wave arrived (this tick).
    assert_eq!(push(&w), Effort::Waiting);
    run(&mut w, &mut log, 3 * SECOND);
    let massing = log.massing();
    assert_eq!(massing.len(), 1, "{:?}", log.reports);
    let (tick, sector, staging) = massing[0];
    assert_eq!(tick, SECOND);
    assert!([NORTH, SOUTH].contains(&sector));
    assert!(matches!(
        push(&w),
        Effort::Pushing(Push::Gathering { target, .. }) if target == sector
    ));
    let zones: Vec<_> = w
        .zones
        .iter()
        .filter(|(_, z)| z.side == Side::Attacker)
        .collect();
    assert_eq!(zones.len(), 1);
    let zone = ZoneRef::of(zones[0].0);
    assert!(
        attackers(&w)
            .iter()
            .all(|a| a.2 == SquadOrder::hold_zone(zone))
    );
    let (min, max) = crate::zones::bounds(zones[0].1.area, w.map.cell_size());
    assert!(min.x < staging.x && staging.x < max.x && min.y < staging.y && staging.y < max.y);
    // The snapshot's intel is the report, in both views.
    let intel = Intel::Massing {
        sector,
        at: staging,
        armor: false,
    };
    for side in Side::BOTH {
        assert_eq!(crate::output::snapshot(&w, View::of(side)).intel(), intel);
    }
    assert!(log.rejected.is_empty(), "{:?}", log.rejected);
}

#[test]
fn it_launches_no_sooner_than_staging_min_and_once_enough_stand_in_the_zone() {
    let mut w = world(&[("rifle_squad", 3)], |c| {
        c.doctrines[0].timing.staging.min = 150.0;
        c.doctrines[0].timing.staging.max = 300.0;
    })
    .build();
    let mut log = Log::default();
    assert!(run_until(&mut w, &mut log, 200 * SECOND, |_, l| !l
        .attacking()
        .is_empty()));
    let (massed, sector, _) = log.massing()[0];
    let (attacked, target) = log.attacking()[0];
    assert_eq!(target, sector);
    // They arrived in under 120 s, so it goes the first decision after staging.min.
    assert_eq!(attacked - massed, 150 * SECOND);
    // And late arrivals: with `launch` 1 and staging.min 0 it waits for all three.
    let mut w = world(&[("rifle_squad", 3)], |c| {
        c.doctrines[0].timing.staging.min = 0.0;
        c.doctrines[0].timing.staging.max = 300.0;
        c.doctrines[0].timing.launch = 1.0;
    })
    .build();
    let mut log = Log::default();
    assert!(run_until(&mut w, &mut log, 300 * SECOND, |_, l| !l
        .attacking()
        .is_empty()));
    let (attacked, _) = log.attacking()[0];
    let gap = attacked - log.massing()[0].0;
    assert!((60 * SECOND..200 * SECOND).contains(&gap), "{gap}");
}

#[test]
fn it_launches_at_staging_max_regardless() {
    let mut w = world(&[("rifle_squad", 3)], |c| {
        c.doctrines[0].timing.staging.min = 0.0;
        c.doctrines[0].timing.staging.max = 5.0;
        c.doctrines[0].timing.launch = 1.0;
    })
    .build();
    let mut log = Log::default();
    assert!(run_until(&mut w, &mut log, 30 * SECOND, |_, l| !l
        .attacking()
        .is_empty()));
    assert_eq!(log.attacking()[0].0 - log.massing()[0].0, 5 * SECOND);
    let goal = w.map.rally_point(log.attacking()[0].1);
    let going = attackers(&w)
        .iter()
        .filter(|a| a.2 == SquadOrder::Assault { to: goal })
        .count();
    // Three squads, a reserve of one (0.25 × 3, rounded): two go.
    assert_eq!(going, 2);
}

#[test]
fn on_launch_the_reserve_stays_and_armor_and_assault_squads_go() {
    let mut w = world(
        &[("rifle_squad", 4), ("assault_squad", 1), ("apc", 1)],
        |_| {},
    )
    .build();
    let mut log = Log::default();
    assert!(run_until(&mut w, &mut log, 150 * SECOND, |_, l| !l
        .attacking()
        .is_empty()));
    let goal = w.map.rally_point(log.attacking()[0].1);
    let rifle = w.content.unit_id("rifle_squad").unwrap();
    for (squad, unit, order) in attackers(&w) {
        if unit != rifle {
            assert_eq!(order, SquadOrder::Assault { to: goal }, "{squad:?}");
        }
    }
    // A reserve of 0.25 × 6 = 2 rifle squads, holding the zone.
    let held = attackers(&w)
        .iter()
        .filter(|a| a.1 == rifle && matches!(a.2, SquadOrder::HoldZone { .. }))
        .count();
    assert_eq!(held, 2);
    assert!(log.rejected.is_empty(), "{:?}", log.rejected);
}

#[test]
fn an_unarmored_vehicle_goes_in_and_is_never_the_reserve() {
    // The Humvee's MG outranges the rifles, but a car can't hold a house: it goes.
    let mut w = world(&[("rifle_squad", 3), ("humvee", 1)], |_| {}).build();
    let mut log = Log::default();
    assert!(run_until(&mut w, &mut log, 150 * SECOND, |_, l| !l
        .attacking()
        .is_empty()));
    let goal = w.map.rally_point(log.attacking()[0].1);
    let (rifle, humvee) = (
        w.content.unit_id("rifle_squad").unwrap(),
        w.content.unit_id("humvee").unwrap(),
    );
    let squads = attackers(&w);
    assert!(
        squads
            .iter()
            .any(|a| a.1 == humvee && a.2 == SquadOrder::Assault { to: goal }),
        "{squads:?}"
    );
    // A reserve of 0.25 × 4 = 1 rifle squad, holding the zone.
    let held = squads
        .iter()
        .filter(|a| a.1 == rifle && matches!(a.2, SquadOrder::HoldZone { .. }))
        .count();
    assert_eq!(held, 1);
    assert!(log.rejected.is_empty(), "{:?}", log.rejected);
}

/// The order of the attacker's only squad of `unit`.
fn order_of(w: &World, unit: &str) -> (SquadRef, SquadOrder) {
    let id = w.content.unit_id(unit).unwrap();
    attackers(w)
        .into_iter()
        .find(|a| a.1 == id)
        .map(|a| (a.0, a.2))
        .unwrap()
}

#[test]
fn a_rocket_truck_fires_from_behind_the_push_and_scoots_after_each_salvo() {
    let mut w = world(&[("rifle_squad", 3), ("rocket_truck", 1)], |_| {}).build();
    let mut log = Log::default();
    assert!(run_until(&mut w, &mut log, 150 * SECOND, |_, l| !l
        .attacking()
        .is_empty()));
    let goal = w.map.rally_point(log.attacking()[0].1);
    let (truck, order) = order_of(&w, "rocket_truck");
    // Not in with the assault, nor held as reserve: off to a spot of its own, behind.
    let SquadOrder::MoveTo { to: spot } = order else {
        panic!("{order:?}");
    };
    assert!((spot - goal).length() > 60.0, "{spot:?} near {goal:?}");
    // Its salvo spent: at the next decision it drives off to another spot.
    run(&mut w, &mut log, 10 * SECOND);
    assert_eq!(
        order_of(&w, "rocket_truck").1,
        SquadOrder::MoveTo { to: spot }
    );
    let id = w.forces.squads.find(truck).unwrap();
    let gunner = w.rosters.get(id).unwrap().members[0];
    let since = w.clock;
    w.combat.launcher_for_test(
        gunner,
        crate::combat::Launcher::Reloading {
            since,
            until: crate::core::clock::Tick(since.0 + 45 * SECOND),
        },
    );
    run(&mut w, &mut log, SECOND);
    let SquadOrder::MoveTo { to: next } = order_of(&w, "rocket_truck").1 else {
        panic!("no longer moving to a spot");
    };
    assert_ne!(next, spot);
    // Once: the rest of the reload it stays on its way there.
    run(&mut w, &mut log, 5 * SECOND);
    assert_eq!(
        order_of(&w, "rocket_truck").1,
        SquadOrder::MoveTo { to: next }
    );
    assert!(log.rejected.is_empty(), "{:?}", log.rejected);
}

#[test]
fn the_reserve_is_committed_at_the_capture_and_a_taken_sector_stages_the_next_push() {
    let mut w = world(&[("rifle_squad", 4)], |_| {}).build();
    let mut log = Log::default();
    let committed =
        |_: &World, l: &Log| l.count(|r| matches!(r, Report::ReserveCommitted { .. })) > 0;
    assert!(run_until(&mut w, &mut log, 500 * SECOND, committed));
    let (_, target) = log.attacking()[0];
    let capture = w.territory.control(target).capture;
    assert!(capture >= 0.4, "{capture}");
    let goal = w.map.rally_point(target);
    assert!(
        attackers(&w)
            .iter()
            .all(|a| a.2 == SquadOrder::Assault { to: goal })
    );
    assert!(matches!(
        push(&w),
        Effort::Pushing(Push::Attacking {
            reserve: Reserve::Committed,
            ..
        })
    ));
    // Taken: the next push gathers on the taken ground, at its rally point.
    let taken =
        |w: &World, l: &Log| w.territory.holder(target) == Side::Attacker && l.massing().len() > 1;
    assert!(run_until(&mut w, &mut log, 300 * SECOND, taken));
    let (_, next, at) = log.massing()[1];
    assert_ne!(next, target);
    assert_eq!(at, w.map.rally_point(target));
    assert!(log.rejected.is_empty(), "{:?}", log.rejected);
}

#[test]
fn a_push_is_spent_by_time_or_losses_and_its_survivors_regroup() {
    // By time: `attack.max` 10 s.
    let mut w = world(&[("rifle_squad", 3)], |c| {
        c.doctrines[0].push.attack.max = 10.0;
    })
    .build();
    let mut log = Log::default();
    let regrouping = |_: &World, l: &Log| l.count(|r| matches!(r, Report::Regrouping { .. })) > 0;
    assert!(run_until(&mut w, &mut log, 150 * SECOND, regrouping));
    let (attacked, _) = log.attacking()[0];
    let (spent, _) = *log
        .reports
        .iter()
        .find(|(_, r)| matches!(r, Report::Regrouping { .. }))
        .unwrap();
    assert_eq!(spent - attacked, 10 * SECOND);
    // A new gathering, in the same decision; next decision everyone is back in a zone.
    assert_eq!(log.massing().last().unwrap().0, spent);
    run(&mut w, &mut log, 2 * SECOND);
    assert!(
        attackers(&w)
            .iter()
            .all(|a| matches!(a.2, SquadOrder::HoldZone { .. }))
    );

    // By losses: most of the push dies.
    let mut w = world(&[("rifle_squad", 3)], |_| {}).build();
    let mut log = Log::default();
    assert!(run_until(&mut w, &mut log, 150 * SECOND, |_, l| !l
        .attacking()
        .is_empty()));
    let goal = w.map.rally_point(log.attacking()[0].1);
    let going: Vec<_> = attackers(&w)
        .iter()
        .filter(|a| a.2 == SquadOrder::Assault { to: goal })
        .map(|a| w.forces.squads.find(a.0).unwrap())
        .collect();
    let dead: Vec<_> = w
        .forces
        .agents
        .iter()
        .filter(|(_, a)| going.contains(&a.squad))
        .map(|(id, _)| id)
        .skip(4)
        .collect();
    for id in dead {
        w.forces.agents.remove(id);
    }
    refresh(&mut w);
    assert!(run_until(&mut w, &mut log, 2 * SECOND, regrouping));
}

#[test]
fn a_cut_target_is_dropped_for_a_new_massing_within_one_period() {
    // The defender's home in West north: the first push goes there.
    let mut w = world(&[("rifle_squad", 2), ("apc", 1)], |_| {})
        .home(Side::Defender, at(150.0, 50.0))
        .build();
    let mut log = Log::default();
    assert!(run_until(&mut w, &mut log, 3 * SECOND, |_, l| !l
        .massing()
        .is_empty()));
    assert_eq!(log.massing()[0].1, NORTH);
    run(&mut w, &mut log, 10 * SECOND);
    let blow = crate::orders::Command::new(Order::DebugDemolish {
        target: DestructibleId(0),
    });
    let blown_at = w.clock.0;
    step(&mut w, &[blow]);
    assert!(run_until(&mut w, &mut log, 3 * SECOND, |_, l| l
        .massing()
        .len()
        > 1));
    let (t, sector, _) = log.massing()[1];
    assert_eq!(sector, SOUTH);
    assert!(t - blown_at <= SECOND, "{t} {blown_at}");
    run(&mut w, &mut log, 60 * SECOND);
    let north = w.map.rally_point(NORTH);
    assert!(
        attackers(&w)
            .iter()
            .all(|a| a.2 != SquadOrder::Assault { to: north })
    );
    assert!(log.attacking().iter().all(|&(_, s)| s == SOUTH));
    assert!(log.rejected.is_empty(), "{:?}", log.rejected);
}

#[test]
fn every_command_the_push_issues_is_accepted() {
    let mut w = TestWorld::shipped()
        .map(two_axis('='))
        .attacker_holds(&['E', 'F'])
        .doctrine("steamroller")
        .waves(
            30.0,
            &[
                &[
                    ("rifle_squad", 3, SquadOrder::Hold),
                    ("assault_squad", 1, SquadOrder::Hold),
                    ("apc", 1, SquadOrder::Hold),
                ],
                &[("rifle_squad", 2, SquadOrder::Hold)],
                &[("assault_squad", 2, SquadOrder::Hold)],
            ],
        )
        .squad(
            "rifle_squad",
            Side::Defender,
            SquadOrder::Hold,
            &crate::tests::matchups::line(170.0, 50.0, 10),
        )
        .squad(
            "rifle_squad",
            Side::Defender,
            SquadOrder::Hold,
            &crate::tests::matchups::line(170.0, 350.0, 10),
        )
        .build();
    let mut log = Log::default();
    run(&mut w, &mut log, 2_000);
    assert!(log.rejected.is_empty(), "{:?}", log.rejected);
    assert_ne!(log.massing().len(), 0);
}

/// Every axis's push.
fn pushes(w: &World) -> Vec<Push> {
    match &w.commander {
        Commander::Commanded { doctrine, .. } => {
            doctrine.efforts().iter().filter_map(Effort::push).collect()
        }
        Commander::Scripted => panic!("not a steamroller"),
    }
}

#[test]
fn with_two_axes_it_masses_on_both_targets_and_shares_the_squads() {
    let mut w = world(&[("rifle_squad", 6)], |c| {
        c.doctrines[0].method = crate::content::MethodDef::Mass { axes: 2 };
    })
    .build();
    let mut log = Log::default();
    run(&mut w, &mut log, 3 * SECOND);
    let mut targets: Vec<SectorId> = log.massing().iter().map(|&(_, s, _)| s).collect();
    targets.sort_unstable();
    assert_eq!(targets, vec![NORTH, SOUTH], "{:?}", log.reports);
    let now = pushes(&w);
    assert_eq!(now.len(), 2);
    assert_ne!(now[0].target(), now[1].target());
    // Each push's zone gets half the wave.
    run(&mut w, &mut log, 5 * SECOND);
    let held: Vec<u32> = w
        .zones
        .iter()
        .filter(|(_, z)| z.side == Side::Attacker)
        .map(|(id, _)| {
            let zone = ZoneRef::of(id);
            u32::try_from(
                attackers(&w)
                    .iter()
                    .filter(|(_, _, o)| o.zone() == Some(zone))
                    .count(),
            )
            .unwrap()
        })
        .collect();
    assert_eq!(held, vec![3, 3], "{:?}", attackers(&w));
    assert!(log.rejected.is_empty(), "{:?}", log.rejected);
}
