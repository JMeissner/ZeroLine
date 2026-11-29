//! Every check of a `ContentDef`, in one place. Problems are collected, not returned at the
//! first one, and each names what it's about.

use std::fmt;

use crate::content::defs::{ContentDef, Cost, MovementClassDef, SteeringDef, UnitDef};
use crate::content::{Content, MovementClass, Unit};
use crate::core::ids::MovementClassId;
use crate::core::math::Scalar;
use crate::map::GroundKind;

const SQUAD_SIZE: (u32, u32) = (1, 50);
const RADIUS: (Scalar, Scalar) = (0.1, 5.0);
const COST: (Scalar, Scalar) = (0.25, 10.0);
const LOOKAHEAD: (u32, u32) = (1, 16);

/// One thing wrong with the content, and what it's about.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ContentProblem {
    pub subject: ContentSubject,
    pub problem: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ContentSubject {
    Content,
    Unit(String),
    MovementClass(String),
    Steering,
}

impl fmt::Display for ContentProblem {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match &self.subject {
            ContentSubject::Content => write!(f, "content: ")?,
            ContentSubject::Unit(id) => write!(f, "unit \"{id}\": ")?,
            ContentSubject::MovementClass(id) => write!(f, "movement class \"{id}\": ")?,
            ContentSubject::Steering => write!(f, "steering: ")?,
        }
        f.write_str(&self.problem)
    }
}

/// Collects problems about one subject.
struct Report<'a> {
    problems: &'a mut Vec<ContentProblem>,
    subject: ContentSubject,
}

impl Report<'_> {
    fn push(&mut self, problem: String) {
        self.problems.push(ContentProblem {
            subject: self.subject.clone(),
            problem,
        });
    }

    fn id(&mut self, id: &str, earlier: &[&str]) {
        if id.is_empty() {
            self.push("id is empty".into());
        } else if !is_snake_case(id) {
            self.push("id must be snake_case (a-z, 0-9 and _)".into());
        } else if earlier.contains(&id) {
            self.push("id is used twice".into());
        }
    }

    fn name(&mut self, name: &str) {
        if name.trim().is_empty() {
            self.push("name is empty".into());
        }
    }

    fn positive(&mut self, field: &str, v: Scalar) {
        if !(v.is_finite() && v > 0.0) {
            self.push(format!("{field} must be positive, got {v}"));
        }
    }

    fn non_negative(&mut self, field: &str, v: Scalar) {
        if !(v.is_finite() && v >= 0.0) {
            self.push(format!("{field} must be zero or more, got {v}"));
        }
    }

    fn between(&mut self, field: &str, v: Scalar, (lo, hi): (Scalar, Scalar)) {
        if !(v.is_finite() && (lo..=hi).contains(&v)) {
            self.push(format!("{field} must be between {lo} and {hi}, got {v}"));
        }
    }

    fn between_u32(&mut self, field: &str, v: u32, (lo, hi): (u32, u32)) {
        if !(lo..=hi).contains(&v) {
            self.push(format!("{field} must be between {lo} and {hi}, got {v}"));
        }
    }
}

fn is_snake_case(id: &str) -> bool {
    id.starts_with(|c: char| c.is_ascii_lowercase())
        && id
            .chars()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_')
}

pub(super) fn load(def: &ContentDef) -> Result<Content, Vec<ContentProblem>> {
    let mut problems = Vec::new();
    let mut content = Report {
        problems: &mut problems,
        subject: ContentSubject::Content,
    };
    if def.units.is_empty() {
        content.push("no units".into());
    }
    if def.movement.classes.is_empty() {
        content.push("no movement classes".into());
    }
    if def.units.len() > usize::from(u16::MAX) {
        content.push("too many units".into());
    }
    if def.movement.classes.len() > usize::from(u8::MAX) {
        content.push("too many movement classes".into());
    }

    let classes = classes(&def.movement.classes, &mut problems);
    steering(&def.movement.steering, &mut problems);
    let units = units(&def.units, &def.movement.classes, &mut problems);

    if problems.is_empty() {
        Ok(Content {
            units,
            classes,
            steering: def.movement.steering,
        })
    } else {
        Err(problems)
    }
}

fn classes(defs: &[MovementClassDef], problems: &mut Vec<ContentProblem>) -> Vec<MovementClass> {
    let mut seen: Vec<&str> = Vec::new();
    for class in defs {
        let mut r = Report {
            problems: &mut *problems,
            subject: ContentSubject::MovementClass(class.id.clone()),
        };
        r.id(&class.id, &seen);
        r.name(&class.name);
        for kind in GroundKind::ALL {
            if let Cost::Factor(f) = class.cost.get(kind) {
                r.between(&format!("cost of {}", kind.name()), f, COST);
            }
        }
        if class.cost.open.factor().is_none() {
            r.push("open ground must be passable".into());
        }
        seen.push(&class.id);
    }
    defs.iter()
        .map(|c| MovementClass::new(c.id.clone(), c.name.clone(), &c.cost))
        .collect()
}

fn steering(s: &SteeringDef, problems: &mut Vec<ContentProblem>) {
    let mut r = Report {
        problems,
        subject: ContentSubject::Steering,
    };
    r.positive("turnRate", s.turn_rate);
    r.non_negative("separationGap", s.separation_gap);
    r.non_negative("separationStrength", s.separation_strength);
    r.positive("spacing", s.spacing);
    r.between_u32("lookahead", s.lookahead, LOOKAHEAD);
    r.positive("wadeSpeed", s.wade_speed);
}

