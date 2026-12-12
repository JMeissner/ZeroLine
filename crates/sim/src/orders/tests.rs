use super::*;
use crate::core::grid::Cell;
use crate::core::ids::{StructureDefId, UnitDefId};
use crate::forces::{Side, SquadRef};
use crate::map::{CellArea, StructureRef};
use crate::testing::{TestMap, TestWorld, at, rect, step};
use crate::world::World;
use crate::zones::{Zone, ZoneRef};

mod abilities;
mod advance;
mod budget;
mod debug;
mod demolition;
mod emplaced;
mod limits;
mod lines;
mod recruit;
mod relocate;

/// 80 × 20 cells of 2 m: a pond at cells 30–32 × 10–12, the river at columns 65–66; a shed
/// at (5, 3) and a barn across the river at (70, 3). The defender deploys west of the river
/// (columns 0–64) with a budget of 300.
fn prep_world() -> World {
    let rows: Vec<String> = (0..20)
        .map(|y| {
            (0..80)
                .map(|x| {
                    let pond = (30..33).contains(&x) && (10..13).contains(&y);
                    if pond || x == 65 || x == 66 { '~' } else { '.' }
                })
                .collect()
        })
        .collect();
    let rows: Vec<&str> = rows.iter().map(String::as_str).collect();
    let map = TestMap::rows(&rows)
        .building("Shed", rect(5, 3, 2, 2), 4)
        .building("Barn", rect(70, 3, 2, 2), 4);
    TestWorld::shipped()
        .map(map)
        .prep(300, rect(0, 0, 65, 20))
        .squad(
            "rifle_squad",
            Side::Attacker,
            SquadOrder::Hold,
            &[at(150.0, 20.0)],
        )
        .squad(
            "rifle_squad",
            Side::Defender,
            SquadOrder::Hold,
            &[at(20.0, 30.0)],
        )
        .build()
}

fn refs(w: &World) -> Vec<SquadRef> {
    w.forces
        .squads
        .iter()
        .map(|(id, _)| SquadRef::of(id))
        .collect()
}

fn rejections(w: &mut World, commands: &[Command]) -> Vec<String> {
    let player = w.mission.player;
    rejections_as(w, player, commands)
}

/// The reasons `commands` applied as `side`'s are rejected for (`CommandRejected` for the
/// player's side, `CommanderRejected` for the other).
fn rejections_as(w: &mut World, side: Side, commands: &[Command]) -> Vec<String> {
    apply(
        commands,
        side,
        &Reads {
            content: &w.content,
            map: &w.map,
            mission: &w.mission,
            phase: w.phase,
            abilities: &w.abilities,
            momentum: w.territory.momentum(),
            charges: &w.charges,
            clock: w.clock,
            rosters: &w.rosters,
            territory: &w.territory,
        },
        &mut Writes {
            squads: &mut w.forces.squads,
            zones: &mut w.zones,
            supplies: &mut w.supplies,
            events: &mut w.events,
        },
    );
    w.events
        .out
        .drain()
        .map(|e| match e {
            PresentationEvent::CommandRejected { reason, .. } if side == w.mission.player => reason,
            PresentationEvent::CommanderRejected { reason, .. } if side != w.mission.player => {
                reason
            }
            other => panic!("unexpected {other:?}"),
        })
        .collect()
}

/// The one reason `command` is rejected for, checking it changed and spent nothing.
fn reason(w: &mut World, command: Order) -> String {
    let (budget, zones, deploys, builds) = (
        w.supplies.stock(Side::Defender),
        w.zones.len(),
        w.events.deploy.len(),
        w.events.build.len(),
    );
    let orders: Vec<SquadOrder> = w.forces.squads.iter().map(|(_, s)| s.order).collect();
    let mut r = rejections(w, &[Command::new(command)]);
    assert_eq!(r.len(), 1, "{r:?}");
    assert_eq!(
        w.supplies.stock(Side::Defender),
        budget,
        "spent on a rejected command"
    );
    assert_eq!(w.zones.len(), zones);
    assert_eq!(w.events.deploy.len(), deploys);
    assert_eq!(w.events.build.len(), builds);
    let after: Vec<SquadOrder> = w.forces.squads.iter().map(|(_, s)| s.order).collect();
    assert_eq!(after, orders);
    r.remove(0)
}

