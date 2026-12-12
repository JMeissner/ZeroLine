//! Tests 6 and 7: both sides use the same code path, and a new ability comes from content
//! alone.

use super::{TICKS_PER_SECOND, cast, explosions, point, reasons, road, run};
use crate::content::{AbilityDef, AbilityLook, ImpactPlace, StepDef, TargetDef};
use crate::core::events::EventQueue;
use crate::core::math::{Vec2, vec2};
use crate::forces::{Side, SquadOrder};
use crate::orders::Command;
use crate::output::{PresentationEvent, View};
use crate::testing::{TestMap, TestWorld, step};
use crate::tests::matchups::line;

/// The blasts of a barrage at (60, 40) on a rifle squad standing there, cast at tick 0 by
/// `side`: the player's command (the defender), or a fixed command list's through the
/// commander's queue (the attacker), from the side's gun in the north-west corner. The squad
/// is the other side's: the forces mirror.
fn barrage_by(side: Side, seed: u64) -> (Vec<(u32, Vec2)>, crate::abilities::Strike, Vec<u8>) {
    let target = vec2(60.0, 40.0);
    let mut w = TestWorld::shipped()
        .seed(seed)
        .map(road())
        .abilities(side, &["artillery_barrage"], (10, 5.0, 10))
        .structure("artillery_gun", side, 0, 0)
        .squad(
            "rifle_squad",
            side.other(),
            SquadOrder::Hold,
            &line(60.0, 40.0, 10),
        )
        .build();
    let c = cast(&w, "artillery_barrage", point(target));
    let mut events = Vec::new();
    let first = if side == w.mission.player {
        step(&mut w, &[c])
    } else {
        let (mut commands, mut out) = (EventQueue::default(), EventQueue::default());
        crate::ai::run(
            &mut Fixed(vec![c]),
            &mut crate::core::rng::Rng::new(seed, 7),
            &crate::testing::commander_reads(&w).view(),
            &mut commands,
            &mut out,
        );
        // `ai::decide` adds its commands to the same queue, which `orders` applies as the
        // commander's side's.
        w.events.commander = commands;
        step(&mut w, &[])
    };
    assert_eq!(reasons(&first), Vec::<String>::new());
    events.push((0, first.events));
    let (_, strike) = w.abilities.strikes().next().map(|(i, s)| (i, *s)).unwrap();
    let snapshot = crate::output::snapshot(&w, View::All);
    let record = snapshot.strikes().next().unwrap();
    let packed = [
        record.from.x.to_le_bytes(),
        record.from.y.to_le_bytes(),
        record.to.x.to_le_bytes(),
        record.to.y.to_le_bytes(),
        record.first.to_le_bytes(),
        record.end.to_le_bytes(),
        u32::from(record.def).to_le_bytes(),
    ]
    .concat();
    for t in 1..15 * TICKS_PER_SECOND {
        events.push((t, step(&mut w, &[]).events));
    }
    (explosions(&events), strike, packed)
}

/// A doctrine that issues a fixed list of commands once.
struct Fixed(Vec<Command>);

impl crate::ai::Doctrine for Fixed {
    fn decide(
        &mut self,
        _: &crate::ai::CommanderView<'_>,
        _: &mut crate::core::rng::Rng,
        out: &mut crate::ai::Decision,
    ) {
        out.commands.append(&mut self.0);
    }

    fn intel(&self) -> crate::ai::Intel {
        crate::ai::Intel::Quiet
    }
}

#[test]
fn both_sides_use_the_same_code_path() {
    for seed in 1..=3 {
        let (player, a, pa) = barrage_by(Side::Defender, seed);
        let (commander, b, pb) = barrage_by(Side::Attacker, seed);
        assert_eq!(player.len(), 16);
        assert_eq!(player, commander, "seed {seed}");
        assert_eq!((a.side, b.side), (Side::Defender, Side::Attacker));
        assert_eq!(
            crate::abilities::Strike {
                side: Side::Defender,
                ..b
            },
            a
        );
        assert_eq!(pa, pb, "the packed strike differs only in its side");
    }
}

