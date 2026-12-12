//! Performance of the River town demo (architecture §7: a tick ≤ 5 ms native at 3,000
//! agents). Run with `cargo bench -p sim`.
//!
//! - `tick/river-crossing/3000`: a normal tick after 600 ticks of the demo scenario and its
//!   command log, when the columns are at the crossings and dense.
//! - `tick/contact/<agents>`: a tick at the moment of the most shots in the first 2,000.
//! - `tick/snapshot/<agents>`, `tick/snapshot-fogged/<agents>`: packing the snapshot, for
//!   everyone and for the defender (fog-filtered).
//! - `tick/prep/<agents>`: a prep tick of the River town mission with its shipped defense
//!   standing (budget: ≤ 0.5 ms native).
//! - `combat/mines/<agents>`: one tick of the mines with a column of 200 attackers on the
//!   ford's minefield.
//! - `vision/refresh/<squads>`: casting every squad's eye once (a full refresh; a normal
//!   tick casts a quarter), at the contact tick.
//! - `combat/fire/<agents>`: one tick of aiming and firing at the contact tick.
//! - `behavior/update_squads/<squads>`, `behavior/update_agents/<agents>`,
//!   `morale/update/<squads>`, `territory/update/<agents>`: one tick of each at the contact
//!   tick (territory's budget: ≤ 0.05 ms native). `update_agents` starts
//!   from no stances, so every soldier of every stopped squad searches for cover at once
//!   (the cover search's worst case).
//! - `flow_field/build/<class>`: one field across River town; `flow_field/escape/<class>`
//!   the class's escape field.
//! - `demolish/rebuild`: the tick that blows Town bridge, with every scenario field live.
//! - `ai/explain/<agents>`: the enemy commander weighing River town's targets 150 s into the
//!   assault (its first push going in): the view, the picture's update and the scores, the
//!   bulk of one decision (budget: ≤ 0.2 ms native; it runs once a second). And
//!   `ai/step/<agents>`, the tick of that decision.
//! - `demolition/wiring/<agents>`: a tick of *Delay/demolish* 20 s into the assault, with
//!   engineers working on all three bridges (the wiring and the record on top of a normal
//!   tick).
//! - `abilities/run`: one tick of the runner with a barrage, an air strike and a drone in
//!   flight, a shell and a bomb due and a reveal up; `tick/barrage/<agents>`:
//!   the demo's contact tick with the defender's barrage landing on the attacker's columns.

use std::hint::black_box;

use criterion::{BatchSize, BenchmarkId, Criterion, criterion_group, criterion_main};
use sim::behavior::{Reads, Stances};
use sim::combat::Combat;
use sim::content::Content;
use sim::core::clock::Tick;
use sim::core::events::EventQueue;
use sim::core::grid::Cell;
use sim::core::rng::Rng;
use sim::core::spatial::SpatialHash;
use sim::forces::{Rosters, Side};
use sim::map::Map;
use sim::movement::costs::StepCosts;
use sim::movement::escape::Escape;
use sim::movement::flow_field::FlowField;
use sim::orders::due;
use sim::vision::Vision;
use sim::{ContentDef, MapDef, MissionSetup, PresentationEvent, ScheduledCommand, Sim, View};

const WARMUP_TICKS: u32 = 600;
/// The demo log blows Town bridge in the step that starts at this tick.
const TOWN_BRIDGE_TICK: u32 = 400;

fn content() -> ContentDef {
    ContentDef {
        units: serde_json::from_str(include_str!("../../../content/units.json")).unwrap(),
        weapons: serde_json::from_str(include_str!("../../../content/weapons.json")).unwrap(),
        movement: serde_json::from_str(include_str!("../../../content/movement.json")).unwrap(),
        combat: serde_json::from_str(include_str!("../../../content/combat.json")).unwrap(),
        behavior: serde_json::from_str(include_str!("../../../content/behavior.json")).unwrap(),
        structures: serde_json::from_str(include_str!("../../../content/structures.json")).unwrap(),
        orders: serde_json::from_str(include_str!("../../../content/orders.json")).unwrap(),
        territory: serde_json::from_str(include_str!("../../../content/territory.json")).unwrap(),
        doctrines: serde_json::from_str(include_str!("../../../content/doctrines.json")).unwrap(),
        abilities: serde_json::from_str(include_str!("../../../content/abilities.json")).unwrap(),
        air: serde_json::from_str(include_str!("../../../content/air.json")).unwrap(),
    }
}

