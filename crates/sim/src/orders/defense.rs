//! Placing a setup's defense (plan M10, Decision 12): its zones, squads and structures go
//! through the same checks as the player's `deploy` and `build`, in the file's order (zones
//! first, then squads, then structures), and are paid for from the budget. A rejected entry
//! is a setup error that names it.

use crate::forces::{Side, SquadOrder};
use crate::orders::{Place, Reads, Writes, prep, squads};
use crate::setup::{Defense, DefensePlace, FieldError};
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
        }
    }
    for (i, s) in defense.structures.iter().enumerate() {
        let field = format!("{path}.structures[{i}]");
        let def = r.content.structure_id(&s.structure).ok_or_else(|| {
            FieldError::new(&field, format!("unknown structure \"{}\"", s.structure))
        })?;
        prep::build(def, s.at, s.turned, s.length, side, r, w)
            .map_err(|p| FieldError::new(&field, p))?;
    }
    Ok(())
}
