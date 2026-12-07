//! Blasts that run along a trench. A blast whose centre lands on a line structure with a
//! `channel` (a trench) runs down the line to both ends, and on into the next line of its kind
//! joined to an end, unless the line turns there by more than the channel's `turn`. It gets
//! weaker the farther it runs and stops at `reach`. Everyone standing in the trench along the
//! way, outside the blast itself, is hit by what's left of it. A zig-zag trench stops it at
//! every corner; a straight one carries it far.

use std::collections::BTreeMap;

use crate::content::{Channel, Content};
use crate::core::events::{Cause, EventQueue, Explosion, Hit};
use crate::core::grid::Cell;
use crate::core::ids::StructureId;
use crate::core::math::{Scalar, Vec2};
use crate::core::spatial::SpatialHash;
use crate::map::{Ground, GroundKind, Map, Structure};
use crate::output::PresentationEvent;

/// One stretch of the walk: along a piece's cells from `start`, forward (toward its line's
/// `to`) or back, `d0` m along the trench from the blast at that cell.
struct Leg {
    piece: StructureId,
    start: usize,
    forward: bool,
    d0: Scalar,
}

/// Hits everyone in the trench the blast `e` runs along, and shows each stretch it runs.
pub(super) fn channel(
    e: &Explosion,
    map: &Map,
    content: &Content,
    spatial: &SpatialHash,
    hits: &mut EventQueue<Hit>,
    out: &mut EventQueue<PresentationEvent>,
) {
    let (at, _) = e.area.circle();
    let Some(cell) = map.cell_at(at) else {
        return;
    };
    let Ground::Structure { id, kind: ground } = *map.ground().get(cell) else {
        return;
    };
    let Some(s) = map.structure(id) else {
        return;
    };
    let Some(&rules) = content.structure(s.def).channel() else {
        return;
    };
    let start = s
        .footprint
        .cells()
        .iter()
        .position(|&c| c == cell)
        .unwrap_or(0);
    let d0 = (map.cell_center(cell) - at).length();
    let mut queue = vec![
        Leg {
            piece: id,
            start,
            forward: false,
            d0,
        },
        Leg {
            piece: id,
            start,
            forward: true,
            d0,
        },
    ];
    let mut visited = vec![id];
    let mut reached: BTreeMap<Cell, Scalar> = BTreeMap::new();
    while let Some(leg) = queue.pop() {
        let Some(piece) = map.structure(leg.piece) else {
            continue;
        };
        let cells = piece.footprint.cells();
        let Some((last, d_end, through)) = walk(map, ground, &rules, &cells, &leg, &mut reached)
        else {
            continue;
        };
        let (from, to) = (
            map.cell_center(cells[leg.start]),
            map.cell_center(cells[last]),
        );
        if from != to {
            out.push(PresentationEvent::Channel { from, to });
        }
        if !through {
            continue;
        }
        let heading = direction(map, piece, leg.forward);
        for (next, entry, forward) in joined(map, piece, cells[last], &visited) {
            let Some(q) = map.structure(next) else {
                continue;
            };
            if heading.dot(direction(map, q, forward)) < rules.min_cos {
                continue;
            }
            visited.push(next);
            let entry_cell = q.footprint.cells()[entry];
            queue.push(Leg {
                piece: next,
                start: entry,
                forward,
                d0: d_end + (map.cell_center(entry_cell) - map.cell_center(cells[last])).length(),
            });
        }
    }
    let rules_combat = content.combat();
    let radius = map.cell_size() * 0.75;
    for (&c, &d) in &reached {
        let share = rules.carry * (1.0 - d / rules.reach).max(0.0);
        let center = map.cell_center(c);
        spatial.for_each_within(center, radius, |entry| {
            if map.cell_at(entry.pos) != Some(c) || e.area.contains(entry.pos) {
                return;
            }
            let shield = map
                .ground_kind_at(entry.pos)
                .map_or(0.0, |k| rules_combat.blast_cover(k));
            hits.push(Hit {
                target: entry.id,
                source: Cause::Blast { from: e.from },
                damage: e.damage * share * (1.0 - shield),
                suppression: e.suppression * share * (1.0 - shield),
            });
        });
    }
}

/// Walks a leg's cells until the trench ends, a cell isn't trench (not dug yet), or the blast
/// runs out of reach, noting how far it ran to each cell. Returns the last cell reached, how
/// far that is, and whether the walk got to the piece's end (and may go on into a joined
/// line); none if the blast didn't get past its start.
fn walk(
    map: &Map,
    ground: GroundKind,
    rules: &Channel,
    cells: &[Cell],
    leg: &Leg,
    reached: &mut BTreeMap<Cell, Scalar>,
) -> Option<(usize, Scalar, bool)> {
    let origin = map.cell_center(*cells.get(leg.start)?);
    let mut last = None;
    let mut i = leg.start;
    loop {
        let c = cells[i];
        let dug = matches!(*map.ground().get(c), Ground::Structure { kind, .. } if kind == ground);
        let d = leg.d0 + (map.cell_center(c) - origin).length();
        if !dug || d > rules.reach {
            return last.map(|(i, d)| (i, d, false));
        }
        reached
            .entry(c)
            .and_modify(|v: &mut Scalar| *v = v.min(d))
            .or_insert(d);
        last = Some((i, d));
        let next = if leg.forward {
            i.checked_add(1).filter(|&n| n < cells.len())
        } else {
            i.checked_sub(1)
        };
        match next {
            Some(n) => i = n,
            None => return Some((i, d, true)),
        }
    }
}

/// The way a piece's line runs, as a unit vector: toward its `to` end going forward.
fn direction(map: &Map, s: &Structure, forward: bool) -> Vec2 {
    let Some((from, to)) = s.footprint.line_ends() else {
        return Vec2::ZERO;
    };
    let v = (map.cell_center(to) - map.cell_center(from)).normalize_or_zero();
    if forward { v } else { v * -1.0 }
}

/// The pieces of the same kind with an end cell on or next to `end` (pieces of one line meet
/// cell to cell; lines drawn on from one another share the cell): each with the index of that
/// end cell and whether a walk from it goes forward.
fn joined(
    map: &Map,
    from: &Structure,
    end: Cell,
    visited: &[StructureId],
) -> Vec<(StructureId, usize, bool)> {
    let near = |c: Cell| c.x.abs_diff(end.x) <= 1 && c.y.abs_diff(end.y) <= 1;
    map.structures()
        .iter()
        .filter(|(id, s)| s.def == from.def && !visited.contains(id))
        .filter_map(|(id, s)| {
            let cells = s.footprint.cells();
            let (first, last) = (*cells.first()?, *cells.last()?);
            if near(first) {
                Some((id, 0, true))
            } else if near(last) {
                Some((id, cells.len() - 1, false))
            } else {
                None
            }
        })
        .collect()
}

#[cfg(test)]
mod tests;