/// Two abilities no code knows about: a mortar (6 shells after 3 s on a 15 m circle) and a
/// flare (a 40 m reveal for 10 s, at once).
fn mortar_and_flare() -> [AbilityDef; 2] {
    [
        AbilityDef {
            id: "mortar".into(),
            name: "Mortar".into(),
            cost: 1,
            cooldown: 10.0,
            target: TargetDef::Area { radius: 15.0 },
            look: AbilityLook::Shells,
            assets: None,
            approach: crate::content::ApproachDef::None,
            carrier: None,
            steps: vec![
                StepDef::Delay { seconds: 3.0 },
                StepDef::Repeat {
                    count: 6,
                    interval: 0.25,
                    step: Box::new(StepDef::Impact {
                        place: ImpactPlace::Scatter,
                        only: crate::content::Quarry::Any,
                        spread: 0.0,
                        radius: 4.0,
                        damage: 60.0,
                        suppression: 0.6,
                        structure_damage: 0.0,
                    }),
                },
            ],
        },
        AbilityDef {
            id: "flare".into(),
            name: "Flare".into(),
            cost: 1,
            cooldown: 20.0,
            target: TargetDef::Area { radius: 40.0 },
            look: AbilityLook::Drone,
            assets: None,
            approach: crate::content::ApproachDef::None,
            carrier: None,
            steps: vec![StepDef::Reveal {
                radius: 40.0,
                seconds: 10.0,
                only: crate::content::Quarry::Any,
            }],
        },
    ]
}

#[test]
fn new_abilities_come_from_content_alone() {
    let rows: Vec<String> = (0..40)
        .map(|_| {
            (0..100)
                .map(|x| if (50..90).contains(&x) { 'T' } else { '.' })
                .collect()
        })
        .collect();
    let rows: Vec<&str> = rows.iter().map(String::as_str).collect();
    let mut w = TestWorld::shipped()
        .map(TestMap::rows(&rows))
        .tune(|c| c.abilities.extend(mortar_and_flare()))
        .abilities(Side::Defender, &["mortar", "flare"], (5, 10.0, 10))
        .squad(
            "rifle_squad",
            Side::Defender,
            SquadOrder::Hold,
            &line(20.0, 40.0, 10),
        )
        .squad(
            "rifle_squad",
            Side::Attacker,
            SquadOrder::Hold,
            &line(140.0, 40.0, 10),
        )
        .build();
    let mortar = cast(&w, "mortar", point(vec2(140.0, 40.0)));
    let flare = cast(&w, "flare", point(vec2(140.0, 40.0)));
    let first = step(&mut w, &[mortar, flare]);
    assert_eq!(reasons(&first), Vec::<String>::new());
    let called = first
        .events
        .iter()
        .filter(|e| matches!(e, PresentationEvent::StrikeCalled { .. }))
        .count();
    assert_eq!(called, 2);
    // The flare lights at once (seen from the next fog swap); the mortar is in every view
    // until its last shell.
    let mut events = run(&mut w, crate::vision::VISION_PERIOD, Vec::new());
    let defender = crate::output::snapshot(&w, View::of(Side::Defender));
    assert_eq!(defender.effects().count(), 1);
    assert!(defender.agents().any(|a| a.side == Side::Attacker as u8));
    assert_eq!(
        crate::output::snapshot(&w, View::of(Side::Attacker))
            .strikes()
            .count(),
        1
    );
    events.extend(
        run(&mut w, 5 * TICKS_PER_SECOND, Vec::new())
            .into_iter()
            .map(|(t, e)| (t + crate::vision::VISION_PERIOD, e)),
    );
    let blasts = explosions(&events);
    assert_eq!(blasts.len(), 6);
    assert_eq!(blasts[0].0 + 1, 3 * TICKS_PER_SECOND, "3 s after the cast");
    assert!(
        blasts
            .iter()
            .all(|(_, at)| (*at - vec2(140.0, 40.0)).length() <= 15.0 + 1e-3)
    );
    assert_eq!(w.economy.points(Side::Defender), 3);
}
