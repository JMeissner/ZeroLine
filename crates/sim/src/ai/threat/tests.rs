//! The risk of a flight, from what the commander knows.

use super::*;
use crate::ai::picture::Fate;
use crate::content::Content;
use crate::core::clock::{Duration, Tick};
use crate::testing::{TestMap, TestWorld, at, commander_reads};
use crate::world::World;

/// 3,000 × 500 m of open ground.
fn world() -> World {
    TestWorld::shipped().map(TestMap::open(1500, 250)).build()
}

fn care(risk: f32) -> AirCare {
    AirCare {
        risk,
        memory: Duration(1000),
    }
}

fn team(content: &Content, unit: &str, at: Vec2, shooters: u16) -> KnownAa {
    KnownAa {
        unit: content.unit_id(unit).unwrap(),
        at,
        shooters,
        seen: Tick(0),
    }
}

fn radar(content: &Content, at: Vec2, fate: Fate) -> KnownBuilding {
    KnownBuilding {
        def: content
            .structures()
            .find(|(_, s)| s.radar.is_some())
            .unwrap()
            .0,
        at,
        fate,
    }
}

/// A bomber along the map's length at `y`.
fn bomber(content: &Content, y: f32) -> Flight {
    Flight {
        aircraft: content
            .aircraft_kinds()
            .find(|(_, a)| a.id == "bomber_jet")
            .unwrap()
            .0,
        count: 1,
        path: vec![at(1.0, y), at(2999.0, y)],
        stay: None,
    }
}

#[test]
fn the_nearer_the_way_passes_the_more_it_costs() {
    let w = world();
    let reads = commander_reads(&w);
    let view = reads.view();
    let known = Known::for_test(
        vec![team(&w.content, "aa_team", at(1500.0, 50.0), 3)],
        vec![],
    );
    let threats = Threats::new(&view, &known, Some(care(0.5)));
    let (over, past) = (
        threats.risk(&view, &bomber(&w.content, 50.0)),
        threats.risk(&view, &bomber(&w.content, 499.0)),
    );
    assert!(over > 0.5 && past < over && past > 0.0, "{over} vs {past}");
    assert!(!threats.allows(&view, &bomber(&w.content, 50.0)));
    // Two fly together: each takes half the fire.
    let pair = Flight {
        count: 2,
        ..bomber(&w.content, 50.0)
    };
    assert!((threats.risk(&view, &pair) - over / 2.0).abs() < 1e-3);
    // Nothing known, nothing feared; and one that isn't careful fears nothing.
    let nothing = Threats::new(&view, &Known::default(), Some(care(0.0)));
    assert!(nothing.none() && nothing.allows(&view, &bomber(&w.content, 50.0)));
    let careless = Threats::new(&view, &known, None);
    assert!(careless.allows(&view, &bomber(&w.content, 50.0)));
}

#[test]
fn one_hit_is_the_end_of_a_missile_however_big() {
    let w = world();
    let reads = commander_reads(&w);
    let view = reads.view();
    let risk = |unit: &str, aircraft: &str| {
        let known = Known::for_test(vec![team(&w.content, unit, at(1500.0, 50.0), 1)], vec![]);
        let flight = Flight {
            aircraft: w
                .content
                .aircraft_kinds()
                .find(|(_, a)| a.id == aircraft)
                .unwrap()
                .0,
            ..bomber(&w.content, 50.0)
        };
        Threats::new(&view, &known, Some(care(0.5))).risk(&view, &flight)
    };
    // 120 damage against the bomber's 300 health, and the missile's 40: the missile's risk is
    // its hits, not three for each (it's also slower: longer in reach, and easier to follow).
    let (missile, bomber) = (
        risk("aa_team", "cruise_missile"),
        risk("aa_team", "bomber_jet"),
    );
    let slower = 120.0 / 70.0;
    let easier = 1.2;
    let expected = bomber * 300.0 / 120.0 * slower * easier;
    assert!(
        (missile / expected - 1.0).abs() < 0.1,
        "{missile} vs {expected}"
    );
}

#[test]
fn a_sam_battery_is_feared_far_out_until_its_radar_is_gone() {
    let w = world();
    let reads = commander_reads(&w);
    let view = reads.view();
    let battery = vec![team(&w.content, "sam_battery", at(200.0, 250.0), 1)];
    // Up and down 2,500 m away from it: out of its own range, within its cued one.
    let far = Flight {
        path: vec![at(2700.0, 1.0), at(2700.0, 499.0)],
        ..bomber(&w.content, 0.0)
    };
    let risk = |buildings: Vec<KnownBuilding>| {
        let known = Known::for_test(battery.clone(), buildings);
        let threats = Threats::new(&view, &known, Some(care(0.5)));
        (threats.risk(&view, &far), threats.dangers(&view, &far))
    };
    // It never saw a radar: it reckons with one.
    let (unknown, _) = risk(vec![]);
    assert!(unknown > 0.0);
    // One it saw: just as dangerous, and the radar is as good a target as the battery.
    let standing = Fate::Standing { struck: 0.0 };
    let (seen, dangers) = risk(vec![radar(&w.content, at(300.0, 350.0), standing)]);
    assert!((seen - unknown).abs() < 1e-4);
    let mut places: Vec<Vec2> = dangers.iter().map(|d| d.at).collect();
    places.sort_by(|a, b| a.x.total_cmp(&b.x));
    assert_eq!(places, [at(200.0, 250.0), at(300.0, 350.0)]);
    // Gone, or too far away to cover it: the sky is open.
    assert!(risk(vec![radar(&w.content, at(300.0, 350.0), Fate::Gone)]).0 <= 0.0);
    assert!(risk(vec![radar(&w.content, at(2990.0, 350.0), standing)]).0 <= 0.0);
}

#[test]
fn the_worst_danger_comes_first() {
    let w = world();
    let reads = commander_reads(&w);
    let view = reads.view();
    let known = Known::for_test(
        vec![
            team(&w.content, "aa_team", at(800.0, 450.0), 1),
            team(&w.content, "sam_carrier", at(1500.0, 50.0), 1),
            // Its spot was never near the way.
            team(&w.content, "flak_tank", at(-5000.0, 0.0), 1),
        ],
        vec![],
    );
    let threats = Threats::new(&view, &known, Some(care(0.5)));
    let dangers = threats.dangers(&view, &bomber(&w.content, 50.0));
    let places: Vec<Vec2> = dangers.iter().map(|d| d.at).collect();
    assert_eq!(places, [at(1500.0, 50.0), at(800.0, 450.0)]);
    assert!(dangers[0].risk > dangers[1].risk);
}
