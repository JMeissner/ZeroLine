//! Firing: each soldier aims at a member of one of his squad's candidate squads and fires
//! when his weapon is ready. Every shot is a `Hit` (0 damage on a miss), a `Fired` (his
//! muzzle flash, for `vision`) and a `Shot`; a shell that bursts is also an `Explosion`, at
//! its target on a hit and within the weapon's `scatter` of it on a miss. The
//! target's cover (plus `proneCover` if he's pinned, and his shield if he's an emplaced gun
//! and the shot comes from in front of it) lowers both the hit chance and the suppression the
//! shot causes.
//!
//! A lobbed shell (`Trajectory::Arc`) needs no line of fire and no cover counts against it:
//! it's a `Shell` that lands where it was aimed (off it on a miss) after its flight. A mortar
//! fires only once it's set up (`mounts`) and never nearer than its minimum range. An emplaced gun fires
//! only within its traverse. In a served crew only the first soldiers fire (`Crew::fires`),
//! slower as the crew falls. A weapon that fires in salvos holds its fire while it reloads
//! (`salvos`).

use crate::air::Air;
use crate::combat::Shell;
use crate::combat::anti_air;
use crate::combat::hit_chance::hit_chance;
use crate::combat::salvos::{self, Launcher};
use crate::combat::targets::range_bonus;
use crate::combat::{Aim, Combat};
use crate::content::{Content, Crew, Picks, Trajectory, Unit, Weapon};
use crate::core::clock::{Duration, Tick};
use crate::core::events::{AirHit, Blast, BlastArea, Cause, EventQueue, Explosion, Fired, Hit};
use crate::core::ids::AgentId;
use crate::core::math::{Scalar, Vec2};
use crate::core::rng::Rng;
use crate::forces::{Agent, Forces, Rosters};
use crate::map::Map;
use crate::output::PresentationEvent;
use crate::vision::{Vision, line_clear};

/// How many members a searching soldier tries per scan.
const TRIES: u32 = 3;
/// The spread of the time between shots, so volleys don't sync.
const JITTER: (Scalar, Scalar) = (0.85, 1.15);

/// What firing and target choice read.
#[derive(Clone, Copy)]
pub(super) struct Field<'a> {
    pub forces: &'a Forces,
    pub rosters: &'a Rosters,
    pub map: &'a Map,
    pub vision: &'a Vision,
    /// What flies, for AA (plan M18).
    pub air: &'a Air,
    /// The air search radars that stand, for AA's cued range (plan M19): none while nothing
    /// flies.
    pub radars: &'a [crate::vision::Radar],
    pub content: &'a Content,
    pub clock: Tick,
}

/// Where firing writes.
pub(super) struct Out<'a> {
    pub rng: &'a mut Rng,
    pub hits: &'a mut EventQueue<Hit>,
    /// Shots at aircraft (plan M18).
    pub air_hits: &'a mut EventQueue<AirHit>,
    pub fired: &'a mut EventQueue<Fired>,
    pub explosions: &'a mut EventQueue<Explosion>,
    /// The shells lobbed this tick.
    pub shells: &'a mut Vec<Shell>,
    /// Every gunner's salvo (`Combat`'s, lent for the tick).
    pub launchers: &'a mut slotmap::SecondaryMap<AgentId, Launcher>,
    pub events: &'a mut EventQueue<PresentationEvent>,
}

