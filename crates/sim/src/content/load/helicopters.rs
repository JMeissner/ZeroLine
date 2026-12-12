//! Checks of what M22's carriers do: a lift (a helicopter with seats, its pickup, then its
//! set-down), a drop (a squad of soldiers on foot) and what a helicopter may fly.

use crate::abilities::largest::VEHICLE_RADIUS;
use crate::content::defs::{
    AbilityDef, AirDef, AircraftDef, AirframeDef, MobilityDef, StepDef, TargetDef, UnitDef,
};
use crate::content::load::Report;

pub(super) fn ability(a: &AbilityDef, units: &[UnitDef], air: &AirDef, r: &mut Report<'_>) {
    let kind = a
        .carrier
        .as_ref()
        .and_then(|c| air.aircraft.iter().find(|k| k.id == c.aircraft));
    let flown = |airframe| kind.is_some_and(|k: &AircraftDef| k.airframe == airframe);
    lift(a, kind, r);
    let patrols = a.steps.iter().any(|s| matches!(s, StepDef::Patrol { .. }));
    if flown(AirframeDef::Helicopter) && !patrols && !matches!(a.target, TargetDef::Lift { .. }) {
        r.push("a helicopter patrols or lifts a squad".into());
    }
    for (i, step) in a.steps.iter().enumerate() {
        let StepDef::Drop { unit, .. } = step else {
            continue;
        };
        if !flown(AirframeDef::Plane) {
            r.push(format!("steps[{i}]: a drop needs a plane to jump from"));
        }
        match units.iter().find(|u| u.id == *unit) {
            None => r.push(format!("steps[{i}]: unknown unit \"{unit}\"")),
            Some(u) if !on_foot(u) => r.push(format!(
                "steps[{i}]: \"{unit}\" can't jump: only soldiers on foot can"
            )),
            Some(_) => {}
        }
    }
}

/// Whether a unit is soldiers on foot, who can ride and jump: not a vehicle or a gun.
fn on_foot(u: &UnitDef) -> bool {
    u.radius <= VEHICLE_RADIUS && u.mobility == MobilityDef::Mobile
}

/// A lift is a pickup and then a set-down, with nothing but waits besides, by one
/// helicopter with seats; and they belong to a lift only.
fn lift(a: &AbilityDef, kind: Option<&AircraftDef>, r: &mut Report<'_>) {
    let doing: Vec<&StepDef> = a
        .steps
        .iter()
        .filter(|s| !matches!(s, StepDef::Delay { .. }))
        .collect();
    let riding = |s: &&StepDef| matches!(**s, StepDef::Pickup { .. } | StepDef::SetDown { .. });
    if !matches!(a.target, TargetDef::Lift { .. }) {
        if doing.iter().any(riding) {
            r.push("a pickup and a setDown need a lift target".into());
        }
        return;
    }
    if !matches!(doing[..], [StepDef::Pickup { .. }, StepDef::SetDown { .. }]) {
        r.push("a lift is a pickup, then a setDown".into());
    }
    if kind.is_none_or(|k| k.airframe != AirframeDef::Helicopter || k.seats == 0) {
        r.push("a lift needs a helicopter with seats".into());
    }
    if a.carrier.as_ref().is_some_and(|c| c.count != 1) {
        r.push("a lift flies one helicopter".into());
    }
}
