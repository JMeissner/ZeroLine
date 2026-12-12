use super::*;
use crate::behavior::SquadState;
use crate::core::events::Demolish;
use crate::forces::SquadOrder;
use crate::territory::{Control, Rally};
use crate::testing::{TestMap, TestWorld, at, rect};
use crate::world::World;

const A: SectorId = SectorId(0);
const B: SectorId = SectorId(1);

/// 40 × 8 m: sector A west, B east, a river between them with one bridge per row pair.
fn map() -> TestMap {
    TestMap::rows(&["........~~.........."; 4])
        .sectors(&["AAAAAAAAAABBBBBBBBBB"; 4])
        .bridge("Upper", rect(7, 0, 4, 1))
        .bridge("Lower", rect(7, 3, 4, 1))
}

/// A defender squad in A and an attacker squad in B, both standing.
fn world(kind: ObjectiveKind, seconds: f32) -> TestWorld {
    TestWorld::new()
        .map(map())
        .objective(kind, &['A'], seconds)
        .squad("soldier", Side::Defender, SquadOrder::Hold, &[at(4.0, 4.0)])
        .squad(
            "soldier",
            Side::Attacker,
            SquadOrder::Hold,
            &[at(36.0, 4.0)],
        )
}

fn judged(w: &World, clock: Tick) -> Option<Outcome> {
    let mut verdicts = EventQueue::default();
    judge(
        &Reads {
            mission: &w.mission,
            phase: w.phase,
            territory: &w.territory,
            squads: &w.forces.squads,
            map: &w.map,
            content: &w.content,
            waves: w.waves,
            clock,
        },
        &mut verdicts,
    );
    verdicts.iter().next().map(|v| v.outcome)
}

#[test]
fn losing_the_command_post_loses_the_mission_whatever_else_stands() {
    let world = || {
        TestWorld::new()
            .map(TestMap::open(25, 25))
            .objective(ObjectiveKind::HoldTheLine, &['A'], 100.0)
            .squad("soldier", Side::Defender, SquadOrder::Hold, &[at(4.0, 4.0)])
            .squad(
                "soldier",
                Side::Attacker,
                SquadOrder::Hold,
                &[at(46.0, 4.0)],
            )
    };
    let mut w = world().command_post(10, 10).build();
    assert_eq!(judged(&w, Tick(10)), None);
    crate::testing::clear(&mut w, at(24.0, 24.0));
    let lost = |reason| Some(Outcome::Lost { reason });
    assert_eq!(judged(&w, Tick(10)), lost(LossReason::CommandPost));
    // It's the reason even when the line falls in the same tick.
    take(&mut w, A);
    assert_eq!(judged(&w, Tick(10)), lost(LossReason::CommandPost));
    // A mission without one has none to lose.
    assert_eq!(judged(&world().build(), Tick(10)), None);
}

fn take(w: &mut World, sector: SectorId) {
    let control = Control {
        holder: Side::Attacker,
        since: Tick(1),
        capture: 0.0,
    };
    w.territory.set(sector, control, 0.0);
}

fn rout(w: &mut World, side: Side) {
    let ids: Vec<_> = w
        .forces
        .squads
        .iter()
        .filter(|(_, s)| s.side == side)
        .map(|(id, _)| id)
        .collect();
    for id in ids {
        w.forces.squads.get_mut(id).unwrap().state = SquadState::Routed {
            since: Tick(0),
            to: Rally::Home,
        };
    }
}

fn blow(w: &mut World, bridge: u16) {
    let mut q = EventQueue::default();
    q.push(Demolish {
        target: DestructibleId(bridge),
    });
    crate::map::demolish(
        &mut w.map,
        &w.content,
        &q,
        &mut EventQueue::default(),
        &mut EventQueue::default(),
        &mut EventQueue::default(),
        &mut EventQueue::default(),
    );
}

const WON_HELD: Outcome = Outcome::Won {
    reason: WinReason::Held,
};