/// One soldier's tick: fire if his weapon is ready and his target still valid, find a new
/// target if he has none (or lost it), or keep waiting. A soldier who is pinned, or whose
/// squad is routed, keeps his head down: he drops his aim and starts no shot; so does one
/// whose weapon isn't set up (`set_up`, from `mounts::mount`).
///
/// When his shot comes due at a target of a kind his weapon doesn't prefer while his squad
/// has a candidate of the kind it does (an AT soldier aimed at a rifleman, and a car in
/// sight), or, for a weapon that picks the valuable, one worth more (a sniper aimed at a
/// rifleman, and an MG team in sight), he aims at that one instead if he can, which costs
/// his weapon's `aim` time.
pub(super) fn soldier(
    combat: &Combat,
    f: &Field<'_>,
    out: &mut Out<'_>,
    id: AgentId,
    me: &Agent,
    aim: Aim,
    set_up: bool,
) -> Aim {
    let Some(squad) = f.forces.squads.get(me.squad) else {
        return Aim::Searching { next_scan: f.clock };
    };
    let unit = f.content.unit(squad.unit);
    // Only the gunners of a served crew fire.
    if squad.state.routed()
        || f.content.combat().pinned(me.suppression)
        || !set_up
        || !mans_gun(f, id, me, unit)
    {
        return Aim::Searching { next_scan: f.clock };
    }
    // Aircraft first, for a weapon that reaches them (plan M18); one that reaches only the
    // air never looks at the ground.
    let weapon_id = unit.weapon;
    let weapon = f.content.weapon(weapon_id);
    if let Some(fire) = weapon.targets.air() {
        let air = anti_air::soldier(
            f,
            out,
            id,
            me,
            squad.side,
            unit,
            (weapon_id, weapon),
            fire,
            aim,
        );
        if let Some(next) = air {
            return next;
        }
        if !weapon.targets.ground() {
            return Aim::Searching {
                next_scan: f.clock + f.content.combat().scan,
            };
        }
    }
    // An aircraft he aimed at is gone or out of reach: he looks on the ground now.
    let aim = match aim {
        Aim::Tracking { .. } => Aim::Searching { next_scan: f.clock },
        Aim::Searching { .. } | Aim::Engaging { .. } => aim,
    };
    // Reloading: he keeps his target, if he has one, and fires again once loaded.
    if let Some((_, until)) = salvos::reloading(out.launchers, id, f.clock) {
        return match aim {
            Aim::Engaging { target, next_shot } => Aim::Engaging {
                target,
                next_shot: next_shot.max(until),
            },
            Aim::Searching { next_scan }
            | Aim::Tracking {
                next_shot: next_scan,
                ..
            } => Aim::Searching {
                next_scan: next_scan.max(until),
            },
        };
    }
    match aim {
        Aim::Engaging { next_shot, .. }
        | Aim::Searching {
            next_scan: next_shot,
        } if f.clock < next_shot => aim,
        Aim::Engaging { target, .. } => {
            if combat.distracted(me, target, f.forces, f.content)
                && let Some(aim) = better(combat, f, out, me, target)
            {
                return aim;
            }
            match valid(combat, f, me, target) {
                Some(distance) => shoot(f, out, id, me, target, distance),
                None => search(combat, f, out, me),
            }
        }
        Aim::Searching { .. } | Aim::Tracking { .. } => search(combat, f, out, me),
    }
}

/// Aims at the first valid one of a few members of the squad's candidates. When they mix
/// kinds, every member of the preferred ones is tried first, in turn (`preferred`), then a
/// few of the others.
fn search(combat: &Combat, f: &Field<'_>, out: &mut Out<'_>, me: &Agent) -> Aim {
    let candidates = combat
        .candidates
        .get(me.squad)
        .map_or(&[][..], Vec::as_slice);
    // A weapon that picks the valuable takes its candidates strictly best first.
    if f.content.weapon_of(unit_of(f, me)).picks == Picks::Valuable {
        return in_turn(f, out, me, combat, candidates).unwrap_or(Aim::Searching {
            next_scan: f.clock + f.content.combat().scan,
        });
    }
    // Preferred candidates come first (`targets::rank`): the others start at `split`.
    let split = candidates
        .iter()
        .position(|&s| !prefers(f, me, s))
        .unwrap_or(candidates.len());
    let tried = if split > 0 && split < candidates.len() {
        if let Some(aim) = preferred(combat, f, out, me) {
            return aim;
        }
        &candidates[split..]
    } else {
        candidates
    };
    if !tried.is_empty() {
        for t in 0..TRIES {
            let squad = tried[t as usize % tried.len()];
            let Some(roster) = f.rosters.get(squad) else {
                continue;
            };
            #[allow(clippy::cast_possible_truncation)] // squads are at most 50 strong
            let member = roster.members[out.rng.below(roster.members.len() as u32) as usize];
            if valid(combat, f, me, member).is_some() {
                return aim_at(f, me, member);
            }
        }
    }
    Aim::Searching {
        next_scan: f.clock + f.content.combat().scan,
    }
}

/// Aims at the first valid member of the squad's preferred candidates, each tried in turn
/// (from a random one, so a team spreads its fire), if there is one.
fn preferred(combat: &Combat, f: &Field<'_>, out: &mut Out<'_>, me: &Agent) -> Option<Aim> {
    let candidates = combat.candidates.get(me.squad)?;
    let n = candidates
        .iter()
        .take_while(|&&s| prefers(f, me, s))
        .count();
    in_turn(f, out, me, combat, &candidates[..n])
}