fn unit(w: &World, id: &str) -> UnitDefId {
    w.content.unit_id(id).unwrap()
}

fn structure(w: &World, id: &str) -> StructureDefId {
    w.content.structure_id(id).unwrap()
}

fn new_zone(area: CellArea) -> Place {
    Place::NewZone { area }
}

fn deploy(w: &World, id: &str, to: Place) -> Order {
    Order::Deploy {
        unit: unit(w, id),
        to,
    }
}

/// `id` at its default size with its top-left cell at `(x, y)`: a line along x.
fn build(w: &World, id: &str, x: u32, y: u32) -> Order {
    let structure = structure(w, id);
    let at = Cell { x, y };
    let layout = match w.content.structure(structure).shape {
        crate::content::StructureShape::Fixed { .. } => {
            crate::orders::Layout::Piece { at, turned: false }
        }
        crate::content::StructureShape::Line { length } => crate::orders::Layout::Line {
            from: at,
            to: Cell {
                x: x + length.default - 1,
                y,
            },
        },
    };
    Order::Build { structure, layout }
}

#[test]
fn each_prep_rejection_has_a_short_reason_and_spends_nothing() {
    let mut w = prep_world();
    let [enemy, own] = refs(&w)[..] else {
        unreachable!()
    };
    let ok = rect(10, 4, 10, 2);
    // For sale.
    let assault_squad = unit(&w, "assault_squad");
    w.mission.units.retain(|&u| u != assault_squad);
    let assault = deploy(&w, "assault_squad", new_zone(ok));
    assert_eq!(
        reason(&mut w, assault),
        "Assault squad isn't available here"
    );
    // The deployment area.
    let east = deploy(&w, "rifle_squad", new_zone(rect(70, 10, 5, 2)));
    assert_eq!(reason(&mut w, east), "Outside your deployment area");
    let barn = deploy(
        &w,
        "rifle_squad",
        Place::Building {
            building: DestructibleId(1),
        },
    );
    assert_eq!(reason(&mut w, barn), "Outside your deployment area");
    // Zone size and ground.
    let thin = deploy(&w, "rifle_squad", new_zone(rect(10, 4, 10, 1)));
    assert_eq!(reason(&mut w, thin), "A zone must be at least 4 m wide");
    let long = deploy(&w, "rifle_squad", new_zone(rect(0, 4, 61, 2)));
    assert_eq!(reason(&mut w, long), "A zone can be at most 120 m long");
    let off = deploy(&w, "rifle_squad", new_zone(rect(75, 4, 10, 2)));
    assert_eq!(reason(&mut w, off), "Outside the map");
    let pond = deploy(&w, "rifle_squad", new_zone(rect(30, 10, 3, 3)));
    assert_eq!(reason(&mut w, pond), "Nowhere to stand in this zone");
    // Garrisons.
    let armor = deploy(
        &w,
        "apc",
        Place::Building {
            building: DestructibleId(0),
        },
    );
    assert_eq!(reason(&mut w, armor), "APC can't garrison");
    // Ownership.
    let send = Order::Send {
        squad: enemy,
        to: new_zone(ok),
    };
    assert_eq!(reason(&mut w, send), "Not your squad");
    assert_eq!(
        reason(&mut w, Order::Withdraw { squad: enemy }),
        "Not your squad"
    );
    let theirs = w.zones.insert(Zone {
        side: Side::Attacker,
        area: rect(70, 10, 5, 2),
    });
    let erase = Order::EraseZone {
        zone: ZoneRef::of(theirs),
    };
    assert_eq!(reason(&mut w, erase), "Not your zone");
    let join = Order::Send {
        squad: own,
        to: Place::Zone {
            zone: ZoneRef::of(theirs),
        },
    };
    assert_eq!(reason(&mut w, join), "Not your zone");
    // Structures: ground, overlap, the map's edge.
    let water = build(&w, "sandbags", 30, 11);
    assert_eq!(reason(&mut w, water), "Sandbag position can't go on water");
    let shed = build(&w, "roadblock", 3, 4);
    assert_eq!(reason(&mut w, shed), "Overlaps Shed");
    let edge = build(&w, "sandbags", 78, 0);
    assert_eq!(reason(&mut w, edge), "Outside the map");
    let sandbags = Command::new(build(&w, "sandbags", 10, 10));
    assert_eq!(rejections(&mut w, &[sandbags]), [] as [String; 0]);
    let twice = build(&w, "roadblock", 8, 10);
    assert_eq!(reason(&mut w, twice), "Overlaps Sandbag position");
    // The budget: 300 - 20 = 280 left.
    let armor = deploy(&w, "apc", new_zone(ok));
    assert_eq!(
        rejections(&mut w, &[Command::new(armor)]),
        [] as [String; 0]
    );
    let more = deploy(&w, "mg_team", new_zone(rect(10, 14, 5, 2)));
    assert_eq!(
        reason(&mut w, more),
        "Not enough budget: needs 120, 30 left"
    );
    // The phase.
    w.phase = Phase::Assault {
        since: crate::core::clock::Tick(1),
    };
    for order in [
        deploy(&w, "rifle_squad", new_zone(ok)),
        build(&w, "sandbags", 20, 10),
        Order::Withdraw { squad: own },
        Order::StartAssault,
    ] {
        assert_eq!(reason(&mut w, order), "The assault has started");
    }
}

