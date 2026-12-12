//! `useAbility` at a lift (plan M22): which squad it takes and where to. Checked in the order
//! a player asks: is it yours, can it ride at all, is it spoken for, is it here, does it fit,
//! can it stand where it's going.

use crate::abilities::Aimed;
use crate::abilities::largest::vehicle;
use crate::content::Ability;
use crate::core::math::Vec2;
use crate::forces::{Side, SquadRef};
use crate::orders::squads::check_point;
use crate::orders::{Reads, Writes, own};

/// What a lift of `squad` to `to` is aimed at: its pickup is where its soldiers' middle is
/// now. Or why it can't be flown, in words.
pub(super) fn aim(
    def: &Ability,
    squad: SquadRef,
    to: Vec2,
    side: Side,
    r: &Reads<'_>,
    w: &Writes<'_>,
) -> Result<Aimed, String> {
    let id = w.squads.find(squad).ok_or("no such squad")?;
    let s = w.squads.get(id).expect("found above");
    own(s.side, side, "squad")?;
    let unit = r.content.unit(s.unit);
    if vehicle(unit) || unit.mobility.emplaced() {
        return Err(format!("{} can't ride in a helicopter", unit.name));
    }
    let lifts = |t: Aimed| matches!(t, Aimed::Lift { squad, .. } if squad == id);
    let spoken_for = r.abilities.strikes().any(|(_, s)| lifts(s.target))
        || w.events.cast.iter().any(|c| lifts(c.target));
    if spoken_for {
        return Err(format!("{} already has a helicopter", unit.name));
    }
    if s.state.routed() {
        return Err(format!("{} is running", unit.name));
    }
    let Some(roster) = r.rosters.get(id) else {
        return Err(format!("{} isn't on the ground", unit.name));
    };
    let seats = def
        .carrier
        .map_or(0, |c| r.content.aircraft(c.aircraft).seats);
    if roster.members.len() > seats as usize {
        return Err(format!("{} doesn't fit: {seats} seats", unit.name));
    }
    if !to.is_finite() {
        return Err("Outside the map".into());
    }
    check_point(to, s.unit, false, r)?;
    Ok(Aimed::Lift {
        squad: id,
        from: roster.centroid,
        to,
    })
}
