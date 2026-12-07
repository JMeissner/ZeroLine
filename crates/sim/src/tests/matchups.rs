//! Matchups: small battles through the full pipeline, over many seeds. They encode what
//! the combat should feel like (M4's done criterion). When one fails, tune `content/`,
//! not the test.
//!
//! The map is an open strip; the defender stands at the west end, the attacker east of it.
//! A squad stands in a north–south line, 2 m between soldiers.

use crate::core::events::{Demolish, EventQueue};
use crate::core::ids::DestructibleId;
use crate::core::math::{Scalar, Vec2, vec2};
use crate::forces::{Side, SquadOrder};
use crate::output::PresentationEvent;
use crate::testing::{TestMap, TestWorld, rect, step};
use crate::world::World;

const TICKS_PER_SECOND: u32 = 20;
const SEEDS: u64 = 40;
/// The strip's middle row, m.
const MID: Scalar = 40.0;
/// Where the defender stands, m.
const WEST: Scalar = 40.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Outcome {
    Won(Side),
    Draw,
}

#[derive(Debug, Default)]
pub(super) struct Battle {
    pub(super) seconds: u32,
    pub(super) shots: [u32; 2],
    pub(super) left: [usize; 2],
    /// Per side: whether it still has a squad that isn't routed.
    standing: [bool; 2],
}

impl Battle {
    /// A side wins when the other has no soldiers left, or only routed squads.
    fn outcome(&self) -> Outcome {
        match self.standing {
            [false, true] => Outcome::Won(Side::Attacker),
            [true, false] => Outcome::Won(Side::Defender),
            _ => Outcome::Draw,
        }
    }

    fn over(&self) -> bool {
        self.standing.contains(&false)
    }
}

/// `n` soldiers in a north–south line around `(x, y)`.
#[allow(clippy::cast_precision_loss)]
pub(crate) fn line(x: Scalar, y: Scalar, n: usize) -> Vec<Vec2> {
    (0..n)
        .map(|i| vec2(x, y + (i as Scalar - (n as Scalar - 1.0) / 2.0) * 2.0))
        .collect()
}

pub(super) fn size(unit: &str) -> usize {
    match unit {
        "mg_team" => 4,
        "at_team" => 3,
        "apc" | "sniper_team" => 2,
        "tank" => 1,
        _ => 10,
    }
}

/// A defender `west` at `WEST` and an attacker `east` `distance` m east of it, both
/// holding, on `map` (an open strip by default). Supply is off (× 1 either way): these
/// battles measure the combat, and the attacker stands in the defender's sector.
pub(super) fn setup(map: TestMap, west: &str, east: &str, distance: Scalar, seed: u64) -> World {
    let spacing = |unit: &str| {
        if matches!(unit, "apc" | "tank") {
            4.0
        } else {
            2.0
        }
    };
    let place = |unit: &str, x: Scalar| -> Vec<Vec2> {
        line(x, MID, size(unit))
            .into_iter()
            .map(|p| vec2(p.x, MID + (p.y - MID) * spacing(unit) / 2.0))
            .collect()
    };
    TestWorld::shipped()
        .seed(seed)
        .map(map)
        .tune(|c| {
            c.territory.supply.supplied = 1.0;
            c.territory.supply.cut = 1.0;
        })
        .squad(west, Side::Defender, SquadOrder::Hold, &place(west, WEST))
        .squad(
            east,
            Side::Attacker,
            SquadOrder::Hold,
            &place(east, WEST + distance),
        )
        .build()
}

pub(super) fn strip() -> TestMap {
    TestMap::open(150, 40)
}

/// Runs until one side has no soldiers left, or only routed squads, or `seconds` pass.
pub(super) fn fight(w: &mut World, seconds: u32) -> Battle {
    let mut b = Battle::default();
    for tick in 0..seconds * TICKS_PER_SECOND {
        for e in step(w, &[]).events {
            if let PresentationEvent::Shot { side, .. } = e {
                b.shots[side as usize] += 1;
            }
        }
        b.left = Side::BOTH.map(|s| alive(w, s));
        b.standing = Side::BOTH.map(|s| standing(w, s));
        b.seconds = tick / TICKS_PER_SECOND;
        if b.over() {
            break;
        }
    }
    b
}

