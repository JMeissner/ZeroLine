//! `ai::decide`: a doctrine's commands reach `orders` as the commander's side's, and it
//! decides only in the assault, every `period`.

use super::*;
use crate::forces::{Side, SquadOrder, SquadRef};
use crate::orders::Order;
use crate::testing::{TestWorld, at, commander_reads, rect, step, two_axis};

/// A doctrine that issues a fixed list of commands once.
struct Fixed(Vec<Command>);

impl Doctrine for Fixed {
    fn decide(&mut self, _: &CommanderView<'_>, _: &mut Rng, out: &mut Decision) {
        out.commands.append(&mut self.0);
        out.reports.push(Report::Regrouping {
            sector: crate::core::ids::SectorId(0),
        });
    }

    fn intel(&self) -> Intel {
        Intel::Quiet
    }
}

#[test]
fn a_doctrines_commands_reach_orders_as_the_attackers() {
    let mut w = TestWorld::new()
        .squad(
            "soldier",
            Side::Attacker,
            SquadOrder::Hold,
            &[at(40.0, 20.0)],
        )
        .squad(
            "soldier",
            Side::Defender,
            SquadOrder::Hold,
            &[at(10.0, 20.0)],
        )
        .build();
    let refs: Vec<SquadRef> = w
        .forces
        .squads
        .iter()
        .map(|(id, _)| SquadRef::of(id))
        .collect();
    let (attacker, defender) = (refs[0], refs[1]);
    let mut fixed = Fixed(vec![
        Command::new(Order::Advance {
            squad: attacker,
            to: at(30.0, 20.0),
        }),
        Command::new(Order::Advance {
            squad: defender,
            to: at(20.0, 20.0),
        }),
    ]);
    let mut queue = EventQueue::default();
    let mut out = EventQueue::default();
    run(
        &mut fixed,
        &mut Rng::new(1, 1),
        &commander_reads(&w).view(),
        &mut queue,
        &mut out,
    );
    let reports: Vec<_> = out.drain().collect();
    assert_eq!(
        reports,
        [PresentationEvent::Intel {
            report: Report::Regrouping {
                sector: crate::core::ids::SectorId(0)
            }
        }]
    );
    for c in queue.drain() {
        w.events.commander.push(c);
    }
    let events = step(&mut w, &[]).events;
    let order = |r: SquadRef| {
        w.forces
            .squads
            .get(w.forces.squads.find(r).unwrap())
            .unwrap()
            .order
    };
    assert_eq!(order(attacker), SquadOrder::MoveTo { to: at(30.0, 20.0) });
    assert_eq!(order(defender), SquadOrder::Hold);
    assert!(matches!(
        &events[..],
        [PresentationEvent::CommanderRejected { reason, .. }] if reason == "Not your squad"
    ));
}

#[test]
fn it_decides_only_in_the_assault_every_period() {
    let mut w = TestWorld::shipped()
        .map(two_axis('='))
        .attacker_holds(&['E', 'F'])
        .doctrine("steamroller")
        .prep(1000, rect(0, 0, 50, 200))
        .squad(
            "rifle_squad",
            Side::Attacker,
            SquadOrder::Hold,
            &[at(340.0, 200.0)],
        )
        .build();
    let intel = |events: &[PresentationEvent]| {
        events
            .iter()
            .filter(|e| matches!(e, PresentationEvent::Intel { .. }))
            .count()
    };
    for _ in 0..45 {
        assert_eq!(intel(&step(&mut w, &[]).events), 0);
    }
    assert_eq!(w.commander.intel(), Intel::Quiet);
    // The assault starts at tick 45; the first decision is at tick 60.
    step(&mut w, &[Command::new(Order::StartAssault)]);
    for _ in 46..60 {
        assert_eq!(intel(&step(&mut w, &[]).events), 0);
    }
    assert_eq!(w.clock.0, 60);
    assert_eq!(intel(&step(&mut w, &[]).events), 1);
    assert!(matches!(w.commander.intel(), Intel::Massing { .. }));
    // A scripted attack never decides.
    let w = TestWorld::new().build();
    assert!(matches!(w.commander, Commander::Scripted));
    assert_eq!(explain(&w.commander, &commander_reads(&w)).len(), 0);
}
