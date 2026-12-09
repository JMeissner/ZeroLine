//! Building during the assault: engineers lay a line (or a fixed shape that can be built
//! then, an AT minefield) out and build it cell by cell, for free (time and risk are the
//! price). `construction::work` counts their work; `map::build` raises
//! the cells as it's done.

use crate::core::events::{Build, StructureStart};
use crate::core::ids::StructureDefId;
use crate::forces::{Side, SquadOrder, SquadRef};
use crate::map::{StructureRef, StructureState};
use crate::mission::Phase;
use crate::orders::{Layout, Reads, Writes, own, prep};

/// Lays out a line or a piece of `structure` for an own squad of engineers to build, and
/// sends them to it. Only in the assault, only what can be built then (it has `work`), never
/// on ground the enemy holds; the same checks of the ground and of what stands there as in
/// prep.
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
    if kind.work.is_none() {
        return Err(format!("{} can't be built now", kind.name));
    }
    let (from, to) = footprint.ends();
    let held = |c| {
        let sector = r.map.sectors.sector_at(r.map.cell_center(c));
        r.territory.holder(sector) == side.other()
    };
    if footprint.cells().into_iter().any(held) {
        return Err("The enemy holds that ground".into());
    }
    prep::clear_of(structure, &footprint, r, w)?;
    prep::within_limit(structure, side, r, w)?;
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
    let StructureState::Site { .. } = structure.state else {
        return Err("It's built already".into());
    };
    let (from, to) = structure.footprint.ends();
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
