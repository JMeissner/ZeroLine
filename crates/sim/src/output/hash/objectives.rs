//! Hashing M10's state: the record and the mission's objective.

use crate::core::hash::Fnv1a;
use crate::forces::Side;
use crate::mission::Mission;

/// The record's counts, its moment count and its last moment.
pub(super) fn hash_record(h: &mut Fnv1a, record: &crate::record::Record) {
    use crate::record::Moment;
    let c = record.counts();
    for side in Side::BOTH {
        h.u32(c.start.get(side))
            .u32(c.bought.get(side))
            .u32(c.strikes.get(side));
    }
    h.u32(c.arrived)
        .u32(c.lost)
        .u32(c.retaken)
        .u32(c.blown)
        .u32(u32::try_from(record.moments().len()).unwrap_or(u32::MAX));
    let Some(last) = record.moments().last() else {
        return;
    };
    h.u32(last.tick);
    match last.moment {
        Moment::SectorTaken { sector, by } => h.u8(0).u16(sector.0).u8(by as u8),
        Moment::SquadBroke { side, unit, at } => {
            h.u8(1).u8(side as u8).u16(unit).f32(at.x).f32(at.y)
        }
        Moment::SquadDestroyed { side, unit, at } => {
            h.u8(2).u8(side as u8).u16(unit).f32(at.x).f32(at.y)
        }
        Moment::Massing { sector, at } => h.u8(3).u16(sector.0).f32(at.x).f32(at.y),
        Moment::Attacking { sector } => h.u8(4).u16(sector.0),
        Moment::Strike { side, ability, at } => {
            h.u8(5).u8(side as u8).u16(ability.0).f32(at.x).f32(at.y)
        }
        Moment::Wired { bridge, side } => h.u8(6).u16(bridge.0).u8(side as u8),
        Moment::Blown { bridge } => h.u8(7).u16(bridge.0),
        Moment::Wave { wave } => h.u8(8).u16(wave),
        Moment::Plays { tactic, why } => h.u8(9).u8(tactic as u8).u8(why as u8),
        Moment::Spent { sector } => h.u8(10).u16(sector.0),
        Moment::Shifted { from, to } => h.u8(11).u16(from.0).u16(to.0),
    };
}

/// The objective, if any: its kind, sectors, bridges, clock and score.
pub(super) fn hash_objective(h: &mut Fnv1a, mission: &Mission) {
    let Some(objective) = &mission.objective else {
        h.u8(0);
        return;
    };
    h.u8(1)
        .bytes(objective.kind.name().as_bytes())
        .u32(objective.seconds.0);
    for s in &objective.keep {
        h.u16(s.0);
    }
    h.u8(0xff);
    for b in objective.kind.bridges() {
        h.u16(b.0);
    }
    let (per, tiers) = (objective.score.per, objective.score.tiers);
    h.u32(per.held)
        .u32(per.retaken)
        .u32(per.kept)
        .u32(per.supplies)
        .u32(per.seconds_left)
        .u32(tiers.silver)
        .u32(tiers.gold)
        .u32(tiers.platinum)
        .u32(tiers.diamond);
}
