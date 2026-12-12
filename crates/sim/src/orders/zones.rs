//! Orders on a side's own zones: `eraseZone`, and `relocate`, which sends a squad that
//! holds a zone to a point and its zone with it (plan M11.3d, Decision 3).

use crate::core::events::Withdraw;
use crate::core::math::Vec2;
use crate::forces::{Side, SquadOrder, SquadRef, ZoneApproach};
use crate::map::{CellArea, Ground};
use crate::orders::squads::{check, check_point};
use crate::orders::{Place, Reads, Writes, own, prep_now};
use crate::zones::{self, Zone, ZoneRef};

/// Erases an own zone. In prep its squads (and squads bought into it this tick) are sold
/// back; in the assault they hold where they stand.
pub(super) fn erase_zone(
    zone: ZoneRef,
    side: Side,
    r: &Reads<'_>,
    w: &mut Writes<'_>,
) -> Result<(), String> {
    let (id, z) = w.zones.lookup(zone).ok_or("no such zone")?;
    own(z.side, side, "zone")?;
    let holders = zones::holders(id, w.squads);
    let prep = prep_now(r, w);
    w.zones.remove(id);
    if prep {
        for squad in holders {
            if w.events.withdraw.iter().any(|q| q.squad == squad) {
                continue;
            }
            let unit = w.squads.get(squad).expect("a holder").unit;
            w.supplies.refund(side, r.content.unit(unit).cost);
            w.events.withdraw.push(Withdraw { squad });
        }
        let (content, supplies) = (r.content, &mut *w.supplies);
        w.events.deploy.retain(|d| {
            let into = d.order.zone() == Some(zone);
            if into {
                supplies.refund(side, content.unit(d.unit).cost);
            }
            !into
        });
    } else {
        for squad in holders {
            w.squads.get_mut(squad).expect("a holder").order = SquadOrder::Hold;
        }
    }
    Ok(())
}

/// Sends an own squad that holds a zone to `to`, and its zone with it: centered on `to`'s
/// cell and moved inside the map. The only holder takes the zone itself (same ref, same
/// size); a squad sharing its zone gets a new one the size of its share, each side at least
/// the content's minimum. `to` must pass `advance`'s checks and lie in no building and no
/// other own zone (`send` goes there; checked first), and the new area a new zone's
/// checks.
pub(super) fn relocate(
    squad: SquadRef,
    to: Vec2,
    approach: ZoneApproach,
    side: Side,
    r: &Reads<'_>,
    w: &mut Writes<'_>,
) -> Result<(), String> {
    let id = w.squads.find(squad).ok_or("no such squad")?;
    let s = *w.squads.get(id).expect("found above");
    own(s.side, side, "squad")?;
    let (zone, held) = s
        .order
        .zone()
        .and_then(|z| w.zones.lookup(z))
        .map(|(zone, z)| (zone, *z))
        .ok_or("Not holding a zone")?;
    let cell = r.map.cell_at(to).ok_or("Outside the map")?;
    if matches!(r.map.ground().get(cell), Ground::Building(_)) {
        return Err("Inside a building".into());
    }
    let inside = |z: &Zone| crate::map::structures::contains(z.rect(), cell);
    if w.zones
        .iter()
        .any(|(other, z)| other != zone && z.side == side && inside(z))
    {
        return Err("Inside another zone".into());
    }
    let prep = prep_now(r, w);
    check_point(to, s.unit, prep, r)?;
    let shares = zones::shares_of(zone, w.zones, w.squads, r.content);
    let alone = shares.len() == 1;
    let footprint = if alone {
        held.area
    } else {
        let part = shares
            .iter()
            .find(|(q, _)| *q == id)
            .map_or(held.area, |&(_, a)| a);
        let least = min_cells(r);
        CellArea {
            width: part.width.max(least),
            height: part.height.max(least),
            ..part
        }
    };
    let area = centered(
        footprint,
        cell.x,
        cell.y,
        r.map.terrain.width(),
        r.map.terrain.height(),
    );
    check(Place::NewZone { area }, s.unit, side, prep, r, w.zones)?;
    let zone = if alone {
        w.zones.set_area(zone, area);
        ZoneRef::of(zone)
    } else {
        ZoneRef::of(w.zones.insert(Zone { side, area }))
    };
    w.squads.get_mut(id).expect("found above").order = SquadOrder::HoldZone { zone, approach };
    Ok(())
}

/// The content's least zone side, in whole cells.
#[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)] // a few cells
fn min_cells(r: &Reads<'_>) -> u32 {
    (r.content.orders().zone.min_side / r.map.cell_size()).ceil() as u32
}

/// An area of `size`'s width and height, centered on cell `(x, y)` and moved inside a map
/// `map_w` × `map_h` cells: the client's `relocatedArea` does the same.
fn centered(size: CellArea, x: u32, y: u32, map_w: u32, map_h: u32) -> CellArea {
    let place =
        |c: u32, side: u32, map: u32| c.saturating_sub(side / 2).min(map.saturating_sub(side));
    CellArea {
        x: place(x, size.width, map_w),
        y: place(y, size.height, map_h),
        width: size.width,
        height: size.height,
    }
}
