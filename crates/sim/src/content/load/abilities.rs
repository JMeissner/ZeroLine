//! Checks of the abilities (`abilities.json`), and their compilation to timelines.

use crate::content::abilities::{Ability, Assets, compile};
use crate::content::defs::{
    AbilityDef, AirDef, AmmoDef, ApproachDef, ImpactPlace, Quarry, ReachDef, StepDef, StructureDef,
    TargetDef, UnitDef,
};
use crate::content::load::{ContentProblem, ContentSubject, Report, is_snake_case};
use crate::core::clock::Duration;
use crate::core::ids::StructureDefId;
use crate::core::math::Scalar;

const COST: (u32, u32) = (0, 99);
const COOLDOWN: (Scalar, Scalar) = (0.0, 600.0);
const AREA_RADIUS: (Scalar, Scalar) = (1.0, 600.0);
const LINE_LENGTH: (Scalar, Scalar) = (10.0, 400.0);
const LINE_WIDTH: (Scalar, Scalar) = (1.0, 50.0);
const DELAY: (Scalar, Scalar) = (0.0, 60.0);
const COUNT: (u32, u32) = (1, 50);
const INTERVAL: (Scalar, Scalar) = (0.05, 10.0);
const IMPACT_RADIUS: (Scalar, Scalar) = (0.5, 50.0);
const DAMAGE: (Scalar, Scalar) = (0.0, 2000.0);
const SPREAD: (Scalar, Scalar) = (0.0, 50.0);
const UNIT: (Scalar, Scalar) = (0.0, 1.0);
const REVEAL_RADIUS: (Scalar, Scalar) = (1.0, 600.0);
const REVEAL_SECONDS: (Scalar, Scalar) = (1.0, 120.0);
/// How long a patrol or a loiter may last, s.
const STATION_SECONDS: (Scalar, Scalar) = (1.0, 120.0);
/// How far a lifted squad may be from its pickup, m.
const LIFT_RADIUS: (Scalar, Scalar) = (5.0, 100.0);
/// How long a helicopter may stand on the ground, and paratroopers come down, s.
const GROUND_SECONDS: (Scalar, Scalar) = (0.0, 30.0);
const FALL_SECONDS: (Scalar, Scalar) = (0.5, 30.0);
/// The longest a timeline may last, s.
const LONGEST: Scalar = 120.0;
/// How far an asset may reach, m.
const RANGE: (Scalar, Scalar) = (10.0, 5000.0);
/// How many casts an asset may hold.
const ROUNDS: (u32, u32) = (1, 99);
/// How fast a plane may fly, m/s.
const SPEED: (Scalar, Scalar) = (10.0, 500.0);

/// The other content an ability names.
pub(super) struct Parts<'a> {
    pub units: &'a [UnitDef],
    pub structures: &'a [StructureDef],
    pub air: &'a AirDef,
}

pub(super) fn abilities(
    defs: &[AbilityDef],
    parts: &Parts<'_>,
    problems: &mut Vec<ContentProblem>,
) -> Vec<Ability> {
    let Parts {
        units,
        structures,
        air,
    } = *parts;
    let mut carriers = Vec::with_capacity(defs.len());
    if defs.len() > usize::from(u16::MAX) {
        problems.push(ContentProblem {
            subject: ContentSubject::Content,
            problem: "too many abilities".into(),
        });
    }
    for (i, a) in defs.iter().enumerate() {
        let mut at = Report {
            problems: &mut *problems,
            subject: ContentSubject::Abilities(i),
        };
        if a.id.is_empty() {
            at.push("id is empty".into());
        } else if !is_snake_case(&a.id) {
            at.push(format!(
                "id \"{}\" must be snake_case (a-z, 0-9 and _)",
                a.id
            ));
        } else if defs[..i].iter().any(|o| o.id == a.id) {
            at.push(format!("id \"{}\" is used twice", a.id));
        }
        let mut r = Report {
            problems: &mut *problems,
            subject: ContentSubject::Ability(a.id.clone()),
        };
        check(a, units, &mut r);
        source(a, structures, &mut r);
        let carrier = super::air::carrier(a, air, &mut r);
        stationed(a, air, &mut r);
        super::helicopters::ability(a, units, air, &mut r);
        carriers.push(carrier);
    }
    defs.iter()
        .zip(carriers)
        .map(|(a, carrier)| Ability {
            id: a.id.clone(),
            name: a.name.clone(),
            cost: a.cost,
            cooldown: Duration::from_seconds(a.cooldown),
            target: a.target,
            look: a.look,
            timeline: compile(&a.steps, units),
            assets: a.assets.as_ref().map(|s| Assets {
                structures: s
                    .structures
                    .iter()
                    .filter_map(|id| structures.iter().position(|d| d.id == *id))
                    .filter_map(|i| u16::try_from(i).ok().map(StructureDefId))
                    .collect(),
                reach: s.reach,
                ammo: s.ammo,
            }),
            approach: a.approach,
            carrier,
        })
        .collect()
}

