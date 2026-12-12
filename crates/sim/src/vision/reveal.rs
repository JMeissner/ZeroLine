//! Reveals (plan M9, Decision 8) and radar sweeps (plan M21), set into each side's `next`
//! fog just before the swap: no line of sight, so they see into forest and buildings. A
//! reveal sets every cell within its radius; a sweep only the cells under each enemy vehicle
//! whose middle is within its radius: its body and `SWEEP_MARGIN` round it.

use crate::abilities::largest::vehicle;
use crate::abilities::{EffectKind, Effects};
use crate::content::Content;
use crate::core::math::{Scalar, Vec2, vec2};
use crate::forces::{Agents, Squads};
use crate::vision::{Bits, SightGrid, Vision};

/// A sweep shows this much round a vehicle's body, m: a sight cell, which covers its drive
/// between two swaps.
pub const SWEEP_MARGIN: Scalar = 4.0;

/// Sets every sight cell whose center is within a reveal in its side's `next`, and for a
/// sweep those within `SWEEP_MARGIN` of the body of each enemy vehicle whose middle is
/// within it.
pub(super) fn reveal(
    vision: &mut Vision,
    effects: &Effects,
    agents: &Agents,
    squads: &Squads,
    content: &Content,
) {
    let Vision { sight, fog, .. } = vision;
    for (_, effect) in effects.iter() {
        let next = &mut fog[effect.side as usize].next;
        match effect.kind {
            EffectKind::Reveal { at, radius } => set_disc(sight, next, at, radius),
            EffectKind::Sweep { at, radius } => {
                for (_, a) in agents.iter() {
                    let Some(squad) = squads.get(a.squad) else {
                        continue;
                    };
                    let unit = content.unit(squad.unit);
                    if squad.side != effect.side
                        && vehicle(unit)
                        && (a.pos - at).length_squared() <= radius * radius
                    {
                        set_disc(sight, next, a.pos, unit.radius + SWEEP_MARGIN);
                    }
                }
            }
        }
    }
}

/// Sets every sight cell of `next` whose center is within `radius` of `at`.
#[allow(clippy::cast_possible_truncation, clippy::cast_possible_wrap)] // sight grids are small
#[allow(clippy::cast_precision_loss)]
fn set_disc(sight: &SightGrid, next: &mut Bits, at: Vec2, radius: Scalar) {
    let size = sight.cell_size();
    let (lo, hi) = (
        sight.cell_of(at - vec2(radius, radius)),
        sight.cell_of(at + vec2(radius, radius)),
    );
    for y in lo.y..=hi.y {
        for x in lo.x..=hi.x {
            let center = vec2((x as Scalar + 0.5) * size, (y as Scalar + 0.5) * size);
            if (center - at).length_squared() <= radius * radius {
                next.set(x as i32, y as i32);
            }
        }
    }
}
