//! Checks of `doctrines.json`.

use super::*;
use crate::content::{DoctrineDef, MethodDef, ResistanceDef};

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
    def.doctrines[0].method = MethodDef::Mass { axes: 0 };
    assert_eq!(
        messages(&def),
        ["doctrines[0]: method axes must be between 1 and 8, got 0"]
    );
    def.doctrines[0].method = MethodDef::Mass { axes: 8 };
    assert_eq!(messages(&def), Vec::<String>::new());
}

#[test]
fn a_probe_method_is_checked() {
    let mut def = TestContent::new().build();
    def.doctrines[0].method = MethodDef::Probe {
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
            "doctrines[0]: method width must be between 1 and 8, got 0",
            "doctrines[0]: method squads must be between 1 and 20, got 21",
            "doctrines[0]: method time must be between 5 and 600, got 1",
            "doctrines[0]: method resistance must not all be 0",
        ]
    );
    def.doctrines[0].method = MethodDef::Probe {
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
fn a_method_reads_from_json_and_a_mass_defaults_to_one_axis() {
    let one: DoctrineDef = serde_json::from_value(serde_json::json!({
        "id": "s", "name": "S", "period": 1,
        "method": { "kind": "mass" },
        "target": { "weights": { "weakness": 1, "depth": 1, "reach": 1, "persistence": 1 },
                    "memory": 60, "tie": 0.1 },
        "timing": { "staging": { "min": 1, "max": 2, "size": 40 }, "launch": 0.5 },
        "push": { "reserve": 0.2, "commit": { "capture": 0.3 }, "spent": 0.3,
                  "attack": { "max": 100 }, "fireSupport": { "standoff": 0.8, "scoot": 80 } }
    }))
    .expect("a steamroller");
    assert_eq!(one.method, MethodDef::Mass { axes: 1 });
    assert_eq!(one.support, crate::content::CallInsDef::default());
    let plan: MethodDef = serde_json::from_value(serde_json::json!({
        "kind": "probe", "width": 3, "squads": 2, "time": 90,
        "resistance": { "losses": 1, "seen": 1, "progress": 1 }
    }))
    .expect("a probe");
    assert!(matches!(
        plan,
        MethodDef::Probe {
            width: 3,
            squads: 2,
            ..
        }
    ));
    let unknown =
        serde_json::from_value::<MethodDef>(serde_json::json!({ "kind": "probe", "axes": 2 }));
    assert!(unknown.is_err());
}

#[test]
fn doctrine_times_and_sizes_are_checked() {
    let mut def = TestContent::new().build();
    let d = &mut def.doctrines[0];
    d.period = 0.0;
    d.timing.staging.min = 130.0;
    d.timing.staging.size = 2.0;
    d.push.attack.max = 5.0;
    d.target.memory = -1.0;
    assert_eq!(
        messages(&def),
        [
            "doctrines[0]: period must be between 0.05 and 10, got 0",
            "doctrines[0]: timing staging min (130) is more than max (120)",
            "doctrines[0]: timing staging size must be between 4 and 120, got 2",
            "doctrines[0]: push attack max must be between 10 and 1200, got 5",
            "doctrines[0]: target memory must be between 0 and 600, got -1",
        ]
    );
}

#[test]
fn doctrine_shares_and_weights_are_checked() {
    let mut def = TestContent::new().build();
    let d = &mut def.doctrines[0];
    d.timing.launch = -0.1;
    d.push.reserve = 1.5;
    d.push.commit.capture = 2.0;
    d.push.spent = Scalar::NAN;
    d.target.tie = 3.0;
    assert_eq!(
        messages(&def),
        [
            "doctrines[0]: timing launch must be between 0 and 1, got -0.1",
            "doctrines[0]: push reserve must be between 0 and 1, got 1.5",
            "doctrines[0]: push commit capture must be between 0 and 1, got 2",
            "doctrines[0]: push spent must be between 0 and 1, got NaN",
            "doctrines[0]: target tie must be between 0 and 1, got 3",
        ]
    );
    let mut def = TestContent::new().build();
    let w = &mut def.doctrines[0].target.weights;
    w.depth = 11.0;
    assert_eq!(
        messages(&def),
        ["doctrines[0]: target weights depth must be between 0 and 10, got 11"]
    );
    let w = &mut def.doctrines[0].target.weights;
    (w.weakness, w.depth, w.reach, w.persistence) = (0.0, 0.0, 0.0, 0.0);
    assert_eq!(
        messages(&def),
        ["doctrines[0]: target weights must not all be 0"]
    );
}

#[test]
fn the_loaded_doctrine_counts_in_ticks() {
    let content = Content::load(&shipped_content_def()).unwrap();
    let id = content.doctrine_id("steamroller").expect("shipped");
    let d = content.doctrine(id);
    assert_eq!(d.name, "Steamroller");
    assert_eq!(d.period.0, 20);
    assert_eq!(
        (d.timing.staging_min.0, d.timing.staging_max.0),
        (600, 2400)
    );
    assert_eq!(d.push.attack_max.0, 4800);
    assert_eq!(d.target.memory.0, 1200);
    assert!(content.doctrine_id("steamroler").is_none());
}

#[test]
fn what_it_calls_in_must_fit_its_slot() {
    use crate::content::{AirCareDef, BombardDef, DropDef, EscortDef, StrikeAtDef};
    let bombard = |ability: &str| BombardDef {
        ability: ability.into(),
        min: 1,
        clear: 1.0,
    };
    let at = |ability: &str| StrikeAtDef {
        ability: ability.into(),
        clear: 9.0,
    };
    let mut def = crate::testing::shipped_content_def();
    let d = &mut def.doctrines[0];
    d.support.strafe = vec![bombard("air_strike"), bombard("gunship")];
    d.support.precision = vec![bombard("nothing")];
    d.support.suppress = vec![at("recon_drone")];
    d.support.hunt = vec![StrikeAtDef {
        clear: 1.0,
        ..at("cruise_missile")
    }];
    d.support.drop = Some(DropDef {
        ability: "airlift".into(),
        most: 101,
    });
    d.support.air = Some(AirCareDef {
        risk: -1.0,
        memory: 601.0,
    });
    d.push.escort = Some(EscortDef {
        standoff: 1001.0,
        spacing: -1.0,
    });
    assert_eq!(
        messages(&def),
        [
            "doctrines[0]: push escort standoff must be between 0 and 1000, got 1001",
            "doctrines[0]: push escort spacing must be between 0 and 300, got -1",
            "doctrines[0]: support strafe: \"air_strike\" needs an area target",
            "doctrines[0]: support precision: no ability \"nothing\"",
            "doctrines[0]: support suppress: \"recon_drone\" needs an area target and an impact",
            "doctrines[0]: support suppress clear must be between 0 and 5, got 9",
            "doctrines[0]: support drop: \"airlift\" needs a drop step",
            "doctrines[0]: support drop most must be between 0 and 100, got 101",
            "doctrines[0]: support air risk must be between 0 and 10, got -1",
            "doctrines[0]: support air memory must be between 0 and 600, got 601",
        ]
    );
}