/// Checks its assets (known structures, range, rounds) and its approach (a plane's speed;
/// `asset` needs assets).
fn source(a: &AbilityDef, structures: &[StructureDef], r: &mut Report<'_>) {
    if let Some(assets) = &a.assets {
        if assets.structures.is_empty() {
            r.push("assets: structures must name at least one structure".into());
        }
        for (i, id) in assets.structures.iter().enumerate() {
            if !structures.iter().any(|s| s.id == *id) {
                r.push(format!(
                    "assets: structures[{i}]: unknown structure \"{id}\""
                ));
            } else if assets.structures[..i].contains(id) {
                r.push(format!("assets: structures[{i}]: \"{id}\" is listed twice"));
            }
        }
        if let ReachDef::Within { range } = assets.reach {
            r.between("assets: reach range", range, RANGE);
        }
        if let AmmoDef::Rounds { count } = assets.ammo {
            r.between_u32("assets: ammo count", count, ROUNDS);
        }
    }
    match a.approach {
        ApproachDef::Asset if a.assets.is_none() => {
            r.push("approach \"asset\" needs assets to come from".into());
        }
        ApproachDef::Takeoff { .. } if a.assets.is_none() => {
            r.push("approach \"takeoff\" needs assets to take off from".into());
        }
        ApproachDef::AirEntry { speed } | ApproachDef::Takeoff { speed } => {
            r.between("approach speed", speed, SPEED);
        }
        ApproachDef::None | ApproachDef::Asset => {}
    }
}

/// A patrol needs a carrier with a weapon, a loiter a carrier (plan M21).
fn stationed(a: &AbilityDef, air: &AirDef, r: &mut Report<'_>) {
    let steps = || {
        a.steps.iter().flat_map(|s| match s {
            StepDef::Repeat { step, .. } => std::slice::from_ref(&**step).iter(),
            other => std::slice::from_ref(other).iter(),
        })
    };
    let kind = a
        .carrier
        .as_ref()
        .and_then(|c| air.aircraft.iter().find(|k| k.id == c.aircraft));
    if steps().any(|s| matches!(s, StepDef::Patrol { .. }))
        && kind.is_none_or(|k| k.weapon.is_none())
    {
        r.push("a patrol needs a carrier whose aircraft has a weapon".into());
    }
    if steps().any(|s| matches!(s, StepDef::Loiter { .. })) && a.carrier.is_none() {
        r.push("a loiter needs a carrier".into());
    }
}

