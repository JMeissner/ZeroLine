//! The snowball scenario on the strip: a small first wave makes the breach at *Front*,
//! bigger waves follow, and a reserve in *Rear* either counterattacks the moment *Front*
//! falls or stays. Forward spawns, a blown bridge, momentum and the early retake.

use super::*;

/// The snowball scenario: a small first wave makes the breach, bigger waves follow.
/// `report` reads every knob from the environment, for tuning.
#[derive(Clone, Debug)]
struct Knobs {
    /// Rifle squads in the first wave, and in each later one.
    first: u32,
    per_wave: u32,
    waves: usize,
    interval: Scalar,
    /// The unit holding *Front* by the bridge.
    front: &'static str,
    /// Rifle squads in *Rear*'s line (with an MG team), and in the reserve (with one).
    rear: usize,
    reserve: usize,
}

impl Default for Knobs {
    fn default() -> Knobs {
        Knobs {
            first: 2,
            per_wave: 4,
            waves: 4,
            interval: 90.0,
            front: "mg_team",
            rear: 2,
            reserve: 4,
        }
    }
}

impl Knobs {
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    #[allow(clippy::cast_precision_loss)]
    fn from_env() -> Knobs {
        let d = Knobs::default();
        let num = |name: &str, default: Scalar| {
            std::env::var(name)
                .ok()
                .and_then(|v| v.parse().ok())
                .unwrap_or(default)
        };
        Knobs {
            first: num("FIRST", d.first as Scalar) as u32,
            per_wave: num("PER_WAVE", d.per_wave as Scalar) as u32,
            waves: num("WAVES", d.waves as Scalar) as usize,
            interval: num("INTERVAL", d.interval),
            front: match std::env::var("FRONT").as_deref() {
                Ok("rifles") => "rifle_squad",
                _ => d.front,
            },
            rear: num("REAR", d.rear as Scalar) as usize,
            reserve: num("RESERVE", d.reserve as Scalar) as usize,
        }
    }

    /// *Front*'s squad by the bridge, *Rear*'s line, then the reserve just behind the wood.
    #[allow(clippy::cast_precision_loss)]
    fn defenders(&self) -> Vec<(&'static str, Vec<Vec2>)> {
        let size = if self.front == "mg_team" { 4 } else { 10 };
        let mut out = vec![(self.front, line(170.0, MID, size))];
        for i in 0..self.rear {
            out.push((
                "rifle_squad",
                line(70.0, MID - 12.0 + 24.0 * i as Scalar, 10),
            ));
        }
        out.push(("mg_team", line(65.0, MID, 4)));
        out.extend(self.reserve_squads());
        out
    }

