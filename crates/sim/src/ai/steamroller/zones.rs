//! *Steamroller*'s staging zones: which squad stands in one, where one is drawn, and the
//! standing orders that fill it.

use crate::ai::Decision;
use crate::ai::steamroller::Push;
use crate::ai::view::{CommanderView, OwnSquad, OwnZone};
use crate::core::math::{Scalar, Vec2};
use crate::forces::{SquadOrder, SquadRef};
use crate::map::CellArea;
use crate::orders::{Command, Order, Place};

/// How far outside its zone a squad's centroid may be and still count as standing in it, m.
const IN_ZONE_MARGIN: Scalar = 5.0;

/// The push's standing orders to its `share`: in a gathering every squad goes to the
/// staging zone (`size` m across); in an attack, squads that just arrived do.
pub(super) fn standing_orders(
    push: Push,
    share: &[&OwnSquad],
    size: Scalar,
    view: &CommanderView<'_>,
    out: &mut Decision,
) {
    let (staging, everyone) = match push {
        Push::Waiting => return,
        Push::Gathering { staging, .. } => (staging, true),
        Push::Attacking { staging, .. } => (staging, false),
    };
    let zone = zone_at(view, staging);
    let ordered: Vec<SquadRef> = out
        .commands
        .iter()
        .filter_map(|c| match c.order {
            Order::Assault { squad, .. } | Order::Send { squad, .. } => Some(squad),
            _ => None,
        })
        .collect();
    let mut drawn = false;
    for s in share {
        if ordered.contains(&s.squad) {
            continue;
        }
        let there = zone.is_some_and(|z| s.order.zone() == Some(z.zone));
        let joins = if everyone {
            !there
        } else {
            s.order == SquadOrder::Hold
        };
        if !joins {
            continue;
        }
        let to = match zone {
            Some(z) => Place::Zone { zone: z.zone },
            // The zone is drawn with the first squad's order; the others follow once
            // it exists (the next decision).
            None if !drawn => {
                drawn = true;
                Place::NewZone {
                    area: staging_area(view, staging, size),
                }
            }
            None => continue,
        };
        out.commands
            .push(Command::new(Order::Send { squad: s.squad, to }));
    }
}

/// Erases the zones nobody holds any more, but those at a push's staging point.
pub(super) fn erase_unheld(stagings: &[Vec2], view: &CommanderView<'_>, out: &mut Decision) {
    let keep: Vec<_> = stagings
        .iter()
        .filter_map(|&at| zone_at(view, at).map(|z| z.zone))
        .collect();
    for z in view.own_zones() {
        if z.holders == 0 && !keep.contains(&z.zone) {
            out.commands
                .push(Command::new(Order::EraseZone { zone: z.zone }));
        }
    }
}

/// The own zone that contains `at`, if there is one.
pub(super) fn zone_at(view: &CommanderView<'_>, at: Vec2) -> Option<OwnZone> {
    let cs = view.cell_size();
    view.own_zones().find(|z| {
        let (min, max) = crate::zones::bounds(z.area, cs);
        at.x >= min.x && at.y >= min.y && at.x < max.x && at.y < max.y
    })
}

/// Whether a squad centered at `centroid` stands in the staging zone around `staging`.
pub(super) fn in_zone(staging: Vec2, centroid: Vec2, size: Scalar) -> bool {
    let half = size / 2.0 + IN_ZONE_MARGIN;
    (centroid.x - staging.x).abs() <= half && (centroid.y - staging.y).abs() <= half
}

/// A square of `size` m centered on `at`, in whole cells, inside the map.
#[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)] // map sides are small
#[allow(clippy::cast_precision_loss)]
fn staging_area(view: &CommanderView<'_>, at: Vec2, size: Scalar) -> CellArea {
    let cell = view.cell_size();
    let (columns, rows) = view.cells();
    let across = ((size / cell).round() as u32).max(1);
    let (width, height) = (across.min(columns), across.min(rows));
    let first = |center: Scalar, length: u32, total: u32| {
        let start = (center / cell - length as Scalar / 2.0).round().max(0.0) as u32;
        start.min(total - length)
    };
    CellArea {
        x: first(at.x, width, columns),
        y: first(at.y, height, rows),
        width,
        height,
    }
}
