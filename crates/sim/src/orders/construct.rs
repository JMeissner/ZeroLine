//! Building during the assault: engineers lay a line out and build it cell by cell, for free
//! (time and risk are the price). `construction::work` counts their work; `map::build` raises
//! the cells as it's done.

use crate::content::StructureShape;
use crate::core::events::{Build, StructureStart};
use crate::core::ids::StructureDefId;
use crate::forces::{Side, SquadOrder, SquadRef};
use crate::map::{StructureRef, StructureState};
use crate::mission::Phase;
use crate::orders::{Layout, Reads, Writes, own, prep};

/// Lays out a line of `structure` for an own squad of engineers to build, and sends them to
/// it. Only in the assault, only a line that can be built then, never on ground the enemy
/// holds; the same checks of the ground and of what stands there as in prep.
pub(super) fn construct(
    squad: SquadRef,
    structure: StructureDefId,
    layout: Layout,
    side: Side,
    r: &Reads<'_>,
    w: &mut Writes<'_>,
) -> Result<(), String> {
    in_assault(r)?;
    let id = w.squads.find(squad).ok_or("no such squad")?;
    let s = w.squads.get(id).expect("found above");
    own(s.side, side, "squad")?;
    let unit = r.content.unit(s.unit);
    if !unit.builds {
        return Err(format!("{} can't build", unit.name));
    }
    let (kind, footprint) = prep::site(structure, layout, r)?;
    let (StructureShape::Line { .. }, Some(_), Some((from, to))) =
        (kind.shape, kind.work, footprint.line_ends())
    else {
        return Err(format!("{} can't be built now", kind.name));
    };
    let held = |c| {
        let sector = r.map.sectors.sector_at(r.map.cell_center(c));
        r.territory.holder(sector) == side.other()
    };
    if footprint.cells().into_iter().any(held) {
        return Err("The enemy holds that ground".into());
    }
    prep::clear_of(structure, &footprint, r, w)?;
    for (piece, _) in kind.pieces(footprint) {
        w.events.build.push(Build {
            def: structure,
            side,
            footprint: piece,
            start: StructureStart::Site,
        });
    }
    w.squads.get_mut(id).expect("found above").order = SquadOrder::Construct { from, to };
    Ok(())
}

/// Sends an own squad of engineers to build on at an own site (the whole line it's part of).
pub(super) fn work(
    squad: SquadRef,
    target: StructureRef,
    side: Side,
    r: &Reads<'_>,
    w: &mut Writes<'_>,
) -> Result<(), String> {
    in_assault(r)?;
    let id = w.squads.find(squad).ok_or("no such squad")?;
    let s = w.squads.get(id).expect("found above");
    own(s.side, side, "squad")?;
    let unit = r.content.unit(s.unit);
    if !unit.builds {
        return Err(format!("{} can't build", unit.name));
    }
    let structure = r
        .map
        .structures()
        .find(target)
        .and_then(|sid| r.map.structure(sid))
        .ok_or("no such structure")?;
    own(structure.side, side, "structure")?;
    let (StructureState::Site { .. }, Some((from, to))) =
        (structure.state, structure.footprint.line_ends())
    else {
        return Err("It's built already".into());
    };
    w.squads.get_mut(id).expect("found above").order = SquadOrder::Construct { from, to };
    Ok(())
}

fn in_assault(r: &Reads<'_>) -> Result<(), String> {
    if matches!(r.phase, Phase::Assault { .. }) {
        Ok(())
    } else {
        Err("Build in prep with the budget; engineers build in the assault".into())
    }
}
