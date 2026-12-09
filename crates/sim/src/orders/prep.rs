//! Prep orders: buying and selling back squads and structures. Prep only; everything sold
//! back is refunded in full.

use crate::content::StructureKind;
use crate::core::events::{Build, Clear, Deploy, Withdraw};
use crate::core::grid::{Cell, CellRect};
use crate::core::ids::{StructureDefId, UnitDefId};
use crate::forces::{Side, SquadOrder, SquadRef};
use crate::map::{Footprint, Ground, StructureRef, StructureState};
use crate::orders::squads::{check, check_point, settle};
use crate::orders::{Layout, Place, Reads, Writes, in_prep, own};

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
    if def.mobility.emplaced() {
        return Err(format!("Place the {} facing a way", def.name));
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

/// Buys a structure and lays it out: a fixed shape as one piece, a line standing as pieces.
/// Paid for what its cells of length cost. All or nothing.
pub(super) fn build(
    structure: StructureDefId,
    layout: Layout,
    side: Side,
    r: &Reads<'_>,
    w: &mut Writes<'_>,
) -> Result<(), String> {
    in_prep(r, w)?;
    let (kind, footprint) = site(structure, layout, r)?;
    if !footprint
        .cells()
        .iter()
        .all(|&c| r.mission.can_deploy(cell_rect(c)))
    {
        return Err("Outside your deployment area".into());
    }
    clear_of(structure, &footprint, r, w)?;
    within_limit(structure, side, r, w)?;
    w.economy.spend(kind.cost_of(&footprint))?;
    for (piece, _) in kind.pieces(footprint) {
        w.events.build.push(Build {
            def: structure,
            side,
            footprint: piece,
            start: crate::core::events::StructureStart::Placed,
        });
    }
    Ok(())
}

/// The structure a request names and where it would stand, if the mission sells it and
/// every cell is on the map, clear of buildings and on ground it may stand on.
pub(super) fn site<'a>(
    structure: StructureDefId,
    layout: Layout,
    r: &Reads<'a>,
) -> Result<(&'a StructureKind, Footprint), String> {
    if structure.index() >= r.content.structures().count() {
        return Err(format!("no such structure: {}", structure.0));
    }
    let kind = r.content.structure(structure);
    if !r.mission.sells_structure(structure) {
        return Err(format!("{} isn't available here", kind.name));
    }
    Ok((kind, ground_site(kind, layout, r)?))
}

/// Where `kind` would stand, if every cell is on the map, clear of buildings and on ground
/// it may stand on (whether the mission sells it aside: a mission's assets).
pub(super) fn ground_site(
    kind: &StructureKind,
    layout: Layout,
    r: &Reads<'_>,
) -> Result<Footprint, String> {
    let footprint = match layout {
        Layout::Piece { at, turned } => kind.piece_at(at, turned)?,
        Layout::Line { from, to } => kind.line(from, to)?,
    };
    let (mw, mh) = (r.map.terrain.width(), r.map.terrain.height());
    let bounds = footprint.bounds();
    if bounds.max.x >= mw || bounds.max.y >= mh {
        return Err("Outside the map".into());
    }
    let ground = r.map.ground();
    let cells = footprint.cells();
    for &cell in &cells {
        if let Ground::Building(b) = *ground.get(cell) {
            return Err(format!("Overlaps {}", r.map.destructible(b).name));
        }
    }
    for &cell in &cells {
        // A structure there is the overlap check's to judge (`clear_of`).
        let under = r.map.bare_ground(cell);
        if !kind.allows(under) {
            return Err(format!("{} can't go on {}", kind.name, under.name()));
        }
    }
    Ok(footprint)
}

