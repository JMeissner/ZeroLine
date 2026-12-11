//! Checks of weapons (`weapons.json`) and the combat rules (`combat.json`).

use crate::content::defs::{Calibre, CombatDef, TrajectoryDef, WeaponDef};
use crate::content::load::{ContentProblem, ContentSubject, Report};
use crate::content::{Salvo, Targets, Trajectory, Weapon};
use crate::core::clock::{Duration, TICK_SECONDS};
use crate::core::math::Scalar;
use crate::map::GroundKind;

const RANGE: (Scalar, Scalar) = (1.0, 500.0);
const PENETRATION: (u32, u32) = (0, 3);
const UNIT: (Scalar, Scalar) = (0.0, 1.0);
const COVER: (Scalar, Scalar) = (-1.0, 0.9);
const HILL: (Scalar, Scalar) = (1.0, 2.0);
const RECOVERY: (Scalar, Scalar) = (0.0, 10.0);
const FIRE_RATE: (Scalar, Scalar) = (0.0, 10.0);
const MARGIN: (Scalar, Scalar) = (0.0, 50.0);
const PRONE_COVER: (Scalar, Scalar) = (0.0, 0.9);
const WIRE_WORK: (Scalar, Scalar) = (1.0, 10_000.0);
const WIRE_REACH: (Scalar, Scalar) = (1.0, 30.0);
const SHORT_SIGHT: (Scalar, Scalar) = (0.0, 100.0);
const BLAST_RADIUS: (Scalar, Scalar) = (0.5, 20.0);
const BLAST_DAMAGE: (Scalar, Scalar) = (0.0, 10_000.0);
const SCATTER: (Scalar, Scalar) = (0.0, 50.0);
/// How long a weapon takes to set up, s.
const SET_UP: (Scalar, Scalar) = (0.0, 120.0);
/// A salvo's rounds, and its reload, s.
const ROUNDS: (u32, u32) = (1, 100);
const RELOAD: (Scalar, Scalar) = (0.1, 600.0);
/// How long a lobbed shell flies, s.
const FLIGHT: (Scalar, Scalar) = (0.1, 60.0);

pub(super) fn weapons(defs: &[WeaponDef], problems: &mut Vec<ContentProblem>) -> Vec<Weapon> {
    let mut seen: Vec<&str> = Vec::new();
    for w in defs {
        let mut r = Report {
            problems: &mut *problems,
            subject: ContentSubject::Weapon(w.id.clone()),
        };
        r.id(&w.id, &seen);
        r.name(&w.name);
        r.between("range", w.range, RANGE);
        if !(w.interval.is_finite() && w.interval >= TICK_SECONDS) {
            r.push(format!(
                "interval must be at least one tick ({TICK_SECONDS} s), got {}",
                w.interval
            ));
        }
        r.non_negative("aim", w.aim);
        r.between("accuracy near", w.accuracy.near, UNIT);
        r.between("accuracy far", w.accuracy.far, UNIT);
        if w.accuracy.far > w.accuracy.near {
            r.push(format!(
                "accuracy far ({}) is above near ({})",
                w.accuracy.far, w.accuracy.near
            ));
        }
        match w.trajectory {
            // A weapon that fires only at aircraft does nothing on the ground.
            TrajectoryDef::Direct if w.targets == crate::content::defs::TargetsDef::Air => {
                r.non_negative("damage", w.damage);
            }
            TrajectoryDef::Direct => r.positive("damage", w.damage),
            TrajectoryDef::Arc { min_range, flight } => {
                // A lobbed shell does only its blast: a hit or miss is where it lands.
                if w.blast.is_none() {
                    r.push("a weapon with an arc trajectory needs a blast".into());
                }
                if w.damage != 0.0 || w.suppression != 0.0 {
                    r.push(
                        "a weapon with an arc trajectory does only its blast: damage and suppression must be 0"
                            .into(),
                    );
                }
                if !(min_range.is_finite() && min_range >= 0.0 && min_range < w.range) {
                    r.push(format!(
                        "minRange must be at least 0 and below the range ({}), got {min_range}",
                        w.range
                    ));
                }
                r.between("flight", flight, FLIGHT);
            }
        }
        r.between("setUp", w.set_up, SET_UP);
        if let Some(s) = w.salvo {
            r.between_u32("salvo rounds", s.rounds, ROUNDS);
            r.between("salvo reload", s.reload, RELOAD);
            if s.reload <= w.interval {
                r.push(format!(
                    "salvo reload ({} s) must be longer than the interval ({} s)",
                    s.reload, w.interval
                ));
            }
        }
        r.between_u32("penetration", u32::from(w.penetration), PENETRATION);
        r.between("suppression", w.suppression, UNIT);
        if let Some(b) = w.blast {
            r.between("blast radius", b.radius, BLAST_RADIUS);
            r.between("blast damage", b.damage, BLAST_DAMAGE);
            r.between("blast suppression", b.suppression, UNIT);
            r.between("blast scatter", b.scatter, SCATTER);
        }
        super::air::weapon(w, &mut r);
        seen.push(&w.id);
    }
    defs.iter()
        .map(|w| Weapon {
            id: w.id.clone(),
            name: w.name.clone(),
            range: w.range,
            interval: Duration(Duration::from_seconds(w.interval).0.max(1)),
            aim: Duration::from_seconds(w.aim),
            accuracy: w.accuracy,
            damage: w.damage,
            penetration: w.penetration,
            suppression: w.suppression,
            prefers: w.prefers,
            picks: w.picks,
            calibre: w.calibre,
            look: w.look,
            blast: w.blast,
            trajectory: Trajectory::new(w.trajectory),
            set_up: Duration::from_seconds(w.set_up),
            salvo: w.salvo.map(Salvo::new),
            targets: Targets::new(w.targets, w.air),
        })
        .collect()
}

