//! Placing a setup's defense (plan M10, Decision 12): its zones, squads and structures go
//! through the same checks as the player's `deploy` and `build`, in the file's order (zones
//! first, then squads, then structures), and are paid for from the budget. A rejected entry
//! is a setup error that names it.

use crate::content::{StructureKind, StructureShape};
use crate::core::events::{Build, StructureStart};
use crate::core::grid::Cell;
use crate::forces::{Side, SquadOrder};
use crate::orders::{Layout, Place, Reads, Writes, prep, squads};
use crate::setup::{Defense, DefensePlace, DefenseStructure, FieldError};
use crate::zones::{Zone, ZoneRef};

/// Places `defense` for `side`: draws its zones and requests its squads (`Deploy`) and
/// structures (`Build`), paying for them. `forces::deploy` and `map::build` place them.
pub fn place_defense(
    defense: &Defense,
    side: Side,
    r: &Reads<'_>,
    w: &mut Writes<'_>,
) -> Result<(), FieldError> {
    let path = "start.defense";
    let mut zones = Vec::with_capacity(defense.zones.len());
    for (i, z) in defense.zones.iter().enumerate() {
        let field = format!("{path}.zones[{i}]");
        squads::shape(z.area, r).map_err(|p| FieldError::new(&field, p))?;
        if !r.mission.can_deploy(crate::map::cell_rect(z.area)) {
            return Err(FieldError::new(field, "Outside your deployment area"));
        }
        zones.push(w.zones.insert(Zone { side, area: z.area }));
    }
    for (i, s) in defense.squads.iter().enumerate() {
        let field = format!("{path}.squads[{i}]");
        let fail = |p: String| FieldError::new(&field, p);
        let unit = r
            .content
            .unit_id(&s.unit)
            .ok_or_else(|| fail(format!("unknown unit \"{}\"", s.unit)))?;
        let named = |name: &str| {
            r.map
                .destructible_named(name)
                .ok_or_else(|| fail(format!("nothing on the map is named \"{name}\"")))
        };
        match &s.to {
            DefensePlace::Zone { zone } => {
                let id = usize::try_from(*zone)
                    .ok()
                    .and_then(|z| zones.get(z))
                    .ok_or_else(|| fail(format!("the defense has no zone {zone}")))?;
                let to = Place::Zone {
                    zone: ZoneRef::of(*id),
                };
                prep::deploy(unit, to, side, r, w).map_err(fail)?;
            }
            DefensePlace::Building { building } => {
                let to = Place::Building {
                    building: named(building)?,
                };
                prep::deploy(unit, to, side, r, w).map_err(fail)?;
            }
            DefensePlace::Point { at } => {
                let order = SquadOrder::MoveTo { to: *at };
                prep::deploy_to(unit, order, side, r, w).map_err(fail)?;
            }
            DefensePlace::Assault { at } => {
                let order = SquadOrder::Assault { to: *at };
                prep::deploy_to(unit, order, side, r, w).map_err(fail)?;
            }
            DefensePlace::Wire { bridge } => {
                let order = SquadOrder::Wire {
                    bridge: named(bridge)?,
                };
                prep::deploy_to(unit, order, side, r, w).map_err(fail)?;
            }
            DefensePlace::Emplacement { at, toward } => {
                let to = Place::Emplacement {
                    at: *at,
                    toward: *toward,
                };
                prep::deploy(unit, to, side, r, w).map_err(fail)?;
            }
        }
    }
    for (i, s) in defense.structures.iter().enumerate() {
        let field = format!("{path}.structures[{i}]");
        let def = r.content.structure_id(s.structure()).ok_or_else(|| {
            FieldError::new(&field, format!("unknown structure \"{}\"", s.structure()))
        })?;
        let layout = layout(r.content.structure(def), s).map_err(|p| FieldError::new(&field, p))?;
        prep::build(def, layout, side, r, w).map_err(|p| FieldError::new(&field, p))?;
    }
    Ok(())
}

/// Places a mission's assets for `side` (plan M15, Decision 9): free, anywhere on the map,
/// through the defense's checks of the ground and of what stands there. `map::build`
/// places them.
pub fn place_assets(
    assets: &[DefenseStructure],
    side: Side,
    r: &Reads<'_>,
    w: &mut Writes<'_>,
) -> Result<(), FieldError> {
    let path = format!("abilities.{}.assets", side.name());
    for (i, s) in assets.iter().enumerate() {
        let field = format!("{path}[{i}]");
        let fail = |p: String| FieldError::new(&field, p);
        let def = r
            .content
            .structure_id(s.structure())
            .ok_or_else(|| fail(format!("unknown structure \"{}\"", s.structure())))?;
        let kind = r.content.structure(def);
        let at = layout(kind, s).map_err(fail)?;
        let footprint = prep::ground_site(kind, at, r.map).map_err(fail)?;
        prep::clear_of(def, &footprint, r, w).map_err(fail)?;
        for (piece, _) in kind.pieces(footprint) {
            w.events.build.push(Build {
                def,
                side,
                footprint: piece,
                start: StructureStart::Placed,
            });
        }
    }
    Ok(())
}

/// How a defense entry lays its structure out. An older line written as a piece runs along
/// x from `at` (along y when turned), `length` cells long (its default without one).
fn layout(kind: &StructureKind, s: &DefenseStructure) -> Result<Layout, String> {
    match (s, kind.shape) {
        (DefenseStructure::Line(l), _) => Ok(Layout::Line {
            from: l.from,
            to: l.to,
        }),
        (DefenseStructure::Piece(p), StructureShape::Fixed { .. }) => match p.length {
            Some(_) => Err(format!("{} has a fixed size", kind.name)),
            None => Ok(Layout::Piece {
                at: p.at,
                turned: p.turned,
            }),
        },
        (DefenseStructure::Piece(p), StructureShape::Line { length }) => {
            let along = p.length.unwrap_or(length.default).max(1) - 1;
            let to = if p.turned {
                Cell {
                    x: p.at.x,
                    y: p.at.y + along,
                }
            } else {
                Cell {
                    x: p.at.x + along,
                    y: p.at.y,
                }
            };
            Ok(Layout::Line { from: p.at, to })
        }
    }
}
