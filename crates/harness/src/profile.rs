//! `harness profile`: one seed of a mission, timed system by system (`sim::profile`).
//! Built only with `--features profile`; the numbers are native, so a tick in WASM costs
//! about twice as much (docs/performance).

use std::error::Error;
use std::time::{Duration, Instant};

use sim::Sim;
use sim::core::clock::TICKS_PER_SECOND;
use sim::orders::due;
use sim::profile::{Timing, take};

use crate::battle::BattleArgs;
use crate::battle::args::START_TICK;

struct Total {
    system: &'static str,
    time: Duration,
    worst: Duration,
}

/// One of the worst ticks.
struct Slow {
    at: u32,
    agents: usize,
    time: Duration,
    systems: Vec<Timing>,
}

fn ms(d: Duration) -> f64 {
    d.as_secs_f64() * 1000.0
}

/// The run: setup, a line per `window` s (agents, the tick's mean and worst), the systems by
/// total time, and the `top` worst ticks with their three most expensive systems.
#[allow(clippy::disallowed_methods)] // wall-clock time is what's measured
pub fn run(args: &BattleArgs, window: u32, top: usize) -> Result<(), Box<dyn Error>> {
    let battle = args.battle(&args.files()?, &[])?;
    let seed = *args.seeds.start();
    let started = Instant::now();
    let mut sim = Sim::new(&battle.content, &battle.map, &battle.setup, seed)?;
    let setup = started.elapsed();
    take();
    println!(
        "setup {:.0} ms (Sim::new: map, fields, content, mission)",
        ms(setup)
    );
    let end = START_TICK + battle.seconds * TICKS_PER_SECOND;
    let mut totals: Vec<Total> = Vec::new();
    let mut worst: Vec<Slow> = Vec::new();
    let mut window_times: Vec<Duration> = Vec::new();
    let mut all = Duration::ZERO;
    let mut peak = 0;
    println!("  time   agents   tick mean   worst (ms)");
    while sim.tick().0 < end && !sim.phase().resolved() {
        let tick = sim.tick().0;
        let commands = due(&battle.commands, tick);
        let started = Instant::now();
        sim.step(&commands);
        let time = started.elapsed();
        let systems = take();
        all += time;
        window_times.push(time);
        let agents = sim.agent_count();
        peak = peak.max(agents);
        for t in &systems {
            match totals.iter_mut().find(|x| x.system == t.system) {
                Some(x) => {
                    x.time += t.time;
                    x.worst = x.worst.max(t.time);
                }
                None => totals.push(Total {
                    system: t.system,
                    time: t.time,
                    worst: t.time,
                }),
            }
        }
        if worst.len() < top || worst.last().is_some_and(|w| w.time < time) {
            worst.push(Slow {
                at: tick,
                agents,
                time,
                systems,
            });
            worst.sort_by_key(|w| std::cmp::Reverse(w.time));
            worst.truncate(top);
        }
        if (tick + 1) % (window * TICKS_PER_SECOND) == 0 {
            let n = u32::try_from(window_times.len()).unwrap_or(1).max(1);
            let mean = window_times.iter().sum::<Duration>() / n;
            let most = window_times.iter().max().copied().unwrap_or_default();
            let secs = (tick + 1) / TICKS_PER_SECOND;
            println!(
                "  {:>2}:{:02}  {agents:>6}   {:>8.2}   {:>8.2}",
                secs / 60,
                secs % 60,
                ms(mean),
                ms(most)
            );
            window_times.clear();
        }
    }
    report(sim.tick().0.max(1), peak, all, &mut totals, &worst);
    Ok(())
}

/// The summary, the systems by total time and the worst ticks.
fn report(ticks: u32, peak: usize, all: Duration, totals: &mut [Total], worst: &[Slow]) {
    println!();
    println!(
        "{ticks} ticks, peak {peak} agents, mean {:.2} ms per tick",
        ms(all) / f64::from(ticks)
    );
    println!();
    println!("by system (total, share, mean per tick, worst tick):");
    totals.sort_by_key(|t| std::cmp::Reverse(t.time));
    for t in totals.iter() {
        println!(
            "  {:<26} {:>9.0} ms {:>5.1}% {:>8.3} ms {:>9.2} ms",
            t.system,
            ms(t.time),
            100.0 * ms(t.time) / ms(all).max(1e-9),
            ms(t.time) / f64::from(ticks),
            ms(t.worst)
        );
    }
    println!();
    println!("worst ticks:");
    for w in worst {
        let mut systems = w.systems.clone();
        systems.sort_by_key(|t| std::cmp::Reverse(t.time));
        let parts: Vec<String> = systems
            .iter()
            .take(3)
            .map(|t| format!("{} {:.1}", t.system, ms(t.time)))
            .collect();
        println!(
            "  tick {:>6} ({:>5.0} s, {:>5} agents): {:>7.2} ms · {}",
            w.at,
            f64::from(w.at) / f64::from(TICKS_PER_SECOND),
            w.agents,
            ms(w.time),
            parts.join(" · ")
        );
    }
}
