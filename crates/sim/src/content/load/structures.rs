//! Checks of the structures (`structures.json`) and the order limits (`orders.json`).

use crate::content::defs::{
    BaseDef, ChannelDef, LineLength, MovementClassDef, OrdersDef, StandDef, StructureDef,
    StructureEffectDef, StructureShapeDef,
};
use crate::content::load::{ContentProblem, ContentSubject, Report};
use crate::content::{
    Channel, ClassSet, Mines, Stand, StructureEffect, StructureKind, StructureShape,
};
use crate::core::clock::{Duration, TICK_SECONDS};
use crate::core::ids::MovementClassId;
use crate::core::math::{Scalar, cos};
use crate::map::GroundKind;

const PRICE: (u32, u32) = (0, 100_000);
const SIZE: (u32, u32) = (1, 32);
/// How long a line may be at most, cells.
const LINE: (u32, u32) = (1, 128);
const CHARGES: (u32, u32) = (1, 100);
const CHANCE: (Scalar, Scalar) = (0.0, 10.0);
const BLAST_RADIUS: (Scalar, Scalar) = (0.5, 20.0);
const UNIT: (Scalar, Scalar) = (0.0, 1.0);
const HP: (Scalar, Scalar) = (1.0, 10_000.0);
/// How far a structure may see, m: as far as a unit.
const SIGHT: (Scalar, Scalar) = (1.0, 500.0);
/// How far an air search radar may reach, m.
const RADAR: (Scalar, Scalar) = (10.0, 50_000.0);
/// Soldier-seconds per cell.
const WORK: (Scalar, Scalar) = (1.0, 10_000.0);
const CHANNEL_REACH: (Scalar, Scalar) = (1.0, 200.0);
const TURN: (Scalar, Scalar) = (0.0, 180.0);
/// How far behind a line's middle a soldier stands, m: inside its cell on every map.
const STAND_DISTANCE: (Scalar, Scalar) = (0.0, 0.9);
/// The longest side a zone may be allowed to have, m.
const ZONE_SIDE: Scalar = 400.0;

/// The ground kinds a structure may turn its cells into.
const STRUCTURE_GROUND: [GroundKind; 6] = [
    GroundKind::Sandbags,
    GroundKind::Roadblock,
    GroundKind::Trench,
    GroundKind::Post,
    GroundKind::Teeth,
    GroundKind::BarbedWire,
];
/// The ground no structure may stand on.
const NEVER_ON: [GroundKind; 8] = [
    GroundKind::Building,
    GroundKind::Water,
    GroundKind::Sandbags,
    GroundKind::Roadblock,
    GroundKind::Trench,
    GroundKind::Post,
    GroundKind::Teeth,
    GroundKind::BarbedWire,
];

pub(super) fn structures(
    defs: &[StructureDef],
    classes: &[MovementClassDef],
    problems: &mut Vec<ContentProblem>,
) -> Vec<StructureKind> {
    let mut seen: Vec<&str> = Vec::new();
    let mut out = Vec::with_capacity(defs.len());
    for s in defs {
        let mut r = Report {
            problems: &mut *problems,
            subject: ContentSubject::Structure(s.id.clone()),
        };
        r.id(&s.id, &seen);
        r.name(&s.name);
        r.between_u32("cost", s.cost, PRICE);
        let shape = shape(s.shape, &mut r);
        let mut on = [false; GroundKind::COUNT];
        if s.on.is_empty() {
            r.push("must stand on at least one kind of ground".into());
        }
        for name in &s.on {
            match GroundKind::from_name(name) {
                None => r.push(format!("unknown ground \"{name}\"")),
                Some(kind) if NEVER_ON.contains(&kind) => {
                    r.push(format!("can't stand on {name}"));
                }
                Some(kind) => on[kind.index()] = true,
            }
        }
        let effect = match &s.effect {
            StructureEffectDef::Ground {
                ground,
                hp,
                channel,
                stand,
                crushed_by,
            } => {
                r.between("hp", *hp, HP);
                let kind = GroundKind::from_name(ground).filter(|k| STRUCTURE_GROUND.contains(k));
                if kind.is_none() {
                    r.push(format!("unknown ground \"{ground}\""));
                }
                let channel = channel.map(|c| channel_of(c, &mut r));
                if channel.is_some() && !matches!(shape, StructureShape::Line { .. }) {
                    r.push("only a line carries a blast along it (channel)".into());
                }
                let stand = stand_of(*stand, shape, &mut r);
                StructureEffect::Ground {
                    ground: kind.unwrap_or(GroundKind::Sandbags),
                    hp: *hp,
                    channel,
                    stand,
                    crushed_by: class_set("crushedBy", crushed_by, classes, &mut r),
                }
            }
            StructureEffectDef::Mines {
                charges,
                chance,
                triggered_by,
                blast,
            } => {
                r.between_u32("charges", *charges, CHARGES);
                if triggered_by.is_empty() {
                    r.push("triggeredBy must name at least one movement class".into());
                }
                let set = class_set("triggeredBy", triggered_by, classes, &mut r);
                r.between("chance", *chance, CHANCE);
                r.between("blast radius", blast.radius, BLAST_RADIUS);
                r.non_negative("blast damage", blast.damage);
                r.between("blast suppression", blast.suppression, UNIT);
                StructureEffect::Mines(Mines {
                    charges: *charges,
                    chance: chance * TICK_SECONDS,
                    triggered_by: set,
                    blast: *blast,
                })
            }
        };
        seen.push(&s.id);
        out.push(StructureKind {
            id: s.id.clone(),
            name: s.name.clone(),
            cost: s.cost,
            shape,
            on,
            effect,
            role: s.role.clone(),
            work: s.work.map(|w| {
                r.between("work", w, WORK);
                Duration(Duration::from_seconds(w).0.max(1))
            }),
            sight: s.sight.inspect(|&v| r.between("sight", v, SIGHT)),
            radar: s.radar.map(|d| {
                r.between("radar range", d.range, RADAR);
                d.range
            }),
            base: base(s, &mut r),
        });
    }
    out
}

