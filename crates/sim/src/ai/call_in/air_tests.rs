//! The commander's air war (plan M23): what it flies at what it sees, and what it does about
//! the anti-air in the way.

use super::*;
use crate::ai::picture::{Known, KnownAa};
use crate::ai::scenario::{Log, NORTH, REAR, SECOND, efforts, run_until, world as scenario};
use crate::content::DoctrineTuning;
use crate::core::clock::Tick;
use crate::forces::{Side, SquadOrder};
use crate::testing::{TestMap, TestWorld, at, commander_reads};
use crate::world::World;

const WEST: SectorId = SectorId(0);

/// 600 × 200 m of open ground, the west (x < 400 m) the defender's. The attacker looks on
/// from x = 420 m, its planes come from the east edge, and it has `abilities` with the
/// buildings they need.
fn builder(abilities: &[&str]) -> TestWorld {
    let row = ".".repeat(300);
    let sectors = format!("{}{}", "W".repeat(200), "E".repeat(100));
    TestWorld::shipped()
        .map(
            TestMap::rows(&[row.as_str(); 100])
                .sectors(&[sectors.as_str(); 100])
                .air_entry("East air", at(599.0, 100.0)),
        )
        .attacker_holds(&['E'])
        .squad(
            "rifle_squad",
            Side::Attacker,
            SquadOrder::Hold,
            &[at(410.0, 60.0), at(410.0, 100.0), at(410.0, 140.0)],
        )
        .abilities(Side::Attacker, abilities, (0, 20.0, 0))
        .structure("artillery_gun", Side::Attacker, 280, 10)
        .structure("air_control_post", Side::Attacker, 280, 40)
        .structure("drone_station", Side::Attacker, 280, 60)
        .structure("helipad", Side::Attacker, 280, 80)
}

/// Ten riflemen of the defender in the open round `(320, 100)`.
fn riflemen(t: TestWorld) -> TestWorld {
    let spots: Vec<Vec2> = (0..10u8)
        .map(|i| {
            at(
                316.0 + 2.0 * f32::from(i % 5),
                98.0 + 4.0 * f32::from(i / 5),
            )
        })
        .collect();
    t.squad("rifle_squad", Side::Defender, SquadOrder::Hold, &spots)
}

/// An AA team by them, and a commander that risks little: the map is small, and crossing it
/// takes a bomber seconds.
fn aa_team(t: TestWorld) -> TestWorld {
    let spots = [at(330.0, 150.0), at(332.0, 150.0), at(334.0, 150.0)];
    t.squad("aa_team", Side::Defender, SquadOrder::Hold, &spots)
        .tune(|c| {
            for d in &mut c.doctrines {
                d.support.air.as_mut().unwrap().risk = 0.1;
            }
        })
}

/// A doctrine of the shipped content.
fn tuning(w: &World, doctrine: &str) -> DoctrineTuning {
    w.content
        .doctrine(w.content.doctrine_id(doctrine).unwrap())
        .clone()
}

/// What the commander of `doctrine` would call in now, having seen what it sees now: the
/// ability's id and where.
fn called(w: &World, doctrine: &str) -> Option<(String, Target)> {
    let mut picture = Picture::new(w.map.sectors.len());
    picture.update(&commander_reads(w).view());
    cast_of(w, doctrine, &picture)
}

fn cast_of(w: &World, doctrine: &str, picture: &Picture) -> Option<(String, Target)> {
    let reads = commander_reads(w);
    let tuning = tuning(w, doctrine);
    let caller = Caller {
        support: &tuning.support,
        picture,
        memory: tuning.target.memory,
    };
    let mut out = Decision::default();
    call_in(caller, &[WEST], &reads.view(), &mut out);
    assert!(out.commands.len() <= 1);
    out.commands.first().map(|c| match c.order {
        Order::UseAbility { ability, target } => (w.content.ability(ability).id.clone(), target),
        ref other => panic!("{other:?}"),
    })
}

fn near(target: Target, p: Vec2, r: f32) -> bool {
    matches!(target, Target::Point { at } if (at - p).length() <= r)
}

#[test]
fn a_bomb_flies_at_what_it_sees_when_nothing_is_in_the_way() {
    let w = riflemen(builder(&["dumb_bomb"])).build();
    let (id, target) = called(&w, "steamroller").expect("a bomb");
    assert_eq!(id, "dumb_bomb");
    assert!(near(target, at(320.0, 100.0), 8.0), "{target:?}");
}

#[test]
fn anti_air_it_knows_keeps_its_planes_away_and_is_shelled_first() {
    let w = aa_team(riflemen(builder(&["artillery_barrage", "dumb_bomb"]))).build();
    let (id, target) = called(&w, "steamroller").expect("a barrage");
    assert_eq!(id, "artillery_barrage");
    assert!(near(target, at(332.0, 150.0), 2.0), "the AA: {target:?}");
    // With nothing to silence it, it waits.
    let w = aa_team(riflemen(builder(&["dumb_bomb"]))).build();
    assert_eq!(called(&w, "steamroller"), None);
    // One that isn't careful flies anyway.
    let w = aa_team(riflemen(builder(&["artillery_barrage", "dumb_bomb"])))
        .tune(|c| {
            for d in &mut c.doctrines {
                d.support.air = None;
                d.support.bombard = None;
            }
        })
        .build();
    assert_eq!(called(&w, "steamroller").unwrap().0, "dumb_bomb");
}