fn river_town() -> MapDef {
    serde_json::from_str(include_str!("../../../content/maps/river-town.json")).unwrap()
}

fn setup() -> MissionSetup {
    serde_json::from_str(include_str!("../../../content/debug/river-crossing.json")).unwrap()
}

fn mission() -> MissionSetup {
    serde_json::from_str(include_str!("../../../content/missions/river-town.json")).unwrap()
}

fn defense() -> Vec<ScheduledCommand> {
    serde_json::from_str(include_str!(
        "../../../content/missions/river-town.defense.json"
    ))
    .unwrap()
}

/// The River town mission with `setup`, its defense played until the step that starts at
/// `until`.
fn defended(setup: &MissionSetup, until: u32) -> Sim {
    let log = defense();
    let mut sim = Sim::new(&content(), &river_town(), setup, 42).expect("valid mission");
    while sim.tick().0 < until {
        let commands = due(&log, sim.tick().0);
        sim.step(&commands);
    }
    sim
}

fn log() -> Vec<ScheduledCommand> {
    serde_json::from_str(include_str!(
        "../../../content/debug/river-crossing.commands.json"
    ))
    .unwrap()
}

/// The tick of the first 2,000 whose step fires the most shots.
fn contact_tick() -> u32 {
    let log = log();
    let mut sim = Sim::new(&content(), &river_town(), &setup(), 42).expect("valid setup");
    let mut best = (0, 0);
    while sim.tick().0 < 2_000 {
        let tick = sim.tick().0;
        let out = sim.step(&due(&log, tick));
        let shots = out
            .events
            .iter()
            .filter(|e| matches!(e, PresentationEvent::Shot { .. }))
            .count();
        if shots > best.1 {
            best = (tick, shots);
        }
    }
    eprintln!("contact: tick {} with {} shots", best.0, best.1);
    best.0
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

#[allow(clippy::too_many_lines)] // one bench per system of the tick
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
    group.finish();

    let contact = demo(contact_tick());
    let agents = contact.agent_count();
    let mut group = c.benchmark_group("tick");
    group.bench_function(BenchmarkId::new("contact", agents), |b| {
        b.iter_batched_ref(
            || contact.clone(),
            |sim| black_box(sim.step(&[])),
            BatchSize::LargeInput,
        );
    });
    group.bench_with_input(BenchmarkId::new("snapshot", agents), &agents, |b, _| {
        b.iter(|| black_box(contact.snapshot(View::All)));
    });
    group.bench_with_input(
        BenchmarkId::new("snapshot-fogged", agents),
        &agents,
        |b, _| {
            b.iter(|| black_box(contact.snapshot(View::of(Side::Defender))));
        },
    );
    // Prep, the defense standing (the log starts the assault at tick 600).
    let mut prep = defended(&mission(), 590);
    group.bench_function(BenchmarkId::new("prep", prep.agent_count()), |b| {
        b.iter(|| black_box(prep.step(&[])));
    });
    group.finish();

    let content = Content::load(&content()).unwrap();
    let map = contact.map();
    let forces = contact.forces();
    let mut rosters = Rosters::default();
    rosters.rebuild(&forces.agents);
    let mut vision = Vision::new(map, &content);
    let stances = contact.stances();
    sim::vision::init(
        &mut vision,
        map,
        &forces.squads,
        &forces.agents,
        &rosters,
        stances,
        &content,
    );
    let mut group = c.benchmark_group("vision");
    group.bench_function(BenchmarkId::new("refresh", forces.squads.len()), |b| {
        b.iter(|| {
            sim::vision::init(
                &mut vision,
                map,
                &forces.squads,
                &forces.agents,
                &rosters,
                stances,
                &content,
            );
        });
    });
    group.finish();

    behavior(c, &contact, &content, &rosters);

    let mut group = c.benchmark_group("combat");
    group.bench_function(BenchmarkId::new("fire", agents), |b| {
        let mut combat = Combat::default();
        let mut rng = Rng::new(1, 1);
        let mut tick = 0;
        let (mut hits, mut explosions) = (EventQueue::default(), EventQueue::default());
        let mut fired = EventQueue::default();
        let mut out = EventQueue::default();
        let (air, mut air_hits) = (sim::air::Air::default(), EventQueue::default());
        b.iter(|| {
            sim::combat::fire(
                &mut combat,
                forces,
                &rosters,
                map,
                &vision,
                &air,
                &content,
                Tick(tick),
                &mut rng,
                &mut hits,
                &mut air_hits,
                &mut fired,
                &mut explosions,
                &mut out,
            );
            tick += 1;
            hits.clear();
            explosions.clear();
            fired.clear();
            out.clear();
        });
    });
    mines(&mut group);
    group.finish();
}

