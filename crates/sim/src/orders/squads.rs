//! Orders that move a side's own squads: `send`, `eraseZone`, `advance` and `assault`, and
//! the checks of a `Place` that `deploy` shares.

use crate::core::events::Withdraw;
use crate::core::grid::CellRect;
use crate::core::ids::{DestructibleId, UnitDefId, ZoneId};
use crate::core::math::Vec2;
use crate::forces::{Side, SquadOrder, SquadRef};
use crate::map::{CellArea, cell_rect};
use crate::orders::{Place, Reads, Writes, can_garrison, own, prep_now};
use crate::zones::{self, Zone, ZoneRef, Zones};

/// A place that passed its checks.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Target {
    Zone(ZoneId),
    NewZone(CellArea),
    Building(DestructibleId),
}

/// Sends an own squad to `to`, in either phase. In prep, `to` must be in the deployment
/// area; in the assault it may be anywhere.
pub(super) fn send(
    squad: SquadRef,
    to: Place,
    side: Side,
    r: &Reads<'_>,
    w: &mut Writes<'_>,
) -> Result<(), String> {
    let id = w.squads.find(squad).ok_or("no such squad")?;
    let s = *w.squads.get(id).expect("found above");
    own(s.side, side, "squad")?;
    let target = check(to, s.unit, side, prep_now(r, w), r, w.zones)?;
    let order = settle(target, side, w.zones);
    w.squads.get_mut(id).expect("found above").order = order;
    Ok(())
}

/// Sends an own squad to a point, with the order `order` makes of it: `to` must be inside
/// the map, on ground the squad can enter, and in prep inside the deployment area.
pub(super) fn advance(
    squad: SquadRef,
    to: Vec2,
    side: Side,
    r: &Reads<'_>,
    w: &mut Writes<'_>,
    order: impl FnOnce(Vec2) -> SquadOrder,
) -> Result<(), String> {
    let id = w.squads.find(squad).ok_or("no such squad")?;
    let s = *w.squads.get(id).expect("found above");
    own(s.side, side, "squad")?;
    check_point(to, s.unit, prep_now(r, w), r)?;
    w.squads.get_mut(id).expect("found above").order = order(to);
    Ok(())
}

/// Checks a point for a squad of `unit`: inside the map, on ground it can enter, and if
/// `prep`, inside the deployment area.
pub(super) fn check_point(
    to: Vec2,
    unit: UnitDefId,
    prep: bool,
    r: &Reads<'_>,
) -> Result<(), String> {
    let cell = r.map.cell_at(to).ok_or("Outside the map")?;
    if prep
        && !r.mission.can_deploy(CellRect {
            min: cell,
            max: cell,
        })
    {
        return Err("Outside your deployment area".into());
    }
    let unit = r.content.unit(unit);
    let kind = r.map.ground().get(cell).kind();
    if !r.content.class(unit.movement).passable(kind) {
        return Err(format!("{} can't go there: {}", unit.name, kind.name()));
    }
    Ok(())
}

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
    let held = SquadOrder::HoldZone { zone };
    if prep {
        for squad in holders {
            if w.events.withdraw.iter().any(|q| q.squad == squad) {
                continue;
            }
            let unit = w.squads.get(squad).expect("a holder").unit;
            w.economy.refund(r.content.unit(unit).cost);
            w.events.withdraw.push(Withdraw { squad });
        }
        let (content, economy) = (r.content, &mut *w.economy);
        w.events.deploy.retain(|d| {
            let into = d.order == held;
            if into {
                economy.refund(content.unit(d.unit).cost);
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

/// Checks a place for a squad of `unit`. `prep`: it must be inside the deployment area.
pub(super) fn check(
    to: Place,
    unit: UnitDefId,
    side: Side,
    prep: bool,
    r: &Reads<'_>,
    zones: &Zones,
) -> Result<Target, String> {
    match to {
        Place::Zone { zone } => {
            let (id, z) = zones.lookup(zone).ok_or("no such zone")?;
            own(z.side, side, "zone")?;
            if prep && !r.mission.can_deploy(z.rect()) {
                return Err("Outside your deployment area".into());
            }
            ground(z.area, unit, r)?;
            Ok(Target::Zone(id))
        }
        Place::NewZone { area } => {
            shape(area, r)?;
            if prep && !r.mission.can_deploy(cell_rect(area)) {
                return Err("Outside your deployment area".into());
            }
            ground(area, unit, r)?;
            Ok(Target::NewZone(area))
        }
        Place::Building { building } => {
            can_garrison(r.content.unit(unit), building, r.map)?;
            let area = r.map.destructible(building).area;
            if prep && !r.mission.can_deploy(area) {
                return Err("Outside your deployment area".into());
            }
            Ok(Target::Building(building))
        }
    }
}

/// The order a checked place gives, drawing the zone if it's new.
pub(super) fn settle(target: Target, side: Side, zones: &mut Zones) -> SquadOrder {
    match target {
        Target::Zone(id) => SquadOrder::HoldZone {
            zone: ZoneRef::of(id),
        },
        Target::NewZone(area) => SquadOrder::HoldZone {
            zone: ZoneRef::of(zones.insert(Zone { side, area })),
        },
        Target::Building(building) => SquadOrder::Garrison { building },
    }
}

/// A new zone's size: inside the map, each side within the content's limits.
#[allow(clippy::cast_precision_loss)] // map sides are at most 1,024 cells
pub(super) fn shape(area: CellArea, r: &Reads<'_>) -> Result<(), String> {
    let (w, h) = (r.map.terrain.width(), r.map.terrain.height());
    let inside = area.width > 0
        && area.height > 0
        && area.x.checked_add(area.width).is_some_and(|e| e <= w)
        && area.y.checked_add(area.height).is_some_and(|e| e <= h);
    if !inside {
        return Err("Outside the map".into());
    }
    let limits = r.content.orders().zone;
    let cs = r.map.cell_size();
    let short = area.width.min(area.height) as f32 * cs;
    let long = area.width.max(area.height) as f32 * cs;
    if short < limits.min_side {
        return Err(format!(
            "A zone must be at least {} m wide",
            limits.min_side
        ));
    }
    if long > limits.max_side {
        return Err(format!("A zone can be at most {} m long", limits.max_side));
    }
    Ok(())
}

/// A zone must have a cell the unit's class can stand on.
fn ground(area: CellArea, unit: UnitDefId, r: &Reads<'_>) -> Result<(), String> {
    let class = r.content.class_of(unit);
    let ground = r.map.ground();
    let any = crate::map::structures::cells(cell_rect(area))
        .any(|c| class.passable(ground.get(c).kind()));
    if any {
        Ok(())
    } else {
        Err("Nowhere to stand in this zone".into())
    }
}
