//! What the commander remembers of anti-air and buildings: only what it saw, where it saw it.

use super::*;
use crate::core::ids::AbilityDefId;
use crate::forces::{Side, SquadOrder};
use crate::testing::{TestMap, TestWorld, at, commander_reads, refresh};
use crate::world::World;

const MEMORY: Duration = Duration(60 * 20);

/// 240 × 40 m, the west (x < 120 m) the defender's, a forest wall at x = 40–48 m. The
/// attacker looks west from x = 160 m.
fn builder() -> TestWorld {
    let row = format!("{}{}{}", ".".repeat(20), "T".repeat(4), ".".repeat(96));
    let sectors = format!("{}{}", "W".repeat(60), "E".repeat(60));
    TestWorld::shipped()
        .map(TestMap::rows(&[row.as_str(); 20]).sectors(&[sectors.as_str(); 20]))
        .attacker_holds(&['E'])
        .squad(
            "rifle_squad",
            Side::Attacker,
            SquadOrder::Hold,
            &[at(160.0, 18.0), at(160.0, 22.0)],
        )
}

fn look(known: &mut Known, w: &World) {
    known.update(&commander_reads(w).view());
}

fn aa(w: &World, known: &Known) -> Vec<(String, f32, u16)> {
    known
        .fresh_aa(w.clock, MEMORY)
        .map(|k| (w.content.unit(k.unit).id.clone(), k.at.x, k.shooters))
        .collect()
}

#[test]
fn it_knows_the_anti_air_it_saw_and_only_that() {
    let w = builder()
        .squad(
            "aa_team",
            Side::Defender,
            SquadOrder::Hold,
            &[at(100.0, 16.0), at(100.0, 20.0), at(100.0, 24.0)],
        )
        // Behind the wall, and one that reaches no jet.
        .squad(
            "flak_tank",
            Side::Defender,
            SquadOrder::Hold,
            &[at(10.0, 20.0)],
        )
        .squad(
            "mg_team",
            Side::Defender,
            SquadOrder::Hold,
            &[at(100.0, 30.0)],
        )
        .build();
    let mut known = Known::default();
    look(&mut known, &w);
    assert_eq!(aa(&w, &known), [("aa_team".to_string(), 100.0, 3)]);
}

#[test]
fn two_teams_side_by_side_are_two() {
    let team = |y: f32| [at(100.0, y)];
    let w = builder()
        .squad("aa_team", Side::Defender, SquadOrder::Hold, &team(10.0))
        .squad("aa_team", Side::Defender, SquadOrder::Hold, &team(30.0))
        .build();
    let mut known = Known::default();
    look(&mut known, &w);
    look(&mut known, &w);
    assert_eq!(aa(&w, &known).len(), 2);
}

#[test]
fn it_follows_one_that_moves_and_forgets_one_that_left_or_is_old() {
    let mut w = builder()
        .squad(
            "aa_team",
            Side::Defender,
            SquadOrder::Hold,
            &[at(100.0, 20.0)],
        )
        .build();
    let mut known = Known::default();
    look(&mut known, &w);
    let team = w.forces.agents.iter().last().unwrap().0;
    let go = |w: &mut World, x: f32, clock: u32| {
        w.forces.agents.get_mut(team).unwrap().pos.x = x;
        w.clock = Tick(clock);
        refresh(w);
    };
    go(&mut w, 80.0, 20);
    look(&mut known, &w);
    assert_eq!(aa(&w, &known), [("aa_team".to_string(), 80.0, 1)]);
    // Behind the wall: its last spot is in plain sight, and it isn't there.
    go(&mut w, 10.0, 40);
    look(&mut known, &w);
    assert_eq!(aa(&w, &known), []);
    // Then the wall is between them: it's remembered, for as long as the doctrine remembers.
    go(&mut w, 100.0, 60);
    look(&mut known, &w);
    for (id, a) in w.forces.agents.iter_mut() {
        if id != team {
            a.pos.x = 10.0;
        }
    }
    w.clock = Tick(60 + MEMORY.0);
    refresh(&mut w);
    look(&mut known, &w);
    assert_eq!(aa(&w, &known).len(), 1);
    w.clock = Tick(61 + MEMORY.0);
    assert_eq!(aa(&w, &known).len(), 0);
}

#[test]
fn a_building_is_known_until_it_is_seen_gone_or_struck_enough() {
    let mut w = builder()
        .structure("artillery_gun", Side::Defender, 48, 8)
        .structure("artillery_gun", Side::Defender, 4, 8)
        .structure("sandbags", Side::Defender, 52, 14)
        .abilities(Side::Attacker, &["cruise_missile"], (0, 20.0, 0))
        .build();
    let mut known = Known::default();
    look(&mut known, &w);
    // Not the one behind the wall, nor the sandbags.
    assert_eq!(known.buildings().len(), 1);
    let gun = known.buildings()[0];
    let missile: AbilityDefId = w.content.ability_id("cruise_missile").unwrap();
    let cast = |at| {
        Command::new(Order::UseAbility {
            ability: missile,
            target: Target::Point { at },
        })
    };
    {
        let reads = commander_reads(&w);
        let view = reads.view();
        assert_eq!(known.standing(&view).count(), 1);
        known.strike(&view, &[cast(at(100.0, 35.0))]);
        assert_eq!(known.standing(&view).count(), 1, "aimed elsewhere");
        // 400 damage against the gun's 300: enough, as far as it knows.
        known.strike(&view, &[cast(gun.at)]);
        assert_eq!(known.standing(&view).count(), 0);
    }
    // It looks again, and the gun still stands.
    look(&mut known, &w);
    assert_eq!(known.standing(&commander_reads(&w).view()).count(), 1);
    // Blown away in sight.
    crate::testing::clear(&mut w, gun.at);
    look(&mut known, &w);
    assert_eq!(known.buildings()[0].fate, Fate::Gone);
    assert_eq!(known.standing(&commander_reads(&w).view()).count(), 0);
}
