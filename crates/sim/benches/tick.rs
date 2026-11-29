//! Tick time with the wander setup (architecture §7: native ≤ 5 ms at 3,000 agents).
//! Run with `cargo bench -p sim`.

use std::hint::black_box;

use criterion::{BenchmarkId, Criterion, criterion_group, criterion_main};
use sim::{Setup, Sim};

/// Ticks run before measuring, so agents have spread out from their spawn positions.
const WARMUP_TICKS: u32 = 100;

fn setup(count: u32) -> Setup {
    let mut setup: Setup = serde_json::from_str(include_str!("../../../content/debug/wander.json"))
        .expect("wander.json parses");
    setup.population.count = count;
    setup
}

fn tick(c: &mut Criterion) {
    let mut group = c.benchmark_group("tick");
    for count in [3_000, 10_000] {
        let mut sim = Sim::new(&setup(count), 42).expect("valid setup");
        for _ in 0..WARMUP_TICKS {
            sim.step();
        }
        group.bench_with_input(BenchmarkId::new("wander", count), &count, |b, _| {
            b.iter(|| {
                sim.step();
                black_box(&sim);
            });
        });
        group.bench_with_input(BenchmarkId::new("snapshot", count), &count, |b, _| {
            b.iter(|| black_box(sim.snapshot()));
        });
    }
    group.finish();
}

criterion_group!(benches, tick);
criterion_main!(benches);
