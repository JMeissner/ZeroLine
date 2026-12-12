//! The state hash, for native-vs-WASM determinism checks.

use crate::behavior::{SquadState, Stance};
use crate::combat::Aim;
use crate::content::{
    Calibre, Content, Look, Picks, Prefers, Stand, StructureEffect, StructureShape,
};
use crate::core::hash::Fnv1a;
use crate::core::ids::FrontId;
use crate::forces::{Side, SquadOrder, SquadRef};
use crate::map::{DestructibleKind, DestructibleState, Footprint, GroundKind, Map, StructureState};
use crate::mission::{CommanderKind, FrontState, Mission, Phase, Until, WaveGroup, Waves};
use crate::objectives::{LossReason, Outcome};
use crate::territory::Rally;
use crate::world::World;

mod abilities;
mod air;
mod commander;
mod guns;
mod objectives;
mod supplies;
use crate::zones::ZoneRef;

/// A hash of the full simulation state, for native-vs-WASM determinism checks.
/// Derived stores (the spatial hash, rosters, the ground and sight grids, flow fields,
/// squad statuses, occupancy) are left out; everything they come from is in, and so are the
/// fog and its muzzle flashes, the aims and the shells in the air, the squads' states and morale and the stances, which depend on earlier
/// ticks; and the phase, each side's Supplies, the zones, the structures, each sector's control, the
/// momentum and the wave clock, and the enemy commander (its rng, its push, its picture);
/// the strikes in flight, the cooldowns and the effects; each
/// side's work on each bridge, and the record (its counts, how many moments, the last one).
/// Presence and crossable borders are derived and left out.
/// The map, the content and the mission are in too, so the tick-0 hash catches a file that
/// loads differently.
pub fn state_hash(w: &World) -> u64 {
    let mut h = Fnv1a::default();
    let (state, inc) = w.rng.fingerprint();
    h.u32(w.clock.0).u64(state).u64(inc);
    hash_content(&mut h, &w.content);
    hash_map(&mut h, &w.map);
    hash_mission(&mut h, &w.mission);
    hash_prep(&mut h, w);
    for c in w.territory.controls() {
        h.u8(c.holder as u8).u32(c.since.0).f32(c.capture);
    }
    h.f32(w.territory.momentum());
    match w.waves {
        Waves::Coming { next, progress } => h.u8(0).u16(next).f32(progress),
        Waves::Done => h.u8(1),
    };
    for front in w.fronts.states() {
        match front {
            FrontState::Closed { held } => {
                h.u8(0).u32(u32::try_from(held.len()).unwrap_or(u32::MAX));
                for g in held {
                    hash_wave_group(&mut h, g);
                }
            }
            FrontState::Open => {
                h.u8(1);
            }
        }
    }
    commander::hash_commander(&mut h, &w.commander);
    abilities::hash_state(&mut h, w);
    air::hash_state(&mut h, w);
    for (_, work) in w.charges.all() {
        for d in work {
            h.u32(d.0);
        }
    }
    objectives::hash_record(&mut h, &w.record);
    hash_squads(&mut h, w);
    for (id, a) in w.forces.agents.iter() {
        let squad = SquadRef::of(a.squad);
        h.u64(id_bits(id))
            .u32(squad.index)
            .u32(squad.version)
            .f32(a.prev_pos.x)
            .f32(a.prev_pos.y)
            .f32(a.pos.x)
            .f32(a.pos.y)
            .f32(a.heading)
            .f32(a.desired.x)
            .f32(a.desired.y)
            .f32(a.health)
            .f32(a.suppression);
    }
    for (id, aim) in w.combat.aims() {
        h.u64(id_bits(id));
        match *aim {
            Aim::Searching { next_scan } => h.u8(0).u32(next_scan.0),
            Aim::Engaging { target, next_shot } => h.u8(1).u64(id_bits(target)).u32(next_shot.0),
            Aim::Tracking {
                aircraft,
                next_shot,
            } => h
                .u8(2)
                .u64(slotmap::Key::data(&aircraft).as_ffi())
                .u32(next_shot.0),
        };
    }
    for (id, candidates) in w.combat.all_candidates() {
        h.u32(SquadRef::of(id).index);
        for &c in candidates {
            h.u32(SquadRef::of(c).index).u32(SquadRef::of(c).version);
        }
    }
    guns::hash_shells(&mut h, &w.combat);
    for side in [Side::Defender, Side::Attacker] {
        let fog = w.vision.fog(side);
        for &word in fog.current.words().iter().chain(fog.next.words()) {
            h.u32(word);
        }
        let flashes = w.vision.flashes(side);
        h.u32(u32::try_from(flashes.len()).expect("fewer flashes than sight cells"));
        for (&cell, ends_at) in flashes {
            h.u32(cell);
            h.u32(ends_at.0);
        }
    }
    h.finish()
}