#[test]
fn the_area_is_checked_before_the_budget() {
    let mut w = prep_world();
    w.supplies = crate::supplies::Supplies::new(crate::forces::PerSide {
        defender: 0,
        attacker: 0,
    });
    let east = deploy(&w, "rifle_squad", new_zone(rect(70, 10, 5, 2)));
    assert_eq!(reason(&mut w, east), "Outside your deployment area");
    let west = deploy(&w, "rifle_squad", new_zone(rect(10, 10, 5, 2)));
    assert_eq!(reason(&mut w, west), "Not enough budget: needs 85, 0 left");
}

#[test]
fn deploying_into_a_new_zone_an_existing_one_and_a_building() {
    let mut w = prep_world();
    w.supplies = crate::supplies::Supplies::new(crate::forces::PerSide {
        defender: 1000,
        attacker: 0,
    });
    let start = w.forces.squads.len();
    let first = deploy(&w, "rifle_squad", new_zone(rect(10, 4, 10, 2)));
    assert_eq!(
        rejections(&mut w, &[Command::new(first)]),
        [] as [String; 0]
    );
    assert_eq!(w.zones.len(), 1);
    assert_eq!(w.supplies.stock(Side::Defender), 915);
    let (zone, _) = w.zones.iter().next().unwrap();
    let held = SquadOrder::hold_zone(ZoneRef::of(zone));
    assert_eq!(
        w.events.deploy.iter().map(|d| d.order).collect::<Vec<_>>(),
        [held]
    );
    step(&mut w, &[]);
    assert_eq!(w.forces.squads.len(), start + 1);
    let join = deploy(
        &w,
        "mg_team",
        Place::Zone {
            zone: ZoneRef::of(zone),
        },
    );
    let shed = deploy(
        &w,
        "at_team",
        Place::Building {
            building: DestructibleId(0),
        },
    );
    let out = step(&mut w, &[Command::new(join), Command::new(shed)]);
    assert!(out.events.is_empty(), "{:?}", out.events);
    assert_eq!(w.zones.len(), 1);
    assert_eq!(w.supplies.stock(Side::Defender), 915 - 120 - 110);
    let orders: Vec<SquadOrder> = w.forces.squads.iter().map(|(_, s)| s.order).collect();
    assert_eq!(orders.iter().filter(|o| **o == held).count(), 2);
    assert!(orders.contains(&SquadOrder::Garrison {
        building: DestructibleId(0)
    }));
}