fn units(
    defs: &[UnitDef],
    classes: &[MovementClassDef],
    problems: &mut Vec<ContentProblem>,
) -> Vec<Unit> {
    let mut seen: Vec<&str> = Vec::new();
    let mut units = Vec::with_capacity(defs.len());
    for unit in defs {
        let mut r = Report {
            problems: &mut *problems,
            subject: ContentSubject::Unit(unit.id.clone()),
        };
        r.id(&unit.id, &seen);
        r.name(&unit.name);
        r.between_u32("squadSize", unit.squad_size, SQUAD_SIZE);
        r.positive("speed", unit.speed);
        r.between("radius", unit.radius, RADIUS);
        let movement = classes.iter().position(|c| c.id == unit.movement);
        if movement.is_none() {
            r.push(format!("unknown movement class \"{}\"", unit.movement));
        }
        seen.push(&unit.id);
        units.push(Unit {
            id: unit.id.clone(),
            name: unit.name.clone(),
            squad_size: unit.squad_size,
            speed: unit.speed,
            movement: MovementClassId(movement.and_then(|i| u8::try_from(i).ok()).unwrap_or(0)),
            radius: unit.radius,
        });
    }
    units
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::{TestContent, shipped_content_def};

    fn messages(def: &ContentDef) -> Vec<String> {
        match Content::load(def) {
            Ok(_) => Vec::new(),
            Err(problems) => problems.iter().map(ToString::to_string).collect(),
        }
    }

    #[test]
    fn the_shipped_content_parses_and_is_valid() {
        let def = shipped_content_def();
        let content = Content::load(&def).expect("content/*.json is valid");
        assert_eq!(content.units().count(), 6);
        let armor = content.unit_id("light_armor").unwrap();
        assert_eq!(content.class_of(armor).id, "vehicle");
        assert!(!content.class_of(armor).passable(GroundKind::Ford));
        assert_eq!(
            content
                .class_of(content.unit_id("rifle_squad").unwrap())
                .cost(GroundKind::Ford),
            Some(2.5)
        );
    }

    #[test]
    fn ids_must_be_snake_case_and_unique() {
        let def = TestContent::new()
            .unit("rifle_squad", "foot")
            .unit("rifle_squad", "foot")
            .unit("Rifle", "foot")
            .unit("", "foot")
            .build();
        assert_eq!(
            messages(&def),
            [
                "unit \"rifle_squad\": id is used twice",
                "unit \"Rifle\": id must be snake_case (a-z, 0-9 and _)",
                "unit \"\": id is empty",
                "unit \"\": name is empty",
            ]
        );
    }

    #[test]
    fn names_must_not_be_empty() {
        let mut def = TestContent::new().unit("mg_team", "foot").build();
        def.units[0].name = " ".into();
        assert_eq!(messages(&def), ["unit \"mg_team\": name is empty"]);
    }

    #[test]
    fn unit_values_are_checked() {
        let mut def = TestContent::new().unit("light_armor", "foot").build();
        def.units[0].speed = 0.0;
        def.units[0].squad_size = 51;
        def.units[0].radius = Scalar::NAN;
        assert_eq!(
            messages(&def),
            [
                "unit \"light_armor\": squadSize must be between 1 and 50, got 51",
                "unit \"light_armor\": speed must be positive, got 0",
                "unit \"light_armor\": radius must be between 0.1 and 5, got NaN",
            ]
        );
    }

    #[test]
    fn movement_classes_must_resolve() {
        let def = TestContent::new().unit("at_team", "boots").build();
        assert_eq!(
            messages(&def),
            ["unit \"at_team\": unknown movement class \"boots\""]
        );
    }

    #[test]
    fn costs_are_in_range_and_open_ground_is_passable() {
        let mut def = TestContent::new().build();
        let vehicle = &mut def.movement.classes[1];
        vehicle.cost.road = Cost::Factor(0.0);
        vehicle.cost.open = Cost::IMPASSABLE;
        assert_eq!(
            messages(&def),
            [
                "movement class \"vehicle\": cost of road must be between 0.25 and 10, got 0",
                "movement class \"vehicle\": open ground must be passable",
            ]
        );
    }

    #[test]
    fn steering_values_are_checked() {
        let mut def = TestContent::new().build();
        def.movement.steering.spacing = 0.0;
        def.movement.steering.lookahead = 0;
        assert_eq!(
            messages(&def),
            [
                "steering: spacing must be positive, got 0",
                "steering: lookahead must be between 1 and 16, got 0",
            ]
        );
    }

    #[test]
    fn there_is_at_least_one_unit_and_class() {
        let mut def = TestContent::new().build();
        def.units.clear();
        def.movement.classes.clear();
        assert_eq!(
            messages(&def),
            ["content: no units", "content: no movement classes"]
        );
    }

    #[test]
    fn unknown_fields_are_rejected() {
        let units =
            include_str!("../../../../content/units.json").replacen("\"radius\"", "\"size\"", 1);
        assert!(serde_json::from_str::<Vec<UnitDef>>(&units).is_err());
    }
}