    #[allow(clippy::cast_precision_loss)]
    fn reserve_squads(&self) -> Vec<(&'static str, Vec<Vec2>)> {
        let mut out: Vec<(&'static str, Vec<Vec2>)> = (0..self.reserve)
            .map(|i| {
                (
                    "rifle_squad",
                    line(80.0, MID - 24.0 + 16.0 * i as Scalar, 10),
                )
            })
            .collect();
        out.push(("mg_team", line(76.0, MID, 4)));
        out
    }

    fn world(&self, seed: u64) -> World {
        let mut sizes = vec![self.per_wave; self.waves];
        sizes[0] = self.first;
        world(seed, &self.defenders(), self.interval, &sizes)
    }
}

/// One wave, as a run saw it.
#[derive(Clone, Copy, Debug)]
struct WaveSeen {
    arrived: u32,
    /// Where its soldiers stood on average when it arrived.
    at: Vec2,
    /// When its first soldier stood in *Rear*.
    in_rear: Option<u32>,
}

/// What a run saw.
#[derive(Debug, Default)]
struct Run {
    waves: Vec<WaveSeen>,
    /// `(tick, sector, by)` for every sector that changed hands.
    taken: Vec<(u32, u16, Side)>,
    /// The momentum at the end.
    momentum: Scalar,
    /// Ticks *Front* was a forward sector.
    forward_ticks: u32,
}

impl Run {
    /// When `by` first took `sector`.
    fn took(&self, sector: SectorId, by: Side) -> Option<u32> {
        self.taken
            .iter()
            .find(|(_, s, b)| *s == sector.0 && *b == by)
            .map(|(t, ..)| *t)
    }
}

/// Whether a wave arrived at *Front*'s rally point rather than the entry.
fn from_front(w: &WaveSeen) -> bool {
    w.at.x < 200.0
}

#[allow(clippy::cast_precision_loss)]
fn centroid(w: &World, squads: &[SquadId]) -> Option<Vec2> {
    let (sum, n) = w
        .forces
        .agents
        .iter()
        .filter(|(_, a)| squads.contains(&a.squad))
        .fold((Vec2::ZERO, 0.0), |(s, n), (_, a)| (s + a.pos, n + 1.0));
    (n > 0.0).then(|| sum / n)
}

type Each<'a> = dyn FnMut(&mut World, &[PresentationEvent]) -> Vec<Command> + 'a;

/// Steps `seconds`; `each` sees every tick's events and returns the next tick's commands.
fn play(w: &mut World, seconds: u32, each: &mut Each<'_>) -> Run {
    let mut run = Run::default();
    let mut commands = Vec::new();
    let mut wave_squads: Vec<Vec<SquadId>> = Vec::new();
    for _ in 0..seconds * TICKS_PER_SECOND {
        let before: Vec<SquadId> = w.forces.squads.iter().map(|(id, _)| id).collect();
        let tick = w.clock.0;
        let out = step(w, &commands);
        for e in &out.events {
            match *e {
                PresentationEvent::WaveArrived { .. } => {
                    let new: Vec<SquadId> = w
                        .forces
                        .squads
                        .iter()
                        .map(|(id, _)| id)
                        .filter(|id| !before.contains(id))
                        .collect();
                    run.waves.push(WaveSeen {
                        arrived: tick,
                        at: centroid(w, &new).unwrap_or(Vec2::ZERO),
                        in_rear: None,
                    });
                    wave_squads.push(new);
                }
                PresentationEvent::SectorTaken { sector, by } => {
                    run.taken.push((tick, sector, by));
                }
                _ => {}
            }
        }
        for (seen, squads) in run.waves.iter_mut().zip(&wave_squads) {
            if seen.in_rear.is_none()
                && w.forces.agents.iter().any(|(_, a)| {
                    squads.contains(&a.squad) && w.map.sectors.sector_at(a.pos) == REAR
                })
            {
                seen.in_rear = Some(tick);
            }
        }
        let supplied = w.territory.supplied(&w.map);
        let forward = crate::territory::forward(&w.territory, &supplied, &w.content, w.clock);
        run.forward_ticks += u32::from(forward[FRONT.index()]);
        run.momentum = w.territory.momentum();
        commands = each(w, &out.events);
    }
    run
}

fn nothing(_: &mut World, _: &[PresentationEvent]) -> Vec<Command> {
    Vec::new()
}

/// Whether the attacker took *Front* this tick.
fn front_fell(events: &[PresentationEvent]) -> bool {
    events.iter().any(|e| {
        matches!(e, PresentationEvent::SectorTaken { sector, by: Side::Attacker } if *sector == FRONT.0)
    })
}

/// Blows the bridge the tick after the attacker takes *Front*.
fn blow_the_bridge(_: &mut World, events: &[PresentationEvent]) -> Vec<Command> {
    if front_fell(events) {
        vec![Command {
            player: PlayerId(0),
            order: Order::DebugDemolish { target: BRIDGE },
        }]
    } else {
        Vec::new()
    }
}

/// The defender squads, the last `n` of them.
fn last_defenders(w: &World, n: usize) -> Vec<SquadRef> {
    let mut ids: Vec<SquadRef> = w
        .forces
        .squads
        .iter()
        .filter(|(_, s)| s.side == Side::Defender)
        .map(|(id, _)| SquadRef::of(id))
        .collect();
    ids.split_off(ids.len() - n)
}

/// The snowball scenario on `seed`: with `counter`, the reserve assaults into *Front* the
/// tick after the attacker takes it.
fn snowball(seed: u64, counter: bool, k: &Knobs) -> Run {
    let mut w = k.world(seed);
    let reserve = last_defenders(&w, k.reserve_squads().len());
    let mut counterattack = move |_: &mut World, events: &[PresentationEvent]| {
        if !front_fell(events) {
            return Vec::new();
        }
        reserve
            .iter()
            .enumerate()
            .map(|(i, &squad)| Command {
                player: PlayerId(0),
                order: Order::DebugAssault {
                    squad,
                    #[allow(clippy::cast_precision_loss)]
                    to: vec2(130.0, MID - 24.0 + 16.0 * i as Scalar),
                },
            })
            .collect()
    };
    if counter {
        play(&mut w, 360, &mut counterattack)
    } else {
        play(&mut w, 360, &mut nothing)
    }
}

/// Prints what the snowball scenario measures, for tuning:
/// `FIRST=2 PER_WAVE=4 cargo test -p sim --release -- --ignored territory_report --nocapture`.
#[test]
#[ignore = "a report for tuning, not a check"]
fn territory_report() {
    let k = Knobs::from_env();
    println!("{k:?}");
    for seed in 1..=SEEDS {
        let show = |r: &Run| {
            #[allow(clippy::cast_possible_truncation)]
            let waves: Vec<(u32, i32, Option<u32>)> = r
                .waves
                .iter()
                .map(|w| (w.arrived, w.at.x as i32, w.in_rear))
                .collect();
            format!(
                "front fell {:?} retaken {:?} rear fell {:?} forward {} momentum {:.2} waves {waves:?}",
                r.took(FRONT, Side::Attacker),
                r.took(FRONT, Side::Defender),
                r.took(REAR, Side::Attacker),
                r.forward_ticks,
                r.momentum,
            )
        };
        let (a, b) = (snowball(seed, true, &k), snowball(seed, false, &k));
        println!("seed {seed}\n  (a) {}\n  (b) {}", show(&a), show(&b));
    }
}

/// Battles over many seeds, seconds to a minute each: `npm run test:slow` (`test:fast` skips them).
mod slow {
    use super::*;
    use crate::testing::{in_parallel, seeds};

