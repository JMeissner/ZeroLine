//! Morale scenarios: a squad that loses most of its men breaks and runs, a break cascades
//! down a line, a routed squad rallies, and a shaken one falls back firing.

use super::*;

#[test]
fn a_squad_that_loses_most_of_its_men_breaks_and_runs_without_firing() {
    let mut w = TestWorld::shipped()
        .map(strip())
        .home(Side::Attacker, vec2(298.0, MID))
        .squad(
            "rifle_squad",
            Side::Defender,
            SquadOrder::Hold,
            &line(40.0, MID, 10),
        )
        .squad(
            "rifle_squad",
            Side::Attacker,
            SquadOrder::Hold,
            &line(140.0, MID, 10),
        )
        .build();
    let attackers = squads_of(&w, Side::Attacker)[0];
    // A blast over the six northernmost (y = 31–41 m).
    w.events.explosions.push(Explosion {
        area: crate::core::events::BlastArea::Circle {
            at: vec2(140.0, 36.0),
            radius: 5.5,
        },
        damage: 500.0,
        suppression: 1.0,
        structure_damage: 0.0,
        from: crate::core::events::Blast::Mine { structure: 0 },
    });
    step(&mut w, &[]);
    assert_eq!(w.forces.agents.of_squad(attackers).count(), 4);
    let start = centroid(&w, attackers).unwrap();
    let rally = w.mission.home.attacker;
    let mut broke = None;
    let mut fired_routed = 0;
    for tick in 1..15 * TICKS_PER_SECOND {
        let routed = state(&w, attackers).is_some_and(SquadState::routed);
        let out = step(&mut w, &[]);
        if routed {
            fired_routed += out
                .events
                .iter()
                .filter(|e| {
                    matches!(
                        e,
                        PresentationEvent::Shot {
                            side: Side::Attacker,
                            ..
                        }
                    )
                })
                .count();
        }
        if broke.is_none() && state(&w, attackers).is_some_and(SquadState::routed) {
            broke = Some(tick);
        }
    }
    let broke = broke.expect("it never broke");
    assert!(broke <= TICKS_PER_SECOND, "broke at tick {broke}");
    let end = centroid(&w, attackers).expect("some survive");
    let toward = (end - start).dot((rally - start).normalize_or_zero());
    assert!(toward >= 30.0, "moved {toward} m toward the rally point");
    assert_eq!(fired_routed, 0);
}

#[test]
fn a_break_cascades_down_a_line_one_squad_a_tick() {
    let mut t = TestWorld::shipped().map(TestMap::open(200, 40));
    for i in 0..5u8 {
        let x = 20.0 + 25.0 * Scalar::from(i);
        t = t.squad(
            "rifle_squad",
            Side::Defender,
            SquadOrder::Hold,
            &line(x, MID, 10),
        );
    }
    t = t.squad(
        "rifle_squad",
        Side::Defender,
        SquadOrder::Hold,
        &line(220.0, MID, 10),
    );
    let mut w = t.build();
    let squads = squads_of(&w, Side::Defender);
    for (i, &s) in squads.iter().enumerate() {
        let morale = if i == 0 { 0.1 } else { 0.3 };
        w.forces.squads.get_mut(s).unwrap().morale = morale;
    }
    let mut broke: Vec<Option<u32>> = vec![None; squads.len()];
    for tick in 0..20 * TICKS_PER_SECOND {
        for e in step(&mut w, &[]).events {
            if let PresentationEvent::SquadBroke { squad, .. } = e {
                let i = squads
                    .iter()
                    .position(|&s| crate::forces::SquadRef::of(s) == squad)
                    .unwrap();
                broke[i].get_or_insert(tick);
            }
        }
    }
    assert_eq!(broke, [Some(0), Some(1), Some(2), Some(3), Some(4), None]);
}

#[test]
fn a_routed_squad_rallies_after_a_while_and_goes_back_to_its_order() {
    let to = vec2(150.0, MID);
    let mut w = TestWorld::shipped()
        .map(strip())
        .squad(
            "rifle_squad",
            Side::Attacker,
            SquadOrder::MoveTo { to },
            &line(100.0, MID, 10),
        )
        .build();
    let squad = squads_of(&w, Side::Attacker)[0];
    let now = w.clock;
    set(
        &mut w,
        squad,
        0.2,
        SquadState::Routed {
            since: now,
            to: crate::territory::Rally::Home,
        },
    );
    let rout = w.content.behavior().rout_for.0;
    let mut rallied = None;
    for tick in 0..40 * TICKS_PER_SECOND {
        for e in step(&mut w, &[]).events {
            if matches!(e, PresentationEvent::SquadRallied { .. }) {
                rallied.get_or_insert(tick);
            }
        }
        if rallied.is_some() {
            break;
        }
    }
    let rallied = rallied.expect("it never rallied");
    assert!(rallied >= rout, "rallied at tick {rallied}");
    assert_eq!(state(&w, squad), Some(SquadState::Advancing));
    let before = (centroid(&w, squad).unwrap() - to).length();
    for _ in 0..10 * TICKS_PER_SECOND {
        step(&mut w, &[]);
    }
    let after = (centroid(&w, squad).unwrap() - to).length();
    assert!(after < before - 5.0, "{before} → {after}");
}

