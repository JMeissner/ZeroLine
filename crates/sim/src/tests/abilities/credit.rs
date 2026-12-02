//! Every death says what caused it (`Killed { by }`): the harness's ledger credits kills
//! with it.

use super::{TICKS_PER_SECOND, cast, open, run};
use crate::core::events::{Blast, Cause};
use crate::core::math::vec2;
use crate::forces::{Side, SquadOrder};
use crate::orders::Target;
use crate::output::PresentationEvent;
use crate::tests::matchups::line;

fn causes(events: &[(u32, Vec<PresentationEvent>)]) -> Vec<Cause> {
    events
        .iter()
        .flat_map(|(_, es)| es.iter())
        .filter_map(|e| match e {
            PresentationEvent::Killed { by, .. } => Some(*by),
            _ => None,
        })
        .collect()
}

#[test]
fn a_kill_by_a_shot_names_the_weapon() {
    let mut w = open(1)
        .squad(
            "rifle_squad",
            Side::Defender,
            SquadOrder::Hold,
            &line(40.0, 40.0, 10),
        )
        .squad(
            "mg_team",
            Side::Attacker,
            SquadOrder::Hold,
            &line(120.0, 40.0, 4),
        )
        .build();
    let rifle = w
        .content
        .weapon_of(w.content.unit_id("rifle_squad").unwrap());
    let rifle = w
        .content
        .weapons()
        .find(|(_, x)| x.id == rifle.id)
        .unwrap()
        .0;
    let mg = w.content.weapons().find(|(_, x)| x.id == "mg").unwrap().0;
    let causes = causes(&run(&mut w, 60 * TICKS_PER_SECOND, Vec::new()));
    assert_ne!(causes.len(), 0);
    assert!(
        causes.contains(&Cause::Weapon { weapon: rifle.0 }),
        "{causes:?}"
    );
    assert!(
        causes.contains(&Cause::Weapon { weapon: mg.0 }),
        "{causes:?}"
    );
}

#[test]
fn a_kill_by_a_strike_names_the_ability_and_its_caller() {
    let mut w = open(1)
        .squad(
            "rifle_squad",
            Side::Attacker,
            SquadOrder::Hold,
            &line(60.0, 40.0, 10),
        )
        .build();
    let c = cast(
        &w,
        "air_strike",
        Target::Line {
            from: vec2(15.0, 40.0),
            toward: vec2(16.0, 40.0),
        },
    );
    let ability = w.content.ability_id("air_strike").unwrap().0;
    let causes = causes(&run(&mut w, 10 * TICKS_PER_SECOND, vec![(0, c)]));
    assert_ne!(causes.len(), 0);
    assert!(
        causes.iter().all(|&c| c
            == Cause::Blast {
                from: Blast::Ability {
                    ability,
                    side: Side::Defender
                }
            }),
        "{causes:?}"
    );
}