/// What kind of base it is, checked: one piece with hit points, so it can be lost.
fn base(s: &StructureDef, r: &mut Report<'_>) -> Option<BaseDef> {
    let base = s.base?;
    if !matches!(s.shape, StructureShapeDef::Fixed { .. })
        || !matches!(s.effect, StructureEffectDef::Ground { .. })
    {
        r.push("a base is one piece with hit points (a fixed shape, a ground effect)".into());
    }
    Some(base)
}

/// The movement classes named in `field`, each one known.
fn class_set(
    field: &str,
    names: &[String],
    classes: &[MovementClassDef],
    r: &mut Report<'_>,
) -> ClassSet {
    let mut set = ClassSet::default();
    for name in names {
        match classes.iter().position(|c| c.id == *name) {
            Some(i) => set.insert(MovementClassId(u8::try_from(i).unwrap_or(0))),
            None => r.push(format!("{field}: unknown movement class \"{name}\"")),
        }
    }
    set
}

/// A fixed shape's sides, or a line's lengths, within bounds; a line at least 1 cell long,
/// its default length between its shortest and longest.
fn shape(def: StructureShapeDef, r: &mut Report<'_>) -> StructureShape {
    let side = SIZE.0..=SIZE.1;
    match def {
        StructureShapeDef::Fixed { width, height } => {
            if !side.contains(&width) || !side.contains(&height) {
                r.push(format!(
                    "size must be {}–{} cells, got {width} × {height}",
                    SIZE.0, SIZE.1
                ));
            }
            StructureShape::Fixed { width, height }
        }
        StructureShapeDef::Line { length } => {
            let LineLength { min, default, max } = length;
            if !(LINE.0..=LINE.1).contains(&max) {
                r.push(format!(
                    "length max must be {}–{} cells, got {max}",
                    LINE.0, LINE.1
                ));
            }
            if !(min <= default && default <= max) {
                r.push(format!(
                    "length must be min ≤ default ≤ max, got {min}, {default}, {max}"
                ));
            }
            if min < 1 {
                r.push(format!("length min must be at least 1, got {min}"));
            }
            StructureShape::Line { length }
        }
    }
}

pub(super) fn orders(o: OrdersDef, problems: &mut Vec<ContentProblem>) {
    let mut r = Report {
        problems,
        subject: ContentSubject::Orders,
    };
    let (min, max) = (o.zone.min_side, o.zone.max_side);
    if !(min.is_finite() && max.is_finite() && min > 0.0 && max <= ZONE_SIDE) {
        r.push(format!(
            "zone sides must be within (0, {ZONE_SIDE}] m, got {min} and {max}"
        ));
    } else if min > max {
        r.push(format!(
            "zone minSide ({min}) must not be above maxSide ({max})"
        ));
    }
}

/// Where a soldier stands in a structure, checked: behind only a line.
fn stand_of(stand: StandDef, shape: StructureShape, r: &mut Report<'_>) -> Stand {
    match stand {
        StandDef::In => Stand::In,
        StandDef::Behind { distance } => {
            r.between("stand distance", distance, STAND_DISTANCE);
            if !matches!(shape, StructureShape::Line { .. }) {
                r.push("only a line has a side to stand behind (stand)".into());
            }
            Stand::Behind { distance }
        }
    }
}

/// How a blast runs along a line, checked.
fn channel_of(c: ChannelDef, r: &mut Report<'_>) -> Channel {
    r.between("channel reach", c.reach, CHANNEL_REACH);
    r.between("channel carry", c.carry, UNIT);
    r.between("channel turn", c.turn, TURN);
    Channel {
        reach: c.reach,
        carry: c.carry,
        turn: c.turn,
        min_cos: cos(c.turn.to_radians()),
    }
}
