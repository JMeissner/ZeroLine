//! A doctrine bombards (plan M9, Decision 10): while a push gathers or goes in, it shells
//! the densest group of enemy soldiers its side sees in the target sector, if it has the
//! ability, the ability is ready, the side can pay, the group is big enough and none of its
//! own soldiers stands near the aim point. Only soldiers a ready, loaded gun of its own
//! reaches are aimed at (plan M15, Decision 9). The same order, ability and runner as the
//! player's.

use crate::ai::view::CommanderView;
use crate::content::Bombard;
use crate::core::ids::SectorId;
use crate::core::math::Vec2;
use crate::orders::{Command, Order, Target};

/// The cast, if the rule says to shell now.
pub fn bombard(view: &CommanderView<'_>, tuning: Bombard, target: SectorId) -> Option<Command> {
    let own = view.abilities().find(|a| a.ability == tuning.ability)?;
    if !own.ready || view.command_points() < own.cost {
        return None;
    }
    let seen: Vec<Vec2> = view
        .enemies()
        .filter(|s| view.sector_at(s.pos) == target)
        .map(|s| s.pos)
        .collect();
    let r2 = own.radius * own.radius;
    // The densest seen soldier in reach: the most seen soldiers within the radius (ties:
    // the first).
    let (aim, count) = seen
        .iter()
        .filter(|&&p| view.reaches(tuning.ability, p))
        .fold((None, 0usize), |best, &p| {
            let n = seen
                .iter()
                .filter(|&&q| (q - p).length_squared() <= r2)
                .count();
            if n > best.1 { (Some(p), n) } else { best }
        });
    let aim = aim?;
    if count < usize::try_from(tuning.min).unwrap_or(usize::MAX) {
        return None;
    }
    let clear = tuning.clear * own.radius;
    if view
        .own_soldiers()
        .any(|p| (p - aim).length_squared() <= clear * clear)
    {
        return None;
    }
    Some(Command::new(Order::UseAbility {
        ability: tuning.ability,
        target: Target::Point { at: aim },
    }))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ai::{Commanded, Decision, Doctrine, Effort, Push};
    use crate::content::Bombard;
    use crate::core::clock::Tick;
    use crate::core::events::{Cast, EventQueue};
    use crate::core::math::Scalar;
    use crate::forces::{Side, SquadOrder};
    use crate::mission::CommanderKind;
    use crate::testing::{TestMap, TestWorld, at, commander_reads};
    use crate::world::World;

    const WEST: SectorId = SectorId(0);

    /// 120 × 40 m: *Sector W* (x < 60 m) with a forest wall at x = 20–28 m, *Sector E* the
    /// attacker's. An attacker squad looks west from `(scout, 20)`. Defenders: five in the
    /// open at x = 50 m, two at x = 34 m (23 m from the middle of the five), and eight behind
    /// the wall at x = 8 m (hidden). With `grant`, the attacker has the barrage and a gun in
    /// the north-east corner (its middle at (117, 3)).
    fn world(scout: Scalar, grant: bool) -> World {
        builder(scout, grant).build()
    }

    fn builder(scout: Scalar, grant: bool) -> TestWorld {
        let row = format!("{}{}{}", ".".repeat(10), "T".repeat(4), ".".repeat(46));
        let sectors = format!("{}{}", "W".repeat(30), "E".repeat(30));
        let mut t = TestWorld::shipped()
            .map(TestMap::rows(&[row.as_str(); 20]).sectors(&[sectors.as_str(); 20]))
            .attacker_holds(&['E'])
            .squad(
                "rifle_squad",
                Side::Attacker,
                SquadOrder::Hold,
                &[at(scout, 18.0), at(scout, 22.0)],
            )
            .squad(
                "rifle_squad",
                Side::Defender,
                SquadOrder::Hold,
                &[at(34.0, 4.0), at(34.0, 36.0)],
            )
            .squad(
                "rifle_squad",
                Side::Defender,
                SquadOrder::Hold,
                &[
                    at(50.0, 12.0),
                    at(50.0, 16.0),
                    at(50.0, 20.0),
                    at(50.0, 24.0),
                    at(50.0, 28.0),
                ],
            )
            .squad(
                "mg_team",
                Side::Defender,
                SquadOrder::Hold,
                &(0..8u8)
                    .map(|i| at(8.0, 6.0 + 4.0 * Scalar::from(i)))
                    .collect::<Vec<_>>(),
            );
        if grant {
            t = t
                .abilities(Side::Attacker, &["artillery_barrage"], (0, 20.0, 0))
                .structure("artillery_gun", Side::Attacker, 57, 0);
        }
        t
    }

    fn tuning(w: &World) -> Bombard {
        Bombard {
            ability: w.content.ability_id("artillery_barrage").unwrap(),
            min: 4,
            clear: 1.5,
        }
    }

    fn aim(w: &World) -> Option<crate::core::math::Vec2> {
        let reads = commander_reads(w);
        match bombard(&reads.view(), tuning(w), WEST)?.order {
            Order::UseAbility {
                target: Target::Point { at },
                ..
            } => Some(at),
            other => panic!("{other:?}"),
        }
    }

    #[test]
    fn it_shells_the_densest_group_it_sees() {
        let w = world(100.0, true);
        // The middle of the five has the two within reach too: seven. The eight behind the
        // wall don't count.
        assert_eq!(aim(&w), Some(at(50.0, 20.0)));
    }

    #[test]
    fn not_without_the_ability_or_a_gun() {
        assert_eq!(aim(&world(100.0, false)), None);
        let no_gun = builder(100.0, false)
            .abilities(Side::Attacker, &["artillery_barrage"], (0, 20.0, 0))
            .build();
        assert_eq!(aim(&no_gun), None);
    }

    #[test]
    fn not_where_no_gun_reaches() {
        let reaching = |range: Scalar| {
            builder(100.0, true)
                .tune(move |def| {
                    let gun = def
                        .abilities
                        .iter_mut()
                        .find(|a| a.id == "artillery_barrage");
                    gun.unwrap().assets.as_mut().unwrap().reach =
                        crate::content::ReachDef::Within { range };
                })
                .build()
        };
        // The five are 69 m from the gun's middle.
        assert_eq!(aim(&reaching(60.0)), None);
        assert_eq!(aim(&reaching(80.0)), Some(at(50.0, 20.0)));
    }

    #[test]
    fn not_while_it_cools_down() {
        let mut w = world(100.0, true);
        let (gun, _) = w.map.structures().iter().next().unwrap();
        let mut casts = EventQueue::default();
        casts.push(Cast {
            side: Side::Attacker,
            ability: tuning(&w).ability,
            target: Target::Point { at: at(50.0, 20.0) },
            reload: crate::abilities::Reload::Asset(gun),
            origin: crate::abilities::Origin::Overhead,
        });
        crate::abilities::run(
            &mut w.abilities,
            &mut w.effects,
            &w.content,
            w.map.structures(),
            &w.air,
            &crate::abilities::Sighting {
                forces: &w.forces,
                vision: &w.vision,
                content: &w.content,
            },
            0.0,
            Tick(0),
            &casts,
            &mut w.rng,
            &mut EventQueue::default(),
            &mut EventQueue::default(),
            &mut EventQueue::default(),
        );
        assert_eq!(aim(&w), None);
        w.clock = Tick(65 * 20);
        assert_eq!(aim(&w), Some(at(50.0, 20.0)));
    }

    #[test]
    fn not_with_fewer_than_min_seen() {
        let w = world(100.0, true);
        let mut t = tuning(&w);
        t.min = 8;
        let reads = commander_reads(&w);
        assert_eq!(bombard(&reads.view(), t, WEST), None);
        t.min = 7;
        assert!(bombard(&reads.view(), t, WEST).is_some());
        // Nothing seen in another sector.
        assert_eq!(bombard(&reads.view(), tuning(&w), SectorId(1)), None);
    }

    #[test]
    fn not_near_its_own_soldiers() {
        // The scout 20 m from the five, within 1.5 × 25 m.
        assert_eq!(aim(&world(70.0, true)), None);
    }

    #[test]
    fn waiting_never_casts() {
        let w = world(100.0, true);
        let content = &w.content;
        let doctrine = content.doctrine_id("steamroller").unwrap();
        let plan = CommanderKind::doctrine(doctrine);
        let CommanderKind::Commanded(phases) = plan else {
            unreachable!("a doctrine")
        };
        let sectors = w.map.sectors.len();
        let mut s = Commanded::new(phases.clone(), content, 1, sectors);
        let reads = commander_reads(&w);
        let view = reads.view();
        let mut rng = crate::core::rng::Rng::new(1, 1);
        // Gathering on the west: the pre-bombardment.
        let mut out = Decision::default();
        s.decide(&view, &mut rng, &mut out);
        assert!(matches!(
            s.effort(),
            Effort::Pushing(Push::Gathering { target: WEST, .. })
        ));
        assert!(
            out.commands
                .iter()
                .any(|c| matches!(c.order, Order::UseAbility { .. }))
        );
        // With nothing to push with, it waits, and doesn't shell.
        let empty = TestWorld::shipped()
            .abilities(Side::Attacker, &["artillery_barrage"], (0, 20.0, 0))
            .structure("artillery_gun", Side::Attacker, 0, 0)
            .build();
        let reads = commander_reads(&empty);
        let mut waiting = Commanded::new(phases, content, 1, 1);
        let mut out = Decision::default();
        waiting.decide(&reads.view(), &mut rng, &mut out);
        assert_eq!(*waiting.effort(), Effort::Waiting);
        assert_eq!(out.commands, []);
    }
}