fn hash_content(h: &mut Fnv1a, content: &Content) {
    for (_, u) in content.units() {
        h.bytes(u.id.as_bytes())
            .u32(u.squad_size)
            .f32(u.speed)
            .u8(u.movement.0)
            .f32(u.radius)
            .f32(u.health)
            .u8(u.armor)
            .f32(u.sight)
            .u16(u.weapon.0)
            .f32(u.nerve)
            .f32(u.cover_search)
            .u8(u8::from(u.garrison))
            .u8(u8::from(u.wires))
            .u8(u8::from(u.builds))
            .u32(u.cost)
            .u32(u.recruit_cooldown.0);
        guns::hash_mobility(h, u.mobility);
        guns::hash_crew(h, u.crew);
    }
    hash_structure_defs(h, content);
    let c = content.combat();
    h.f32(c.sight.short);
    for kind in GroundKind::ALL {
        h.u8(c.sight.of(kind) as u8).f32(c.blast_cover(kind));
        for calibre in Calibre::ALL {
            h.f32(c.cover(kind, calibre));
        }
    }
    h.f32(c.hill.sight)
        .f32(c.hill.range)
        .f32(c.suppression.recovery)
        .f32(c.suppression.accuracy)
        .f32(c.suppression.fire_rate)
        .f32(c.suppression.speed)
        .f32(c.suppression.suppressed)
        .f32(c.suppression.pinned)
        .f32(c.suppression.prone_cover)
        .f32(c.moving_accuracy)
        .u32(c.scan.0)
        .f32(c.demolition.damage)
        .f32(c.demolition.suppression)
        .f32(c.demolition.margin)
        .u32(c.wire.work.0)
        .f32(c.wire.reach)
        .f32(c.build.reach);
    for (_, c) in content.classes() {
        h.bytes(c.id.as_bytes()).f32(c.turn_rate).f32(c.hold_speed);
        for kind in GroundKind::ALL {
            match c.cost(kind) {
                Some(f) => h.f32(f),
                None => h.u8(0xff),
            };
        }
    }
    let s = content.steering();
    h.f32(s.separation_gap)
        .f32(s.separation_strength)
        .f32(s.spacing)
        .u32(s.lookahead)
        .f32(s.wade_speed);
    let b = content.behavior();
    h.f32(b.casualty)
        .f32(b.suppression)
        .f32(b.recovery)
        .f32(b.calm)
        .f32(b.garrison)
        .f32(b.cascade.radius)
        .f32(b.cascade.shock)
        .f32(b.fall_back)
        .u32(b.fall_back_for.0)
        .f32(b.breaks)
        .u32(b.rout_for.0)
        .f32(b.rout_speed)
        .f32(b.rally)
        .f32(b.contact_suppression)
        .u32(b.contact_memory.0)
        .f32(b.cover_distance)
        .u32(b.out_of_contact_every)
        .f32(b.out_of_contact_margin);
    let territory = content.territory();
    h.f32(territory.capture_rate)
        .u32(territory.capture_soldiers)
        .f32(territory.outnumber)
        .f32(territory.capture_decay)
        .u32(territory.establish.0)
        .f32(territory.supplied)
        .f32(territory.cut)
        .f32(territory.momentum_taken)
        .f32(territory.momentum_retaken)
        .f32(territory.momentum_decay)
        .f32(territory.wave_speedup);
    for (_, doctrine) in content.doctrines() {
        commander::hash_doctrine(h, doctrine);
    }
    abilities::hash_defs(h, content);
}

