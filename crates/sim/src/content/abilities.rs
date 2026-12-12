//! The validated abilities (`abilities.json`), compiled to timelines (plan M9, Decision 4).
//!
//! The steps are unrolled at load into beats sorted by time; a strike plays them by one
//! index (`abilities::run`). A new primitive is one `StepDef` variant, one `Action` variant
//! and one arm in `abilities::beat`.

use crate::content::Content;
use crate::content::defs::{
    AbilityLook, AmmoDef, ApproachDef, ImpactPlace, Quarry, ReachDef, StepDef, TargetDef, UnitDef,
};
use crate::core::clock::Duration;
use crate::core::ids::{AbilityDefId, StructureDefId, UnitDefId};
use crate::core::math::{Scalar, Vec2};

#[derive(Clone, Debug, PartialEq)]
pub struct Ability {
    pub id: String,
    pub name: String,
    pub cost: u32,
    pub cooldown: Duration,
    pub target: TargetShape,
    pub look: AbilityLook,
    /// Sorted by `at`; never empty.
    pub timeline: Vec<Beat>,
    /// The buildings it's cast from; none: anywhere, as its cooldown allows (plan M15).
    pub assets: Option<Assets>,
    pub approach: ApproachDef,
    /// The aircraft that fly it, if any (plan M18).
    pub carrier: Option<crate::content::Carrier>,
}

/// The structures an ability is cast from, validated: one standing structure of these
/// kinds is one asset.
#[derive(Clone, Debug, PartialEq)]
pub struct Assets {
    /// Never empty.
    pub structures: Vec<StructureDefId>,
    pub reach: ReachDef,
    pub ammo: AmmoDef,
}

impl Assets {
    /// Whether an asset of `kind` it is.
    pub fn of_kind(&self, kind: StructureDefId) -> bool {
        self.structures.contains(&kind)
    }

    /// Whether an asset standing at `from` reaches `to`.
    pub fn reaches(&self, from: Vec2, to: Vec2) -> bool {
        match self.reach {
            ReachDef::Anywhere => true,
            ReachDef::Within { range } => (to - from).length_squared() <= range * range,
        }
    }

    /// Casts left to an asset that has fired `fired` times (`u32::MAX`: unlimited).
    pub fn ammo_left(&self, fired: u32) -> u32 {
        match self.ammo {
            AmmoDef::Unlimited => u32::MAX,
            AmmoDef::Rounds { count } => count.saturating_sub(fired),
        }
    }
}

/// The target's shape, as `TargetDef`.
pub type TargetShape = TargetDef;

impl Ability {
    /// From the cast to the first beat (the warning the telegraph gives).
    pub fn warning(&self) -> Duration {
        self.timeline.first().map_or(Duration(0), |b| b.at)
    }

    /// From the cast to the last beat.
    pub fn lasts(&self) -> Duration {
        self.timeline.last().map_or(Duration(0), |b| b.at)
    }

    /// How many impacts its timeline has.
    pub fn impacts(&self) -> u32 {
        let n = self
            .timeline
            .iter()
            .filter(|b| matches!(b.action, Action::Impact { .. }))
            .count();
        u32::try_from(n).unwrap_or(u32::MAX)
    }

    /// How long its (longest) reveal lasts; none for an ability without one.
    pub fn reveal(&self) -> Duration {
        let lasts = self.timeline.iter().filter_map(|b| match b.action {
            Action::Reveal { lasts, .. } => Some(lasts.0),
            _ => None,
        });
        Duration(lasts.max().unwrap_or(0))
    }

    /// Where its carrier keeps station (plan M21): its first reveal, patrol or loiter beat,
    /// as when it starts (after the strike's start), how wide the circle's zone is (the
    /// reveal's radius; the target's for a patrol or a loiter) and how long it stays.
    pub fn station(&self) -> Option<Station> {
        self.timeline.iter().find_map(|b| {
            let (radius, lasts) = match b.action {
                Action::Reveal { radius, lasts, .. } => (radius, lasts),
                Action::Patrol { lasts } | Action::Loiter { lasts } => (self.reach(), lasts),
                Action::Impact { .. }
                | Action::Pickup { .. }
                | Action::SetDown { .. }
                | Action::Drop { .. } => return None,
            };
            Some(Station {
                at: b.at,
                radius,
                lasts,
            })
        })
    }

    /// Its loiter beat, if it has one (plan M21): its index in the timeline.
    pub fn loiter(&self) -> Option<usize> {
        self.timeline
            .iter()
            .position(|b| matches!(b.action, Action::Loiter { .. }))
    }

    /// Whether its carriers patrol (plan M21).
    pub fn patrols(&self) -> bool {
        self.timeline
            .iter()
            .any(|b| matches!(b.action, Action::Patrol { .. }))
    }

    /// Its pickup beat, if it lifts a squad (plan M22): its index in the timeline.
    pub fn pickup(&self) -> Option<usize> {
        self.timeline
            .iter()
            .position(|b| matches!(b.action, Action::Pickup { .. }))
    }

    /// How fast its aircraft flies in, m/s: none for one that comes from overhead, or that's
    /// there in a fixed time (a drone).
    pub fn flies_in(&self) -> Option<Scalar> {
        match self.approach {
            ApproachDef::AirEntry { speed } | ApproachDef::Takeoff { speed } => Some(speed),
            ApproachDef::None | ApproachDef::Asset => None,
        }
    }

    /// How far the target reaches from its point: an area's radius, half a line's length, how
    /// close to its pickup a squad must be.
    pub fn reach(&self) -> Scalar {
        match self.target {
            TargetDef::Area { radius } | TargetDef::Lift { radius } => radius,
            TargetDef::Line { length, .. } => length / 2.0,
        }
    }
}

