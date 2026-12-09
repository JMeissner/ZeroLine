//! How a unit's weapon is served and fired, validated: a mortar's arc, an emplaced gun's
//! traverse and shield, and a crew that serves its guns. Pure rules over facts the caller
//! passes in; nothing here is stored per squad.

use crate::content::defs::{CrewDef, MobilityDef, SalvoDef, TrajectoryDef};
use crate::core::clock::Duration;
use crate::core::math::{self, Scalar, Vec2};

/// A weapon that fires in salvos, validated: `rounds` shots, then `reload` before the next.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Salvo {
    pub rounds: u32,
    pub reload: Duration,
}

impl Salvo {
    pub fn new(def: SalvoDef) -> Salvo {
        Salvo {
            rounds: def.rounds.max(1),
            reload: Duration(Duration::from_seconds(def.reload).0.max(1)),
        }
    }

    /// As written in `weapons.json` (for the catalog).
    pub fn def(self) -> SalvoDef {
        SalvoDef {
            rounds: self.rounds,
            reload: self.reload.seconds(),
        }
    }
}

/// How a weapon's rounds fly.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Trajectory {
    /// Straight, along a clear line of fire.
    Direct,
    /// Lobbed: at a target no nearer than `min_range` m, landing `flight` later.
    Arc { min_range: Scalar, flight: Duration },
}

impl Trajectory {
    pub fn new(def: TrajectoryDef) -> Trajectory {
        match def {
            TrajectoryDef::Direct => Trajectory::Direct,
            TrajectoryDef::Arc { min_range, flight } => Trajectory::Arc {
                min_range,
                flight: Duration(Duration::from_seconds(flight).0.max(1)),
            },
        }
    }

    /// As written in `weapons.json` (for the catalog).
    pub fn def(self) -> TrajectoryDef {
        match self {
            Trajectory::Direct => TrajectoryDef::Direct,
            Trajectory::Arc { min_range, flight } => TrajectoryDef::Arc {
                min_range,
                flight: flight.seconds(),
            },
        }
    }

    /// The nearest it fires, m (0 for a direct weapon).
    pub fn min_range(self) -> Scalar {
        match self {
            Trajectory::Direct => 0.0,
            Trajectory::Arc { min_range, .. } => min_range,
        }
    }

    /// Whether it needs a clear line to its target.
    pub fn needs_line(self) -> bool {
        matches!(self, Trajectory::Direct)
    }
}

/// Whether a squad can move.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Mobility {
    Mobile,
    /// Never moves. Fires only where `facing` says, and its `shield` covers it from there.
    Emplaced {
        traverse: Traverse,
        shield: Scalar,
    },
}

impl Mobility {
    pub fn new(def: MobilityDef) -> Mobility {
        match def {
            MobilityDef::Mobile => Mobility::Mobile,
            MobilityDef::Emplaced { arc, shield } => Mobility::Emplaced {
                traverse: Traverse::degrees(arc),
                shield,
            },
        }
    }

    /// As written in `units.json` (for the catalog).
    pub fn def(self) -> MobilityDef {
        match self {
            Mobility::Mobile => MobilityDef::Mobile,
            Mobility::Emplaced { traverse, shield } => MobilityDef::Emplaced {
                arc: traverse.arc,
                shield,
            },
        }
    }

    pub fn emplaced(self) -> bool {
        matches!(self, Mobility::Emplaced { .. })
    }

    /// Whether a soldier facing `heading` can fire along `toward` (any direction for a
    /// mobile one).
    pub fn bears(self, heading: Scalar, toward: Vec2) -> bool {
        match self {
            Mobility::Mobile => true,
            Mobility::Emplaced { traverse, .. } => traverse.covers(heading, toward),
        }
    }

    /// The cover a soldier facing `heading` gets from a shot that comes from `from` (the
    /// direction from him to the shooter): his shield's, if it's in front.
    pub fn shield(self, heading: Scalar, from: Vec2) -> Scalar {
        match self {
            Mobility::Emplaced { traverse, shield } if traverse.covers(heading, from) => shield,
            Mobility::Mobile | Mobility::Emplaced { .. } => 0.0,
        }
    }
}

