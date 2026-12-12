//! Orders: turns `Command`s into changes. The only writer of squad orders and zones, and
//! the only one that pays with `Supplies` (the budget, in prep). Everything else is requested from
//! the system that owns it: `StartAssault` from `mission`, `Deploy` and `Withdraw` from
//! `forces`, `Build` and `Clear` from `map::build`, `Demolish` from `map::demolish` (a
//! debug demolition, or a `blow` of a wired bridge), `Cast` from `abilities` (which sets
//! the cooldown). Once the battle is resolved, it rejects everything: `The battle is over`.
//!
//! Every command that can't be applied comes back as `CommandRejected`, with a short reason
//! that names the thing; nothing fails silently, and nothing is spent. Checks run in this
//! order, so the reason is the one a player expects: phase, ownership, for sale, place,
//! budget.
//!
//! `apply` runs once per side (plan M8, Decision 4): for the player's commands as the
//! mission's player side, then for the enemy commander's as the other side. The same checks
//! hold for both; a command of the commander's that fails is a bug in its doctrine and comes
//! back as `CommanderRejected`.

mod abilities;
mod command;
mod construct;
mod defense;
mod demolition;
mod lift;
mod prep;
mod recruit;
mod squads;
#[cfg(test)]
mod tests;
mod zones;

pub use command::{Command, Layout, Order, Place, PlayerId, ScheduledCommand, Target, due};
pub use defense::{place_assets, place_defense};
pub use demolition::can_wire;
pub use prep::ground_site;

use crate::abilities::Abilities;
use crate::content::{Content, Unit};
use crate::core::clock::{Duration, TICKS_PER_SECOND, Tick};
use crate::core::ids::DestructibleId;
use crate::core::math::Scalar;
use crate::core::math::Vec2;
use crate::demolition::Charges;
use crate::forces::{Rosters, Side, SquadOrder, SquadRef, Squads};
use crate::map::{DestructibleKind, DestructibleState, Map};
use crate::mission::{Mission, Phase};
use crate::output::PresentationEvent;
use crate::supplies::Supplies;
use crate::territory::Territory;
use crate::world::Events;
use crate::zones::Zones;

/// How many players there are. The slice has one.
const PLAYERS: u8 = 1;

/// What `apply` reads.
pub struct Reads<'a> {
    pub content: &'a Content,
    pub map: &'a Map,
    pub mission: &'a Mission,
    pub phase: Phase,
    /// The cooldowns (read-only: `abilities::run` sets them).
    pub abilities: &'a Abilities,
    /// The attacker's momentum (it shortens the attacker's cooldowns).
    pub momentum: Scalar,
    /// The work on each bridge (read-only: `demolition::wire` counts it).
    pub charges: &'a Charges,
    pub clock: Tick,
    /// Where each squad's soldiers are, as of last tick: a lift picks them up there.
    pub rosters: &'a Rosters,
    /// Who holds each sector: engineers don't build on the enemy's.
    pub territory: &'a Territory,
}

/// What `apply` writes: orders, zones and Supplies directly; the rest as requests.
pub struct Writes<'a> {
    pub squads: &'a mut Squads,
    pub zones: &'a mut Zones,
    pub supplies: &'a mut Supplies,
    pub events: &'a mut Events,
}

/// Applies `commands` in order, as `side`'s: the player's (the mission's player side) or the
/// enemy commander's (the other side).
pub fn apply(commands: &[Command], side: Side, r: &Reads<'_>, w: &mut Writes<'_>) {
    for command in commands {
        if let Err(reason) = apply_one(command, side, r, w) {
            let command = command.clone();
            w.events.out.push(if side == r.mission.player {
                PresentationEvent::CommandRejected { reason, command }
            } else {
                PresentationEvent::CommanderRejected { reason, command }
            });
        }
    }
}

fn apply_one(
    command: &Command,
    side: Side,
    r: &Reads<'_>,
    w: &mut Writes<'_>,
) -> Result<(), String> {
    if command.player.0 >= PLAYERS {
        return Err(format!("unknown player {}", command.player.0));
    }
    if r.phase.resolved() {
        return Err("The battle is over".into());
    }
    movable(&command.order, r, w)?;
    match command.order {
        Order::DebugMoveSquad { squad, to } => {
            move_to(squad, to, r, w.squads, |to| SquadOrder::MoveTo { to })?;
        }
        Order::DebugAssault { squad, to } => {
            move_to(squad, to, r, w.squads, |to| SquadOrder::Assault { to })?;
        }
        Order::DebugGarrison { squad, building } => {
            let id = w.squads.find(squad).ok_or("no such squad")?;
            let squad = w.squads.get_mut(id).expect("found above");
            can_garrison(r.content.unit(squad.unit), building, r.map)?;
            squad.order = SquadOrder::Garrison { building };
        }
        Order::DebugDemolish { target } => {
            let d = r
                .map
                .find_destructible(target)
                .ok_or_else(|| format!("no such destructible: {}", target.0))?;
            let requested = w.events.demolish.iter().any(|q| q.target == target);
            if d.state == DestructibleState::Destroyed || requested {
                return Err(format!("{} is already destroyed", d.name));
            }
            w.events
                .demolish
                .push(crate::core::events::Demolish { target });
        }
        Order::Advance { squad, to } => {
            squads::advance(squad, to, side, r, w, |to| SquadOrder::MoveTo { to })?;
        }
        Order::Assault { squad, to } => {
            squads::advance(squad, to, side, r, w, |to| SquadOrder::Assault { to })?;
        }
        Order::Deploy { unit, to } => prep::deploy(unit, to, side, r, w)?,
        Order::Recruit { unit, to } => recruit::recruit(unit, to, side, r, w)?,
        Order::Send { squad, to } => squads::send(squad, to, side, r, w)?,
        Order::Withdraw { squad } => prep::withdraw(squad, side, r, w)?,
        Order::EraseZone { zone } => zones::erase_zone(zone, side, r, w)?,
        Order::Relocate {
            squad,
            to,
            approach,
        } => zones::relocate(squad, to, approach, side, r, w)?,
        Order::Build { structure, layout } => prep::build(structure, layout, side, r, w)?,
        Order::RemoveStructure { structure } => prep::remove_structure(structure, side, r, w)?,
        Order::Construct {
            squad,
            structure,
            layout,
        } => construct::construct(squad, structure, layout, side, r, w)?,
        Order::Work { squad, site } => construct::work(squad, site, side, r, w)?,
        Order::UseAbility { ability, target } => {
            abilities::use_ability(ability, target, side, r, w)?;
        }
        Order::Wire { squad, bridge } => demolition::wire(squad, bridge, side, r, w)?,
        Order::Blow { bridge } => demolition::blow(bridge, side, r, w)?,
        Order::StartAssault => {
            in_prep(r, w)?;
            w.events
                .start_assault
                .push(crate::core::events::StartAssault);
        }
    }
    Ok(())
}