/// Aims at the first valid member of the squad's candidates that its weapon ranks above the
/// squad of `target` (`Combat::distracted`), each tried in turn, if there is one.
fn better(
    combat: &Combat,
    f: &Field<'_>,
    out: &mut Out<'_>,
    me: &Agent,
    target: AgentId,
) -> Option<Aim> {
    let candidates = combat.candidates.get(me.squad)?;
    let aimed = f.forces.agents.get(target)?.squad;
    let weapon = f.content.weapon_of(unit_of(f, me));
    let above = |s: &&crate::core::ids::SquadId| {
        Combat::ranks_above(weapon, **s, aimed, f.forces, f.content)
    };
    let n = candidates.iter().take_while(above).count();
    in_turn(f, out, me, combat, &candidates[..n])
}

/// Aims at the first valid member of `squads`, taken in order, each squad's members tried
/// from a random one (so a team spreads its fire), if there is one.
fn in_turn(
    f: &Field<'_>,
    out: &mut Out<'_>,
    me: &Agent,
    combat: &Combat,
    squads: &[crate::core::ids::SquadId],
) -> Option<Aim> {
    for &squad in squads {
        let Some(roster) = f.rosters.get(squad) else {
            continue;
        };
        let n = roster.members.len();
        #[allow(clippy::cast_possible_truncation)] // squads are at most 50 strong
        let start = out.rng.below(n as u32) as usize;
        for k in 0..n {
            let member = roster.members[(start + k) % n];
            if valid(combat, f, me, member).is_some() {
                return Some(aim_at(f, me, member));
            }
        }
    }
    None
}

/// Whether `me`'s weapon prefers the kind of `squad`.
fn prefers(f: &Field<'_>, me: &Agent, squad: crate::core::ids::SquadId) -> bool {
    f.forces.squads.get(squad).is_some_and(|s| {
        f.content
            .weapon_of(unit_of(f, me))
            .prefers(f.content.unit(s.unit))
    })
}

/// A new target: the first shot comes after the weapon's `aim` time.
fn aim_at(f: &Field<'_>, me: &Agent, target: AgentId) -> Aim {
    Aim::Engaging {
        target,
        next_shot: f.clock + f.content.weapon_of(unit_of(f, me)).aim,
    }
}

/// Whether `me` (agent `id`) fires his squad's weapon: always, unless it's a served crew's,
/// whose first living members man its guns.
pub(super) fn mans_gun(f: &Field<'_>, id: AgentId, me: &Agent, unit: &Unit) -> bool {
    unit.crew == Crew::All
        || f.rosters
            .get(me.squad)
            .and_then(|r| r.members.iter().position(|&m| m == id))
            .is_some_and(|place| unit.crew.fires(place))
}

/// The distance to `target` if `me` may fire at it: alive, in one of his squad's
/// candidates, in range (and not inside a mortar's minimum range), within an emplaced gun's
/// traverse, seen by his side, and with a clear line of fire unless his weapon lobs.
fn valid(combat: &Combat, f: &Field<'_>, me: &Agent, target: AgentId) -> Option<Scalar> {
    let t = f.forces.agents.get(target)?;
    let candidates = combat.candidates.get(me.squad)?;
    if !candidates.contains(&t.squad) {
        return None;
    }
    let unit = f.content.unit(unit_of(f, me));
    let weapon = f.content.weapon(unit.weapon);
    let side = f.forces.squads.get(me.squad)?.side;
    let range = weapon.range * range_bonus(f.map, f.content, me.pos);
    let toward = t.pos - me.pos;
    let distance = toward.length();
    let clear = distance <= range
        && distance >= weapon.trajectory.min_range()
        && unit.mobility.bears(me.heading, toward)
        && f.vision.sees(side, t.pos)
        && (!weapon.trajectory.needs_line()
            || line_clear(f.map.ground(), &f.content.combat().sight, me.pos, t.pos));
    clear.then_some(distance)
}