fn hash_map(h: &mut Fnv1a, map: &Map) {
    h.u32(map.terrain.width())
        .u32(map.terrain.height())
        .f32(map.cell_size());
    for &t in map.terrain.as_slice() {
        h.u8(t as u8);
    }
    for id in map.sectors.grid().as_slice() {
        h.u16(id.0);
    }
    for d in map.destructibles() {
        h.u32(d.area.min.x)
            .u32(d.area.min.y)
            .u32(d.area.max.x)
            .u32(d.area.max.y);
        if let DestructibleKind::Building { capacity } = d.kind {
            h.u32(capacity);
        }
        match d.state {
            DestructibleState::Intact { hp } => h.u8(0).f32(hp),
            DestructibleState::Destroyed => h.u8(1),
        };
    }
    for e in &map.entries {
        h.f32(e.at.x).f32(e.at.y);
    }
    for (id, _) in map.sectors.iter() {
        let at = map.staging_point(id);
        h.f32(at.x).f32(at.y);
    }
}

fn hash_mission(h: &mut Fnv1a, m: &Mission) {
    h.u8(m.player as u8).u32(m.budget);
    supplies::hash_mission(h, m);
    hash_phase(h, m.opens);
    for s in &m.deploy_sectors {
        h.u16(s.0);
    }
    for &d in m.deploy.as_slice() {
        h.u8(u8::from(d));
    }
    for u in &m.units {
        h.u16(u.0);
    }
    for s in &m.structures {
        h.u16(s.0);
    }
    for side in Side::BOTH {
        let at = m.home.get(side);
        h.f32(at.x).f32(at.y);
        for s in m.starting.of(side) {
            h.u16(s.0);
        }
        h.u8(0xff);
    }
    h.u32(m.interval.0);
    match &m.commander {
        CommanderKind::Scripted => {
            h.u8(0);
        }
        CommanderKind::Commanded(phases) => {
            h.u8(1).u32(u32::try_from(phases.len()).unwrap_or(u32::MAX));
            for p in phases {
                h.u32(u32::try_from(p.doctrines.len()).unwrap_or(u32::MAX));
                for d in &p.doctrines {
                    h.u8(d.0);
                }
                h.u32(p.stint);
                match p.until {
                    Until::End => h.u8(0),
                    Until::Wave(n) => h.u8(1).u16(n),
                    Until::Time(t) => h.u8(2).u32(t.0),
                    Until::Taken(s) => h.u8(3).u16(s.0),
                    Until::Setbacks(n) => h.u8(4).u32(n),
                };
            }
        }
    }
    abilities::hash_mission(h, m);
    objectives::hash_objective(h, m);
    for wave in &m.waves {
        h.u32(u32::try_from(wave.groups.len()).unwrap_or(u32::MAX));
        for g in &wave.groups {
            hash_wave_group(h, g);
        }
    }
    for f in &m.fronts {
        h.u8(0xf0).u16(f.opens.0);
    }
}

/// A wave group; its front only when it isn't the main one.
fn hash_wave_group(h: &mut Fnv1a, g: &WaveGroup) {
    h.u16(g.unit.0)
        .u32(g.count)
        .u32(u32::try_from(g.entry).unwrap_or(u32::MAX));
    // A group the commander may route: the entries it may.
    if g.entries.count_ones() > 1 {
        h.u8(0xe1).u64(g.entries);
    }
    hash_order(h, g.order);
    if g.front != FrontId::MAIN {
        h.u8(0xf1).u8(g.front.0);
    }
}