/// Whether `footprint` overlaps nothing standing (but what's sold back this tick) or bought
/// this tick. A line may share an end cell with a line of the same kind it continues.
pub(super) fn clear_of(
    structure: StructureDefId,
    footprint: &Footprint,
    r: &Reads<'_>,
    w: &Writes<'_>,
) -> Result<(), String> {
    let clearing = |id| w.events.clear.iter().any(|c: &Clear| c.structure == id);
    let blocks = |def: StructureDefId, other: &Footprint| {
        let shared = footprint.shared(other);
        let joined = def == structure && joins(footprint, other, &shared);
        !shared.is_empty() && !joined
    };
    let standing = r
        .map
        .structures()
        .iter()
        .find(|(id, s)| !clearing(*id) && blocks(s.def, &s.footprint))
        .map(|(_, s)| s.def);
    let bought = w
        .events
        .build
        .iter()
        .find(|b| blocks(b.def, &b.footprint))
        .map(|b| b.def);
    match standing.or(bought) {
        Some(def) => Err(format!("Overlaps {}", r.content.structure(def).name)),
        None => Ok(()),
    }
}

/// Fails if `side` already has as many of `structure` as the mission allows: built, sites
/// and bought this tick count; one sold back or given up this tick doesn't.
pub(super) fn within_limit(
    structure: StructureDefId,
    side: Side,
    r: &Reads<'_>,
    w: &Writes<'_>,
) -> Result<(), String> {
    let Some(most) = r.mission.limit(structure) else {
        return Ok(());
    };
    let clearing = |id| w.events.clear.iter().any(|c: &Clear| c.structure == id);
    let standing = r
        .map
        .structures()
        .iter()
        .filter(|(id, s)| s.def == structure && s.side == side && !clearing(*id))
        .count();
    let bought = w
        .events
        .build
        .iter()
        .filter(|b| b.def == structure && b.side == side)
        .count();
    if standing + bought >= most as usize {
        let name = &r.content.structure(structure).name;
        return Err(format!("{name} limit reached ({most})"));
    }
    Ok(())
}

/// Whether two lines that share `shared` only meet at a joint: an end of each on or next to
/// the other's, the cells they share all there (two lines leaving one cell at a slant may
/// both cross the cell beside it, and a drag may start a cell off the end it goes on from).
fn joins(new: &Footprint, other: &Footprint, shared: &[Cell]) -> bool {
    let (Some((a, b)), Some(_)) = (new.line_ends(), other.line_ends()) else {
        return false;
    };
    let theirs = other.cells();
    let (Some(&c), Some(&d)) = (theirs.first(), theirs.last()) else {
        return false;
    };
    let near = |p: Cell, q: Cell| p.x.abs_diff(q.x) <= 1 && p.y.abs_diff(q.y) <= 1;
    // Only the ends of the whole line count (a piece's inner end is the middle of a line).
    let line_end = |e: Cell| other.line_ends().is_some_and(|(f, t)| e == f || e == t);
    [a, b].into_iter().any(|mine| {
        [c, d]
            .into_iter()
            .filter(|&e| line_end(e) && near(mine, e))
            .any(|e| shared.iter().all(|&s| near(s, mine) || near(s, e)))
    })
}

fn cell_rect(c: Cell) -> CellRect {
    CellRect { min: c, max: c }
}

/// Sells an own structure back.
pub(super) fn remove_structure(
    structure: StructureRef,
    side: Side,
    r: &Reads<'_>,
    w: &mut Writes<'_>,
) -> Result<(), String> {
    let id = r
        .map
        .structures()
        .find(structure)
        .ok_or("no such structure")?;
    if w.events.clear.iter().any(|c| c.structure == id) {
        return Err("no such structure".into());
    }
    let s = r.map.structure(id).expect("found above");
    // In the assault, a site not built yet may be given up, for nothing back.
    if !crate::orders::prep_now(r, w) && matches!(s.state, StructureState::Site { .. }) {
        own(s.side, side, "structure")?;
        w.events.clear.push(Clear { structure: id });
        return Ok(());
    }
    in_prep(r, w)?;
    own(s.side, side, "structure")?;
    w.economy
        .refund(r.content.structure(s.def).cost_of(&s.footprint));
    w.events.clear.push(Clear { structure: id });
    Ok(())
}
