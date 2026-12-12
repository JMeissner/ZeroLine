//! Soldiers who come out of the air (plan M22): a lifted squad let out of its helicopter, one
//! lost with it, and paratroopers, who jump as a **stick** and are a squad once they're down.
//!
//! A stick is out of everyone's hands: nobody can shoot it, and the plane it came from no
//! longer matters. Each trooper's spot is drawn when they jump, so the client can show where
//! he comes down.

use crate::content::{Content, MovementClass};
use crate::core::clock::Tick;
use crate::core::events::{Blast, Cause, EventQueue, Landing};
use crate::core::grid::Cell;
use crate::core::ids::{SquadId, UnitDefId};
use crate::core::math::{Scalar, TAU, Vec2};
use crate::core::rng::Rng;
use crate::forces::spawn::Flood;
use crate::forces::{Agent, Forces, Rider, Side, Squad, SquadOrder, SquadRef};
use crate::map::Map;
use crate::mission::Mission;
use crate::output::PresentationEvent;

/// How often a trooper's spot is drawn again before he lands by the middle instead.
const TRIES: u32 = 12;
/// How far from its spot a squad is let out at most when it can't stand there any more, m.
const SEARCH: Scalar = 60.0;
/// The soldiers lost in a crash lie round it, this far out, m.
const THROWN: Scalar = 3.0;

/// Paratroopers on their way down.
#[derive(Clone, Debug, PartialEq)]
pub struct Stick {
    pub side: Side,
    pub unit: UnitDefId,
    /// The middle of their area, where they gather.
    pub at: Vec2,
    /// Where each of them lands.
    pub points: Vec<Vec2>,
    pub lands: Tick,
}

/// What landing reads.
#[derive(Clone, Copy)]
pub struct LandReads<'a> {
    pub content: &'a Content,
    pub map: &'a Map,
    /// The unit a side's paratroopers are, if the mission names one.
    pub mission: &'a Mission,
    pub clock: Tick,
}

/// What landing writes besides the forces.
pub struct LandOut<'a> {
    pub rng: &'a mut Rng,
    pub out: &'a mut EventQueue<PresentationEvent>,
}

/// Puts the squads let out this tick on the map, removes those lost in a crash, starts the
/// jumps, and turns the sticks that are down into squads: in the events' order, then the
/// sticks', so the rng's draws stay in a fixed order.
pub fn land(
    forces: &mut Forces,
    landings: &EventQueue<Landing>,
    r: &LandReads<'_>,
    w: &mut LandOut<'_>,
) {
    for landing in landings {
        match landing {
            Landing::SetDown { squad, riders, at } => {
                set_down(forces, *squad, riders, *at, r, w);
            }
            Landing::Lost {
                squad,
                riders,
                at,
                heading,
                crash,
            } => lose(forces, *squad, riders.len(), (*at, *heading), *crash, w.out),
            Landing::Jump {
                side,
                unit,
                from,
                at,
                radius,
                falls,
            } => {
                let unit = r.mission.abilities.of(*side).paratroopers.unwrap_or(*unit);
                let lands = r.clock + *falls;
                if let Some(stick) = stick(*side, unit, (*at, *radius), lands, r, w.rng) {
                    w.out.push(PresentationEvent::Jumped {
                        side: *side,
                        from: *from,
                        at: *at,
                        points: stick.points.clone(),
                        seconds: falls.seconds(),
                    });
                    forces.sticks.push(stick);
                }
            }
        }
    }
    if forces.sticks.iter().all(|s| s.lands > r.clock) {
        return;
    }
    let (down, falling): (Vec<Stick>, Vec<Stick>) = std::mem::take(&mut forces.sticks)
        .into_iter()
        .partition(|s| s.lands <= r.clock);
    forces.sticks = falling;
    for stick in down {
        touch_down(forces, &stick, r, w);
    }
}

/// `riders` back on the map as `squad`, round `at`, one per cell (round the nearest cell they
/// can stand on, if the ground there changed).
fn set_down(
    forces: &mut Forces,
    squad: SquadId,
    riders: &[Rider],
    at: Vec2,
    r: &LandReads<'_>,
    w: &mut LandOut<'_>,
) {
    let Some(s) = forces.squads.get(squad).copied() else {
        return;
    };
    let class = r.content.class_of(s.unit);
    let spot = nearest_ground(r.map, class, at).unwrap_or(at);
    let cells: Vec<Vec2> = r.map.cell_at(spot).map_or_else(Vec::new, |cell| {
        Flood::new(r.map.ground(), cell, class, r.map.cell_size())
            .take(riders.len())
            .map(|c| r.map.cell_center(c))
            .collect()
    });
    for (i, rider) in riders.iter().enumerate() {
        let pos = cells.get(i).copied().unwrap_or(spot);
        let mut a = Agent::new(squad, pos, w.rng.angle(), rider.health);
        a.suppression = rider.suppression;
        forces.agents.spawn(a);
    }
    w.out.push(PresentationEvent::SquadLanded {
        squad: SquadRef::of(squad),
        side: s.side,
        unit: s.unit.0,
        at: spot,
    });
}

