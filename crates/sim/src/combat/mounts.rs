//! Weapons that are set up before they fire (a mortar, `setUp`): the soldier who mans one
//! sets it up once he stands still, which takes his weapon's set-up time; moving packs it up
//! again. Each mount is a fact, the tick it's ready (`Combat`'s `mounts`); "setting up" and
//! "set up" are derived from it.

use slotmap::SecondaryMap;

use crate::combat::fire::{Field, mans_gun};
use crate::core::clock::Tick;
use crate::core::ids::AgentId;
use crate::forces::Agent;

/// Sets up, keeps or packs up `me`'s weapon, and says whether it's ready to fire: always for
/// a weapon that needs no setting up, for one that does only once it stands set up. A soldier
/// on the move, or one who doesn't man a gun of his served crew, has none set up.
pub(super) fn mount(
    mounts: &mut SecondaryMap<AgentId, Tick>,
    f: &Field<'_>,
    id: AgentId,
    me: &Agent,
) -> bool {
    let Some(squad) = f.forces.squads.get(me.squad) else {
        mounts.remove(id);
        return false;
    };
    let unit = f.content.unit(squad.unit);
    let set_up = f.content.weapon(unit.weapon).set_up;
    if set_up.0 == 0 {
        return true;
    }
    if me.moving() || !mans_gun(f, id, me, unit) {
        mounts.remove(id);
        return false;
    }
    let Some(entry) = mounts.entry(id) else {
        return false;
    };
    f.clock >= *entry.or_insert(f.clock + set_up)
}
