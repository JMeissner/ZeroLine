//! The budget invariant: in prep, the budget left plus what every own squad and structure
//! cost never changes, whatever the player buys, sells back or erases.

use proptest::prelude::*;

use super::{new_zone, prep_world};
use crate::core::grid::Cell;
use crate::core::ids::{StructureDefId, UnitDefId};
use crate::forces::{Side, SquadRef};
use crate::map::StructureRef;
use crate::orders::{Command, Layout, Order, Place};
use crate::testing::{rect, step};
use crate::world::World;
use crate::zones::ZoneRef;

#[derive(Clone, Debug)]
enum Step {
    Deploy(u16, u32, u32),
    Withdraw(usize),
    Build(u16, u32, u32, bool, Option<u32>),
    Remove(usize),
    Erase(usize),
    Join(u16, usize),
}

fn steps() -> impl Strategy<Value = Step> {
    prop_oneof![
        (0u16..4, 0u32..60, 0u32..18).prop_map(|(u, x, y)| Step::Deploy(u, x, y)),
        (0usize..8).prop_map(Step::Withdraw),
        (
            0u16..3,
            0u32..70,
            0u32..20,
            any::<bool>(),
            prop::option::of(1u32..34)
        )
            .prop_map(|(s, x, y, t, l)| Step::Build(s, x, y, t, l)),
        (0usize..8).prop_map(Step::Remove),
        (0usize..8).prop_map(Step::Erase),
        (0u16..4, 0usize..8).prop_map(|(u, z)| Step::Join(u, z)),
    ]
}

fn command(world: &World, planned: &Step) -> Option<Command> {
    let own: Vec<SquadRef> = world
        .forces
        .squads
        .iter()
        .filter(|(_, q)| q.side == Side::Defender)
        .map(|(id, _)| SquadRef::of(id))
        .collect();
    let zones: Vec<ZoneRef> = world.zones.iter().map(|(id, _)| ZoneRef::of(id)).collect();
    let structures: Vec<StructureRef> = world
        .map
        .structures()
        .iter()
        .map(|(id, _)| StructureRef::of(id))
        .collect();
    let order = match *planned {
        Step::Deploy(u, x, y) => Order::Deploy {
            unit: UnitDefId(u),
            to: new_zone(rect(x, y, 4, 2)),
        },
        Step::Withdraw(i) => Order::Withdraw {
            squad: *own.get(i % own.len().max(1))?,
        },
        Step::Build(def, x, y, turned, length) => {
            let structure = StructureDefId(def);
            let at = Cell { x, y };
            let shape = world
                .content
                .structures()
                .nth(usize::from(def))
                .map(|(_, s)| s.shape);
            let layout = match (shape, length) {
                (Some(crate::content::StructureShape::Line { length: bounds }), _) => {
                    let along = length.unwrap_or(bounds.default).max(1) - 1;
                    let to = if turned {
                        Cell { x, y: y + along }
                    } else {
                        Cell { x: x + along, y }
                    };
                    Layout::Line { from: at, to }
                }
                (_, None) => Layout::Piece { at, turned },
                (_, Some(l)) => Layout::Line {
                    from: at,
                    to: Cell { x: x + l, y },
                },
            };
            Order::Build { structure, layout }
        }
        Step::Remove(i) => Order::RemoveStructure {
            structure: *structures.get(i % structures.len().max(1))?,
        },
        Step::Erase(i) => Order::EraseZone {
            zone: *zones.get(i % zones.len().max(1))?,
        },
        Step::Join(u, i) => Order::Deploy {
            unit: UnitDefId(u),
            to: Place::Zone {
                zone: *zones.get(i % zones.len().max(1))?,
            },
        },
    };
    Some(Command::new(order))
}

/// The budget left plus what every own squad and structure cost.
fn worth(w: &World) -> u32 {
    let squads: u32 = w
        .forces
        .squads
        .iter()
        .filter(|(_, s)| s.side == Side::Defender)
        .map(|(_, s)| w.content.unit(s.unit).cost)
        .sum();
    let structures: u32 = w
        .map
        .structures()
        .iter()
        .filter(|(_, s)| s.side == Side::Defender)
        .map(|(_, s)| w.content.structure(s.def).cost_of(&s.footprint))
        .sum();
    w.supplies.stock(Side::Defender) + squads + structures
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(48))]
    #[test]
    fn the_budget_and_what_it_bought_add_up(plan in prop::collection::vec(prop::collection::vec(steps(), 0..4), 1..12)) {
        let mut w = prep_world();
        w.supplies = crate::supplies::Supplies::new(crate::forces::PerSide {
        defender: 600,
        attacker: 0,
    });
        // The defender squad the test world starts with counts as bought.
        let start = worth(&w);
        for tick in &plan {
            let commands: Vec<Command> = tick.iter().filter_map(|s| command(&w, s)).collect();
            step(&mut w, &commands);
            prop_assert_eq!(worth(&w), start);
        }
    }
}