#[test]
fn a_shaken_squad_falls_back_firing() {
    let mut w = TestWorld::shipped()
        .map(strip())
        .squad(
            "rifle_squad",
            Side::Defender,
            SquadOrder::Hold,
            &line(60.0, MID, 10),
        )
        .squad(
            "rifle_squad",
            Side::Attacker,
            SquadOrder::Hold,
            &line(160.0, MID, 1),
        )
        .build();
    let defenders = squads_of(&w, Side::Defender)[0];
    w.forces.squads.get_mut(defenders).unwrap().morale = 0.4;
    let start = centroid(&w, defenders).unwrap();
    let mut fired = 0;
    // A fall back lasts at least `fallBack.seconds` (8 s).
    for _ in 0..7 * TICKS_PER_SECOND {
        let falling = matches!(state(&w, defenders), Some(SquadState::FallingBack { .. }));
        for e in step(&mut w, &[]).events {
            if falling
                && matches!(
                    e,
                    PresentationEvent::Shot {
                        side: Side::Defender,
                        ..
                    }
                )
            {
                fired += 1;
            }
        }
    }
    assert!(matches!(
        state(&w, defenders),
        Some(SquadState::FallingBack { .. })
    ));
    let moved = start.x - centroid(&w, defenders).unwrap().x;
    assert!(moved >= 5.0, "fell back {moved} m");
    assert!(fired > 0, "it never fired while falling back");
}

/// Battles over many seeds, seconds each: `npm run test:slow` (`test:fast` skips them).
mod slow {
    use super::*;
    use crate::orders::{Command, Order, Target};

    /// A column of eight rifle squads marching west along y = `MID`, each in file (10
    /// soldiers 2 m apart, 5 m between squads), with the defender's gun in reach.
    fn column(seed: u64) -> World {
        let mut t = TestWorld::shipped()
            .seed(seed)
            .map(TestMap::open(250, 40))
            .home(Side::Attacker, vec2(498.0, MID))
            .abilities(Side::Defender, &["artillery_barrage"], (10, 5.0, 10))
            .structure("artillery_gun", Side::Defender, 0, 0);
        for i in 0..8u8 {
            let x0 = 150.0 + Scalar::from(i) * 25.0;
            let file: Vec<Vec2> = (0..10u8)
                .map(|k| vec2(x0 + 2.0 * Scalar::from(k), MID))
                .collect();
            t = t.squad(
                "rifle_squad",
                Side::Attacker,
                SquadOrder::MoveTo {
                    to: vec2(10.0, MID),
                },
                &file,
            );
        }
        t.build()
    }

    #[test]
    fn a_barrage_on_a_marching_column_turns_back_only_squads_it_hurts_badly() {
        // Without support about two in three of the squads that lost men turned back.
        let (mut hurt, mut turned) = (0, 0);
        for seed in 1..=SEEDS {
            let mut w = column(seed);
            let ids = squads_of(&w, Side::Attacker);
            // Its middle, where the column will be once the 8 s warning is over.
            let cast = Command::new(Order::UseAbility {
                ability: w.content.ability_id("artillery_barrage").unwrap(),
                target: Target::Point {
                    at: vec2(240.0, MID),
                },
            });
            let mut shaken = vec![false; ids.len()];
            for tick in 0..40 * TICKS_PER_SECOND {
                let now = if tick == 0 {
                    vec![cast.clone()]
                } else {
                    Vec::new()
                };
                step(&mut w, &now);
                for (i, &s) in ids.iter().enumerate() {
                    shaken[i] |= state(&w, s).is_some_and(SquadState::shaken);
                }
            }
            for (i, &s) in ids.iter().enumerate() {
                let lost = w.forces.agents.of_squad(s).count() < 10;
                assert!(
                    lost || !shaken[i],
                    "seed {seed}: an unhurt squad turned back"
                );
                hurt += usize::from(lost);
                turned += usize::from(shaken[i]);
            }
        }
        assert!(hurt >= 60, "the barrages hurt {hurt} squads");
        assert!(
            2 * turned <= hurt,
            "{turned} of {hurt} hurt squads turned back"
        );
    }
}
