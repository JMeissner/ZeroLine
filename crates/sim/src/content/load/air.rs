//! Checks of `air.json`, of the weapons' reach into the air, and of the abilities'
//! carriers (plan M18).

use crate::content::air::{AirRules, Aircraft, Carrier};
use crate::content::defs::{
    AbilityDef, AirDef, AirframeDef, ApproachDef, TargetsDef, TrajectoryDef, WeaponDef,
};
use crate::content::load::{ContentProblem, ContentSubject, Report};
use crate::core::clock::Duration;
use crate::core::ids::{AircraftDefId, WeaponDefId};
use crate::core::math::Scalar;

const SIGHT: (Scalar, Scalar) = (10.0, 10_000.0);
const SCATTER: (Scalar, Scalar) = (0.0, 200.0);
const FALL: (Scalar, Scalar) = (0.5, 30.0);
const SPEED: (Scalar, Scalar) = (5.0, 500.0);
const ALTITUDE: (Scalar, Scalar) = (10.0, 20_000.0);
const HEALTH: (Scalar, Scalar) = (1.0, 100_000.0);
const CRASH_RADIUS: (Scalar, Scalar) = (0.5, 50.0);
const CRASH_DAMAGE: (Scalar, Scalar) = (0.0, 10_000.0);
const UNIT: (Scalar, Scalar) = (0.0, 1.0);
const AIR_RANGE: (Scalar, Scalar) = (10.0, 50_000.0);
const CEILING: (Scalar, Scalar) = (10.0, 30_000.0);
const TRACKING: (Scalar, Scalar) = (1.0, 2_000.0);
const AIR_DAMAGE: (Scalar, Scalar) = (0.0, 100_000.0);
const CARRIERS: (u32, u32) = (1, 4);
const SEATS: (u32, u32) = (0, 50);

/// The rules and the aircraft kinds (an armed one's weapon among `weapons`).
pub(super) fn air(
    def: &AirDef,
    weapons: &[WeaponDef],
    problems: &mut Vec<ContentProblem>,
) -> (AirRules, Vec<Aircraft>) {
    let mut r = Report {
        problems: &mut *problems,
        subject: ContentSubject::Air,
    };
    r.between("sight", def.sight, SIGHT);
    r.between("damagedScatter", def.damaged_scatter, SCATTER);
    r.between("fall", def.fall, FALL);
    if def.aircraft.len() > usize::from(u16::MAX) {
        r.push("too many aircraft".into());
    }
    let mut seen: Vec<&str> = Vec::new();
    for a in &def.aircraft {
        let mut r = Report {
            problems: &mut *problems,
            subject: ContentSubject::Aircraft(a.id.clone()),
        };
        r.id(&a.id, &seen);
        r.name(&a.name);
        r.between("speed", a.speed, SPEED);
        r.between("altitude", a.altitude, ALTITUDE);
        r.between("health", a.health, HEALTH);
        if let Some(c) = a.crash {
            r.between("crash radius", c.radius, CRASH_RADIUS);
            r.between("crash damage", c.damage, CRASH_DAMAGE);
            r.between("crash suppression", c.suppression, UNIT);
        }
        if let Some(id) = &a.weapon {
            match weapons.iter().find(|w| w.id == *id) {
                None => r.push(format!("weapon: unknown weapon \"{id}\"")),
                // One that fires at the ground fires straight, one shot at a time.
                Some(w)
                    if w.targets == TargetsDef::Ground
                        && (w.salvo.is_some() || w.trajectory != TrajectoryDef::Direct) =>
                {
                    r.push(format!(
                        "weapon: \"{id}\" lobs or fires in salvos: an aircraft's must fire straight"
                    ));
                }
                Some(_) => {}
            }
        }
        r.between_u32("seats", a.seats, SEATS);
        seen.push(&a.id);
    }
    let rules = AirRules {
        sight: def.sight,
        damaged_scatter: def.damaged_scatter,
        fall: Duration::from_seconds(def.fall),
    };
    let kinds = def
        .aircraft
        .iter()
        .map(|a| Aircraft {
            id: a.id.clone(),
            name: a.name.clone(),
            speed: a.speed,
            altitude: a.altitude,
            health: a.health,
            airframe: a.airframe,
            crash: a.crash,
            weapon: a
                .weapon
                .as_ref()
                .and_then(|id| weapons.iter().position(|w| w.id == *id))
                .and_then(|i| u16::try_from(i).ok())
                .map(WeaponDefId),
            seats: a.seats,
        })
        .collect();
    (rules, kinds)
}

/// A weapon's `targets` and `air` block agree, and the block's values are in bounds.
pub(super) fn weapon(w: &WeaponDef, r: &mut Report<'_>) {
    match (w.targets, w.air) {
        (TargetsDef::Ground, Some(_)) => {
            r.push("an air block needs targets \"air\" or \"both\"".into());
        }
        (TargetsDef::Air | TargetsDef::Both, None) => {
            r.push("a weapon that targets the air needs an air block".into());
        }
        _ => {}
    }
    if let Some(a) = w.air {
        r.between("air range", a.range, AIR_RANGE);
        r.between("air ceiling", a.ceiling, CEILING);
        r.between("air tracking", a.tracking, TRACKING);
        r.between("air accuracy near", a.accuracy.near, UNIT);
        r.between("air accuracy far", a.accuracy.far, UNIT);
        if a.accuracy.far > a.accuracy.near {
            r.push(format!(
                "air accuracy far ({}) is above near ({})",
                a.accuracy.far, a.accuracy.near
            ));
        }
        r.between("air damage", a.damage, AIR_DAMAGE);
        if let Some(c) = a.cued {
            r.between("air cued range", c.range, AIR_RANGE);
            if c.range <= a.range {
                r.push(format!(
                    "air cued range ({}) must be above its range ({})",
                    c.range, a.range
                ));
            }
        }
    }
}

/// An ability's carrier: a known aircraft, 1 to 4 of them, an approach it can fly (from an
/// air entry at the aircraft's speed, or from an asset).
pub(super) fn carrier(a: &AbilityDef, air: &AirDef, r: &mut Report<'_>) -> Option<Carrier> {
    let c = a.carrier.as_ref()?;
    r.between_u32("carrier count", c.count, CARRIERS);
    let Some(i) = air.aircraft.iter().position(|k| k.id == c.aircraft) else {
        r.push(format!("carrier: unknown aircraft \"{}\"", c.aircraft));
        return None;
    };
    let kind = &air.aircraft[i];
    match a.approach {
        ApproachDef::None => {
            r.push("a carrier needs an airEntry, asset or takeoff approach".into());
        }
        ApproachDef::AirEntry { speed } | ApproachDef::Takeoff { speed }
            if (speed - kind.speed).abs() > 1e-3 =>
        {
            r.push(format!(
                "approach speed ({speed}) must be the carrier's ({})",
                kind.speed
            ));
        }
        ApproachDef::AirEntry { .. } | ApproachDef::Asset | ApproachDef::Takeoff { .. } => {}
    }
    let helicopter = kind.airframe == AirframeDef::Helicopter;
    if helicopter != matches!(a.approach, ApproachDef::Takeoff { .. }) {
        r.push("a helicopter takes off from its asset, and nothing else does".into());
    }
    Some(Carrier {
        aircraft: AircraftDefId(u16::try_from(i).unwrap_or(0)),
        count: u8::try_from(c.count.clamp(CARRIERS.0, CARRIERS.1)).unwrap_or(1),
    })
}
