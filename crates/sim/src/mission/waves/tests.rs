//! The wave clock, driven by hand: `reinforce` on its own, with the momentum and the
//! territory set by the test.

use super::*;
use crate::core::ids::SectorId;
use crate::core::math::Vec2;
use crate::forces::{Side, SquadOrder};
use crate::territory::Control;
use crate::testing::{TestMap, TestWorld, at, rect};
use crate::world::World;

/// Three sectors, 20 m each, west to east: A | B | C; the attacker holds C. One entry at
/// the east edge. Waves every 60 s of one soldier squad assaulting A's west end.
fn world(waves: usize) -> World {
    let row = ".".repeat(30);
    let sectors = format!("{}{}{}", "A".repeat(10), "B".repeat(10), "C".repeat(10));
    let map = TestMap::rows(&[row.as_str(); 10])
        .sectors(&[sectors.as_str(); 10])
        .entry("East", at(59.0, 9.0));
    let assault = SquadOrder::Assault { to: at(2.0, 9.0) };
    let wave: &[(&str, u32, SquadOrder)] = &[("soldier", 1, assault)];
    TestWorld::new()
        .map(map)
        .attacker_holds(&['C'])
        .waves(60.0, &vec![wave; waves])
        .build()
}

fn tick(w: &mut World) -> Vec<PresentationEvent> {
    let mut out = EventQueue::default();
    reinforce(
        &mut w.waves,
        &mut w.fronts,
        &Ground {
            phase: w.phase,
            route: None,
            clock: w.clock,
            mission: &w.mission,
            territory: &w.territory,
            vision: &w.vision,
            content: &w.content,
            map: &w.map,
        },
        &mut w.rng,
        &mut w.forces,
        &mut out,
    );
    w.clock = w.clock.next();
    out.drain().collect()
}

/// Ticks until the next wave arrives, at most `limit`.
fn ticks_to_wave(w: &mut World, limit: u32) -> Option<u32> {
    (1..=limit).find(|_| {
        tick(w)
            .iter()
            .any(|e| matches!(e, PresentationEvent::WaveArrived { .. }))
    })
}

fn set_momentum(w: &mut World, momentum: Scalar) {
    let c = *w.territory.control(SectorId(0));
    w.territory.set(SectorId(0), c, momentum);
}

/// Where the newest squad's soldiers stand, on average.
#[allow(clippy::cast_precision_loss)]
fn newest(w: &World) -> Vec2 {
    let squad = w.forces.squads.iter().last().unwrap().0;
    let (sum, n) = w
        .forces
        .agents
        .of_squad(squad)
        .fold((Vec2::ZERO, 0.0), |(s, n), (_, a)| (s + a.pos, n + 1.0));
    sum / n
}

#[test]
fn wave_0_arrives_when_the_assault_starts_at_its_entry() {
    let mut w = TestWorld::new()
        .waves(
            60.0,
            &[&[("soldier", 2, SquadOrder::MoveTo { to: at(1.0, 1.0) })]],
        )
        .prep(1000, rect(0, 0, 5, 5))
        .build();
    for _ in 0..100 {
        assert_eq!(tick(&mut w), []);
    }
    assert_eq!(w.forces.squads.len(), 0);
    w.phase = Phase::Assault { since: w.clock };
    assert_eq!(tick(&mut w), [PresentationEvent::WaveArrived { wave: 0 }]);
    assert_eq!(w.forces.squads.len(), 2);
    assert_eq!(w.forces.agents.len(), 8);
    // Around the entry, in its corner.
    assert!((newest(&w) - w.map.entries[0].at).length() < 8.0);
    // The only wave: the attack is done.
    assert_eq!(w.waves, Waves::Done);
    assert_eq!(ticks_to_wave(&mut w, 5_000), None);
}

#[test]
fn at_no_momentum_the_next_wave_comes_after_the_interval() {
    let mut w = world(3);
    assert_eq!(tick(&mut w), [PresentationEvent::WaveArrived { wave: 0 }]);
    let ticks = ticks_to_wave(&mut w, 5_000).unwrap();
    assert!((1199..=1201).contains(&ticks), "{ticks}");
    assert_eq!(w.waves.arrived(3), 2);
}