/// The directions a gun can point: within half its arc of where it faces.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Traverse {
    /// The whole arc, degrees.
    pub arc: Scalar,
    /// The cosine of half the arc: a direction is inside if its angle to the facing has a
    /// cosine at least this (−1 for a full circle).
    cos_half: Scalar,
}

impl Traverse {
    pub fn degrees(arc: Scalar) -> Traverse {
        let half = (arc * 0.5).to_radians();
        Traverse {
            arc,
            cos_half: if arc >= 360.0 { -1.0 } else { math::cos(half) },
        }
    }

    /// Whether `toward` is inside the arc around `heading` (a zero direction is).
    pub fn covers(self, heading: Scalar, toward: Vec2) -> bool {
        let length = toward.length();
        if length <= 1e-6 {
            return true;
        }
        Vec2::from_angle(heading).dot(toward) >= self.cos_half * length
    }
}

/// Who in a squad fires its weapon.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Crew {
    All,
    Served { guns: u32 },
}

impl Crew {
    pub fn new(def: CrewDef) -> Crew {
        match def {
            CrewDef::All => Crew::All,
            CrewDef::Served { guns } => Crew::Served { guns },
        }
    }

    /// As written in `units.json` (for the catalog).
    pub fn def(self) -> CrewDef {
        match self {
            Crew::All => CrewDef::All,
            Crew::Served { guns } => CrewDef::Served { guns },
        }
    }

    /// Whether the soldier who is `place`-th among his squad's living members (0 first)
    /// mans a gun.
    pub fn fires(self, place: usize) -> bool {
        match self {
            Crew::All => true,
            Crew::Served { guns } => place < guns as usize,
        }
    }

    /// How much longer its guns take between shots with `alive` of `size` soldiers left: 1 at
    /// full strength, `size ÷ alive` below it.
    #[allow(clippy::cast_precision_loss)] // squads are at most 50 strong
    pub fn slowdown(self, size: u32, alive: usize) -> Scalar {
        match self {
            Crew::All => 1.0,
            Crew::Served { .. } => (size as Scalar / alive.max(1) as Scalar).max(1.0),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::core::math::{PI, vec2};

    #[test]
    fn a_traverse_covers_half_its_arc_each_side() {
        let t = Traverse::degrees(60.0);
        assert!(t.covers(0.0, vec2(10.0, 0.0)));
        assert!(t.covers(0.0, Vec2::from_angle(0.5)));
        assert!(!t.covers(0.0, Vec2::from_angle(0.55)));
        assert!(!t.covers(0.0, vec2(-10.0, 0.0)));
        assert!(t.covers(PI, vec2(-10.0, 1.0)));
        assert!(Traverse::degrees(360.0).covers(0.0, vec2(-1.0, 0.0)));
    }

    #[test]
    fn a_shield_covers_only_from_the_front() {
        let gun = Mobility::new(MobilityDef::Emplaced {
            arc: 90.0,
            shield: 0.6,
        });
        assert_eq!(gun.shield(0.0, vec2(50.0, 10.0)), 0.6);
        assert_eq!(gun.shield(0.0, vec2(0.0, 50.0)), 0.0);
        assert_eq!(Mobility::Mobile.shield(0.0, vec2(50.0, 0.0)), 0.0);
        assert!(Mobility::Mobile.bears(0.0, vec2(-1.0, 0.0)));
    }

    #[test]
    fn a_served_crew_fires_its_guns_slower_as_it_falls() {
        let mortar = Crew::Served { guns: 1 };
        assert!(mortar.fires(0));
        assert!(!mortar.fires(1));
        assert!((mortar.slowdown(3, 3) - 1.0).abs() < 1e-6);
        assert!((mortar.slowdown(3, 2) - 1.5).abs() < 1e-6);
        assert!((mortar.slowdown(3, 1) - 3.0).abs() < 1e-6);
        assert!(Crew::All.fires(9));
        assert!((Crew::All.slowdown(10, 1) - 1.0).abs() < 1e-6);
    }
}
