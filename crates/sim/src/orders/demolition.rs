//! Orders for demolition (plan M10, Decisions 4 and 5): `wire` sends engineers to a bridge,
//! `blow` destroys a bridge the side has wired.

use crate::content::Content;
use crate::core::events::Demolish;
use crate::core::ids::{DestructibleId, UnitDefId};
use crate::forces::{Side, SquadOrder, SquadRef};
use crate::map::{DestructibleKind, DestructibleState, Map};
use crate::mission::Phase;
use crate::orders::{Reads, Writes, own};

/// Sends an own squad of a unit that wires to `bridge`, in either phase.
pub(super) fn wire(
    squad: SquadRef,
    bridge: DestructibleId,
    side: Side,
    r: &Reads<'_>,
    w: &mut Writes<'_>,
) -> Result<(), String> {
    let id = w.squads.find(squad).ok_or("no such squad")?;
    let s = *w.squads.get(id).expect("found above");
    own(s.side, side, "squad")?;
    can_wire(r.content, s.unit, bridge, r.map)?;
    w.squads.get_mut(id).expect("found above").order = SquadOrder::Wire { bridge };
    Ok(())
}

/// Whether a squad of `unit` may be sent to wire `bridge`: the unit wires, and the bridge is
/// a bridge, standing.
pub fn can_wire(
    content: &Content,
    unit: UnitDefId,
    bridge: DestructibleId,
    map: &Map,
) -> Result<(), String> {
    let u = content.unit(unit);
    if !u.wires {
        let wirer = content
            .units()
            .find(|(_, u)| u.wires)
            .map_or("Engineers", |(_, u)| u.name.as_str());
        return Err(format!("{wirer} can wire bridges, {} can't", u.name));
    }
    standing_bridge(bridge, map, "wired")?;
    Ok(())
}

/// Blows `bridge`, which `side` has wired: `map::demolish` destroys it next.
pub(super) fn blow(
    bridge: DestructibleId,
    side: Side,
    r: &Reads<'_>,
    w: &mut Writes<'_>,
) -> Result<(), String> {
    if r.phase == Phase::Prep || !w.events.start_assault.is_empty() {
        return Err("The assault hasn't started".into());
    }
    let name = standing_bridge(bridge, r.map, "blown")?;
    if w.events.demolish.iter().any(|q| q.target == bridge) {
        return Err(format!("{name} is already down"));
    }
    let rules = r.content.combat().wire;
    if !r.charges.wired(side, bridge, &rules) {
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)] // 0–100
        let done = (r.charges.progress(side, bridge, &rules) * 100.0) as u32;
        return Err(format!("{name} isn't wired yet: {done}%"));
    }
    w.events.demolish.push(Demolish { target: bridge });
    Ok(())
}

/// The name of `bridge` if it's a bridge and standing; `what` is what the order does to it.
fn standing_bridge<'a>(
    bridge: DestructibleId,
    map: &'a Map,
    what: &str,
) -> Result<&'a str, String> {
    let d = map
        .find_destructible(bridge)
        .ok_or_else(|| format!("no such bridge: {}", bridge.0))?;
    if d.kind != DestructibleKind::Bridge {
        return Err(format!("Only bridges can be {what}"));
    }
    if d.state == DestructibleState::Destroyed {
        return Err(format!("{} is already down", d.name));
    }
    Ok(&d.name)
}