#[test]
fn momentum_speeds_the_clock_up() {
    let mut w = world(3);
    tick(&mut w);
    set_momentum(&mut w, 0.5);
    // × 1.5: two thirds of the interval.
    let ticks = ticks_to_wave(&mut w, 5_000).unwrap();
    assert!((799..=801).contains(&ticks), "{ticks}");

    // Momentum rising half-way brings the wave forward.
    let mut w = world(3);
    tick(&mut w);
    for _ in 0..600 {
        tick(&mut w);
    }
    let before = w
        .waves
        .ticks_to_next(w.phase, &w.mission, w.territory.momentum(), &w.content)
        .unwrap();
    assert!((599..=601).contains(&before), "{before}");
    set_momentum(&mut w, 1.0);
    let after = w
        .waves
        .ticks_to_next(w.phase, &w.mission, 1.0, &w.content)
        .unwrap();
    assert!((299..=301).contains(&after), "{after}");
    let ticks = ticks_to_wave(&mut w, 5_000).unwrap();
    assert!((299..=301).contains(&ticks), "{ticks}");
}

#[test]
fn a_wave_arrives_at_a_forward_sector_nearer_its_target() {
    let mut w = world(2);
    tick(&mut w);
    let entry = w.map.entries[0].at;
    assert!((newest(&w) - entry).length() < 4.0);
    // B taken long ago and clear: forward. The next wave comes out of its rally point.
    let taken = Control {
        holder: Side::Attacker,
        since: Tick(0),
        capture: 0.0,
    };
    w.territory.set(SectorId(1), taken, 0.0);
    w.forces = crate::forces::Forces::default();
    w.territory.recount(&w.forces, &w.map);
    ticks_to_wave(&mut w, 5_000).unwrap();
    let rally = w.map.rally_point(SectorId(1));
    assert!((newest(&w) - rally).length() < 4.0, "{:?}", newest(&w));
}

#[test]
fn a_forward_sector_the_player_sees_takes_no_wave() {
    let mut w = world(2);
    tick(&mut w);
    // A defender in A, looking into B: B stays clear of defenders, but its rally point is seen.
    w.forces = crate::forces::Forces::default();
    let lookout = TestWorld::new()
        .squad("soldier", Side::Defender, SquadOrder::Hold, &[at(8.0, 9.0)])
        .build();
    w.forces = lookout.forces;
    crate::testing::refresh(&mut w);
    let taken = Control {
        holder: Side::Attacker,
        since: Tick(0),
        capture: 0.0,
    };
    w.territory.set(SectorId(1), taken, 0.0);
    assert!(
        w.vision
            .sees(Side::Defender, w.map.rally_point(SectorId(1)))
    );
    assert_eq!(w.territory.presence(SectorId(1)).defender, 0);
    ticks_to_wave(&mut w, 5_000).unwrap();
    let entry = w.map.entries[0].at;
    assert!((newest(&w) - entry).length() < 4.0, "{:?}", newest(&w));
}