#[test]
fn the_line_is_held_exactly_when_the_clock_runs_out() {
    let w = world(ObjectiveKind::HoldTheLine, 60.0).build();
    assert_eq!(judged(&w, Tick(1198)), None);
    assert_eq!(judged(&w, Tick(1199)), Some(WON_HELD));
}

#[test]
fn nothing_is_judged_in_prep_or_without_an_objective() {
    let mut w = world(ObjectiveKind::HoldTheLine, 60.0).build();
    w.phase = Phase::Prep;
    assert_eq!(judged(&w, Tick(5000)), None);
    let mut w = world(ObjectiveKind::HoldTheLine, 60.0).build();
    w.mission.objective = None;
    rout(&mut w, Side::Defender);
    assert_eq!(judged(&w, Tick(5000)), None);
}

#[test]
fn a_kept_sector_taken_loses_and_another_sector_doesnt() {
    let mut w = world(ObjectiveKind::HoldTheLine, 60.0).build();
    take(&mut w, B);
    assert_eq!(judged(&w, Tick(10)), None);
    take(&mut w, A);
    let lost = Outcome::Lost {
        reason: LossReason::SectorLost { sector: A },
    };
    assert_eq!(judged(&w, Tick(10)), Some(lost));
    // Losses come first: the same tick the clock runs out, it's still lost.
    assert_eq!(judged(&w, Tick(1199)), Some(lost));
}

#[test]
fn the_force_is_gone_when_no_own_squad_stands() {
    let mut w = world(ObjectiveKind::HoldTheLine, 60.0)
        .squad("soldier", Side::Defender, SquadOrder::Hold, &[at(6.0, 4.0)])
        .build();
    let first = w
        .forces
        .squads
        .iter()
        .find(|(_, s)| s.side == Side::Defender)
        .unwrap()
        .0;
    w.forces.squads.get_mut(first).unwrap().state = SquadState::Routed {
        since: Tick(0),
        to: Rally::Home,
    };
    assert_eq!(judged(&w, Tick(10)), None);
    rout(&mut w, Side::Defender);
    assert_eq!(
        judged(&w, Tick(10)),
        Some(Outcome::Lost {
            reason: LossReason::ForceGone
        })
    );
}

#[test]
fn the_attack_is_spent_once_every_wave_came_and_none_stands() {
    let mut w = world(ObjectiveKind::HoldTheLine, 60.0)
        .waves(60.0, &[&[("soldier", 1, SquadOrder::Hold)]])
        .build();
    rout(&mut w, Side::Attacker);
    w.phase = Phase::Assault { since: Tick(0) };
    // Before the last wave: nothing.
    assert_eq!(judged(&w, Tick(10)), None);
    w.waves = Waves::Done;
    assert_eq!(
        judged(&w, Tick(10)),
        Some(Outcome::Won {
            reason: WinReason::AttackSpent
        })
    );
}

#[test]
fn demolish_is_won_when_the_last_target_falls_unless_the_line_broke() {
    let bridges = vec![DestructibleId(0), DestructibleId(1)];
    let kind = ObjectiveKind::Demolish { bridges };
    let mut w = world(kind.clone(), 120.0).build();
    blow(&mut w, 0);
    assert_eq!(judged(&w, Tick(10)), None);
    blow(&mut w, 1);
    let down = Outcome::Won {
        reason: WinReason::BridgesDown,
    };
    assert_eq!(judged(&w, Tick(10)), Some(down));
    take(&mut w, A);
    assert_eq!(
        judged(&w, Tick(10)),
        Some(Outcome::Lost {
            reason: LossReason::SectorLost { sector: A }
        })
    );
    // The deadline with a target standing.
    let mut w = world(kind, 120.0).build();
    blow(&mut w, 1);
    assert_eq!(judged(&w, Tick(2398)), None);
    assert_eq!(
        judged(&w, Tick(2399)),
        Some(Outcome::Lost {
            reason: LossReason::BridgesStanding
        })
    );
}
