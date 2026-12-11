//! Test 5, the milestone's question: does reading *Steamroller* beat not reading it? Same
//! budget, two defenses, per seed: (a) *spread*, the whole line split between the bridges;
//! (b) *reads*, a thinner line at each bridge and a reserve behind them that the test sends
//! to a zone in the sector each `Massing` names (the player's commands, nothing more).
//! M9's test 9 adds (c) *shells*: (b), and the player's barrage on each `Massing`'s staging
//! point whenever it's ready and affordable while the push gathers.

use super::*;
use crate::core::math::Scalar;
use crate::forces::SquadRef;
use crate::orders::Place;
use crate::zones::{Zone, ZoneRef};

/// The three defenses.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Defense {
    Spread,
    Reads,
    /// Reads, and shells each gathering.
    Shells,
}

/// The scenario's knobs; `reading_report` reads them from the environment, for tuning.
#[derive(Clone, Debug)]
pub(crate) struct Knobs {
    /// Per wave: rifle squads and assault squads.
    rifles: u32,
    assault: u32,
    waves: usize,
    /// Rifle squads at each bridge in the spread defense (each line has an MG team too).
    spread: usize,
    /// Rifle squads at each bridge in the reading defense, and in its reserve.
    line: usize,
    reserve: usize,
    seconds: u32,
}

impl Default for Knobs {
    fn default() -> Knobs {
        Knobs {
            rifles: 3,
            assault: 1,
            waves: 5,
            spread: 2,
            line: 1,
            reserve: 2,
            seconds: 600,
        }
    }
}

impl Knobs {
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    #[allow(clippy::cast_precision_loss)]
    pub(crate) fn from_env() -> Knobs {
        let d = Knobs::default();
        let num = |name: &str, default: usize| {
            std::env::var(name)
                .ok()
                .and_then(|v| v.parse().ok())
                .unwrap_or(default)
        };
        Knobs {
            rifles: num("RIFLES", d.rifles as usize) as u32,
            assault: num("ASSAULT", d.assault as usize) as u32,
            waves: num("WAVES", d.waves),
            spread: num("SPREAD", d.spread),
            line: num("LINE", d.line),
            reserve: num("RESERVE", d.reserve),
            seconds: num("SECONDS", d.seconds as usize) as u32,
        }
    }

    /// A line at the bridge at `y`: `rifles` rifle squads and an MG team, behind the bank.
    #[allow(clippy::cast_precision_loss)]
    fn bridge_line(y: Scalar, rifles: usize) -> Vec<(&'static str, Vec<Vec2>)> {
        let mut out = vec![("mg_team", line(166.0, y, 4))];
        for i in 0..rifles {
            let offset = (i as Scalar - (rifles as Scalar - 1.0) / 2.0) * 24.0;
            out.push(("rifle_squad", line(172.0, y + offset, 10)));
        }
        out
    }

    /// Both lines, then (reading) the reserve in *Rear*.
    #[allow(clippy::cast_precision_loss)]
    fn defenders(&self, reads: bool) -> Vec<(&'static str, Vec<Vec2>)> {
        let per = if reads { self.line } else { self.spread };
        let mut out = Knobs::bridge_line(50.0, per);
        out.extend(Knobs::bridge_line(350.0, per));
        if reads {
            for i in 0..self.reserve {
                out.push(("rifle_squad", line(80.0, 188.0 + 24.0 * i as Scalar, 10)));
            }
        }
        out
    }

    fn world(&self, seed: u64, defense: Defense) -> World {
        let mut wave = vec![("rifle_squad", self.rifles)];
        if self.assault > 0 {
            wave.push(("assault_squad", self.assault));
        }
        let reads = defense != Defense::Spread;
        let t = builder(seed, &wave, self.waves, &self.defenders(reads));
        if reads {
            // A gun in the defender's rear, the north-west corner.
            t.abilities(Side::Defender, &["artillery_barrage"], (0, 15.0, 0))
                .structure("artillery_gun", Side::Defender, 0, 0)
        } else {
            t
        }
        .build()
    }
}

/// How one battle went.
pub(crate) struct Outcome {
    /// The first west sector to fall, and when (s).
    pub(crate) fell: Option<(SectorId, u32)>,
    pub(crate) run: Run,
    /// The ticks the player's barrages were cast at.
    pub(crate) shelled: Vec<u32>,
}

/// Whether the defender has a gun ready and loaded for `barrage`.
fn gun_ready(w: &World, barrage: crate::core::ids::AbilityDefId) -> bool {
    use crate::abilities::{Availability, assets};
    let def = w
        .content
        .ability(barrage)
        .assets
        .as_ref()
        .expect("cast from guns");
    let standing: Vec<_> =
        assets::of_side(&w.abilities, &w.map, barrage, def, Side::Defender).collect();
    assets::availability(&standing, w.clock) == Availability::Ready
}