pub(super) fn combat(c: &CombatDef, problems: &mut Vec<ContentProblem>) {
    let mut r = Report {
        problems,
        subject: ContentSubject::Combat,
    };
    for calibre in Calibre::ALL {
        for kind in GroundKind::ALL {
            r.between(
                &format!("{} cover of {}", calibre.name(), kind.name()),
                c.cover.get(calibre).get(kind),
                COVER,
            );
        }
    }
    for kind in GroundKind::ALL {
        r.between(
            &format!("blastCover of {}", kind.name()),
            c.blast_cover.get(kind),
            UNIT,
        );
    }
    r.between("shortSight", c.short_sight, SHORT_SIGHT);
    if !(c.see_out >= 0.0 && 2.0 * c.see_out <= c.short_sight) {
        r.push(format!(
            "seeOut must be between 0 and half the shortSight ({}), got {}",
            c.short_sight / 2.0,
            c.see_out
        ));
    }
    r.between("hill sight", c.hill.sight, HILL);
    r.between("hill range", c.hill.range, HILL);
    r.between("suppression recovery", c.suppression.recovery, RECOVERY);
    r.between("suppression accuracy", c.suppression.accuracy, UNIT);
    r.between("suppression fireRate", c.suppression.fire_rate, FIRE_RATE);
    r.between("suppression speed", c.suppression.speed, UNIT);
    let s = c.suppression;
    let ordered = 0.0 < s.suppressed && s.suppressed < s.pinned && s.pinned <= 1.0;
    if !ordered {
        r.push(format!(
            "suppressed ({}) must be below pinned ({}), both in (0, 1]",
            s.suppressed, s.pinned
        ));
    }
    r.between("proneCover", s.prone_cover, PRONE_COVER);
    r.between("movingAccuracy", c.moving_accuracy, UNIT);
    r.positive("scanInterval", c.scan_interval);
    r.positive("muzzleFlash", c.muzzle_flash);
    r.non_negative("demolition damage", c.demolition.damage);
    r.between("demolition suppression", c.demolition.suppression, UNIT);
    r.between("demolition margin", c.demolition.margin, MARGIN);
    r.between("wire.work", c.wire.work, WIRE_WORK);
    r.between("wire.reach", c.wire.reach, WIRE_REACH);
    r.between("build.reach", c.build.reach, WIRE_REACH);
}
