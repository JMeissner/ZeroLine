//! Building: the only writer of structures (besides `demolish`, which takes down what
//! stands on a blown bridge). `orders` checked every request; this applies them.

use crate::content::{Content, StructureEffect};
use crate::core::events::{Build, Clear, EventQueue, MapChanged, MineSpent, StructureStart, Work};
use crate::map::{Map, Structure, StructureState};

/// Removes the structures sold back, places the ones bought or laid out, adds the engineers'
/// work to their sites, and takes one charge from each minefield a mine went off in (removing
/// a field with none left), in that order. Each change to the ground (a structure placed or
/// removed, a site's next cells built) pushes `MapChanged` over its area, so flow fields, the
/// sight grid and arrival update as they do for a blown bridge. A site with all its cells
/// built stands (a minefield's arms: its mines go off only once all are laid).
pub fn build(
    map: &mut Map,
    content: &Content,
    builds: &EventQueue<Build>,
    clears: &EventQueue<Clear>,
    work: &EventQueue<Work>,
    spent: &EventQueue<MineSpent>,
    changes: &mut EventQueue<MapChanged>,
) {
    if builds.is_empty() && clears.is_empty() && work.is_empty() && spent.is_empty() {
        return;
    }
    let mut rederive = false;
    for c in clears {
        if let Some(s) = map.structures.remove(c.structure) {
            rederive |= ground_change(&s, content, changes);
        }
    }
    for b in builds {
        let kind = content.structure(b.def);
        let state = match b.start {
            StructureStart::Placed => standing(kind),
            // A minefield being laid has no hit points (`StructureKind::hp`): blasts leave it.
            StructureStart::Site => StructureState::Site {
                work: crate::core::clock::Duration(0),
                hp: kind.hp().unwrap_or(0.0),
            },
        };
        let s = Structure {
            def: b.def,
            side: b.side,
            footprint: b.footprint,
            state,
        };
        map.structures.insert(s);
        // A site stands on nothing yet.
        if b.start == StructureStart::Placed {
            rederive |= ground_change(&s, content, changes);
        }
    }
    for w in work {
        let Some(s) = map.structures.get_mut(w.site) else {
            continue;
        };
        let StructureState::Site { work: done, hp } = s.state else {
            continue;
        };
        let kind = content.structure(s.def);
        let before = s.built(kind);
        let done = crate::core::clock::Duration(done.0.saturating_add(w.ticks));
        let finished = s.work_needed(kind).is_none_or(|need| done >= need);
        s.state = if finished {
            match kind.effect {
                StructureEffect::Mines(_) => standing(kind),
                StructureEffect::Ground { .. } => StructureState::Standing { hp },
            }
        } else {
            StructureState::Site { work: done, hp }
        };
        if s.built(kind) > before {
            let s = *s;
            rederive |= ground_change(&s, content, changes);
        }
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

/// What a structure of `kind` is once it stands: whole, or a minefield with all its mines.
fn standing(kind: &crate::content::StructureKind) -> StructureState {
    match kind.effect {
        StructureEffect::Mines(m) => StructureState::Armed { charges: m.charges },
        StructureEffect::Ground { hp, .. } => StructureState::Standing { hp },
    }
}

/// Pushes `MapChanged` if `s` changes the ground. Returns whether it does.
fn ground_change(s: &Structure, content: &Content, changes: &mut EventQueue<MapChanged>) -> bool {
    let changes_ground = content.structure(s.def).ground().is_some();
    if changes_ground {
        changes.push(MapChanged {
            area: s.footprint.bounds(),
        });
    }
    changes_ground
}

#[cfg(test)]
mod tests;