#[test]
fn anti_air_it_never_saw_does_not_stop_it() {
    // Seen by nobody: 300 m from the attacker's eyes.
    let spots = [at(60.0, 100.0), at(62.0, 100.0), at(64.0, 100.0)];
    let w = riflemen(builder(&["artillery_barrage", "dumb_bomb"]))
        .squad("aa_team", Side::Defender, SquadOrder::Hold, &spots)
        .tune(|c| {
            for d in &mut c.doctrines {
                d.support.bombard = None;
            }
        })
        .build();
    assert_eq!(called(&w, "steamroller").unwrap().0, "dumb_bomb");
}

#[test]
fn a_guided_bomb_goes_for_the_heaviest_vehicle() {
    let w = riflemen(builder(&["guided_bomb", "dumb_bomb"]))
        .squad("apc", Side::Defender, SquadOrder::Hold, &[at(330.0, 40.0)])
        .squad(
            "tank",
            Side::Defender,
            SquadOrder::Hold,
            &[at(340.0, 160.0)],
        )
        .build();
    let (id, target) = called(&w, "steamroller").unwrap();
    assert_eq!(id, "guided_bomb");
    assert!(near(target, at(340.0, 160.0), 1.0), "{target:?}");
    // Without one in sight, the plain bomb on the riflemen.
    let w = riflemen(builder(&["guided_bomb", "dumb_bomb"])).build();
    assert_eq!(called(&w, "steamroller").unwrap().0, "dumb_bomb");
}

#[test]
fn a_gunship_goes_for_a_dense_group_but_not_over_its_own() {
    let w = riflemen(builder(&["gunship"])).build();
    assert_eq!(called(&w, "steamroller").unwrap().0, "gunship");
    let w = riflemen(builder(&["gunship"]))
        .squad(
            "rifle_squad",
            Side::Attacker,
            SquadOrder::Hold,
            &[at(320.0, 110.0)],
        )
        .build();
    assert_eq!(called(&w, "steamroller"), None);
}

#[test]
fn a_cruise_missile_hunts_the_buildings_it_knows_a_radar_first() {
    let w = builder(&["cruise_missile"])
        .structure("artillery_gun", Side::Defender, 180, 40)
        .structure("air_search_radar", Side::Defender, 160, 20)
        .build();
    let reads = commander_reads(&w);
    let mut picture = Picture::new(2);
    picture.update(&reads.view());
    let mut aims = Vec::new();
    // Each is struck once: 400 damage is enough for either, as far as it knows.
    while let Some((id, target)) = cast_of(&w, "steamroller", &picture) {
        assert_eq!(id, "cruise_missile");
        let Target::Point { at } = target else {
            panic!("{target:?}")
        };
        aims.push(at);
        picture.strike(
            &reads.view(),
            &[cast(w.content.ability_id(&id).unwrap(), at)],
        );
        assert!(aims.len() < 5, "{aims:?}");
    }
    assert_eq!(aims, [at(323.0, 43.0), at(363.0, 83.0)]);
}

#[test]
fn a_drone_looks_elsewhere_than_over_known_anti_air() {
    let w = scenario("steamroller", &[&[("rifle_squad", 2)]], 600.0, |c| {
        for d in &mut c.doctrines {
            d.support.drone = Some(crate::content::DroneDef {
                ability: "recon_drone".into(),
                stale: 60.0,
            });
        }
    })
    .abilities(Side::Attacker, &["recon_drone"], (10, 5.0, 10))
    .structure("drone_station", Side::Attacker, 170, 100)
    .build();
    let reads = commander_reads(&w);
    let view = reads.view();
    let tuning = tuning(&w, "steamroller");
    let look = |threats: &Threats| {
        drone(
            &view,
            &Picture::new(5),
            threats,
            tuning.support.drone.unwrap(),
        )
    };
    let clear = Threats::new(&view, &Known::default(), tuning.support.air);
    assert!(look(&clear).is_some());
    let aa = KnownAa {
        unit: w.content.unit_id("aa_gun").unwrap(),
        at: view.rally_point(NORTH),
        shooters: 4,
        seen: Tick(0),
    };
    let known = Known::for_test(vec![aa], Vec::new());
    let threats = Threats::new(&view, &known, tuning.support.air);
    assert!(look(&threats).is_none(), "all of it is in reach");
}

