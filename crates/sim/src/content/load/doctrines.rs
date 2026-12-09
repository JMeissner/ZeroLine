//! Checks of the doctrines (`doctrines.json`).

use crate::content::DoctrineTuning;
use crate::content::defs::{AbilityDef, DoctrineDef, PlanDef, TargetDef};
use crate::content::load::{ContentProblem, ContentSubject, Report};
use crate::core::ids::AbilityDefId;
use crate::core::math::Scalar;

const PERIOD: (Scalar, Scalar) = (0.05, 10.0);
const STAGING: (Scalar, Scalar) = (0.0, 600.0);
const UNIT: (Scalar, Scalar) = (0.0, 1.0);
const ATTACK: (Scalar, Scalar) = (10.0, 1200.0);
const MEMORY: (Scalar, Scalar) = (0.0, 600.0);
const WEIGHT: (Scalar, Scalar) = (0.0, 10.0);
const BOMBARD_MIN: (u32, u32) = (1, 100);
const AXES: (u32, u32) = (1, 8);
const CLEAR: (Scalar, Scalar) = (0.0, 5.0);
const WIDTH: (u32, u32) = (1, 8);
const PROBE_SQUADS: (u32, u32) = (1, 20);
const PROBE_TIME: (Scalar, Scalar) = (5.0, 600.0);
/// The smallest staging zone, m.
const MIN_SIZE: Scalar = 4.0;

pub(super) fn doctrines(
    defs: &[DoctrineDef],
    abilities: &[AbilityDef],
    zone_max_side: Scalar,
    problems: &mut Vec<ContentProblem>,
) -> Vec<DoctrineTuning> {
    if defs.is_empty() {
        problems.push(ContentProblem {
            subject: ContentSubject::Content,
            problem: "no doctrines".into(),
        });
    }
    if defs.len() > usize::from(u8::MAX) {
        problems.push(ContentProblem {
            subject: ContentSubject::Content,
            problem: "too many doctrines".into(),
        });
    }
    for (i, d) in defs.iter().enumerate() {
        let mut r = Report {
            problems: &mut *problems,
            subject: ContentSubject::Doctrine(i),
        };
        if defs[..i].iter().any(|o| o.id == d.id) {
            r.push(format!("id \"{}\" is used twice", d.id));
        } else {
            r.id(&d.id, &[]);
        }
        r.name(&d.name);
        r.between("period", d.period, PERIOD);
        match d.plan {
            PlanDef::Steamroller { axes } => r.between_u32("plan axes", axes, AXES),
            PlanDef::Probe {
                width,
                squads,
                time,
                resistance,
            } => {
                r.between_u32("plan width", width, WIDTH);
                r.between_u32("plan squads", squads, PROBE_SQUADS);
                r.between("plan time", time, PROBE_TIME);
                let terms = [
                    ("losses", resistance.losses),
                    ("seen", resistance.seen),
                    ("progress", resistance.progress),
                ];
                for (name, v) in terms {
                    r.between(&format!("plan resistance {name}"), v, WEIGHT);
                }
                if terms.iter().all(|(_, v)| *v == 0.0) {
                    r.push("plan resistance must not all be 0".into());
                }
            }
        }
        let s = &d.staging;
        r.between("staging min", s.min, STAGING);
        r.between("staging max", s.max, STAGING);
        if s.min.is_finite() && s.max.is_finite() && s.min > s.max {
            r.push(format!(
                "staging min ({}) is more than max ({})",
                s.min, s.max
            ));
        }
        r.between("staging size", s.size, (MIN_SIZE, zone_max_side));
        r.between("launch", d.launch, UNIT);
        r.between("reserve", d.reserve, UNIT);
        r.between("commit capture", d.commit.capture, UNIT);
        r.between("spent", d.spent, UNIT);
        r.between("tie", d.tie, UNIT);
        r.between("attack max", d.attack.max, ATTACK);
        r.between("memory", d.memory, MEMORY);
        r.between("fireSupport standoff", d.fire_support.standoff, (0.1, 1.0));
        r.between("fireSupport scoot", d.fire_support.scoot, (0.0, 300.0));
        let w = &d.weights;
        let weights = [
            ("weakness", w.weakness),
            ("depth", w.depth),
            ("reach", w.reach),
            ("persistence", w.persistence),
        ];
        for (name, v) in weights {
            r.between(&format!("weights {name}"), v, WEIGHT);
        }
        if weights.iter().all(|(_, v)| *v == 0.0) {
            r.push("weights must not all be 0".into());
        }
        if let Some(b) = &d.bombard {
            match abilities.iter().find(|a| a.id == b.ability) {
                None => r.push(format!("bombard: no ability \"{}\"", b.ability)),
                Some(a) if !matches!(a.target, TargetDef::Area { .. }) => {
                    r.push(format!("bombard: \"{}\" needs an area target", b.ability));
                }
                Some(_) => {}
            }
            r.between_u32("bombard min", b.min, BOMBARD_MIN);
            r.between("bombard clear", b.clear, CLEAR);
        }
    }
    let ability = |id: &str| {
        let i = abilities.iter().position(|a| a.id == id)?;
        Some(AbilityDefId(u16::try_from(i).ok()?))
    };
    defs.iter()
        .map(|d| DoctrineTuning::new(d, ability))
        .collect()
}