fn shoot(
    f: &Field<'_>,
    out: &mut Out<'_>,
    id: AgentId,
    me: &Agent,
    target: AgentId,
    distance: Scalar,
) -> Aim {
    let unit = unit_of(f, me);
    let weapon_id = f.content.unit(unit).weapon;
    let weapon = f.content.weapon(weapon_id);
    if let Trajectory::Arc { flight, .. } = weapon.trajectory {
        return lob(f, out, id, me, target, distance, flight);
    }
    let rules = f.content.combat();
    let t = f.forces.agents.get(target).expect("validated target");
    let mut cover = f
        .map
        .ground_kind_at(t.pos)
        .map_or(0.0, |k| rules.cover(k, weapon.calibre));
    if rules.pinned(t.suppression) {
        cover += rules.suppression.prone_cover;
    }
    if let Some(them) = f.forces.squads.get(t.squad) {
        cover += f
            .content
            .unit(them.unit)
            .mobility
            .shield(t.heading, me.pos - t.pos);
    }
    let p = hit_chance(weapon, distance, cover, me.suppression, me.moving(), rules);
    let hit = out.rng.chance(p);
    // Cover is harder to hit and harder to rattle: walls and trees stop the near misses
    // too (and a ford, exposed, rattles more).
    out.hits.push(Hit {
        target,
        source: Cause::Weapon {
            weapon: weapon_id.0,
        },
        damage: if hit { weapon.damage } else { 0.0 },
        suppression: weapon.suppression * (1.0 - cover).max(0.0),
    });
    let side = f.forces.squads.get(me.squad).expect("live squad").side;
    out.fired.push(Fired { side, at: me.pos });
    // A shell bursts where it lands: at the target, or off it on a miss (only weapons that
    // burst draw for that, so the others' rolls are as they were).
    let lands = match weapon.blast {
        Some(b) => {
            let at = if hit {
                t.pos
            } else {
                let off = Vec2::from_angle(out.rng.angle()) * out.rng.range_f32(0.0, b.scatter);
                t.pos + off
            };
            out.explosions.push(Explosion {
                area: BlastArea::Circle {
                    at,
                    radius: b.radius,
                },
                damage: b.damage,
                suppression: b.suppression,
                structure_damage: 0.0,
                from: Blast::Weapon {
                    weapon: weapon_id.0,
                    side,
                },
            });
            at
        }
        None => t.pos,
    };
    out.events.push(PresentationEvent::Shot {
        from: me.pos,
        to: lands,
        weapon: weapon_id.0,
        side,
        hit,
    });
    Aim::Engaging {
        target,
        next_shot: next_shot(f, out, id, me, weapon),
    }
}

/// Lobs a shell at `target`: it lands on him on a hit, within the blast's `scatter` of where
/// he stands now on a miss, `flight` from now. Cover doesn't count (it falls on top of it);
/// the blast's cover does, when it lands.
fn lob(
    f: &Field<'_>,
    out: &mut Out<'_>,
    id: AgentId,
    me: &Agent,
    target: AgentId,
    distance: Scalar,
    flight: Duration,
) -> Aim {
    let weapon_id = f.content.unit(unit_of(f, me)).weapon;
    let weapon = f.content.weapon(weapon_id);
    let t = f.forces.agents.get(target).expect("validated target");
    let p = hit_chance(
        weapon,
        distance,
        0.0,
        me.suppression,
        false,
        f.content.combat(),
    );
    let hit = out.rng.chance(p);
    let scatter = weapon.blast.map_or(0.0, |b| b.scatter);
    let at = if hit {
        t.pos
    } else {
        t.pos + Vec2::from_angle(out.rng.angle()) * out.rng.range_f32(0.0, scatter)
    };
    let side = f.forces.squads.get(me.squad).expect("live squad").side;
    out.shells.push(Shell {
        at,
        lands_at: f.clock + flight,
        weapon: weapon_id,
        side,
    });
    out.fired.push(Fired { side, at: me.pos });
    out.events.push(PresentationEvent::Shot {
        from: me.pos,
        to: at,
        weapon: weapon_id.0,
        side,
        hit,
    });
    Aim::Engaging {
        target,
        next_shot: next_shot(f, out, id, me, weapon),
    }
}

/// When `me` (`id`), who just fired, fires next: his weapon's interval, longer while he's
/// suppressed and while his served crew is short of hands, with a little jitter; after a
/// salvo's last round, its reload.
pub(super) fn next_shot(
    f: &Field<'_>,
    out: &mut Out<'_>,
    id: AgentId,
    me: &Agent,
    weapon: &Weapon,
) -> Tick {
    let rules = f.content.combat();
    let unit = f.content.unit(unit_of(f, me));
    let alive = f.rosters.get(me.squad).map_or(1, |r| r.members.len());
    #[allow(clippy::cast_precision_loss)] // intervals are a few hundred ticks at most
    let gap = weapon.interval.0 as Scalar
        * (1.0 + rules.suppression.fire_rate * me.suppression)
        * unit.crew.slowdown(unit.squad_size, alive);
    let jitter = out.rng.range_f32(JITTER.0, JITTER.1);
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let next = f.clock + Duration(((gap * jitter + 0.5) as u32).max(1));
    match weapon.salvo {
        Some(salvo) => salvos::fired(out.launchers, id, salvo, f.clock, next, jitter),
        None => next,
    }
}

fn unit_of(f: &Field<'_>, me: &Agent) -> crate::core::ids::UnitDefId {
    f.forces.squads.get(me.squad).expect("live squad").unit
}