fn check(a: &AbilityDef, units: &[UnitDef], r: &mut Report<'_>) {
    r.name(&a.name);
    r.between_u32("cost", a.cost, COST);
    r.between("cooldown", a.cooldown, COOLDOWN);
    let line = match a.target {
        TargetDef::Area { radius } => {
            r.between("radius", radius, AREA_RADIUS);
            false
        }
        TargetDef::Line { length, width } => {
            r.between("length", length, LINE_LENGTH);
            r.between("width", width, LINE_WIDTH);
            true
        }
        TargetDef::Lift { radius } => {
            r.between("radius", radius, LIFT_RADIUS);
            false
        }
    };
    let before = r.problems.len();
    let mut does = false;
    let mut loitered = false;
    for (i, step) in a.steps.iter().enumerate() {
        let path = format!("steps[{i}]");
        if let StepDef::Repeat {
            count,
            interval,
            step: inner,
        } = step
        {
            r.between_u32(&format!("{path}: count"), *count, COUNT);
            r.between(&format!("{path}: interval"), *interval, INTERVAL);
            if matches!(**inner, StepDef::Repeat { .. }) {
                r.push(format!("{path}: a repeat can't hold a repeat"));
            } else if matches!(**inner, StepDef::Loiter { .. }) {
                r.push(format!("{path}: a repeat can't hold a loiter"));
            } else if matches!(
                **inner,
                StepDef::Pickup { .. } | StepDef::SetDown { .. } | StepDef::Drop { .. }
            ) {
                r.push(format!(
                    "{path}: a repeat can't hold a pickup, a setDown or a drop"
                ));
            } else {
                let at = Place { line, loitered };
                does |= primitive(inner, &format!("{path}.step"), at, r);
            }
        } else {
            if matches!(step, StepDef::Loiter { .. }) && loitered {
                r.push(format!("{path}: an ability loiters at most once"));
            }
            does |= primitive(step, &path, Place { line, loitered }, r);
            loitered |= matches!(step, StepDef::Loiter { .. });
        }
    }
    if !does {
        r.push("steps do nothing".into());
    }
    if r.problems.len() == before {
        let lasts = compile(&a.steps, units)
            .last()
            .map_or(0.0, |b| b.at.seconds());
        if lasts > LONGEST + 1e-3 {
            r.push(format!("its steps last {lasts} s, more than {LONGEST}"));
        }
    }
}

/// Where a step stands: whether its ability's target is a line, and whether a loiter comes
/// before it.
#[derive(Clone, Copy)]
struct Place {
    line: bool,
    loitered: bool,
}

/// Checks a step that isn't a repeat. Returns whether it does something (an impact, a
/// reveal or a patrol).
fn primitive(step: &StepDef, path: &str, at: Place, r: &mut Report<'_>) -> bool {
    let Place { line, loitered } = at;
    let field = |name: &str| format!("{path}: {name}");
    match *step {
        StepDef::Delay { seconds } => {
            r.between(&field("seconds"), seconds, DELAY);
            false
        }
        StepDef::Impact {
            place,
            only,
            spread,
            radius,
            damage,
            suppression,
            structure_damage,
        } => {
            r.between(&field("radius"), radius, IMPACT_RADIUS);
            r.between(&field("damage"), damage, DAMAGE);
            r.between(&field("structureDamage"), structure_damage, DAMAGE);
            r.between(&field("suppression"), suppression, UNIT);
            r.between(&field("spread"), spread, SPREAD);
            if place == ImpactPlace::Along && !line {
                r.push(format!("{path}: \"along\" needs a line target"));
            }
            if place == ImpactPlace::Largest && line {
                r.push(format!("{path}: \"largest\" needs an area target"));
            }
            if only != Quarry::Any && place != ImpactPlace::Largest {
                r.push(format!("{path}: \"only\" needs place \"largest\""));
            }
            if place == ImpactPlace::Dive && !loitered {
                r.push(format!("{path}: \"dive\" needs a loiter before it"));
            }
            true
        }
        StepDef::Reveal {
            radius, seconds, ..
        } => {
            r.between(&field("radius"), radius, REVEAL_RADIUS);
            r.between(&field("seconds"), seconds, REVEAL_SECONDS);
            true
        }
        StepDef::Patrol { seconds } => {
            r.between(&field("seconds"), seconds, STATION_SECONDS);
            if line {
                r.push(format!("{path}: a patrol needs an area target"));
            }
            true
        }
        StepDef::Loiter { seconds } => {
            r.between(&field("seconds"), seconds, STATION_SECONDS);
            if line {
                r.push(format!("{path}: a loiter needs an area target"));
            }
            false
        }
        StepDef::Pickup { seconds } | StepDef::SetDown { seconds } => {
            r.between(&field("seconds"), seconds, GROUND_SECONDS);
            true
        }
        StepDef::Drop { seconds, .. } => {
            r.between(&field("seconds"), seconds, FALL_SECONDS);
            if line {
                r.push(format!("{path}: a drop needs an area target"));
            }
            true
        }
        StepDef::Repeat { .. } => unreachable!("handled by the caller"),
    }
}
