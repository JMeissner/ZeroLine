//! Orders: turns `Command`s into changes. The only writer of squad orders and zones, and
//! the only spender of the budget (through `Economy`). Everything else is requested from
//! the system that owns it: `StartAssault` from `mission`, `Deploy` and `Withdraw` from
//! `forces`, `Build` and `Clear` from `map::build`, `Demolish` from `map::demolish`.
//!
//! Every command that can't be applied comes back as `CommandRejected`, with a short reason
//! that names the thing; nothing fails silently, and nothing is spent. Checks run in this
//! order, so the reason is the one a player expects: phase, ownership, for sale, place,
//! budget.

mod command;
mod prep;
mod squads;
#[cfg(test)]
mod tests;

pub use command::{Command, Order, Place, PlayerId, ScheduledCommand, due};

use crate::content::{Content, Unit};
use crate::core::ids::DestructibleId;
use crate::core::math::Vec2;
use crate::economy::Economy;
use crate::forces::{Side, SquadOrder, SquadRef, Squads};
use crate::map::{DestructibleKind, DestructibleState, Map};
use crate::mission::{Mission, Phase};
use crate::output::PresentationEvent;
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
}

/// What `apply` writes: orders, zones and the budget directly; the rest as requests.
pub struct Writes<'a> {
    pub squads: &'a mut Squads,
    pub zones: &'a mut Zones,
    pub economy: &'a mut Economy,
    pub events: &'a mut Events,
}

/// Applies `commands` in order.
pub fn apply(commands: &[Command], r: &Reads<'_>, w: &mut Writes<'_>) {
    for command in commands {
        if let Err(reason) = apply_one(command, r, w) {
            w.events.out.push(PresentationEvent::CommandRejected {
                reason,
                command: command.clone(),
            });
        }
    }
}

fn apply_one(command: &Command, r: &Reads<'_>, w: &mut Writes<'_>) -> Result<(), String> {
    if command.player.0 >= PLAYERS {
        return Err(format!("unknown player {}", command.player.0));
    }
    // The slice's one player commands the mission's player side.
    let side = r.mission.player;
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
        Order::Deploy { unit, to } => prep::deploy(unit, to, side, r, w)?,
        Order::Send { squad, to } => squads::send(squad, to, side, r, w)?,
        Order::Withdraw { squad } => prep::withdraw(squad, side, r, w)?,
        Order::EraseZone { zone } => squads::erase_zone(zone, side, r, w)?,
        Order::Build {
            structure,
            at,
            turned,
        } => prep::build(structure, at, turned, side, r, w)?,
        Order::RemoveStructure { structure } => prep::remove_structure(structure, side, r, w)?,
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
