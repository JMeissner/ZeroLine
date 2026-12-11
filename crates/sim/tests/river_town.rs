//! M3's done criterion, in code: squads of different movement classes path across River
//! town through its bridges and the ford, and reroute after a bridge is blown. Shipped
//! content (with harmless blasts) and map, small setups of one side, a fixed seed; only the
//! public API.

use sim::behavior::SquadStatus;
use sim::core::ids::DestructibleId;
use sim::core::math::{Vec2, vec2};
use sim::forces::{PerSide, Side, SquadOrder};
use sim::map::{GroundKind, Map};
use sim::output::SquadRecord;
use sim::setup::SquadGroup;
use sim::{Command, ContentDef, MapDef, MissionSetup, Order, Sim, View};

const SEED: u64 = 42;
/// On the main road, behind each side's lines (as in the debug setups).
const HOME: PerSide<Vec2> = PerSide {
    defender: Vec2 { x: 150.0, y: 201.0 },
    attacker: Vec2 { x: 600.0, y: 201.0 },
};
const TICKS_PER_SECOND: u32 = 20;

/// River town's sectors: the west bank the defender's, the east bank the attacker's.
fn territory() -> PerSide<Vec<String>> {
    let names = |list: &[&str]| list.iter().map(|s| (*s).to_owned()).collect();
    PerSide {
        defender: names(&[
            "West road",
            "North crossing",
            "Old town",
            "Church hill",
            "Mill quarter",
        ]),
        attacker: names(&["East fields", "East suburb", "South woods"]),
    }
}

/// The shipped content, with harmless demolitions: these scenarios are about movement
/// (rerouting, wading ashore), and a blast would kill the squads they watch. The blast
/// itself is tested in `river_battle.rs`.
fn content() -> ContentDef {
    let mut content = ContentDef {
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
    };
    content.combat.demolition.damage = 0.0;
    content.combat.demolition.suppression = 0.0;
    content
}

fn river_town() -> MapDef {
    serde_json::from_str(include_str!("../../../content/maps/river-town.json")).unwrap()
}

fn sim(groups: Vec<SquadGroup>) -> Sim {
    let setup = MissionSetup::assault(groups, HOME, territory());
    Sim::new(&content(), &river_town(), &setup, SEED).unwrap()
}

fn moving(unit: &str, at: Vec2, to: Vec2) -> SquadGroup {
    SquadGroup {
        unit: unit.into(),
        side: Side::Attacker,
        at,
        count: 1,
        order: SquadOrder::MoveTo { to },
    }
}

fn bridge(map: &Map, name: &str) -> DestructibleId {
    let i = map
        .destructibles()
        .iter()
        .position(|d| d.name == name)
        .unwrap();
    DestructibleId(u16::try_from(i).unwrap())
}

fn blow(target: DestructibleId) -> Command {
    Command::new(Order::DebugDemolish { target })
}

fn squads(sim: &Sim) -> Vec<SquadRecord> {
    sim.snapshot(View::All).squads().collect()
}

fn positions(sim: &Sim) -> Vec<Vec2> {
    sim.snapshot(View::All).agents().map(|a| a.pos).collect()
}

/// Steps until every squad has arrived or has no route (and nobody is in the water), or
/// `seconds` pass. Returns whether
/// every squad arrived. `each` sees the sim after every tick and returns the commands for
/// the next one.
fn run(sim: &mut Sim, seconds: u32, mut each: impl FnMut(&Sim) -> Vec<Command>) -> bool {
    let mut commands = Vec::new();
    for _ in 0..seconds * TICKS_PER_SECOND {
        let out = sim.step(&commands);
        // Nobody fights: only blasts, and the attackers taking the empty sectors they cross.
        assert!(
            out.events.iter().all(|e| matches!(
                e,
                sim::PresentationEvent::Demolished { .. }
                    | sim::PresentationEvent::Explosion { .. }
                    | sim::PresentationEvent::SectorTaken { .. }
            )),
            "{:?}",
            out.events
        );
        commands = each(sim);
        let statuses: Vec<SquadStatus> = squads(sim).iter().map(|s| s.status).collect();
        // A squad wading ashore shows no route for a moment; that's not the end.
        let settled = statuses
            .iter()
            .all(|s| matches!(s, SquadStatus::Arrived | SquadStatus::NoRoute));
        if settled && !kinds_under(sim).contains(&GroundKind::Water) {
            return statuses.iter().all(|s| *s == SquadStatus::Arrived);
        }
    }
    false
}

fn kinds_under(sim: &Sim) -> Vec<GroundKind> {
    positions(sim)
        .iter()
        .map(|&p| sim.map().ground_kind_at(p).unwrap())
        .collect()
}

fn on_bridge(sim: &Sim, id: DestructibleId) -> bool {
    let area = sim.map().destructible(id).area;
    positions(sim).iter().any(|&p| {
        let c = sim.map().cell_at(p).unwrap();
        (area.min.x..=area.max.x).contains(&c.x) && (area.min.y..=area.max.y).contains(&c.y)
    })
}

/// In the South woods, east of the ford, and the meadow west of it.
const SOUTH_WOODS: Vec2 = vec2(450.0, 342.0);
const MEADOW: Vec2 = vec2(350.0, 342.0);

