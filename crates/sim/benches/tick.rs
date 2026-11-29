//! Performance of the River town demo (architecture §7: a tick ≤ 5 ms native at 3,000
//! agents). Run with `cargo bench -p sim`.
//!
//! - `tick/river-crossing/3000`: a normal tick after 600 ticks of the demo scenario and its
//!   command log, when the columns are at the crossings and dense.
//! - `tick/snapshot/3000`: packing the snapshot (squad statuses included).
//! - `flow_field/build/<class>`: one field across River town; `flow_field/escape/<class>`
//!   the class's escape field.
//! - `demolish/rebuild`: the tick that blows Town bridge, with every scenario field live.

use std::hint::black_box;

use criterion::{BatchSize, BenchmarkId, Criterion, criterion_group, criterion_main};
use sim::content::Content;
use sim::core::grid::Cell;
use sim::map::Map;
use sim::movement::costs::StepCosts;
use sim::movement::escape::Escape;
use sim::movement::flow_field::FlowField;
use sim::orders::due;
use sim::{ContentDef, MapDef, ScheduledCommand, Setup, Sim};

const WARMUP_TICKS: u32 = 600;
/// The demo log blows Town bridge in the step that starts at this tick.
const TOWN_BRIDGE_TICK: u32 = 400;

fn content() -> ContentDef {
    ContentDef {
        units: serde_json::from_str(include_str!("../../../content/units.json")).unwrap(),
        movement: serde_json::from_str(include_str!("../../../content/movement.json")).unwrap(),
    }
}

fn river_town() -> MapDef {
    serde_json::from_str(include_str!("../../../content/maps/river-town.json")).unwrap()
}

fn setup() -> Setup {
    serde_json::from_str(include_str!("../../../content/debug/river-crossing.json")).unwrap()
}

fn log() -> Vec<ScheduledCommand> {
    serde_json::from_str(include_str!(
        "../../../content/debug/river-crossing.commands.json"
    ))
    .unwrap()
}

/// The demo, run (with its command log) until the step that starts at `until`.
fn demo(until: u32) -> Sim {
    let log = log();
    let mut sim = Sim::new(&content(), &river_town(), &setup(), 42).expect("valid setup");
    while sim.tick().0 < until {
        let commands = due(&log, sim.tick().0);
        sim.step(&commands);
    }
    sim
}

fn tick(c: &mut Criterion) {
    let mut sim = demo(WARMUP_TICKS);
    let agents = sim.agent_count();
    let mut group = c.benchmark_group("tick");
    group.bench_with_input(
        BenchmarkId::new("river-crossing", agents),
        &agents,
        |b, _| {
            b.iter(|| black_box(sim.step(&[])));
        },
    );
    group.bench_with_input(BenchmarkId::new("snapshot", agents), &agents, |b, _| {
        b.iter(|| black_box(sim.snapshot()));
    });
    group.finish();
}

fn flow_field(c: &mut Criterion) {
    let content = Content::load(&content()).unwrap();
    let map = Map::load(&river_town()).unwrap();
    // Old town, west of the river: every field crosses it.
    let goal = map
        .cell_at(sim::core::math::vec2(330.0, 200.0))
        .unwrap_or(Cell { x: 0, y: 0 });
    let mut group = c.benchmark_group("flow_field");
    for (_, class) in content.classes() {
        let costs = StepCosts::new(class, map.cell_size());
        group.bench_function(BenchmarkId::new("build", &class.id), |b| {
            b.iter(|| black_box(FlowField::build(goal, map.ground(), &costs)));
        });
        group.bench_function(BenchmarkId::new("escape", &class.id), |b| {
            b.iter(|| black_box(Escape::build(map.ground(), class)));
        });
    }
    group.finish();
}

fn demolish(c: &mut Criterion) {
    let before = demo(TOWN_BRIDGE_TICK);
    let commands = due(&log(), TOWN_BRIDGE_TICK);
    let mut group = c.benchmark_group("demolish");
    group.bench_function(
        BenchmarkId::new("rebuild", before.flow_field_count()),
        |b| {
            b.iter_batched_ref(
                || before.clone(),
                |sim| black_box(sim.step(&commands)),
                BatchSize::LargeInput,
            );
        },
    );
    group.finish();
}

criterion_group!(benches, tick, flow_field, demolish);
criterion_main!(benches);