/// Whether `side` has a squad that isn't routed.
pub(super) fn standing(w: &World, side: Side) -> bool {
    w.forces
        .squads
        .iter()
        .any(|(_, s)| s.side == side && !s.state.routed())
}

pub(super) fn alive(w: &World, side: Side) -> usize {
    w.forces
        .agents
        .iter()
        .filter(|(_, a)| w.forces.squads.get(a.squad).is_some_and(|s| s.side == side))
        .count()
}

/// Wins per outcome over `SEEDS` seeds: `[defender, attacker, draw]`, and the battles.
pub(super) fn tally(mut make: impl FnMut(u64) -> World, seconds: u32) -> ([u32; 3], Vec<Battle>) {
    let mut wins = [0; 3];
    let mut battles = Vec::new();
    for seed in 1..=SEEDS {
        let b = fight(&mut make(seed), seconds);
        match b.outcome() {
            Outcome::Won(Side::Defender) => wins[0] += 1,
            Outcome::Won(Side::Attacker) => wins[1] += 1,
            Outcome::Draw => wins[2] += 1,
        }
        battles.push(b);
    }
    (wins, battles)
}

#[allow(clippy::cast_precision_loss)]
pub(super) fn share(n: u32) -> Scalar {
    n as Scalar / SEEDS as Scalar
}

#[test]
fn rifles_against_rifles_in_the_open_are_even() {
    let (wins, battles) = tally(
        |seed| setup(strip(), "rifle_squad", "rifle_squad", 100.0, seed),
        180,
    );
    assert!((0.3..=0.7).contains(&share(wins[0])), "{wins:?}");
    assert!(share(wins[2]) <= 0.1, "{wins:?} {battles:?}");
}

#[test]
fn an_mg_team_beats_a_rifle_squad() {
    let (wins, _) = tally(
        |seed| setup(strip(), "mg_team", "rifle_squad", 110.0, seed),
        180,
    );
    assert!(share(wins[0]) >= 0.7, "{wins:?}");
}

#[test]
fn a_squad_at_a_woods_edge_beats_one_in_the_open() {
    // Forest over x = 20–40 m; the defender stands in its east edge cell (38–40 m).
    let row = format!("{}{}{}", ".".repeat(10), "T".repeat(10), ".".repeat(130));
    let map = || TestMap::rows(&vec![row.as_str(); 40]);
    let (wins, _) = tally(
        |seed| {
            let mut w = setup(map(), "rifle_squad", "rifle_squad", 100.0, seed);
            shift_side(&mut w, Side::Defender, -1.0);
            w
        },
        180,
    );
    assert!(share(wins[0]) >= 0.8, "{wins:?}");
}

#[test]
fn a_squad_in_the_fringe_of_a_wood_fires_first_and_beats_one_in_the_open() {
    // Forest over x = 0–40 m; the defender stands 7 m into it, behind the tree line the
    // open sees (36–40 m), within the see-out (10 m).
    let row = format!("{}{}", "T".repeat(20), ".".repeat(130));
    let map = || TestMap::rows(&vec![row.as_str(); 40]);
    let make = |seed| {
        let mut w = setup(map(), "rifle_squad", "rifle_squad", 100.0, seed);
        shift_side(&mut w, Side::Defender, -7.0);
        w
    };
    let mut w = make(1);
    let first = (0..30 * TICKS_PER_SECOND)
        .find_map(|_| {
            step(&mut w, &[]).events.into_iter().find_map(|e| match e {
                PresentationEvent::Shot { side, .. } => Some(side),
                _ => None,
            })
        })
        .expect("a shot");
    assert_eq!(first, Side::Defender);
    let (wins, battles) = tally(make, 180);
    assert!(share(wins[0]) >= 0.8, "{wins:?}");
    // Its muzzle flashes give it away: the open fires back.
    assert!(
        battles.iter().filter(|b| b.shots[1] > 0).count() * 2 > battles.len(),
        "{battles:?}"
    );
}

