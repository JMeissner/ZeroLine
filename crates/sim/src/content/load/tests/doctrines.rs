//! Checks of `doctrines.json`.

use super::*;
use crate::content::{DoctrineDef, PlanDef, ResistanceDef};

#[test]
fn doctrine_ids_are_unique_and_there_is_one() {
    let mut def = TestContent::new().build();
    let first = def.doctrines[0].clone();
    def.doctrines.push(first);
    let twice = def.doctrines.len() - 1;
    assert_eq!(
        messages(&def),
        [format!(
            "doctrines[{twice}]: id \"steamroller\" is used twice"
        )]
    );
    def.doctrines.clear();
    assert_eq!(messages(&def), ["content: no doctrines"]);
}

#[test]
fn axes_are_one_to_eight() {
    let mut def = TestContent::new().build();
    def.doctrines[0].plan = PlanDef::Steamroller { axes: 0 };
    assert_eq!(
        messages(&def),
        ["doctrines[0]: plan axes must be between 1 and 8, got 0"]
    );
    def.doctrines[0].plan = PlanDef::Steamroller { axes: 8 };
    assert_eq!(messages(&def), Vec::<String>::new());
}

#[test]
fn a_probe_plan_is_checked() {
    let mut def = TestContent::new().build();
    def.doctrines[0].plan = PlanDef::Probe {
        width: 0,
        squads: 21,
        time: 1.0,
        resistance: ResistanceDef {
            losses: 0.0,
            seen: 0.0,
            progress: 0.0,
        },
    };
    assert_eq!(
        messages(&def),
        [
            "doctrines[0]: plan width must be between 1 and 8, got 0",
            "doctrines[0]: plan squads must be between 1 and 20, got 21",
            "doctrines[0]: plan time must be between 5 and 600, got 1",
            "doctrines[0]: plan resistance must not all be 0",
        ]
    );
    def.doctrines[0].plan = PlanDef::Probe {
        width: 3,
        squads: 2,
        time: 90.0,
        resistance: ResistanceDef {
            losses: 1.0,
            seen: 1.0,
            progress: 0.5,
        },
    };
    assert_eq!(messages(&def), Vec::<String>::new());
}

#[test]
fn a_plan_reads_from_json_and_defaults_to_one_axis() {
    let one: DoctrineDef = serde_json::from_value(serde_json::json!({
        "id": "s", "name": "S", "period": 1,
        "staging": { "min": 1, "max": 2, "size": 40 }, "launch": 0.5, "reserve": 0.2,
        "commit": { "capture": 0.3 }, "spent": 0.3, "attack": { "max": 100 }, "memory": 60,
        "tie": 0.1, "weights": { "weakness": 1, "depth": 1, "reach": 1, "persistence": 1 },
        "fireSupport": { "standoff": 0.8, "scoot": 80 }
    }))
    .expect("a steamroller");
    assert_eq!(one.plan, PlanDef::Steamroller { axes: 1 });
    let plan: PlanDef = serde_json::from_value(serde_json::json!({
        "kind": "probe", "width": 3, "squads": 2, "time": 90,
        "resistance": { "losses": 1, "seen": 1, "progress": 1 }
    }))
    .expect("a probe");
    assert!(matches!(
        plan,
        PlanDef::Probe {
            width: 3,
            squads: 2,
            ..
        }
    ));
    let unknown =
        serde_json::from_value::<PlanDef>(serde_json::json!({ "kind": "probe", "axes": 2 }));
    assert!(unknown.is_err());
}

#[test]
fn doctrine_times_and_sizes_are_checked() {
    let mut def = TestContent::new().build();
    let d = &mut def.doctrines[0];
    d.period = 0.0;
    d.staging.min = 130.0;
    d.staging.size = 2.0;
    d.attack.max = 5.0;
    d.memory = -1.0;
    assert_eq!(
        messages(&def),
        [
            "doctrines[0]: period must be between 0.05 and 10, got 0",
            "doctrines[0]: staging min (130) is more than max (120)",
            "doctrines[0]: staging size must be between 4 and 120, got 2",
            "doctrines[0]: attack max must be between 10 and 1200, got 5",
            "doctrines[0]: memory must be between 0 and 600, got -1",
        ]
    );
}

#[test]
fn doctrine_shares_and_weights_are_checked() {
    let mut def = TestContent::new().build();
    let d = &mut def.doctrines[0];
    d.launch = -0.1;
    d.reserve = 1.5;
    d.commit.capture = 2.0;
    d.spent = Scalar::NAN;
    d.tie = 3.0;
    assert_eq!(
        messages(&def),
        [
            "doctrines[0]: launch must be between 0 and 1, got -0.1",
            "doctrines[0]: reserve must be between 0 and 1, got 1.5",
            "doctrines[0]: commit capture must be between 0 and 1, got 2",
            "doctrines[0]: spent must be between 0 and 1, got NaN",
            "doctrines[0]: tie must be between 0 and 1, got 3",
        ]
    );
    let mut def = TestContent::new().build();
    let w = &mut def.doctrines[0].weights;
    w.depth = 11.0;
    assert_eq!(
        messages(&def),
        ["doctrines[0]: weights depth must be between 0 and 10, got 11"]
    );
    let w = &mut def.doctrines[0].weights;
    (w.weakness, w.depth, w.reach, w.persistence) = (0.0, 0.0, 0.0, 0.0);
    assert_eq!(messages(&def), ["doctrines[0]: weights must not all be 0"]);
}

#[test]
fn the_loaded_doctrine_counts_in_ticks() {
    let content = Content::load(&shipped_content_def()).unwrap();
    let id = content.doctrine_id("steamroller").expect("shipped");
    let d = content.doctrine(id);
    assert_eq!(d.name, "Steamroller");
    assert_eq!(d.period.0, 20);
    assert_eq!((d.staging_min.0, d.staging_max.0), (600, 2400));
    assert_eq!(d.attack_max.0, 4800);
    assert_eq!(d.memory.0, 1200);
    assert!(content.doctrine_id("steamroler").is_none());
}
