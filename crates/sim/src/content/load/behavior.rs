//! Checks of the behavior rules (`behavior.json`).

use crate::content::defs::BehaviorDef;
use crate::content::load::{ContentProblem, ContentSubject, Report};
use crate::core::clock::{TICK_SECONDS, TICKS_PER_SECOND};
use crate::core::math::Scalar;

const RATE: (Scalar, Scalar) = (0.0, 10.0);
const UNIT: (Scalar, Scalar) = (0.0, 1.0);
const CASCADE_RADIUS: (Scalar, Scalar) = (0.0, 500.0);
const ROUT_SPEED: (Scalar, Scalar) = (0.5, 3.0);
const SUPPORT_FULL: (Scalar, Scalar) = (1.0, 1000.0);
const OUTNUMBERED: (Scalar, Scalar) = (1.0, 5.0);

pub(super) fn behavior(b: &BehaviorDef, problems: &mut Vec<ContentProblem>) {
    let mut r = Report {
        problems,
        subject: ContentSubject::Behavior,
    };
    let m = &b.morale;
    r.between("morale casualty", m.casualty, RATE);
    r.between("morale suppression", m.suppression, RATE);
    r.between("morale recovery", m.recovery, RATE);
    r.between("morale calm", m.calm, UNIT);
    r.between("morale garrison", m.garrison, UNIT);
    r.between("cascade radius", m.cascade.radius, CASCADE_RADIUS);
    r.between("cascade shock", m.cascade.shock, UNIT);
    r.between("support radius", m.support.radius, CASCADE_RADIUS);
    r.between("support full", m.support.full, SUPPORT_FULL);
    r.between("support steady", m.support.steady, UNIT);
    r.between("support outnumbered", m.support.outnumbered, OUTNUMBERED);

    let (breaks, fall_back, rally) = (b.breaking.below, b.fall_back.below, b.rally);
    if !(breaks.is_finite() && breaks > 0.0) {
        r.push(format!("break must be above 0, got {breaks}"));
    }
    if !below(breaks, fall_back) {
        r.push(format!(
            "break ({breaks}) must be below fallBack ({fall_back})"
        ));
    }
    if !below(fall_back, rally) {
        r.push(format!(
            "fallBack ({fall_back}) must be below rally ({rally})"
        ));
    }
    if !below(rally, 1.0 + Scalar::EPSILON) {
        r.push(format!("rally must be at most 1, got {rally}"));
    }

    for (what, seconds) in [
        ("fallBack seconds", b.fall_back.seconds),
        ("rout seconds", b.rout.seconds),
    ] {
        if !(seconds.is_finite() && seconds >= TICK_SECONDS) {
            r.push(format!("{what} must be at least one tick, got {seconds}"));
        }
    }
    r.between("rout speed", b.rout.speed, ROUT_SPEED);
    r.between("contact suppression", b.contact.suppression, UNIT);
    r.non_negative("contact memory", b.contact.memory);
    r.between("cover distance", b.cover.distance, UNIT);
    let every = b.out_of_contact.every;
    if !(1..=TICKS_PER_SECOND).contains(&every) {
        r.push(format!(
            "outOfContact every must be 1–{TICKS_PER_SECOND} ticks, got {every}"
        ));
    }
    r.non_negative("outOfContact margin", b.out_of_contact.margin);
}

/// `a < b`, and false if either is NaN.
fn below(a: Scalar, b: Scalar) -> bool {
    a < b
}