/// One tick of the mines: the River town mission's map once its defense stands (the
/// minefield before the ford), with a column of attackers from a battle placed on it.
fn mines(group: &mut criterion::BenchmarkGroup<'_, criterion::measurement::WallTime>) {
    let sim = defended(&mission(), 600);
    let column: MissionSetup = serde_json::from_value(serde_json::json!({
        "player": "defender",
        "home": { "defender": { "x": 150, "y": 201 }, "attacker": { "x": 600, "y": 201 } },
        "territory": {
            "defender": ["West road", "North crossing", "Old town", "Church hill", "Mill quarter"],
            "attacker": ["East fields", "East suburb", "South woods"]
        },
        "start": { "kind": "assault", "squads": [
            { "unit": "rifle_squad", "side": "attacker", "at": { "x": 374, "y": 340 },
              "count": 20, "order": { "kind": "hold" } }
        ] }
    }))
    .unwrap();
    let column = Sim::new(&content(), &river_town(), &column, 42).expect("valid setup");
    let content = Content::load(&content()).unwrap();
    let mut spatial = SpatialHash::new(sim.map().bounds(), 4.0);
    spatial.rebuild(column.forces().bodies(&content));
    let mut rng = Rng::new(1, 1);
    let (mut explosions, mut spent) = (EventQueue::default(), EventQueue::default());
    group.bench_function(BenchmarkId::new("mines", column.agent_count()), |b| {
        b.iter(|| {
            sim::combat::mines(
                sim.map(),
                column.forces(),
                &spatial,
                &content,
                &mut rng,
                &mut explosions,
                &mut spent,
            );
            explosions.clear();
            spent.clear();
        });
    });
}