#[test]
fn foot_takes_the_ford() {
    let mut sim = sim(vec![moving("rifle_squad", SOUTH_WOODS, MEADOW)]);
    let mut forded = vec![false; sim.agent_count()];
    let arrived = run(&mut sim, 150, |sim| {
        for (f, k) in forded.iter_mut().zip(kinds_under(sim)) {
            *f |= k == GroundKind::Ford;
        }
        Vec::new()
    });
    assert!(arrived, "{:?}", squads(&sim));
    let n = forded.iter().filter(|f| **f).count();
    assert!(n * 2 >= forded.len(), "only {n} agents crossed the ford");
}

#[test]
fn vehicles_take_a_bridge() {
    let mut sim = sim(vec![moving("apc", SOUTH_WOODS, MEADOW)]);
    let mill = bridge(sim.map(), "Mill bridge");
    let mut crossed = false;
    let arrived = run(&mut sim, 150, |sim| {
        assert!(!kinds_under(sim).contains(&GroundKind::Ford));
        crossed |= on_bridge(sim, mill);
        Vec::new()
    });
    assert!(arrived, "{:?}", squads(&sim));
    assert!(crossed, "the APC didn't cross Mill bridge");
}

#[test]
fn a_squad_reroutes_when_its_bridge_is_blown() {
    let mut sim = sim(vec![moving(
        "rifle_squad",
        vec2(470.0, 200.0),
        vec2(340.0, 200.0),
    )]);
    let town = bridge(sim.map(), "Town bridge");
    let others = [
        bridge(sim.map(), "North bridge"),
        bridge(sim.map(), "Mill bridge"),
    ];
    let mut used_other = false;
    let arrived = run(&mut sim, 400, |sim| {
        let t = sim.tick().0;
        if t > 10 * TICKS_PER_SECOND {
            assert!(!kinds_under(sim).contains(&GroundKind::Water), "tick {t}");
        }
        used_other |= others.iter().any(|&b| on_bridge(sim, b))
            || kinds_under(sim).contains(&GroundKind::Ford);
        if t == 100 {
            vec![blow(town)]
        } else {
            Vec::new()
        }
    });
    assert!(arrived, "{:?}", squads(&sim));
    assert!(used_other);
}

#[test]
fn a_squad_caught_on_a_blown_bridge_wades_ashore() {
    let mut sim = sim(vec![moving(
        "rifle_squad",
        vec2(440.0, 201.0),
        vec2(360.0, 201.0),
    )]);
    let town = bridge(sim.map(), "Town bridge");
    let mut blown_at = None;
    let mut wet_after_15_s = None;
    run(&mut sim, 120, |sim| {
        let t = sim.tick().0;
        if blown_at.is_none() && squads(sim)[0].centroid.x < 412.0 {
            blown_at = Some(t);
            return vec![blow(town)];
        }
        if blown_at.is_some_and(|b| t == b + 15 * TICKS_PER_SECOND) {
            let wet = kinds_under(sim)
                .iter()
                .filter(|k| **k == GroundKind::Water)
                .count();
            wet_after_15_s = Some(wet);
        }
        Vec::new()
    });
    assert!(blown_at.is_some(), "the squad never reached the bridge");
    // If the squad arrived before the 15 s were up, it's on land now.
    let wet = wet_after_15_s.unwrap_or_else(|| {
        kinds_under(&sim)
            .iter()
            .filter(|k| **k == GroundKind::Water)
            .count()
    });
    assert_eq!(wet, 0, "still in the water 15 s after the blast");
}

#[test]
fn with_every_bridge_blown_vehicles_have_no_route_and_foot_fords() {
    let start = vec2(470.0, 200.0);
    let to = vec2(340.0, 200.0);
    let mut sim = sim(vec![
        moving("apc", start, to),
        moving("rifle_squad", vec2(480.0, 230.0), to),
    ]);
    let all: Vec<Command> = ["North bridge", "Town bridge", "Mill bridge"]
        .iter()
        .map(|n| blow(bridge(sim.map(), n)))
        .collect();
    sim.step(&all);
    // The fields are rebuilt within a second (a tick's work at a time); from then on the APC
    // knows it has no route and stands.
    let mut knows: Option<(u32, Vec2)> = None;
    let mut forded = false;
    run(&mut sim, 400, |sim| {
        forded |= kinds_under(sim).contains(&GroundKind::Ford);
        let armor = squads(sim)[0];
        let tick = sim.tick().0;
        match knows {
            None if armor.status == SquadStatus::NoRoute => knows = Some((tick, armor.centroid)),
            None => assert!(
                tick <= TICKS_PER_SECOND + 1,
                "still no NoRoute at tick {tick}"
            ),
            Some((_, at)) => {
                assert_eq!(armor.status, SquadStatus::NoRoute, "tick {tick}");
                assert!((armor.centroid - at).length() < 0.5, "tick {tick}");
            }
        }
        Vec::new()
    });
    assert!(knows.is_some());
    let rifles = squads(&sim)[1];
    assert_eq!(rifles.status, SquadStatus::Arrived, "{rifles:?}");
    assert!(forded);
}
