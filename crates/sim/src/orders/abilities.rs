//! `useAbility` (plan M9, Decision 6): the same order for both sides. Checked in this
//! order, so the reason is the one a player expects: phase, ownership, target shape, place,
//! readiness, points. There's no sight or range check: firing into the fog is allowed.

use crate::abilities::cooldown;
use crate::content::TargetDef;
use crate::core::clock::{Duration, TICKS_PER_SECOND};
use crate::core::events::Cast;
use crate::core::ids::AbilityDefId;
use crate::forces::Side;
use crate::mission::Phase;
use crate::orders::{Reads, Target, Writes};

/// The shortest drag that gives a line a heading, m.
const HEADING: f32 = 0.5;

pub(super) fn use_ability(
    ability: AbilityDefId,
    target: Target,
    side: Side,
    r: &Reads<'_>,
    w: &mut Writes<'_>,
) -> Result<(), String> {
    if !matches!(r.phase, Phase::Assault { .. }) {
        return Err("The assault hasn't started".into());
    }
    if ability.index() >= r.content.abilities().count() {
        return Err(format!("no such ability: {}", ability.0));
    }
    let def = r.content.ability(ability);
    if !r.mission.grants(side, ability) {
        return Err(format!("You don't have {}", def.name));
    }
    let at = match (def.target, target) {
        (TargetDef::Area { .. }, Target::Point { at }) => at,
        (TargetDef::Line { .. }, Target::Line { from, .. }) => from,
        (TargetDef::Area { .. }, Target::Line { .. }) => {
            return Err(format!("{} needs a point", def.name));
        }
        (TargetDef::Line { .. }, Target::Point { .. }) => {
            return Err(format!("{} needs a line", def.name));
        }
    };
    if !at.is_finite() || r.map.cell_at(at).is_none() {
        return Err("Outside the map".into());
    }
    if let Target::Line { from, toward } = target
        && !(toward.is_finite() && (toward - from).length() >= HEADING)
    {
        return Err(format!("Drag to aim {}", def.name));
    }
    let queued = w
        .events
        .cast
        .iter()
        .any(|c| c.side == side && c.ability == ability);
    let wait = if queued {
        cooldown(r.content, ability, side, r.momentum)
    } else {
        r.abilities.ready_in(side, ability, r.clock)
    };
    if wait.0 > 0 {
        return Err(format!("{} ready in {}", def.name, clock_text(wait)));
    }
    w.economy.spend_points(side, def.cost)?;
    w.events.cast.push(Cast {
        side,
        ability,
        target,
    });
    Ok(())
}

/// `m:ss`, rounded up to the second.
fn clock_text(d: Duration) -> String {
    let seconds = d.0.div_ceil(TICKS_PER_SECOND);
    format!("{}:{:02}", seconds / 60, seconds % 60)
}