/// The `riders` of `squad` died in `crash` at `at`, heading `heading`: the squad is gone.
#[allow(clippy::cast_precision_loss)] // a squad
fn lose(
    forces: &mut Forces,
    squad: SquadId,
    riders: usize,
    (at, heading): (Vec2, Scalar),
    crash: Blast,
    out: &mut EventQueue<PresentationEvent>,
) {
    let Some(gone) = forces.squads.remove(squad) else {
        return;
    };
    for i in 0..riders {
        let angle = TAU * i as Scalar / riders as Scalar;
        out.push(PresentationEvent::Killed {
            at: at + Vec2::from_angle(angle) * THROWN,
            heading,
            unit: gone.unit.0,
            side: gone.side,
            by: Cause::Blast { from: crash },
        });
    }
    out.push(PresentationEvent::SquadDestroyed {
        squad: SquadRef::of(squad),
        side: gone.side,
        unit: gone.unit.0,
        at,
    });
}

/// A squad of `unit` that jumps over the disc of `radius` m round `at`: each trooper's spot,
/// uniform over it on ground he can stand on. None with nowhere at all to stand.
fn stick(
    side: Side,
    unit: UnitDefId,
    (at, radius): (Vec2, Scalar),
    lands: Tick,
    r: &LandReads<'_>,
    rng: &mut Rng,
) -> Option<Stick> {
    let class = r.content.class_of(unit);
    let middle = nearest_ground(r.map, class, at)?;
    let points = (0..r.content.unit(unit).squad_size)
        .map(|_| {
            (0..TRIES)
                .map(|_| {
                    let d = radius * rng.next_f32().sqrt();
                    at + Vec2::from_angle(rng.angle()) * d
                })
                .find(|&p| stands(r.map, class, p))
                .unwrap_or(middle)
        })
        .collect();
    Some(Stick {
        side,
        unit,
        at: middle,
        points,
        lands,
    })
}

/// `stick` is down: a squad from now on, which gathers at the area's middle. A trooper whose
/// spot nobody can stand on any more lands at the nearest place he can.
fn touch_down(forces: &mut Forces, stick: &Stick, r: &LandReads<'_>, w: &mut LandOut<'_>) {
    let class = r.content.class_of(stick.unit);
    let points: Vec<Vec2> = stick
        .points
        .iter()
        .filter_map(|&p| nearest_ground(r.map, class, p))
        .collect();
    if points.is_empty() {
        return;
    }
    let order = match nearest_ground(r.map, class, stick.at) {
        Some(to) => SquadOrder::MoveTo { to },
        None => SquadOrder::Hold,
    };
    let squad = forces
        .squads
        .spawn(Squad::new(stick.unit, stick.side, order));
    let health = r.content.unit(stick.unit).health;
    for p in points {
        let a = Agent::new(squad, p, w.rng.angle(), health);
        forces.agents.spawn(a);
    }
    w.out.push(PresentationEvent::SquadLanded {
        squad: SquadRef::of(squad),
        side: stick.side,
        unit: stick.unit.0,
        at: stick.at,
    });
}

/// Whether `class` can stand at `p`.
fn stands(map: &Map, class: &MovementClass, p: Vec2) -> bool {
    map.ground_kind_at(p).is_some_and(|k| class.passable(k))
}

/// `at` if `class` can stand there, else the middle of the nearest cell it can within
/// `SEARCH`.
#[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)] // a few dozen cells
fn nearest_ground(map: &Map, class: &MovementClass, at: Vec2) -> Option<Vec2> {
    if stands(map, class, at) {
        return Some(at);
    }
    let middle = map.cell_at(at)?;
    let reach = (SEARCH / map.cell_size()) as u32;
    let ground = map.ground();
    let mut best: Option<(Vec2, Scalar)> = None;
    for y in middle.y.saturating_sub(reach)..=(middle.y + reach).min(ground.height() - 1) {
        for x in middle.x.saturating_sub(reach)..=(middle.x + reach).min(ground.width() - 1) {
            let cell = Cell { x, y };
            let p = map.cell_center(cell);
            let d = (p - at).length_squared();
            if class.passable(ground.get(cell).kind())
                && d <= SEARCH * SEARCH
                && best.is_none_or(|(_, b)| d < b)
            {
                best = Some((p, d));
            }
        }
    }
    best.map(|(p, _)| p)
}