#[test]
fn a_fronts_groups_wait_until_its_sector_falls_then_arrive_at_its_entry() {
    use crate::core::ids::FrontId;
    use crate::mission::FrontRule;
    let row = ".".repeat(30);
    let sectors = format!("{}{}{}", "A".repeat(10), "B".repeat(10), "C".repeat(10));
    let map = TestMap::rows(&[row.as_str(); 10])
        .sectors(&[sectors.as_str(); 10])
        .entry("East", at(59.0, 9.0))
        .entry("North", at(50.0, 1.0));
    let assault = SquadOrder::Assault { to: at(2.0, 9.0) };
    let wave: &[(&str, u32, SquadOrder)] = &[("soldier", 1, assault)];
    let mut w = TestWorld::new()
        .map(map)
        .attacker_holds(&['C'])
        .waves(60.0, &[wave, wave, wave])
        .build();
    // Each wave also brings a squad on the north front, which opens when B falls.
    for wave in &mut w.mission.waves {
        let mut flank = wave.groups[0];
        flank.entry = 1;
        flank.front = FrontId(1);
        wave.groups.push(flank);
    }
    w.mission.fronts = vec![FrontRule { opens: SectorId(1) }];
    w.fronts = Fronts::new(&w.mission);
    let fronts =
        |w: &World| -> Vec<FrontId> { w.forces.squads.iter().map(|(_, s)| s.front).collect() };
    tick(&mut w);
    ticks_to_wave(&mut w, 5_000).unwrap();
    // Two waves: two squads of the main front, two held.
    assert_eq!(fronts(&w), [FrontId::MAIN; 2]);
    assert!(matches!(&w.fronts.states()[0], FrontState::Closed { held } if held.len() == 2));
    // B falls: both held squads arrive at the north entry, at once.
    let taken = Control {
        holder: Side::Attacker,
        since: w.clock,
        capture: 0.0,
    };
    w.territory.set(SectorId(1), taken, 0.0);
    tick(&mut w);
    assert_eq!(w.fronts.states(), [FrontState::Open]);
    assert_eq!(
        fronts(&w),
        [FrontId::MAIN, FrontId::MAIN, FrontId(1), FrontId(1)]
    );
    assert!(
        (newest(&w) - w.map.entries[1].at).length() < 4.0,
        "{:?}",
        newest(&w)
    );
    // From then on its groups come with their waves, at its entry.
    ticks_to_wave(&mut w, 5_000).unwrap();
    assert_eq!(fronts(&w).iter().filter(|&&f| f == FrontId(1)).count(), 3);
    assert!(
        (newest(&w) - w.map.entries[1].at).length() < 4.0,
        "{:?}",
        newest(&w)
    );
}

#[test]
fn the_countdown_is_none_in_prep_and_after_the_last_wave() {
    let mut w = world(1);
    w.phase = Phase::Prep;
    let next = |w: &World| {
        w.waves
            .ticks_to_next(w.phase, &w.mission, w.territory.momentum(), &w.content)
    };
    assert_eq!(next(&w), None);
    w.phase = Phase::Assault { since: w.clock };
    assert_eq!(next(&w), Some(0));
    tick(&mut w);
    assert_eq!(next(&w), None);
    assert_eq!(
        Waves::new(&w.mission),
        Waves::Coming {
            next: 0,
            progress: 0.0
        }
    );
    assert_eq!(Waves::Done.arrived(4), 4);
}

#[test]
fn a_group_without_an_order_arrives_toward_the_defenders_home() {
    let row = ".".repeat(30);
    let sectors = format!("{}{}{}", "A".repeat(10), "B".repeat(10), "C".repeat(10));
    let map = TestMap::rows(&[row.as_str(); 10])
        .sectors(&[sectors.as_str(); 10])
        .entry("East", at(59.0, 9.0));
    let wave: &[(&str, u32, SquadOrder)] = &[("soldier", 1, SquadOrder::Hold)];
    let mut w = TestWorld::new()
        .map(map)
        .attacker_holds(&['C'])
        .doctrine("steamroller")
        .waves(60.0, &[wave, wave, wave])
        .build();
    // No forward sector: at the entry.
    tick(&mut w);
    assert!((newest(&w) - w.map.entries[0].at).length() < 4.0);
    // A and B both taken long ago and clear: the deepest, nearest the defender's home.
    let taken = Control {
        holder: Side::Attacker,
        since: Tick(0),
        capture: 0.0,
    };
    w.territory.set(SectorId(1), taken, 0.0);
    w.forces = crate::forces::Forces::default();
    w.territory.recount(&w.forces, &w.map);
    ticks_to_wave(&mut w, 5_000).unwrap();
    let b = w.map.rally_point(SectorId(1));
    assert!((newest(&w) - b).length() < 4.0, "{:?}", newest(&w));
    assert_eq!(
        w.forces.squads.iter().last().unwrap().1.order,
        SquadOrder::Hold
    );
    w.territory.set(SectorId(0), taken, 0.0);
    w.forces = crate::forces::Forces::default();
    ticks_to_wave(&mut w, 5_000).unwrap();
    let a = w.map.rally_point(SectorId(0));
    assert!((newest(&w) - a).length() < 4.0, "{:?}", newest(&w));
}
