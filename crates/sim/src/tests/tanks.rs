//! The tank: heavy armor that only AT, mines, blasts and other tanks hurt, with a gun whose
//! shells burst among infantry. Matchups on the open strip, over many seeds.

use super::matchups::{setup, share, strip, tally};
use crate::core::events::{Blast, Cause};
use crate::output::PresentationEvent;
use crate::testing::step;

#[test]
fn rifles_cannot_hurt_a_tank_and_do_not_try() {
    let (wins, battles) = tally(
        |seed| setup(strip(), "rifle_squad", "tank", 90.0, seed),
        180,
    );
    assert_eq!(share(wins[1]), 1.0, "{wins:?}");
    assert!(battles.iter().all(|b| b.shots[0] == 0), "{battles:?}");
}

#[test]
fn an_at_team_stands_a_fair_chance_against_a_tank() {
    // A tank costs nearly four AT teams; one team alone wins about half the time.
    let (wins, _) = tally(|seed| setup(strip(), "at_team", "tank", 120.0, seed), 180);
    assert!(share(wins[0]) >= 0.35, "{wins:?}");
    assert!(share(wins[1]) >= 0.2, "{wins:?}");
}

#[test]
fn a_tank_beats_an_apc_and_an_mg_team() {
    let (wins, _) = tally(|seed| setup(strip(), "tank", "apc", 120.0, seed), 180);
    assert!(share(wins[0]) >= 0.8, "{wins:?}");
    let (wins, _) = tally(|seed| setup(strip(), "tank", "mg_team", 120.0, seed), 180);
    assert!(share(wins[0]) >= 0.8, "{wins:?}");
}

#[test]
fn a_tanks_shells_burst_where_they_land_and_kill_around_their_target() {
    let mut bursts = 0;
    let mut splash = 0;
    for seed in 1..=5 {
        let mut w = setup(strip(), "tank", "rifle_squad", 120.0, seed);
        let gun = w.content.unit(w.content.unit_id("tank").unwrap()).weapon.0;
        for _ in 0..60 * 20 {
            let events = step(&mut w, &[]).events;
            for e in &events {
                match *e {
                    PresentationEvent::Shot {
                        to, weapon, side, ..
                    } => {
                        // Every shell bursts where its shot lands, and rifles burst nothing.
                        let burst = events.iter().any(|x| {
                            matches!(*x, PresentationEvent::Explosion { at, from: Blast::Weapon { weapon: wp, side: s }, .. }
                                if wp == weapon && s == side && (at - to).length() < 1e-3)
                        });
                        assert_eq!(burst, weapon == gun, "shot of weapon {weapon}");
                        bursts += u32::from(burst);
                    }
                    PresentationEvent::Killed {
                        by:
                            Cause::Blast {
                                from: Blast::Weapon { .. },
                            },
                        ..
                    } => splash += 1,
                    _ => {}
                }
            }
        }
    }
    assert!(bursts >= 10, "{bursts} shells in 5 minutes");
    assert!(splash > 0, "no soldier died to a burst");
}
