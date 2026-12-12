//! Checks of the doctrines (`doctrines.json`).

use crate::content::DoctrineTuning;
use crate::content::defs::{
    AbilityDef, BombardDef, CallInsDef, DoctrineDef, FitDef, MethodDef, PushDef, StepDef,
    TargetDef, TargetingDef, TimingDef,
};
use crate::content::load::{ContentProblem, ContentSubject, Report};
use crate::core::ids::AbilityDefId;
use crate::core::math::Scalar;

const PERIOD: (Scalar, Scalar) = (0.05, 10.0);
const STAGING: (Scalar, Scalar) = (0.0, 600.0);
const UNIT: (Scalar, Scalar) = (0.0, 1.0);
const ATTACK: (Scalar, Scalar) = (10.0, 1200.0);
const MEMORY: (Scalar, Scalar) = (0.0, 600.0);
const WEIGHT: (Scalar, Scalar) = (0.0, 10.0);
const FIT: (Scalar, Scalar) = (-10.0, 10.0);
const BOMBARD_MIN: (u32, u32) = (1, 100);
const DROP_MOST: (u32, u32) = (0, 100);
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
        method(&mut r, &d.method);
        timing(&mut r, &d.timing, zone_max_side);
        push(&mut r, &d.push);
        target(&mut r, &d.target);
        support(&mut r, &d.support, abilities);
        fit(&mut r, &d.fit);
        if let Some(l) = d.traits.learns {
            r.between("traits learns fresh", l.fresh, WEIGHT);
            r.between("traits learns spread", l.spread, (1.0, 4.0));
            let wide = d.timing.staging.size * l.spread;
            if wide > zone_max_side {
                r.push(format!(
                    "traits learns spread: a staging zone {wide} m wide is more than the {zone_max_side} m a zone may be"
                ));
            }
        }
        if let Some(a) = d.traits.adapts {
            r.between("traits adapts shift", a.shift, (0.0, 10.0));
            r.between("traits adapts exploit", a.exploit, (0.0, 600.0));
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

fn method(r: &mut Report<'_>, method: &MethodDef) {
    match *method {
        MethodDef::Mass { axes } => r.between_u32("method axes", axes, AXES),
        MethodDef::Probe {
            width,
            squads,
            time,
            resistance,
        } => {
            r.between_u32("method width", width, WIDTH);
            r.between_u32("method squads", squads, PROBE_SQUADS);
            r.between("method time", time, PROBE_TIME);
            let terms = [
                ("losses", resistance.losses),
                ("seen", resistance.seen),
                ("progress", resistance.progress),
            ];
            for (name, v) in terms {
                r.between(&format!("method resistance {name}"), v, WEIGHT);
            }
            if terms.iter().all(|(_, v)| *v == 0.0) {
                r.push("method resistance must not all be 0".into());
            }
        }
        MethodDef::Broad { most } => r.between_u32("method most", most, AXES),
        MethodDef::PinAndFlank { anvil } => r.between("method anvil", anvil, (0.05, 0.8)),
        MethodDef::Bypass => {}
        MethodDef::Feint { decoy, warning } => {
            r.between("method decoy", decoy, (0.05, 0.6));
            r.between("method warning", warning, (20.0, 300.0));
        }
        MethodDef::Siege { cracked, max } => {
            r.between("method cracked", cracked, UNIT);
            r.between("method max", max, ATTACK);
        }
        MethodDef::Infiltrate { squads, groups } => {
            r.between_u32("method squads", squads, PROBE_SQUADS);
            r.between_u32("method groups", groups, WIDTH);
        }
    }
}

fn timing(r: &mut Report<'_>, timing: &TimingDef, zone_max_side: Scalar) {
    let staging = &timing.staging;
    r.between("timing staging min", staging.min, STAGING);
    r.between("timing staging max", staging.max, STAGING);
    if staging.min.is_finite() && staging.max.is_finite() && staging.min > staging.max {
        r.push(format!(
            "timing staging min ({}) is more than max ({})",
            staging.min, staging.max
        ));
    }
    r.between(
        "timing staging size",
        staging.size,
        (MIN_SIZE, zone_max_side),
    );
    r.between("timing launch", timing.launch, UNIT);
    if let Some(bait) = timing.bait {
        r.between("timing bait share", bait.share, (0.05, 0.6));
        r.between("timing bait wait", bait.wait, STAGING);
    }
}

fn push(r: &mut Report<'_>, push: &PushDef) {
    r.between("push reserve", push.reserve, UNIT);
    r.between("push commit capture", push.commit.capture, UNIT);
    r.between("push spent", push.spent, UNIT);
    r.between("push attack max", push.attack.max, ATTACK);
    let fire = push.fire_support;
    r.between("push fireSupport standoff", fire.standoff, (0.1, 1.0));
    r.between("push fireSupport scoot", fire.scoot, (0.0, 300.0));
    if let Some(escort) = push.escort {
        r.between("push escort standoff", escort.standoff, (0.0, 1000.0));
        r.between("push escort spacing", escort.spacing, (0.0, 300.0));
    }
}

fn target(r: &mut Report<'_>, target: &TargetingDef) {
    r.between("target tie", target.tie, UNIT);
    r.between("target memory", target.memory, MEMORY);
    let w = &target.weights;
    let weights = [
        ("weakness", w.weakness),
        ("depth", w.depth),
        ("reach", w.reach),
        ("persistence", w.persistence),
        ("armorSafety", w.armor_safety),
        ("fresh", w.fresh),
    ];
    for (name, v) in weights {
        r.between(&format!("target weights {name}"), v, WEIGHT);
    }
    if weights.iter().all(|(_, v)| *v == 0.0) {
        r.push("target weights must not all be 0".into());
    }
}

fn fit(r: &mut Report<'_>, fit: &FitDef) {
    let terms = [
        ("base", fit.base),
        ("armor", fit.armor),
        ("antiTank", fit.anti_tank),
        ("mg", fit.mg),
        ("shelled", fit.shelled),
        ("setbacks", fit.setbacks),
        ("artillery", fit.artillery),
        ("wide", fit.wide),
        ("repeat", fit.repeat),
    ];
    for (name, v) in terms {
        r.between(&format!("fit {name}"), v, FIT);
    }
}

fn support(r: &mut Report<'_>, support: &CallInsDef, abilities: &[AbilityDef]) {
    if let Some(air) = &support.air_strike {
        ability(
            r,
            "airStrike",
            &air.ability,
            abilities,
            "a line target",
            |a| matches!(a.target, TargetDef::Line { .. }),
        );
        bombard(r, "airStrike", air);
    }
    if let Some(drone) = &support.drone {
        ability(
            r,
            "drone",
            &drone.ability,
            abilities,
            "an area target",
            area,
        );
        r.between("support drone stale", drone.stale, MEMORY);
    }
    if let Some(b) = &support.bombard {
        ability(r, "bombard", &b.ability, abilities, "an area target", area);
        bombard(r, "bombard", b);
    }
    for (slot, list) in [
        ("strafe", &support.strafe),
        ("precision", &support.precision),
    ] {
        for b in list {
            ability(r, slot, &b.ability, abilities, "an area target", area);
            bombard(r, slot, b);
        }
    }
    for (slot, list) in [("suppress", &support.suppress), ("hunt", &support.hunt)] {
        for s in list {
            let wants = "an area target and an impact";
            ability(r, slot, &s.ability, abilities, wants, |a| {
                area(a) && a.steps.iter().any(hits)
            });
            r.between(&format!("support {slot} clear"), s.clear, CLEAR);
        }
    }
    if let Some(drop) = &support.drop {
        ability(r, "drop", &drop.ability, abilities, "a drop step", |a| {
            a.steps.iter().any(|s| matches!(s, StepDef::Drop { .. }))
        });
        r.between_u32("support drop most", drop.most, DROP_MOST);
    }
    if let Some(air) = &support.air {
        r.between("support air risk", air.risk, WEIGHT);
        r.between("support air memory", air.memory, MEMORY);
    }
}

/// A slot's ability exists and is `right` for it.
fn ability(
    r: &mut Report<'_>,
    slot: &str,
    id: &str,
    abilities: &[AbilityDef],
    needs: &str,
    right: impl Fn(&AbilityDef) -> bool,
) {
    match abilities.iter().find(|a| a.id == id) {
        None => r.push(format!("support {slot}: no ability \"{id}\"")),
        Some(a) if !right(a) => r.push(format!("support {slot}: \"{id}\" needs {needs}")),
        Some(_) => {}
    }
}

fn bombard(r: &mut Report<'_>, slot: &str, b: &BombardDef) {
    r.between_u32(&format!("support {slot} min"), b.min, BOMBARD_MIN);
    r.between(&format!("support {slot} clear"), b.clear, CLEAR);
}

fn area(a: &AbilityDef) -> bool {
    matches!(a.target, TargetDef::Area { .. })
}

/// Whether a step is an impact, or repeats one.
fn hits(step: &StepDef) -> bool {
    match step {
        StepDef::Impact { .. } => true,
        StepDef::Repeat { step, .. } => hits(step),
        _ => false,
    }
}