fn hash_order(h: &mut Fnv1a, order: SquadOrder) {
    match order {
        SquadOrder::Hold => h.u8(0),
        SquadOrder::MoveTo { to } => h.u8(1).f32(to.x).f32(to.y),
        SquadOrder::Assault { to } => h.u8(2).f32(to.x).f32(to.y),
        SquadOrder::Garrison { building } => h.u8(3).u16(building.0),
        SquadOrder::HoldZone { zone, approach } => {
            h.u8(4).u32(zone.index).u32(zone.version).u8(approach as u8)
        }
        SquadOrder::Wire { bridge } => h.u8(5).u16(bridge.0),
        SquadOrder::Construct { from, to } => h.u8(6).u32(from.x).u32(from.y).u32(to.x).u32(to.y),
        SquadOrder::Emplaced { at, toward } => {
            h.u8(7).f32(at.x).f32(at.y).f32(toward.x).f32(toward.y)
        }
    };
}

/// The phase, and how a resolved battle ended.
fn hash_phase(h: &mut Fnv1a, phase: Phase) {
    match phase {
        Phase::Prep => h.u8(0),
        Phase::Assault { since } => h.u8(1).u32(since.0),
        Phase::Resolved { since, at, outcome } => {
            h.u8(2).u32(since.0).u32(at.0);
            match outcome {
                Outcome::Won { reason } => h.u8(0).u32(reason.code()),
                Outcome::Lost { reason } => {
                    h.u8(1).u32(reason.code());
                    if let LossReason::SectorLost { sector } = reason {
                        h.u16(sector.0);
                    }
                    h
                }
            }
        }
    };
}

fn hash_rally(h: &mut Fnv1a, to: Rally) {
    match to {
        Rally::Sector(s) => h.u8(0).u16(s.0),
        Rally::Home => h.u8(1),
    };
}

fn id_bits(id: crate::core::ids::AgentId) -> u64 {
    use slotmap::Key;
    id.data().as_ffi()
}

/// The phase, the Supplies, the zones and the structures.
fn hash_prep(h: &mut Fnv1a, w: &World) {
    hash_phase(h, w.phase);
    supplies::hash_supplies(h, &w.supplies);
    for (id, z) in w.zones.iter() {
        let r = ZoneRef::of(id);
        h.u32(r.index)
            .u32(r.version)
            .u8(z.side as u8)
            .u32(z.area.x)
            .u32(z.area.y)
            .u32(z.area.width)
            .u32(z.area.height);
    }
    for (id, s) in w.map.structures().iter() {
        let r = crate::map::StructureRef::of(id);
        h.u32(r.index).u32(r.version).u16(s.def.0).u8(s.side as u8);
        match s.footprint {
            Footprint::Rect(a) => h.u8(0).u32(a.min.x).u32(a.min.y).u32(a.max.x).u32(a.max.y),
            Footprint::Line {
                from,
                to,
                first,
                last,
            } => h
                .u8(1)
                .u32(from.x)
                .u32(from.y)
                .u32(to.x)
                .u32(to.y)
                .u16(first)
                .u16(last),
        };
        match s.state {
            StructureState::Standing { hp } => h.u8(0).f32(hp),
            StructureState::Site { work, hp } => h.u8(2).u32(work.0).f32(hp),
            StructureState::Armed { charges } => h.u8(1).u32(charges),
        };
    }
}

