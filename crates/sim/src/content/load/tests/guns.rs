//! Checks of M16's content: a mortar's arc, an emplaced gun, a served crew.

use super::messages;
use crate::content::defs::{ContentDef, CrewDef, MobilityDef, TrajectoryDef, WeaponDef};
use crate::content::{Content, Crew, Mobility, Trajectory};
use crate::core::clock::Duration;
use crate::testing::{TestContent, shipped_content_def};

fn weapon<'a>(def: &'a mut ContentDef, id: &str) -> &'a mut WeaponDef {
    def.weapons
        .iter_mut()
        .find(|w| w.id == id)
        .expect("shipped")
}

#[test]
fn the_shipped_mortar_and_at_gun_load() {
    let content = Content::load(&shipped_content_def()).expect("valid");
    let mortar = content.unit(content.unit_id("mortar_team").unwrap());
    assert_eq!(mortar.crew, Crew::Served { guns: 1 });
    assert_eq!(mortar.mobility, Mobility::Mobile);
    let tube = content.weapon(mortar.weapon);
    assert_eq!(
        tube.trajectory,
        Trajectory::Arc {
            min_range: 40.0,
            flight: Duration::from_seconds(4.0)
        }
    );
    let gun = content.unit(content.unit_id("at_gun").unwrap());
    assert!(gun.mobility.emplaced());
    assert_eq!(gun.crew, Crew::All);
    assert_eq!(content.weapon(gun.weapon).trajectory, Trajectory::Direct);
}

#[test]
fn an_arc_weapon_bursts_and_does_nothing_else() {
    let mut def = TestContent::new().build();
    let mg = weapon(&mut def, "mg");
    mg.trajectory = TrajectoryDef::Arc {
        min_range: 200.0,
        flight: 0.0,
    };
    assert_eq!(
        messages(&def),
        [
            "weapon \"mg\": a weapon with an arc trajectory needs a blast",
            "weapon \"mg\": a weapon with an arc trajectory does only its blast: damage and \
             suppression must be 0",
            "weapon \"mg\": minRange must be at least 0 and below the range (150), got 200",
            "weapon \"mg\": flight must be between 0.1 and 60, got 0",
        ]
    );
}

#[test]
fn only_an_arc_weapon_may_do_no_damage() {
    let mut def = TestContent::new().build();
    weapon(&mut def, "rifle").damage = 0.0;
    assert_eq!(
        messages(&def),
        ["weapon \"rifle\": damage must be positive, got 0"]
    );
}

#[test]
fn an_emplaced_unit_never_moves_and_its_arc_and_shield_are_checked() {
    let mut def = TestContent::new().unit("gun", "foot").build();
    let gun = &mut def.units[0];
    gun.mobility = MobilityDef::Emplaced {
        arc: 400.0,
        shield: 1.0,
    };
    gun.wires = true;
    assert_eq!(
        messages(&def),
        [
            "unit \"gun\": mobility arc must be between 1 and 360, got 400",
            "unit \"gun\": mobility shield must be between 0 and 0.9, got 1",
            "unit \"gun\": an emplaced unit can't garrison, wire or build: it never moves",
        ]
    );
}

#[test]
fn a_served_crew_has_between_one_gun_and_one_per_soldier() {
    for (guns, problem) in [
        (
            0,
            Some("unit \"mortar\": crew guns must be between 1 and 4, got 0"),
        ),
        (
            5,
            Some("unit \"mortar\": crew guns must be between 1 and 4, got 5"),
        ),
        (4, None),
    ] {
        let mut def = TestContent::new().unit("mortar", "foot").build();
        def.units[0].crew = CrewDef::Served { guns };
        assert_eq!(messages(&def), problem.into_iter().collect::<Vec<_>>());
    }
}
