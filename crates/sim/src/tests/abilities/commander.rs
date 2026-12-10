//! Tests 8 and 9, on M8's two-axis map: *Steamroller* shells the target while its push
//! gathers, never its own troops; and the milestone's question: does spending command points
//! on what the telegraph shows pay off?

use super::{SEEDS, TICKS_PER_SECOND};
use crate::ai::Report;
use crate::core::ids::SectorId;
use crate::core::math::Vec2;
use crate::forces::Side;
use crate::output::PresentationEvent;
use crate::tests::commander::reading::{Defense, Knobs, battle};
use crate::tests::commander::{NORTH, Run, SOUTH, builder, tick};
use crate::tests::matchups::line;

/// A strike the attacker called, when, where, and how near its nearest own soldier stood.
struct Called {
    tick: u32,
    at: Vec2,
    nearest: f32,
}

/// Defender lines on the west bank opposite both staging points: an MG team and a rifle
/// squad each, in the open 130 m from the staging point.
fn lines() -> Vec<(&'static str, Vec<Vec2>)> {
    let mut out = Vec::new();
    for y in [50.0, 350.0] {
        out.push(("mg_team", line(192.0, y - 12.0, 4)));
        out.push(("rifle_squad", line(192.0, y + 6.0, 10)));
    }
    out
}

/// Battles over many seeds, seconds to a minute each: `npm run test:slow` (`test:fast` skips them).
mod slow {
    use super::*;
    use crate::testing::{in_parallel, seeds};

    #[test]
    fn the_commander_shells_the_target_while_its_push_gathers() {
        let mut hits = 0;
        for seed in 1..=SEEDS {
            let mut w = builder(
                seed,
                &[("rifle_squad", 4), ("assault_squad", 1)],
                2,
                &lines(),
            )
            .abilities(Side::Attacker, &["artillery_barrage"], (0, 20.0, 0))
            // Two guns in the attacker's rear, the north-east corner.
            .structure("artillery_gun", Side::Attacker, 176, 0)
            .structure("artillery_gun", Side::Attacker, 172, 0)
            .build();
            let barrage = w.content.ability_id("artillery_barrage").unwrap();
            let radius = w.content.ability(barrage).reach();
            let clear = w
                .content
                .doctrine(w.content.doctrine_id("steamroller").unwrap())
                .support
                .bombard
                .unwrap()
                .clear;
            let mut run = Run::default();
            let mut called: Vec<Called> = Vec::new();
            for _ in 0..240 * TICKS_PER_SECOND {
                let t = w.clock.0;
                for e in tick(&mut w, &mut run, &[]) {
                    if let PresentationEvent::StrikeCalled {
                        side: Side::Attacker,
                        at,
                        ..
                    } = e
                    {
                        let nearest = w
                            .forces
                            .agents
                            .iter()
                            .filter(|(_, a)| {
                                w.forces.squads.get(a.squad).unwrap().side == Side::Attacker
                            })
                            .map(|(_, a)| (a.pos - at).length())
                            .fold(f32::MAX, f32::min);
                        called.push(Called {
                            tick: t,
                            at,
                            nearest,
                        });
                    }
                }
            }
            assert!(run.rejected.is_empty(), "seed {seed}: {:?}", run.rejected);
            for c in &called {
                // Its soldiers move for a tick after the decision that saw them.
                assert!(
                    c.nearest >= clear * radius - 1.0,
                    "seed {seed}: shelled {:.0} m from its own soldiers",
                    c.nearest
                );
            }
            // The first push: its target, and the time from its `Massing` to its `Attacking`.
            let (massed, target, _) = run.massing()[0];
            let launched = run
                .reports
                .iter()
                .find(|(_, r)| matches!(r, Report::Attacking { .. }))
                .map_or(u32::MAX, |(t, _)| *t);
            let pre = called.iter().any(|c| {
                (massed..=launched).contains(&c.tick) && w.map.sectors.sector_at(c.at) == target
            });
            hits += usize::from(pre);
            if !pre {
                eprintln!("seed {seed}: no pre-bombardment on {target:?} ({massed}..{launched})");
            }
        }
        assert!(hits >= 15, "a pre-bombardment in {hits} of {SEEDS} seeds");
    }

    /// Prints the three defenses per seed, for tuning test 9 (the knobs of `reading_report`):
    /// `cargo test -p sim --release -- --ignored shelling_report --nocapture`.
    #[test]
    #[ignore = "a report for tuning, not a check"]
    fn shelling_report() {
        let k = Knobs::from_env();
        println!("{k:?}");
        let mut held = [0; 3];
        for seed in 1..=SEEDS {
            let runs =
                [Defense::Spread, Defense::Reads, Defense::Shells].map(|d| battle(seed, d, &k));
            for (h, o) in held.iter_mut().zip(&runs) {
                *h += usize::from(o.fell.is_none());
            }
            let fell = |o: &crate::tests::commander::reading::Outcome| {
                o.fell.map_or("held".to_owned(), |(s, t)| {
                    format!("{} fell at {t} s", name(s))
                })
            };
            println!(
                "seed {seed}: spread {} · reads {} · shells {} ({} barrages)",
                fell(&runs[0]),
                fell(&runs[1]),
                fell(&runs[2]),
                runs[2].shelled.len()
            );
        }
        println!(
            "held: spread {} · reads {} · shells {}",
            held[0], held[1], held[2]
        );
    }

    fn name(s: SectorId) -> &'static str {
        match s {
            NORTH => "north",
            SOUTH => "south",
            _ => "other",
        }
    }

    #[test]
    fn shelling_what_the_telegraph_shows_pays_off() {
        let k = Knobs::default();
        let (mut reads, mut shells) = (0, 0);
        let pairs = in_parallel(&seeds(SEEDS), |&seed| {
            (
                battle(seed, Defense::Reads, &k),
                battle(seed, Defense::Shells, &k),
            )
        });
        for (seed, (b, c)) in (1..).zip(pairs) {
            assert!(b.run.rejected.is_empty() && c.run.rejected.is_empty());
            assert!(!c.shelled.is_empty(), "seed {seed}: never shelled");
            reads += usize::from(b.fell.is_none());
            shells += usize::from(c.fell.is_none());
        }
        assert!(
            shells >= reads + 3,
            "held: reads {reads}, reads and shells {shells} of {SEEDS}"
        );
    }
}
