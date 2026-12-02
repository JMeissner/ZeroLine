//! Building: the only writer of structures (besides `demolish`, which takes down what
//! stands on a blown bridge). `orders` checked every request; this applies them.

use crate::content::{Content, StructureEffect};
use crate::core::events::{Build, Clear, EventQueue, MapChanged, MineSpent};
use crate::map::{Map, Structure, StructureState};

/// Removes the structures sold back, places the ones bought, and takes one charge from
/// each minefield a mine went off in (removing a field with none left), in that order.
/// Each structure placed or removed that changes the ground pushes `MapChanged` over its
/// area, so flow fields, the sight grid and arrival update as they do for a blown bridge.
pub fn build(
    map: &mut Map,
    content: &Content,
    builds: &EventQueue<Build>,
    clears: &EventQueue<Clear>,
    spent: &EventQueue<MineSpent>,
    changes: &mut EventQueue<MapChanged>,
) {
    if builds.is_empty() && clears.is_empty() && spent.is_empty() {
        return;
    }
    let mut rederive = false;
    for c in clears {
        if let Some(s) = map.structures.remove(c.structure) {
            rederive |= ground_change(&s, content, changes);
        }
    }
    for b in builds {
        let state = match content.structure(b.def).effect {
            StructureEffect::Mines(m) => StructureState::Armed { charges: m.charges },
            StructureEffect::Ground { hp, .. } => StructureState::Standing { hp },
        };
        let s = Structure {
            def: b.def,
            side: b.side,
            area: b.area,
            state,
        };
        map.structures.insert(s);
        rederive |= ground_change(&s, content, changes);
    }
    for m in spent {
        let Some(s) = map.structures.get_mut(m.structure) else {
            continue;
        };
        let left = s.charges().saturating_sub(1);
        s.state = StructureState::Armed { charges: left };
        if left == 0 {
            map.structures.remove(m.structure);
        }
    }
    if rederive {
        map.rederive(content);
    }
}

/// Pushes `MapChanged` if `s` changes the ground. Returns whether it does.
fn ground_change(s: &Structure, content: &Content, changes: &mut EventQueue<MapChanged>) -> bool {
    let changes_ground = content.structure(s.def).ground().is_some();
    if changes_ground {
        changes.push(MapChanged { area: s.area });
    }
    changes_ground
}

#[cfg(test)]
mod tests;