/// Whether it's still prep: the phase says so, and no command before this one in the same
/// tick started the assault.
fn prep_now(r: &Reads<'_>, w: &Writes<'_>) -> bool {
    r.phase == Phase::Prep && w.events.start_assault.is_empty()
}

/// Fails with the phase reason unless it's prep.
fn in_prep(r: &Reads<'_>, w: &Writes<'_>) -> Result<(), String> {
    if prep_now(r, w) {
        Ok(())
    } else {
        Err("The assault has started".into())
    }
}

/// Fails unless `side` is the player's.
fn own(side: Side, player: Side, what: &str) -> Result<(), String> {
    if side == player {
        Ok(())
    } else {
        Err(format!("Not your {what}"))
    }
}

/// Fails if `order` would move an emplaced squad: an AT gun never moves once placed (only
/// selling it back in prep takes it away).
fn movable(order: &Order, r: &Reads<'_>, w: &Writes<'_>) -> Result<(), String> {
    let squad = match *order {
        Order::DebugMoveSquad { squad, .. }
        | Order::DebugAssault { squad, .. }
        | Order::DebugGarrison { squad, .. }
        | Order::Advance { squad, .. }
        | Order::Assault { squad, .. }
        | Order::Send { squad, .. }
        | Order::Relocate { squad, .. }
        | Order::Construct { squad, .. }
        | Order::Work { squad, .. }
        | Order::Wire { squad, .. } => squad,
        Order::DebugDemolish { .. }
        | Order::Deploy { .. }
        | Order::Recruit { .. }
        | Order::Withdraw { .. }
        | Order::EraseZone { .. }
        | Order::Build { .. }
        | Order::RemoveStructure { .. }
        | Order::UseAbility { .. }
        | Order::Blow { .. }
        | Order::StartAssault => return Ok(()),
    };
    let Some(s) = w.squads.find(squad).and_then(|id| w.squads.get(id)) else {
        return Ok(()); // the order itself says there's no such squad
    };
    let unit = r.content.unit(s.unit);
    if unit.mobility.emplaced() {
        return Err(format!("{} can't move", unit.name));
    }
    Ok(())
}

/// Orders `squad` to a point: `to` must be on ground its class can enter.
fn move_to(
    squad: SquadRef,
    to: Vec2,
    r: &Reads<'_>,
    squads: &mut Squads,
    order: impl FnOnce(Vec2) -> SquadOrder,
) -> Result<(), String> {
    let id = squads.find(squad).ok_or("no such squad")?;
    let kind = r
        .map
        .ground_kind_at(to)
        .ok_or("the target is outside the map")?;
    let squad = squads.get_mut(id).expect("found above");
    let unit = r.content.unit(squad.unit);
    if !r.content.class(unit.movement).passable(kind) {
        return Err(format!("{} can't go there: {}", unit.name, kind.name()));
    }
    squad.order = order(to);
    Ok(())
}

/// Whether `unit` may be ordered into `building`: it must be a standing building, and the
/// unit one that garrisons. A full building, or one the enemy holds, is fine: the soldiers
/// who find no seat wait outside.
pub fn can_garrison(unit: &Unit, building: DestructibleId, map: &Map) -> Result<(), String> {
    let d = map
        .find_destructible(building)
        .ok_or_else(|| format!("no such building: {}", building.0))?;
    if !matches!(d.kind, DestructibleKind::Building { .. }) {
        return Err(format!("{} is not a building", d.name));
    }
    if d.state == DestructibleState::Destroyed {
        return Err(format!("{} is destroyed", d.name));
    }
    if !unit.garrison {
        return Err(format!("{} can't garrison", unit.name));
    }
    Ok(())
}

/// `m:ss`, rounded up to the second.
fn clock_text(d: Duration) -> String {
    let seconds = d.0.div_ceil(TICKS_PER_SECOND);
    format!("{}:{:02}", seconds / 60, seconds % 60)
}
