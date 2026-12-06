//! Prep orders: buying and selling back squads and structures. Prep only; everything sold
//! back is refunded in full.

use crate::core::events::{Build, Clear, Deploy, Withdraw};
use crate::core::grid::{Cell, CellRect};
use crate::core::ids::{StructureDefId, UnitDefId};
use crate::forces::{Side, SquadOrder, SquadRef};
use crate::map::structures::{cells, overlap};
use crate::map::{Ground, StructureRef};
use crate::orders::squads::{check, check_point, settle};
use crate::orders::{Place, Reads, Writes, in_prep, own};

/// Buys a squad of `unit` and sends it to `to`.
pub(super) fn deploy(
    unit: UnitDefId,
    to: Place,
    side: Side,
    r: &Reads<'_>,
    w: &mut Writes<'_>,
) -> Result<(), String> {
    in_prep(r, w)?;
    if unit.index() >= r.content.units().count() {
        return Err(format!("no such unit: {}", unit.0));
    }
    let def = r.content.unit(unit);
    if !r.mission.sells_unit(unit) {
        return Err(format!("{} isn't available here", def.name));
    }
    let target = check(to, unit, side, true, r, w.zones)?;
    w.economy.spend(def.cost)?;
    let order = settle(target, side, w.zones);
    w.events.deploy.push(Deploy { unit, side, order });
    Ok(())
}

/// Buys a squad of `unit` with an order to a point or a bridge (a setup's defense): it
/// spawns around the point, which must pass the checks of `advance` in prep.
pub(super) fn deploy_to(
    unit: UnitDefId,
    order: SquadOrder,
    side: Side,
    r: &Reads<'_>,
    w: &mut Writes<'_>,
) -> Result<(), String> {
    in_prep(r, w)?;
    if unit.index() >= r.content.units().count() {
        return Err(format!("no such unit: {}", unit.0));
    }
    let def = r.content.unit(unit);
    if !r.mission.sells_unit(unit) {
        return Err(format!("{} isn't available here", def.name));
    }
    if let SquadOrder::Wire { bridge } = order {
        crate::orders::can_wire(r.content, unit, bridge, r.map)?;
    }
    let point = order
        .point(side, &r.mission.home, r.map)
        .ok_or("Nowhere to go")?;
    check_point(point, unit, true, r)?;
    w.economy.spend(def.cost)?;
    w.events.deploy.push(Deploy { unit, side, order });
    Ok(())
}

/// Sells an own squad back.
pub(super) fn withdraw(
    squad: SquadRef,
    side: Side,
    r: &Reads<'_>,
    w: &mut Writes<'_>,
) -> Result<(), String> {
    in_prep(r, w)?;
    let id = w.squads.find(squad).ok_or("no such squad")?;
    if w.events.withdraw.iter().any(|q| q.squad == id) {
        return Err("no such squad".into());
    }
    let s = w.squads.get(id).expect("found above");
    own(s.side, side, "squad")?;
    w.economy.refund(r.content.unit(s.unit).cost);
    w.events.withdraw.push(Withdraw { squad: id });
    Ok(())
}

/// Buys a structure and places it with its top-left cell at `at`: a line `length` cells
/// long (its default without one) stands as pieces, each paid for what its cells cost.
/// All or nothing.
pub(super) fn build(
    structure: StructureDefId,
    at: Cell,
    turned: bool,
    length: Option<u32>,
    side: Side,
    r: &Reads<'_>,
    w: &mut Writes<'_>,
) -> Result<(), String> {
    in_prep(r, w)?;
    if structure.index() >= r.content.structures().count() {
        return Err(format!("no such structure: {}", structure.0));
    }
    let kind = r.content.structure(structure);
    if !r.mission.sells_structure(structure) {
        return Err(format!("{} isn't available here", kind.name));
    }
    let (width, height) = kind.footprint(turned, length)?;
    let (mw, mh) = (r.map.terrain.width(), r.map.terrain.height());
    if at.x + width > mw || at.y + height > mh {
        return Err("Outside the map".into());
    }
    let area = CellRect {
        min: at,
        max: Cell {
            x: at.x + width - 1,
            y: at.y + height - 1,
        },
    };
    if !r.mission.can_deploy(area) {
        return Err("Outside your deployment area".into());
    }
    let clearing = |id| w.events.clear.iter().any(|c: &Clear| c.structure == id);
    let standing = r
        .map
        .structures()
        .iter()
        .find(|(id, s)| overlap(s.area, area) && !clearing(*id))
        .map(|(_, s)| s.def);
    let bought = w
        .events
        .build
        .iter()
        .find(|b| overlap(b.area, area))
        .map(|b| b.def);
    if let Some(def) = standing.or(bought) {
        return Err(format!("Overlaps {}", r.content.structure(def).name));
    }
    let ground = r.map.ground();
    for cell in cells(area) {
        if let Ground::Building(b) = *ground.get(cell) {
            return Err(format!("Overlaps {}", r.map.destructible(b).name));
        }
    }
    for cell in cells(area) {
        let under = ground.get(cell).kind();
        if !kind.allows(under) {
            return Err(format!("{} can't go on {}", kind.name, under.name()));
        }
    }
    w.economy.spend(kind.cost_of(area))?;
    for piece in kind.pieces(area) {
        w.events.build.push(Build {
            def: structure,
            side,
            area: piece,
        });
    }
    Ok(())
}

/// Sells an own structure back.
pub(super) fn remove_structure(
    structure: StructureRef,
    side: Side,
    r: &Reads<'_>,
    w: &mut Writes<'_>,
) -> Result<(), String> {
    in_prep(r, w)?;
    let id = r
        .map
        .structures()
        .find(structure)
        .ok_or("no such structure")?;
    if w.events.clear.iter().any(|c| c.structure == id) {
        return Err("no such structure".into());
    }
    let s = r.map.structure(id).expect("found above");
    own(s.side, side, "structure")?;
    w.economy.refund(r.content.structure(s.def).cost_of(s.area));
    w.events.clear.push(Clear { structure: id });
    Ok(())
}
