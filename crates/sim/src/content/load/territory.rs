//! Checks of the territory rules (`territory.json`).

use crate::content::defs::TerritoryDef;
use crate::content::load::{ContentProblem, ContentSubject, Report};
use crate::core::math::Scalar;

const CAPTURE_SECONDS: (Scalar, Scalar) = (1.0, 600.0);
const CAPTURE_SOLDIERS: (u32, u32) = (1, 100);
const OUTNUMBER: (Scalar, Scalar) = (1.0, 10.0);
const UNIT: (Scalar, Scalar) = (0.0, 1.0);
const ESTABLISH: (Scalar, Scalar) = (0.0, 600.0);
const FACTOR: (Scalar, Scalar) = (0.0, 10.0);

pub(super) fn territory(t: &TerritoryDef, problems: &mut Vec<ContentProblem>) {
    let mut r = Report {
        problems,
        subject: ContentSubject::Territory,
    };
    let c = &t.capture;
    r.between("capture seconds", c.seconds, CAPTURE_SECONDS);
    r.between_u32("capture soldiers", c.soldiers, CAPTURE_SOLDIERS);
    r.between("capture outnumber", c.outnumber, OUTNUMBER);
    r.between("capture decay", c.decay, UNIT);
    r.between("establish", t.establish, ESTABLISH);
    r.between("supply supplied", t.supply.supplied, FACTOR);
    r.between("supply cut", t.supply.cut, FACTOR);
    let m = &t.momentum;
    r.between("momentum taken", m.taken, UNIT);
    r.between("momentum retaken", m.retaken, UNIT);
    r.between("momentum decay", m.decay, UNIT);
    r.between("momentum waveSpeedup", m.wave_speedup, FACTOR);
    r.between("momentum abilitySpeedup", m.ability_speedup, FACTOR);
}