#[test]
fn a_squad_in_a_ford_loses_to_one_on_the_bank() {
    // A ford over x = 116–140 m; the attacker stands in it, 80 m from the defender.
    let row = format!("{}{}{}", ".".repeat(58), "f".repeat(12), ".".repeat(80));
    let map = TestMap::rows(&vec![row.as_str(); 40]);
    let (wins, _) = tally(
        |seed| setup(map.clone(), "rifle_squad", "rifle_squad", 88.0, seed),
        180,
    );
    assert!(share(wins[0]) >= 0.8, "{wins:?}");
}

#[test]
fn an_at_team_beats_an_apc() {
    let (wins, _) = tally(|seed| setup(strip(), "at_team", "apc", 90.0, seed), 180);
    assert!(share(wins[0]) >= 0.6, "{wins:?}");
}

#[test]
fn rifles_cannot_hurt_an_apc_and_do_not_try() {
    let (wins, battles) = tally(|seed| setup(strip(), "rifle_squad", "apc", 90.0, seed), 180);
    assert_eq!(wins[1], u32::try_from(SEEDS).unwrap(), "{wins:?}");
    assert!(battles.iter().all(|b| b.shots[0] == 0), "{battles:?}");
}

#[test]
fn a_building_between_blocks_fire_until_it_is_blown() {
    // A house over x = 66–76 m, between squads at 40 and 100 m.
    let map = TestMap::open(150, 40).building("House", rect(33, 12, 5, 16), 4);
    let mut w = setup(map, "rifle_squad", "rifle_squad", 60.0, 1);
    let quiet = fight(&mut w, 60);
    assert_eq!(quiet.shots, [0, 0]);
    let mut requests = EventQueue::default();
    requests.push(Demolish {
        target: DestructibleId(0),
    });
    w.events.demolish = requests;
    let loud = fight(&mut w, 30);
    assert!(loud.shots[0] > 0 && loud.shots[1] > 0, "{loud:?}");
}

#[test]
fn a_belt_of_forest_blocks_fire() {
    // Forest over x = 60–70 m, between squads at 40 and 100 m.
    let row = format!("{}{}{}", ".".repeat(30), "T".repeat(5), ".".repeat(115));
    let map = TestMap::rows(&vec![row.as_str(); 40]);
    let mut w = setup(map, "rifle_squad", "rifle_squad", 60.0, 1);
    assert_eq!(fight(&mut w, 60).shots, [0, 0]);
}

#[test]
fn squads_out_of_range_do_not_fire() {
    let mut w = setup(strip(), "rifle_squad", "rifle_squad", 150.0, 1);
    assert_eq!(fight(&mut w, 60).shots, [0, 0]);
}

#[test]
fn soldiers_on_a_bridge_die_when_it_is_blown() {
    // A river over x = 60–80 m, bridged; a rifle squad crossing it, nobody shooting.
    let row = format!("{}{}{}", ".".repeat(30), "~".repeat(10), ".".repeat(110));
    let map = TestMap::rows(&vec![row.as_str(); 40]).bridge("Bridge", rect(29, 15, 12, 10));
    let mut w = TestWorld::shipped()
        .map(map)
        .squad(
            "rifle_squad",
            Side::Attacker,
            SquadOrder::Hold,
            &line(70.0, MID, 10),
        )
        .build();
    w.events.demolish.push(Demolish {
        target: DestructibleId(0),
    });
    step(&mut w, &[]);
    assert_eq!(alive(&w, Side::Attacker), 0);
    assert!(w.forces.squads.is_empty());
}