#[test]
fn the_infiltrator_drops_paratroopers_behind_the_line_and_they_take_the_sector() {
    let mut w = scenario("infiltrator", &[&[("rifle_squad", 4)]], 600.0, |_| {})
        .map(crate::testing::two_axis('=').air_entry("East air", at(359.0, 200.0)))
        .abilities(Side::Attacker, &["paratroopers"], (0, 20.0, 0))
        .structure("air_control_post", Side::Attacker, 170, 100)
        .build();
    let mut log = Log::default();
    let landed = run_until(&mut w, &mut log, 120 * SECOND, |w, _| {
        w.forces.agents.iter().any(|(_, a)| {
            w.forces.squads.get(a.squad).unwrap().side == Side::Attacker
                && w.map.sectors.sector_at(a.pos) == REAR
        })
    });
    assert!(landed, "{:?}", log.rejected);
    // They're a group of their own from then on, and the empty sector falls to them.
    run_until(&mut w, &mut log, 2 * SECOND, |_, _| false);
    let crate::ai::Effort::Infiltrating { groups } = &efforts(&w)[0] else {
        panic!("{:?}", efforts(&w));
    };
    assert!(
        groups
            .iter()
            .any(|g| g.target == REAR && g.squads.len() == 1)
    );
    let taken = run_until(&mut w, &mut log, 120 * SECOND, |w, _| {
        w.territory.control(REAR).holder == Side::Attacker
    });
    assert!(taken);
    assert!(log.rejected.is_empty(), "{:?}", log.rejected);
}

mod slow {
    use super::*;
    use crate::output::PresentationEvent;
    use crate::testing::step;

    /// 2,000 × 200 m, the west (x < 1,000 m) the defender's: eight rifle squads in the open at
    /// x = 800–850 m, in sight of the attacker's observation post, and a SAM carrier at x = 760 m,
    /// behind a forest if `hidden`. The attacker has a bomber and no guns.
    fn world(hidden: bool) -> World {
        let wall = if hidden { "T" } else { "." };
        let row = format!("{}{}{}", ".".repeat(385), wall.repeat(5), ".".repeat(610));
        let sectors = format!("{}{}", "W".repeat(500), "E".repeat(500));
        let mut t = TestWorld::shipped()
            .map(
                TestMap::rows(&[row.as_str(); 100])
                    .sectors(&[sectors.as_str(); 100])
                    .air_entry("East air", at(1999.0, 100.0)),
            )
            .attacker_holds(&['E'])
            .abilities(Side::Attacker, &["dumb_bomb"], (0, 20.0, 0))
            .structure("air_control_post", Side::Attacker, 900, 40)
            .structure("observation_post", Side::Attacker, 530, 50)
            .squad(
                "rifle_squad",
                Side::Attacker,
                SquadOrder::Hold,
                &[at(1100.0, 100.0)],
            )
            .squad(
                "sam_carrier",
                Side::Defender,
                SquadOrder::Hold,
                &[at(760.0, 100.0)],
            );
        // Far enough apart that a bomb takes one squad.
        for (x, y) in (0..8u8).map(|i| {
            (
                800.0 + 40.0 * f32::from(i % 2),
                20.0 + 45.0 * f32::from(i / 2),
            )
        }) {
            let spots: Vec<Vec2> = (0..10u8)
                .map(|i| at(x + 2.0 * f32::from(i % 5), y + 4.0 * f32::from(i / 5)))
                .collect();
            t = t.squad("rifle_squad", Side::Defender, SquadOrder::Hold, &spots);
        }
        t.build()
    }

    /// The attacker's sorties and how many were shot down in twelve minutes of calling in
    /// whatever the *Steamroller* would.
    fn sorties(hidden: bool) -> (u32, u32) {
        let mut w = world(hidden);
        let tuning = tuning(&w, "steamroller");
        let mut picture = Picture::new(w.map.sectors.len());
        let (mut flown, mut downed) = (0, 0);
        for tick in 0..12 * 60 * SECOND {
            if tick % SECOND == 0 {
                let mut out = Decision::default();
                {
                    let reads = commander_reads(&w);
                    let view = reads.view();
                    picture.update(&view);
                    let caller = Caller {
                        support: &tuning.support,
                        picture: &picture,
                        memory: tuning.target.memory,
                    };
                    call_in(caller, &[WEST], &view, &mut out);
                }
                for c in out.commands {
                    w.events.commander.push(c);
                }
            }
            for e in step(&mut w, &[]).events {
                match e {
                    PresentationEvent::StrikeCalled { .. } => flown += 1,
                    PresentationEvent::AircraftDowned { .. } => downed += 1,
                    _ => {}
                }
            }
        }
        (flown, downed)
    }

    /// M23's done criterion: it loses fewer aircraft to anti-air it has seen than to
    /// anti-air it hasn't.
    #[test]
    fn it_loses_fewer_aircraft_to_anti_air_it_has_seen() {
        let (flown_seen, lost_seen) = sorties(false);
        let (flown_hidden, lost_hidden) = sorties(true);
        assert_eq!(
            (flown_seen, lost_seen),
            (0, 0),
            "it waits while it sees the AA"
        );
        assert!(
            flown_hidden >= 1 && lost_hidden >= 1,
            "{flown_hidden}, {lost_hidden}"
        );
        // Having seen it fire, it stays away until it has forgotten it: not every reload.
        assert!(flown_hidden <= 6, "{flown_hidden}");
    }
}