/// The behavior and morale systems, one tick each, at the contact tick.
#[allow(clippy::too_many_lines)] // one bench per system, with what each reads
fn behavior(c: &mut Criterion, contact: &Sim, content: &Content, rosters: &Rosters) {
    let forces = contact.forces();
    let map = contact.map();
    let arrivals = sim::behavior::Arrivals::new(
        &forces.squads,
        &sim::behavior::Bearings {
            home: contact.home(),
            zones: contact.zones(),
            rosters,
            content,
            map,
        },
    );
    let before = sim::behavior::Intents::of(&forces.squads);
    let cadence =
        sim::behavior::Cadence::new(&forces.squads, &before, rosters, content, contact.tick());
    let reads = Reads {
        arrivals: &arrivals,
        rosters,
        combat: contact.combat(),
        stances: contact.stances(),
        map,
        content,
        home: contact.home(),
        zones: contact.zones(),
        territory: contact.territory(),
        clock: contact.tick(),
    };
    let mut group = c.benchmark_group("behavior");
    group.bench_function(
        BenchmarkId::new("update_squads", forces.squads.len()),
        |b| {
            b.iter_batched_ref(
                || forces.squads.clone(),
                |squads| {
                    let mut broke = EventQueue::default();
                    let mut out = EventQueue::default();
                    sim::behavior::update_squads(squads, &reads, &mut broke, &mut out);
                    black_box(out.len())
                },
                BatchSize::SmallInput,
            );
        },
    );
    group.bench_function(
        BenchmarkId::new("update_agents", forces.agents.len()),
        |b| {
            b.iter_batched_ref(
                Stances::default,
                |stances| {
                    sim::behavior::update_agents(
                        stances,
                        forces,
                        rosters,
                        contact.combat(),
                        map,
                        content,
                        contact.zones(),
                        &arrivals,
                        &cadence,
                        contact.home(),
                    );
                },
                BatchSize::SmallInput,
            );
        },
    );
    group.finish();

    let mut group = c.benchmark_group("morale");
    group.bench_function(BenchmarkId::new("update", forces.squads.len()), |b| {
        b.iter_batched_ref(
            || forces.squads.clone(),
            |squads| {
                sim::morale::update(
                    squads,
                    rosters,
                    contact.stances(),
                    contact.combat(),
                    contact.territory(),
                    map,
                    content,
                    &EventQueue::default(),
                    &EventQueue::default(),
                );
            },
            BatchSize::SmallInput,
        );
    });
    group.finish();

    let mut group = c.benchmark_group("territory");
    group.bench_function(BenchmarkId::new("update", forces.agents.len()), |b| {
        b.iter_batched_ref(
            || contact.territory().clone(),
            |territory| {
                let mut out = EventQueue::default();
                sim::territory::update(
                    territory,
                    forces,
                    map,
                    content,
                    contact.tick(),
                    &EventQueue::default(),
                    &mut out,
                );
                black_box(out.len())
            },
            BatchSize::SmallInput,
        );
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
            b.iter(|| black_box(FlowField::build(&[goal], map.ground(), &costs)));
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

fn wiring(c: &mut Criterion) {
    let setup: MissionSetup = serde_json::from_str(include_str!(
        "../../../content/missions/river-town-bridges.json"
    ))
    .unwrap();
    let log: Vec<ScheduledCommand> = serde_json::from_str(include_str!(
        "../../../content/missions/river-town-bridges.defense.json"
    ))
    .unwrap();
    let mut sim = Sim::new(&content(), &river_town(), &setup, 42).expect("valid mission");
    while sim.tick().0 < 600 + 20 * 20 {
        let commands = due(&log, sim.tick().0);
        sim.step(&commands);
    }
    let mut group = c.benchmark_group("demolition");
    group.bench_function(BenchmarkId::new("wiring", sim.agent_count()), |b| {
        b.iter_batched_ref(
            || sim.clone(),
            |sim| black_box(sim.step(&[])),
            BatchSize::LargeInput,
        );
    });
    group.finish();
}

fn ai(c: &mut Criterion) {
    // 600 ticks of prep, then 150 s of the assault: on a decision tick.
    let sim = defended(&mission(), 600 + 150 * 20);
    let agents = sim.agent_count();
    let mut group = c.benchmark_group("ai");
    group.bench_function(BenchmarkId::new("explain", agents), |b| {
        b.iter(|| black_box(sim.explain()));
    });
    group.bench_function(BenchmarkId::new("step", agents), |b| {
        b.iter_batched_ref(
            || sim.clone(),
            |sim| black_box(sim.step(&[])),
            BatchSize::LargeInput,
        );
    });
    group.finish();
}

/// The abilities in flight, and the contact tick under a barrage.
fn abilities(c: &mut Criterion) {
    use sim::abilities::{Abilities, Aimed, Effects, RunOut};
    use sim::core::events::Cast;
    use sim::core::math::vec2;
    let def = content();
    let content = Content::load(&def).unwrap();
    let id = |s: &str| content.ability_id(s).unwrap();
    let cast = |ability: &str, target: Aimed| {
        let mut casts = EventQueue::default();
        casts.push(Cast {
            side: Side::Defender,
            ability: id(ability),
            target,
            reload: sim::abilities::Reload::Side,
            origin: sim::abilities::Origin::Overhead,
        });
        casts
    };
    let barrage = cast(
        "artillery_barrage",
        Aimed::Point {
            at: vec2(300.0, 200.0),
        },
    );
    let drone = cast(
        "recon_drone",
        Aimed::Point {
            at: vec2(470.0, 300.0),
        },
    );
    let air = cast(
        "air_strike",
        Aimed::Line {
            from: vec2(560.0, 200.0),
            toward: vec2(450.0, 200.0),
        },
    );
    let (mut abilities, mut effects) = (Abilities::new(&content), Effects::default());
    let mut rng = Rng::new(42, 1);
    // Nothing on the ground: none of these strikes aims at what it sees.
    let forces = sim::forces::Forces::default();
    let vision = Vision::new(&Map::load(&river_town()).unwrap(), &content);
    let seen = sim::abilities::Sighting {
        forces: &forces,
        vision: &vision,
        content: &content,
    };
    let run = |abilities: &mut Abilities,
               effects: &mut Effects,
               rng: &mut Rng,
               t,
               casts: &EventQueue<Cast>| {
        let mut explosions = EventQueue::default();
        sim::abilities::run(
            abilities,
            effects,
            &content,
            &sim::map::Structures::default(),
            &sim::air::Air::default(),
            &seen,
            0.0,
            Tick(t),
            casts,
            rng,
            &mut RunOut {
                launches: &mut EventQueue::default(),
                handling: &mut EventQueue::default(),
                explosions: &mut explosions,
                embarks: &mut EventQueue::default(),
                landings: &mut EventQueue::default(),
                out: &mut EventQueue::default(),
            },
        );
        explosions.len()
    };
    // The barrage and the drone at tick 40, the air strike at 80: at tick 200 the barrage's
    // first shell and a bomb are due, and the drone's reveal is up.
    let none = EventQueue::default();
    for t in 40..200 {
        let casts = match t {
            40 => &barrage,
            41 => &drone,
            80 => &air,
            _ => &none,
        };
        run(&mut abilities, &mut effects, &mut rng, t, casts);
    }
    let mut group = c.benchmark_group("abilities");
    group.bench_function("run", |b| {
        b.iter_batched_ref(
            || (abilities.clone(), effects.clone(), rng.clone()),
            |(a, e, r)| black_box(run(a, e, r, 200, &none)),
            BatchSize::SmallInput,
        );
    });
    group.finish();
}

/// The demo's contact tick with the defender's barrage landing on the attacker's columns.
fn barrage(c: &mut Criterion) {
    use sim::core::math::vec2;
    use sim::orders::Target;
    let def = content();
    let content = Content::load(&def).unwrap();
    let id = |s: &str| content.ability_id(s).unwrap();
    let contact = contact_tick();
    let mut setup = setup();
    setup.abilities = serde_json::from_str(
        r#"{ "defender": { "use": ["artillery_barrage"], "commandPoints": { "start": 3, "every": 15, "max": 10 } } }"#,
    )
    .unwrap();
    let log = log();
    let mut sim = Sim::new(&def, &river_town(), &setup, 42).expect("valid setup");
    let cast_at = contact.saturating_sub(170);
    while sim.tick().0 < contact {
        let mut commands = due(&log, sim.tick().0);
        if sim.tick().0 == cast_at {
            let attackers: Vec<_> = sim
                .snapshot(View::All)
                .agents()
                .filter(|a| a.side == Side::Attacker as u8)
                .map(|a| a.pos)
                .collect();
            #[allow(clippy::cast_precision_loss)]
            let at = attackers.iter().fold(vec2(0.0, 0.0), |s, p| s + *p) / attackers.len() as f32;
            commands.push(sim::Command::new(sim::Order::UseAbility {
                ability: id("artillery_barrage"),
                target: Target::Point { at },
            }));
        }
        sim.step(&commands);
    }
    let agents = sim.agent_count();
    let mut group = c.benchmark_group("tick");
    group.bench_function(BenchmarkId::new("barrage", agents), |b| {
        b.iter_batched_ref(
            || sim.clone(),
            |sim| black_box(sim.step(&[])),
            BatchSize::LargeInput,
        );
    });
    group.finish();
}

criterion_group!(
    benches, tick, flow_field, demolish, wiring, ai, abilities, barrage
);
criterion_main!(benches);