/// Every squad's order, state and morale, and every soldier's stance.
fn hash_squads(h: &mut Fnv1a, w: &World) {
    for (id, s) in w.forces.squads.iter() {
        let r = SquadRef::of(id);
        h.u32(r.index).u32(r.version).u16(s.unit.0).u8(s.side as u8);
        if s.front != FrontId::MAIN {
            h.u8(0xf1).u8(s.front.0);
        }
        hash_order(h, s.order);
        match s.state {
            SquadState::Holding => {
                h.u8(0);
            }
            SquadState::Advancing => {
                h.u8(1);
            }
            SquadState::InContact { until } => {
                h.u8(2).u32(until.0);
            }
            SquadState::Assaulting => {
                h.u8(3);
            }
            SquadState::FallingBack { since, to } => {
                h.u8(4).u32(since.0);
                hash_rally(h, to);
            }
            SquadState::Routed { since, to } => {
                h.u8(5).u32(since.0);
                hash_rally(h, to);
            }
        }
        h.f32(s.morale);
    }
    for (id, stance) in w.behavior.stances.iter() {
        h.u64(id_bits(id));
        match stance {
            Stance::Free => h.u8(0),
            Stance::Posted { post } => h.u8(1).f32(post.x).f32(post.y),
            Stance::Seated { building, seat } => h.u8(2).u16(building.0).u8(seat),
        };
    }
}

fn hash_structure_defs(h: &mut Fnv1a, content: &Content) {
    for (_, s) in content.structures() {
        h.bytes(s.id.as_bytes())
            .u32(s.cost)
            .u32(s.work.map_or(0, |w| w.0))
            .f32(s.sight.unwrap_or(0.0))
            .f32(s.radar.unwrap_or(0.0))
            .u8(u8::from(s.command_post()));
        match s.shape {
            StructureShape::Fixed { width, height } => h.u8(0).u32(width).u32(height),
            StructureShape::Line { length } => {
                h.u8(1).u32(length.min).u32(length.default).u32(length.max)
            }
        };
        for kind in s.allowed() {
            h.u8(kind as u8);
        }
        match s.effect {
            StructureEffect::Ground {
                ground,
                hp,
                channel,
                stand,
                crushed_by,
            } => {
                h.u8(0).u8(ground as u8).f32(hp);
                for class in crushed_by.iter() {
                    h.u8(class.0);
                }
                match channel {
                    Some(c) => h.u8(1).f32(c.reach).f32(c.carry).f32(c.min_cos),
                    None => h.u8(0),
                };
                match stand {
                    Stand::In => h.u8(0),
                    Stand::Behind { distance } => h.u8(1).f32(distance),
                };
            }
            StructureEffect::Mines(m) => {
                h.u8(1)
                    .u32(m.charges)
                    .f32(m.chance)
                    .f32(m.blast.radius)
                    .f32(m.blast.damage)
                    .f32(m.blast.suppression);
                for class in m.triggered_by.iter() {
                    h.u8(class.0);
                }
            }
        }
    }
    let zone = content.orders().zone;
    h.f32(zone.min_side).f32(zone.max_side);
    for (_, wp) in content.weapons() {
        h.bytes(wp.id.as_bytes())
            .f32(wp.range)
            .u32(wp.interval.0)
            .u32(wp.aim.0)
            .f32(wp.accuracy.near)
            .f32(wp.accuracy.far)
            .f32(wp.damage)
            .u8(wp.penetration)
            .f32(wp.suppression)
            .u8(wp.calibre as u8)
            .u8(match wp.prefers {
                Prefers::Infantry => 0,
                Prefers::Armor => 1,
            })
            .u8(match wp.look {
                Look::Bullet => 0,
                Look::Rocket => 1,
                Look::Shell => 2,
                Look::Lob => 3,
                Look::Flak => 4,
                Look::Missile => 5,
            })
            .u8(match wp.picks {
                Picks::Nearest => 0,
                Picks::Valuable => 1,
            });
        match wp.blast {
            Some(b) => h
                .u8(1)
                .f32(b.radius)
                .f32(b.damage)
                .f32(b.suppression)
                .f32(b.scatter),
            None => h.u8(0),
        };
        guns::hash_trajectory(h, wp.trajectory);
        h.u32(wp.set_up.0);
        match wp.salvo {
            Some(s) => h.u8(1).u32(s.rounds).u32(s.reload.0),
            None => h.u8(0),
        };
        air::hash_targets(h, wp.targets);
    }
    air::hash_content(h, content);
}