    #[test]
    fn a_taken_sector_becomes_a_forward_spawn_point() {
        let mut forward = 0;
        for seed in 1..=SEEDS {
            let run = snowball(seed, false, &Knobs::default());
            let fell = run.took(FRONT, Side::Attacker).expect("Front fell");
            // The first wave arriving after Front fell and was established comes out of Front's
            // rally point, and reaches Rear sooner than the wave before it.
            let i = run
                .waves
                .iter()
                .position(|w| w.arrived > fell + establish())
                .expect("a wave after the fall");
            let (before, after) = (run.waves[i - 1], run.waves[i]);
            let rally = vec2(149.0, 49.0);
            let reach = |w: WaveSeen| w.in_rear.map(|t| t - w.arrived);
            if (after.at - rally).length() < 15.0
                && !from_front(&before)
                && reach(after).is_some_and(|a| reach(before).is_none_or(|b| a < b))
            {
                forward += 1;
            }
        }
        assert!(
            forward >= 18,
            "the next wave came out of Front in {forward} of {SEEDS}"
        );
    }

    #[test]
    fn blowing_the_bridge_cuts_the_bridgehead_off() {
        for seed in 1..=5 {
            let mut w = Knobs::default().world(seed);
            let run = play(&mut w, 360, &mut blow_the_bridge);
            let fell = run.took(FRONT, Side::Attacker).expect("Front fell");
            assert!(run.forward_ticks == 0, "seed {seed}: Front was forward");
            assert!(!run.waves.iter().any(from_front));
            assert!(fell > 0);
            if w.territory.holder(FRONT) == Side::Attacker {
                assert!(!w.territory.supplied(&w.map)[FRONT.index()]);
            }
        }
    }

    #[test]
    fn momentum_brings_the_next_wave_forward() {
        let k = Knobs::default();
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let interval = (k.interval * 20.0) as u32;
        let m = crate::testing::shipped_territory().momentum;
        let speedup = 1.0 + m.taken * m.wave_speedup;
        for seed in 1..=5 {
            let run = snowball(seed, false, &k);
            let fell = run.took(FRONT, Side::Attacker).expect("Front fell");
            let i = run
                .waves
                .iter()
                .position(|w| w.arrived > fell)
                .expect("a wave after the fall");
            let gap = run.waves[i].arrived - run.waves[i - 1].arrived;
            // Earlier than the interval; not earlier than the interval at the momentum one
            // taken sector gives.
            #[allow(
                clippy::cast_possible_truncation,
                clippy::cast_sign_loss,
                clippy::cast_precision_loss
            )]
            let fastest = (interval as Scalar / speedup) as u32;
            assert!(gap < interval && gap >= fastest, "seed {seed}: {gap} ticks");
        }
    }

    #[test]
    fn a_sector_retaken_early_stops_the_snowball() {
        let k = Knobs::default();
        let establish = establish();
        let (mut early, mut blocked, mut slower) = (0, 0, 0);
        let pairs = in_parallel(&seeds(SEEDS), |&seed| {
            (snowball(seed, true, &k), snowball(seed, false, &k))
        });
        for (a, b) in pairs {
            let fell = a.took(FRONT, Side::Attacker).expect("Front fell");
            let retaken = a
                .taken
                .iter()
                .find(|(t, s, by)| *t > fell && *s == FRONT.0 && *by == Side::Defender)
                .map(|(t, ..)| *t);
            if retaken.is_some_and(|t| t < fell + establish) {
                early += 1;
            }
            // Retaken early, no wave comes out of Front until the attacker takes it again.
            let again = a
                .taken
                .iter()
                .filter(|(t, s, by)| {
                    retaken.is_some_and(|r| *t > r) && *s == FRONT.0 && *by == Side::Attacker
                })
                .map(|(t, ..)| *t)
                .next()
                .unwrap_or(u32::MAX);
            if !a.waves.iter().any(|w| from_front(w) && w.arrived < again) {
                blocked += 1;
            }
            // Without the retake, Front feeds the waves; the attack comes faster.
            assert!(b.forward_ticks > 0 && b.waves.iter().any(from_front));
            let last = |r: &Run| r.waves.last().map(|w| w.arrived);
            if last(&b) < last(&a) {
                slower += 1;
            }
        }
        assert!(
            early >= 16,
            "retaken before established in {early} of {SEEDS}"
        );
        assert!(
            blocked >= 16,
            "no wave out of Front after the retake in {blocked} of {SEEDS}"
        );
        assert!(
            slower >= 16,
            "the last wave came later after a retake in {slower} of {SEEDS}"
        );
    }
}
