//! Buying during the assault (plan M24): a fresh squad for Supplies. It appears at its
//! side's base (`bases::source`) and goes where it's sent; a gun is towed to its point.
//! Checked in this order: phase, for sale, place, base, limit, cooldown, squads standing,
//! Supplies.

use crate::bases;
use crate::core::events::{Deploy, Spawn};
use crate::core::ids::UnitDefId;
use crate::core::math::Vec2;
use crate::forces::{Side, SquadOrder};
use crate::mission::Phase;
use crate::orders::prep::{sold, squads_standing, unit_within_limit};
use crate::orders::squads::{Target, check, settle};
use crate::orders::{Place, Reads, Writes, clock_text};

/// Buys a squad of `unit` and sends it to `to`.
pub(super) fn recruit(
    unit: UnitDefId,
    to: Place,
    side: Side,
    r: &Reads<'_>,
    w: &mut Writes<'_>,
) -> Result<(), String> {
    if !matches!(r.phase, Phase::Assault { .. }) {
        return Err("The assault hasn't started".into());
    }
    let def = sold(unit, r)?;
    let target = check(to, unit, side, false, r, w.zones)?;
    if let Target::Emplacement { at, .. } = target {
        clear_of_guns(at, unit, side, r, w)?;
    }
    let point = target.point(r, w.zones).ok_or("Nowhere to go")?;
    let class = r.content.class_of(unit);
    let from = bases::source(r.map, r.content, r.mission, side, class, point)?;
    unit_within_limit(unit, side, r, w)?;
    let cooling = w.supplies.cooling(side, unit, r.content, r.clock);
    if cooling.0 > 0 {
        return Err(format!("{} ready in {}", def.name, clock_text(cooling)));
    }
    let most = r.mission.supplies.max_squads.get(side);
    if squads_standing(side, w, |_| true) >= most as usize {
        return Err(format!("At most {most} squads at once"));
    }
    w.supplies.spend(side, def.cost)?;
    w.supplies.note_recruit(side, unit, r.clock);
    let order = settle(target, side, w.zones);
    w.events.deploy.push(Deploy {
        unit,
        side,
        order,
        from: Spawn::At {
            at: from,
            faces: point,
        },
    });
    Ok(())
}

/// Fails if an own gun stands, or is on its way, within a body's width of `at`: the new one
/// could never get onto its point.
fn clear_of_guns(
    at: Vec2,
    unit: UnitDefId,
    side: Side,
    r: &Reads<'_>,
    w: &Writes<'_>,
) -> Result<(), String> {
    let width = r.content.spacing_of(unit);
    let near = |order: SquadOrder| matches!(order, SquadOrder::Emplaced { at: other, .. } if (other - at).length() < width);
    let standing = w
        .squads
        .iter()
        .any(|(_, s)| s.side == side && near(s.order));
    let bought = w
        .events
        .deploy
        .iter()
        .any(|d| d.side == side && near(d.order));
    if standing || bought {
        return Err("A gun stands there".into());
    }
    Ok(())
}
