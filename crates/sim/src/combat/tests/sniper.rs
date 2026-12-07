//! A sniper: fires past his own sight at what his side sees, the most valuable squad first.

use super::*;

#[test]
fn a_sniper_ranks_the_most_valuable_squad_first() {
    // Worth per soldier: AT team 110 ÷ 3, MG team 120 ÷ 4, rifles 85 ÷ 10. The rifles are
    // nearest, the AT team farthest.
    let mut w = TestWorld::shipped()
        .map(TestMap::open(100, 40))
        .squad(
            "sniper_team",
            Side::Defender,
            SquadOrder::Hold,
            &line(20.0, 2),
        )
        .squad(
            "rifle_squad",
            Side::Attacker,
            SquadOrder::Hold,
            &line(60.0, 10),
        )
        .squad("mg_team", Side::Attacker, SquadOrder::Hold, &line(100.0, 4))
        .squad("at_team", Side::Attacker, SquadOrder::Hold, &line(130.0, 3))
        .build();
    fire_once(&mut w);
    let at = squad_of(&w, Side::Attacker, "at_team");
    let mg = squad_of(&w, Side::Attacker, "mg_team");
    let rifles = squad_of(&w, Side::Attacker, "rifle_squad");
    assert_eq!(
        candidates(&w, Side::Defender, "sniper_team"),
        [at, mg, rifles]
    );
    // A rifle squad, which picks the nearest, ranks them the other way round.
    let mut w = TestWorld::shipped()
        .map(TestMap::open(100, 40))
        .squad(
            "rifle_squad",
            Side::Defender,
            SquadOrder::Hold,
            &line(20.0, 10),
        )
        .squad(
            "rifle_squad",
            Side::Attacker,
            SquadOrder::Hold,
            &line(60.0, 10),
        )
        .squad("mg_team", Side::Attacker, SquadOrder::Hold, &line(100.0, 4))
        .squad("at_team", Side::Attacker, SquadOrder::Hold, &line(130.0, 3))
        .build();
    fire_once(&mut w);
    let first = candidates(&w, Side::Defender, "rifle_squad")[0];
    assert_eq!(first, squad_of(&w, Side::Attacker, "rifle_squad"));
}

#[test]
fn a_sniper_fires_only_at_what_his_side_sees() {
    // An MG team 230 m off: inside the sniper's 300 m range, past his 140 m sight.
    let world = |spotter: bool| {
        let mut b = TestWorld::shipped()
            .map(TestMap::open(150, 40))
            .squad(
                "sniper_team",
                Side::Defender,
                SquadOrder::Hold,
                &line(20.0, 2),
            )
            .squad("mg_team", Side::Attacker, SquadOrder::Hold, &line(250.0, 4));
        if spotter {
            b = b.squad(
                "rifle_squad",
                Side::Defender,
                SquadOrder::Hold,
                &line(150.0, 10),
            );
        }
        b.build()
    };
    let mut alone = world(false);
    fire_once(&mut alone);
    assert_eq!(candidates(&alone, Side::Defender, "sniper_team"), []);
    let mut spotted = world(true);
    fire_once(&mut spotted);
    let mg = squad_of(&spotted, Side::Attacker, "mg_team");
    assert_eq!(candidates(&spotted, Side::Defender, "sniper_team"), [mg]);
    // And he hits it from there.
    let mut long_shots = 0;
    for _ in 0..60 * 20 {
        for e in step(&mut spotted, &[]).events {
            if let PresentationEvent::Shot {
                side: Side::Defender,
                from,
                to,
                ..
            } = e
                && (to - from).length() > 200.0
            {
                long_shots += 1;
            }
        }
    }
    assert!(long_shots > 0, "no long shot in a minute");
}

#[test]
fn a_sniper_turns_to_a_more_valuable_squad() {
    let w = TestWorld::shipped()
        .map(TestMap::open(100, 40))
        .squad(
            "sniper_team",
            Side::Defender,
            SquadOrder::Hold,
            &line(20.0, 2),
        )
        .squad(
            "rifle_squad",
            Side::Attacker,
            SquadOrder::Hold,
            &line(60.0, 10),
        )
        .squad("mg_team", Side::Attacker, SquadOrder::Hold, &line(100.0, 4))
        .squad("apc", Side::Attacker, SquadOrder::Hold, &line(120.0, 2))
        .build();
    let c = &w.content;
    let mg = squad_of(&w, Side::Attacker, "mg_team");
    let rifles = squad_of(&w, Side::Attacker, "rifle_squad");
    let apc = squad_of(&w, Side::Attacker, "apc");
    let sniper = c.weapon_of(c.unit_id("sniper_team").unwrap());
    let rifle = c.weapon_of(c.unit_id("rifle_squad").unwrap());
    let launcher = c.weapon_of(c.unit_id("at_team").unwrap());
    assert!(Combat::ranks_above(sniper, mg, rifles, &w.forces, c));
    assert!(!Combat::ranks_above(sniper, rifles, mg, &w.forces, c));
    // A weapon that picks the nearest takes them alike; one that prefers armor doesn't.
    assert!(!Combat::ranks_above(rifle, mg, rifles, &w.forces, c));
    assert!(Combat::ranks_above(launcher, apc, rifles, &w.forces, c));
    assert!(!Combat::ranks_above(launcher, mg, rifles, &w.forces, c));
}