#[test]
fn fire_slows_an_advancing_squad() {
    let mut w = setup(strip(), "mg_team", "rifle_squad", 140.0, 1);
    let attackers: Vec<_> = w
        .forces
        .squads
        .iter()
        .filter(|(_, s)| s.side == Side::Attacker)
        .map(|(id, _)| id)
        .collect();
    // An assault keeps moving under fire (an advance would stop and fight).
    for id in attackers {
        let squad = w.forces.squads.get_mut(id).unwrap();
        squad.order = SquadOrder::Assault {
            to: vec2(WEST + 20.0, MID),
        };
        squad.state = crate::behavior::SquadState::Assaulting;
    }
    crate::movement::flow_fields::update(
        &mut w.flow_fields,
        &w.map,
        &w.content,
        &w.forces.squads,
        &w.mission.home,
        &w.zones,
        &EventQueue::default(),
    );
    let (mut calm, mut rattled) = (Vec::new(), Vec::new());
    for _ in 0..40 * TICKS_PER_SECOND {
        step(&mut w, &[]);
        for (_, a) in w.forces.agents.iter() {
            // Routed soldiers run, whatever their suppression.
            let assaulting = w.forces.squads.get(a.squad).is_some_and(|s| {
                s.side == Side::Attacker && s.state == crate::behavior::SquadState::Assaulting
            });
            if assaulting && a.moving() {
                let speed = a.desired.length();
                if a.suppression < 0.05 {
                    calm.push(speed);
                } else if a.suppression > 0.3 {
                    rattled.push(speed);
                }
            }
        }
    }
    #[allow(clippy::cast_precision_loss)]
    let mean = |v: &[Scalar]| v.iter().sum::<Scalar>() / v.len().max(1) as Scalar;
    assert!(!rattled.is_empty(), "the squad was never suppressed");
    assert!(
        mean(&rattled) < mean(&calm) * 0.9,
        "{} vs {}",
        mean(&rattled),
        mean(&calm)
    );
}

/// Moves every soldier of `side` by `dx` m (to put a squad exactly in a wood's edge).
fn shift_side(w: &mut World, side: Side, dx: Scalar) {
    let ids: Vec<_> = w
        .forces
        .agents
        .iter()
        .filter(|(_, a)| w.forces.squads.get(a.squad).is_some_and(|s| s.side == side))
        .map(|(id, _)| id)
        .collect();
    for id in ids {
        let a = w.forces.agents.get_mut(id).unwrap();
        a.pos.x += dx;
        a.prev_pos = a.pos;
    }
    w.spatial.rebuild(w.forces.bodies(&w.content));
    w.rosters.rebuild(&w.forces.agents);
    crate::vision::init(
        &mut w.vision,
        &w.map,
        &w.forces.squads,
        &w.forces.agents,
        &w.rosters,
        &w.behavior.stances,
        &w.content,
    );
}

/// A strip of forest, or open ground west of `x` m and forest east of it.
fn wood_from(x: usize) -> TestMap {
    let row = format!("{}{}", ".".repeat(x / 2), "T".repeat(150 - x / 2));
    TestMap::rows(&vec![row.as_str(); 40])
}

#[test]
fn squads_in_a_wood_fight_at_close_range_and_not_beyond_the_short_sight() {
    let mut near = setup(wood_from(0), "rifle_squad", "rifle_squad", 16.0, 1);
    let b = fight(&mut near, 20);
    assert!(b.shots[0] > 0 && b.shots[1] > 0, "{b:?}");
    // 25 m is the shipped short sight.
    let mut far = setup(wood_from(0), "rifle_squad", "rifle_squad", 40.0, 1);
    assert_eq!(fight(&mut far, 20).shots, [0, 0]);
}

#[test]
fn a_squad_in_the_open_fights_one_just_inside_a_wood() {
    // The defender stands at 40 m in the open; the wood starts at 44 m.
    let mut w = setup(wood_from(44), "rifle_squad", "rifle_squad", 12.0, 1);
    let b = fight(&mut w, 20);
    assert!(b.shots[0] > 0 && b.shots[1] > 0, "{b:?}");
}
