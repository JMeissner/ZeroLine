//! Checks of the structures (`structures.json`) and the order limits (`orders.json`).

use crate::content::defs::{OrdersDef, StructureDef, StructureEffectDef};
use crate::content::load::{ContentProblem, ContentSubject, Report};
use crate::content::{Mines, StructureEffect, StructureKind};
use crate::core::clock::TICK_SECONDS;
use crate::core::math::Scalar;
use crate::map::GroundKind;

const PRICE: (u32, u32) = (0, 100_000);
const SIZE: (u32, u32) = (1, 32);
const CHARGES: (u32, u32) = (1, 100);
const CHANCE: (Scalar, Scalar) = (0.0, 10.0);
const BLAST_RADIUS: (Scalar, Scalar) = (0.5, 20.0);
const UNIT: (Scalar, Scalar) = (0.0, 1.0);
const HP: (Scalar, Scalar) = (1.0, 10_000.0);
/// The longest side a zone may be allowed to have, m.
const ZONE_SIDE: Scalar = 400.0;

/// The ground kinds a structure may turn its cells into.
const STRUCTURE_GROUND: [GroundKind; 2] = [GroundKind::Sandbags, GroundKind::Roadblock];
/// The ground no structure may stand on.
const NEVER_ON: [GroundKind; 4] = [
    GroundKind::Building,
    GroundKind::Water,
    GroundKind::Sandbags,
    GroundKind::Roadblock,
];

pub(super) fn structures(
    defs: &[StructureDef],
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
        let (w, h) = (s.size.width, s.size.height);
        let side = SIZE.0..=SIZE.1;
        if !side.contains(&w) || !side.contains(&h) {
            r.push(format!(
                "size must be {}–{} cells, got {w} × {h}",
                SIZE.0, SIZE.1
            ));
        }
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
            StructureEffectDef::Ground { ground, hp } => {
                r.between("hp", *hp, HP);
                let kind = GroundKind::from_name(ground).filter(|k| STRUCTURE_GROUND.contains(k));
                if kind.is_none() {
                    r.push(format!("unknown ground \"{ground}\""));
                }
                StructureEffect::Ground {
                    ground: kind.unwrap_or(GroundKind::Sandbags),
                    hp: *hp,
                }
            }
            StructureEffectDef::Mines {
                charges,
                chance,
                blast,
            } => {
                r.between_u32("charges", *charges, CHARGES);
                r.between("chance", *chance, CHANCE);
                r.between("blast radius", blast.radius, BLAST_RADIUS);
                r.non_negative("blast damage", blast.damage);
                r.between("blast suppression", blast.suppression, UNIT);
                StructureEffect::Mines(Mines {
                    charges: *charges,
                    chance: chance * TICK_SECONDS,
                    blast: *blast,
                })
            }
        };
        seen.push(&s.id);
        out.push(StructureKind {
            id: s.id.clone(),
            name: s.name.clone(),
            cost: s.cost,
            width: w,
            height: h,
            on,
            effect,
        });
    }
    out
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