#[test]
fn send_works_in_both_phases_and_selling_back_only_in_prep() {
    let mut w = prep_world();
    let [_, own] = refs(&w)[..] else {
        unreachable!()
    };
    let send = |area| {
        Command::new(Order::Send {
            squad: own,
            to: new_zone(area),
        })
    };
    assert_eq!(
        rejections(&mut w, &[send(rect(70, 10, 5, 2))]),
        ["Outside your deployment area"]
    );
    assert_eq!(
        rejections(&mut w, &[send(rect(10, 10, 5, 2))]),
        [] as [String; 0]
    );
    step(&mut w, &[Command::new(Order::StartAssault)]);
    assert!(matches!(w.phase, Phase::Assault { .. }));
    // In the assault, anywhere.
    assert_eq!(
        rejections(&mut w, &[send(rect(70, 10, 5, 2))]),
        [] as [String; 0]
    );
    // Erasing a zone in the assault: its squads hold where they stand.
    let (zone, _) = w.zones.iter().last().unwrap();
    let erase = Command::new(Order::EraseZone {
        zone: ZoneRef::of(zone),
    });
    assert_eq!(rejections(&mut w, &[erase]), [] as [String; 0]);
    let own_order = w
        .forces
        .squads
        .get(w.forces.squads.find(own).unwrap())
        .unwrap()
        .order;
    assert_eq!(own_order, SquadOrder::Hold);
    assert_eq!(w.supplies.stock(Side::Defender), 300);
}

#[test]
fn selling_back_refunds_in_full() {
    let mut w = prep_world();
    let zone = deploy(&w, "rifle_squad", new_zone(rect(10, 4, 10, 2)));
    let sandbags = build(&w, "sandbags", 10, 10);
    step(&mut w, &[Command::new(zone), Command::new(sandbags)]);
    assert_eq!(w.supplies.stock(Side::Defender), 195);
    let squad = refs(&w)[2];
    let (sid, _) = w.map.structures().iter().next().unwrap();
    let out = step(
        &mut w,
        &[
            Command::new(Order::Withdraw { squad }),
            Command::new(Order::RemoveStructure {
                structure: StructureRef::of(sid),
            }),
        ],
    );
    assert_eq!(out.events, [PresentationEvent::SquadWithdrawn { squad }]);
    assert_eq!(w.supplies.stock(Side::Defender), 300);
    assert!(w.map.structures().is_empty());
    assert_eq!(w.forces.squads.len(), 2);
    // Erasing a zone in prep sells its squads back.
    let zone = deploy(&w, "mg_team", new_zone(rect(10, 4, 10, 2)));
    step(&mut w, &[Command::new(zone)]);
    let (zone, _) = w.zones.iter().last().unwrap();
    step(
        &mut w,
        &[Command::new(Order::EraseZone {
            zone: ZoneRef::of(zone),
        })],
    );
    assert_eq!(w.supplies.stock(Side::Defender), 300);
    assert_eq!(w.forces.squads.len(), 2);
}

#[test]
fn the_player_cant_order_the_enemy_but_the_debug_orders_can() {
    let mut w = prep_world();
    let [enemy, _] = refs(&w)[..] else {
        unreachable!()
    };
    assert_eq!(
        rejections(
            &mut w,
            &[Command::new(Order::DebugMoveSquad {
                squad: enemy,
                to: at(140.0, 20.0)
            })]
        ),
        [] as [String; 0]
    );
}