/// Plays the battle; unless `Spread`, the reserve moves to the sector each `Massing` names;
/// with `Shells`, the barrage goes to the staging point while the push gathers.
pub(crate) fn battle(seed: u64, defense: Defense, k: &Knobs) -> Outcome {
    let reads = defense != Defense::Spread;
    let mut w = k.world(seed, defense);
    let reserve: Vec<SquadRef> = w
        .forces
        .squads
        .iter()
        .filter(|(_, s)| s.side == Side::Defender)
        .map(|(id, _)| SquadRef::of(id))
        .collect::<Vec<_>>()
        .into_iter()
        .rev()
        .take(if reads { k.reserve } else { 0 })
        .collect();
    // The reserve's zones, one along each line (drawn as in prep).
    let zone = |w: &mut World, area| {
        ZoneRef::of(w.zones.insert(Zone {
            side: Side::Defender,
            area,
        }))
    };
    let north = zone(&mut w, rect(84, 10, 3, 30));
    let south = zone(&mut w, rect(84, 160, 3, 30));
    let mut run = Run::default();
    let mut fell = None;
    let mut shelled = Vec::new();
    let mut commands = Vec::new();
    let barrage = w.content.ability_id("artillery_barrage").expect("shipped");
    let detail = std::env::var("DETAIL").is_ok_and(|v| v == seed.to_string());
    for _ in 0..k.seconds * TICKS_PER_SECOND {
        if detail && w.clock.0.is_multiple_of(10 * TICKS_PER_SECOND) {
            let mut count = [[0u32; 5]; 2];
            for (_, a) in w.forces.agents.iter() {
                let side = w.forces.squads.get(a.squad).unwrap().side as usize;
                count[side][w.map.sectors.sector_at(a.pos).index()] += 1;
            }
            let shaken = w
                .forces
                .squads
                .iter()
                .filter(|(_, s)| s.side == Side::Defender && s.state.shaken())
                .count();
            eprintln!(
                "{reads} t={} D {:?} A {:?} shakenD {shaken} cap N {:.2} S {:.2} {:?}",
                w.clock.0 / TICKS_PER_SECOND,
                count[0],
                count[1],
                w.territory.control(NORTH).capture,
                w.territory.control(SOUTH).capture,
                w.commander.intel(),
            );
        }
        if defense == Defense::Shells
            && let crate::ai::Intel::Massing { at, .. } = w.commander.intel()
            && gun_ready(&w, barrage)
        {
            shelled.push(w.clock.0);
            commands.push(Command::new(Order::UseAbility {
                ability: barrage,
                target: crate::orders::Target::Point { at },
            }));
        }
        let events = tick(&mut w, &mut run, &commands);
        assert!(
            !events
                .iter()
                .any(|e| matches!(e, PresentationEvent::CommandRejected { .. })),
            "{events:?}"
        );
        commands.clear();
        for e in &events {
            if let PresentationEvent::Intel {
                report: Report::Massing { sector, .. },
            } = e
            {
                let to = match *sector {
                    NORTH => north,
                    SOUTH => south,
                    _ => continue,
                };
                for &squad in &reserve {
                    if w.forces.squads.find(squad).is_some() {
                        commands.push(Command::new(Order::Send {
                            squad,
                            to: Place::Zone { zone: to },
                        }));
                    }
                }
            }
            if let PresentationEvent::SectorTaken { sector, by } = e
                && *by == Side::Attacker
                && fell.is_none()
                && [NORTH, SOUTH].contains(&SectorId(*sector))
            {
                fell = Some((SectorId(*sector), w.clock.0 / TICKS_PER_SECOND));
            }
        }
    }
    Outcome { fell, run, shelled }
}

/// Prints both defenses per seed, for tuning (`DETAIL=<seed>` traces that seed's soldiers
/// per sector every 10 s):
/// `RIFLES=3 WAVES=5 DETAIL=7 cargo test -p sim --release -- --ignored reading_report --nocapture`.
#[test]
#[ignore = "a report for tuning, not a check"]
fn reading_report() {
    let k = Knobs::from_env();
    println!("{k:?}");
    let (mut held_a, mut held_b) = (0, 0);
    for seed in 1..=SEEDS {
        let (a, b) = (
            battle(seed, Defense::Spread, &k),
            battle(seed, Defense::Reads, &k),
        );
        let show = |o: &Outcome| {
            let pushes: Vec<String> = o
                .run
                .massing()
                .iter()
                .map(|(t, s, _)| format!("{}@{}", s.0, t / TICKS_PER_SECOND))
                .collect();
            format!("fell {:?} pushes {}", o.fell, pushes.join(" "))
        };
        held_a += usize::from(a.fell.is_none());
        held_b += usize::from(b.fell.is_none());
        println!("seed {seed}\n  (a) {}\n  (b) {}", show(&a), show(&b));
    }
    println!("held: spread {held_a}, reads {held_b}");
}

/// Battles over many seeds, seconds to a minute each: `npm run test:slow` (`test:fast` skips them).
mod slow {
    use super::*;
    use crate::testing::{in_parallel, seeds};

    #[test]
    fn a_defense_that_reads_the_doctrine_holds_more_often() {
        let k = Knobs::default();
        let (mut spread, mut reads) = (0, 0);
        let pairs = in_parallel(&seeds(SEEDS), |&seed| {
            (
                battle(seed, Defense::Spread, &k),
                battle(seed, Defense::Reads, &k),
            )
        });
        for (a, b) in pairs {
            assert!(a.run.rejected.is_empty() && b.run.rejected.is_empty());
            spread += usize::from(a.fell.is_none());
            reads += usize::from(b.fell.is_none());
        }
        assert!(
            reads >= spread + 5,
            "held: spread {spread}, reads {reads} of {SEEDS}"
        );
    }
}
