//! Orders that move a side's own squads: `send`, `advance` and `assault`, and the checks
//! of a `Place` that `deploy` and `relocate` share.

use crate::core::grid::CellRect;
use crate::core::ids::{DestructibleId, UnitDefId, ZoneId};
use crate::core::math::Vec2;
use crate::forces::{Side, SquadOrder, SquadRef};
use crate::map::{CellArea, cell_rect};
use crate::orders::{Place, Reads, Writes, can_garrison, own, prep_now};
use crate::zones::{Zone, ZoneRef, Zones};

/// A place that passed its checks.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum Target {
    Zone(ZoneId),
    NewZone(CellArea),
    Point(Vec2),
    Building(DestructibleId),
    Emplacement { at: Vec2, toward: Vec2 },
}

/// How far from its point the place an emplaced gun faces must be, m: a click without a
/// drag gives no direction.
const FACING: f32 = 0.5;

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

/// Checks a place for a squad of `unit`. `prep`: it must be inside the deployment area.
pub(super) fn check(
    to: Place,
    unit: UnitDefId,
    side: Side,
    prep: bool,
    r: &Reads<'_>,
    zones: &Zones,
) -> Result<Target, String> {
    let def = r.content.unit(unit);
    let emplacement = matches!(to, Place::Emplacement { .. });
    if def.mobility.emplaced() && !emplacement {
        return Err(format!("Place the {} facing a way", def.name));
    }
    if emplacement && !def.mobility.emplaced() {
        return Err(format!("{} isn't placed facing a way", def.name));
    }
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
        Place::Point { at } => {
            check_point(at, unit, prep, r)?;
            Ok(Target::Point(at))
        }
        Place::Building { building } => {
            can_garrison(r.content.unit(unit), building, r.map)?;
            let area = r.map.destructible(building).area;
            if prep && !r.mission.can_deploy(area) {
                return Err("Outside your deployment area".into());
            }
            Ok(Target::Building(building))
        }
        Place::Emplacement { at, toward } => {
            if !(at.is_finite() && toward.is_finite() && (toward - at).length() >= FACING) {
                return Err("Drag toward where it faces".into());
            }
            check_point(at, unit, prep, r)?;
            Ok(Target::Emplacement { at, toward })
        }
    }
}

impl Target {
    /// Where it is, m: a zone's or a building's middle.
    pub(super) fn point(self, r: &Reads<'_>, zones: &Zones) -> Option<Vec2> {
        let middle = |area: CellRect| {
            r.map
                .cell_center(area.min)
                .lerp(r.map.cell_center(area.max), 0.5)
        };
        match self {
            Target::Zone(id) => zones.get(id).map(|z| middle(z.rect())),
            Target::NewZone(area) => Some(middle(cell_rect(area))),
            Target::Point(at) | Target::Emplacement { at, .. } => Some(at),
            Target::Building(b) => Some(middle(r.map.destructible(b).area)),
        }
    }
}

/// The order a checked place gives, drawing the zone if it's new.
pub(super) fn settle(target: Target, side: Side, zones: &mut Zones) -> SquadOrder {
    match target {
        Target::Zone(id) => SquadOrder::hold_zone(ZoneRef::of(id)),
        Target::NewZone(area) => {
            SquadOrder::hold_zone(ZoneRef::of(zones.insert(Zone { side, area })))
        }
        Target::Point(to) => SquadOrder::MoveTo { to },
        Target::Building(building) => SquadOrder::Garrison { building },
        Target::Emplacement { at, toward } => SquadOrder::Emplaced { at, toward },
    }
}

/// A new zone's size: inside the map, each side within the content's limits.
#[allow(clippy::cast_precision_loss)] // map sides are at most 1,536 cells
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
