//! Plan M17's readability rule, for every doctrine a pool may pick: its reports are true.
//! On the two-axis map against a line at each bridge, every push that goes in was announced
//! (`Attacking` follows a `Massing` on the same sector, or an `Exploiting` toward it), every
//! `Massing` well before the end is followed through on its sector (`Attacking`, `Fixing`,
//! `Sieging`, a bait's `Probing`, or a `Shifting` away from it), unless the sector fell
//! while the push gathered, and the commander never gives a command the player couldn't.

use super::*;

/// Every doctrine of `content/debug/river-town-endless.json`'s pool.
const DOCTRINES: [&str; 9] = [
    "steamroller",
    "recon_in_force",
    "broad_front",
    "hammer_and_anvil",
    "armored_thrust",
    "feint",
    "cooldown_hunter",
    "siege",
    "infiltrator",
];
const SECONDS: u32 = 420;
/// A `Massing` this close to the end may still be gathering.
const LATE: u32 = 150 * TICKS_PER_SECOND;

fn battle(doctrine: &str, seed: u64) -> Run {
    let mut defenders = Vec::new();
    for y in [50.0, 350.0] {
        defenders.push(("mg_team", line(166.0, y, 4)));
        defenders.push(("rifle_squad", line(172.0, y - 12.0, 10)));
        defenders.push(("rifle_squad", line(172.0, y + 12.0, 10)));
    }
    let wave = [("rifle_squad", 3), ("assault_squad", 1), ("apc", 1)];
    let mut w = builder(seed, &wave, 5, &defenders)
        .doctrine(doctrine)
        .build();
    let mut run = Run::default();
    for _ in 0..SECONDS * TICKS_PER_SECOND {
        tick(&mut w, &mut run, &[]);
    }
    run
}

/// What's wrong with `run`'s reports, if anything.
fn untrue(run: &Run) -> Vec<String> {
    let end = SECONDS * TICKS_PER_SECOND;
    let mut wrong = Vec::new();
    for (i, &(t, r)) in run.reports.iter().enumerate() {
        let before = &run.reports[..i];
        let after = &run.reports[i + 1..];
        match r {
            Report::Attacking { sector } => {
                let announced = before.iter().any(|&(_, b)| {
                    matches!(b, Report::Massing { sector: s, .. } | Report::Exploiting { sector: s } if s == sector)
                });
                if !announced {
                    wrong.push(format!("{t}: Attacking {sector:?} never announced"));
                }
            }
            Report::Massing { sector, .. } if t + LATE < end => {
                let followed = after.iter().any(|&(_, a)| match a {
                    Report::Attacking { sector: s }
                    | Report::Fixing { sector: s }
                    | Report::Sieging { sector: s }
                    | Report::Probing { sector: s } => s == sector,
                    Report::Shifting { from, .. } => from == sector,
                    _ => false,
                }) || run.taken.iter().any(|&(at, s)| s == sector && at > t);
                if !followed {
                    let next: Vec<String> = after
                        .iter()
                        .take(6)
                        .map(|(t, r)| format!("{t} {r:?}"))
                        .collect();
                    wrong.push(format!(
                        "{t}: Massing {sector:?} never followed through: then {next:?}"
                    ));
                }
            }
            _ => {}
        }
    }
    wrong
}

/// Battles of minutes each: `npm run test:slow`.
mod slow {
    use super::*;
    use crate::testing::in_parallel;

    #[test]
    fn every_doctrine_reports_truly_and_gives_only_commands_the_player_could() {
        let mut failures = Vec::new();
        let games: Vec<_> = DOCTRINES
            .iter()
            .flat_map(|&doctrine| [(doctrine, 1), (doctrine, 2)])
            .collect();
        let runs = in_parallel(&games, |&(doctrine, seed)| battle(doctrine, seed));
        for (&(doctrine, seed), run) in games.iter().zip(runs) {
            for problem in untrue(&run) {
                failures.push(format!("{doctrine} seed {seed}: {problem}"));
            }
            for rejected in &run.rejected {
                failures.push(format!("{doctrine} seed {seed}: rejected {rejected}"));
            }
            // It did something the radio told of.
            if run.reports.is_empty() {
                failures.push(format!("{doctrine} seed {seed}: no reports"));
            }
        }
        assert!(failures.is_empty(), "{failures:#?}");
    }
}