/// Where an ability's carrier keeps station (plan M21): from `at` (after the strike's
/// start) for `lasts`, circling a zone of `radius` m round the target.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Station {
    pub at: Duration,
    pub radius: Scalar,
    pub lasts: Duration,
}

/// Something that happens `at` after the cast.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Beat {
    pub at: Duration,
    pub action: Action,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Action {
    /// A blast: the `index`-th of `of` (for `along`), within `spread` m of its place.
    Impact {
        place: ImpactPlace,
        /// What `largest` picks from.
        only: Quarry,
        spread: Scalar,
        index: u16,
        of: u16,
        radius: Scalar,
        damage: Scalar,
        suppression: Scalar,
        structure_damage: Scalar,
    },
    /// The caster's side sees within `radius` of the target for `lasts`: everything, or the
    /// enemy vehicles only (plan M21).
    Reveal {
        radius: Scalar,
        lasts: Duration,
        only: Quarry,
    },
    /// The carriers fire at the enemy over the target, or on the ground there, for `lasts`
    /// (plans M21, M22). The beat itself does nothing: the aircraft's duty does.
    Patrol { lasts: Duration },
    /// The carrier looks for a vehicle to dive on for up to `lasts` (plan M21). The beats
    /// after it count from the dive's end; compiled, they come `lasts` after it.
    Loiter { lasts: Duration },
    /// The squad of a lift boards now, the helicopter having been on the ground for `waits`
    /// (plan M22). The beats after it also wait for the flight to the spot
    /// (`Strike::beat_at`).
    Pickup { waits: Duration },
    /// The lifted squad is out now, the helicopter having been on the ground for `waits`
    /// (plan M22).
    SetDown { waits: Duration },
    /// A squad of `unit` jumps now, and lands after `falls` (plan M22).
    Drop { unit: UnitDefId, falls: Duration },
}

/// Unrolls `steps` into beats, sorted by time. The steps must be valid (an unknown unit
/// compiles to the first of `units`).
pub fn compile(steps: &[StepDef], units: &[UnitDef]) -> Vec<Beat> {
    let mut beats = Vec::new();
    let mut at = Duration(0);
    for step in steps {
        match step {
            StepDef::Delay { seconds } => at = at + Duration::from_seconds(*seconds),
            StepDef::Repeat {
                count,
                interval,
                step,
            } => {
                let interval = Duration::from_seconds(*interval);
                let of = u16::try_from(*count).unwrap_or(u16::MAX);
                for i in 0..of {
                    let when = at + Duration(interval.0 * u32::from(i));
                    beats.extend(action(step, i, of).map(|action| Beat { at: when, action }));
                }
                at = at + Duration(interval.0 * u32::from(of));
            }
            StepDef::Loiter { seconds } => {
                beats.push(Beat {
                    at,
                    action: Action::Loiter {
                        lasts: Duration::from_seconds(*seconds),
                    },
                });
                at = at + Duration::from_seconds(*seconds);
            }
            // These come at the end of their wait: the squad is aboard (or out) then.
            StepDef::Pickup { seconds } | StepDef::SetDown { seconds } => {
                let waits = Duration::from_seconds(*seconds);
                at = at + waits;
                let action = if matches!(step, StepDef::Pickup { .. }) {
                    Action::Pickup { waits }
                } else {
                    Action::SetDown { waits }
                };
                beats.push(Beat { at, action });
            }
            StepDef::Drop { unit, seconds } => {
                let unit = units.iter().position(|u| u.id == *unit).unwrap_or(0);
                beats.push(Beat {
                    at,
                    action: Action::Drop {
                        unit: UnitDefId(u16::try_from(unit).unwrap_or(0)),
                        falls: Duration::from_seconds(*seconds),
                    },
                });
            }
            other => beats.extend(action(other, 0, 1).map(|action| Beat { at, action })),
        }
    }
    beats.sort_by_key(|b| b.at);
    beats
}

/// The action of an impact, reveal, patrol or loiter step; `None` for the others.
fn action(step: &StepDef, index: u16, of: u16) -> Option<Action> {
    match *step {
        StepDef::Impact {
            place,
            only,
            spread,
            radius,
            damage,
            suppression,
            structure_damage,
        } => Some(Action::Impact {
            place,
            only,
            spread,
            index,
            of,
            radius,
            damage,
            suppression,
            structure_damage,
        }),
        StepDef::Reveal {
            radius,
            seconds,
            only,
        } => Some(Action::Reveal {
            radius,
            lasts: Duration::from_seconds(seconds),
            only,
        }),
        StepDef::Patrol { seconds } => Some(Action::Patrol {
            lasts: Duration::from_seconds(seconds),
        }),
        StepDef::Loiter { seconds } => Some(Action::Loiter {
            lasts: Duration::from_seconds(seconds),
        }),
        StepDef::Delay { .. }
        | StepDef::Repeat { .. }
        | StepDef::Pickup { .. }
        | StepDef::SetDown { .. }
        | StepDef::Drop { .. } => None,
    }
}

impl Content {
    pub fn ability(&self, id: AbilityDefId) -> &Ability {
        &self.abilities[id.index()]
    }

    /// All abilities, in file order.
    pub fn abilities(&self) -> impl Iterator<Item = (AbilityDefId, &Ability)> {
        (0u16..).map(AbilityDefId).zip(&self.abilities)
    }

    pub fn ability_id(&self, id: &str) -> Option<AbilityDefId> {
        self.abilities().find(|(_, a)| a.id == id).map(|(i, _)| i)
    }
}
