//! Minefields: each tick, each enemy soldier standing in a field (positions from the start
//! of the tick, as in the spatial hash) sets off one of its mines with the field's chance.
//! At most one mine per field per tick. A mine is an `Explosion` at the soldier, which
//! `explode` turns into hits on everyone near (friends too); `map::build` takes the charge.
//! A side's own soldiers never set off its own mines, and nobody of a movement class the
//! field isn't `triggeredBy` does (infantry walk over anti-tank mines).

use crate::content::Content;
use crate::core::events::{Blast, BlastArea, EventQueue, Explosion, MineSpent};
use crate::core::ids::AgentId;
use crate::core::math::Vec2;
use crate::core::rng::Rng;
use crate::core::spatial::SpatialHash;
use crate::forces::Forces;
use crate::map::Map;
use crate::zones;

pub fn mines(
    map: &Map,
    forces: &Forces,
    spatial: &SpatialHash,
    content: &Content,
    rng: &mut Rng,
    explosions: &mut EventQueue<Explosion>,
    spent: &mut EventQueue<MineSpent>,
) {
    let cs = map.cell_size();
    for (id, field) in map.structures().iter() {
        let Some(m) = content.structure(field.def).mines() else {
            continue;
        };
        if field.charges() == 0 {
            continue;
        }
        let b = field.footprint.bounds();
        let area = crate::map::CellArea {
            x: b.min.x,
            y: b.min.y,
            width: b.max.x - b.min.x + 1,
            height: b.max.y - b.min.y + 1,
        };
        let (min, max) = zones::bounds(area, cs);
        let center = (min + max) * 0.5;
        let radius = (max - min).length() * 0.5;
        // Enemy soldiers inside who set its mines off, by agent ID so the rolls don't depend on the hash's order.
        let mut inside: Vec<(AgentId, Vec2)> = Vec::new();
        spatial.for_each_within(center, radius, |e| {
            let p = e.pos;
            let within = p.x >= min.x && p.x < max.x && p.y >= min.y && p.y < max.y;
            let sets_off = forces
                .agents
                .get(e.id)
                .and_then(|a| forces.squads.get(a.squad))
                .is_some_and(|s| {
                    s.side != field.side && m.triggered_by(content.unit(s.unit).movement)
                });
            if within && sets_off {
                inside.push((e.id, p));
            }
        });
        inside.sort_by_key(|&(id, _)| id);
        for (_, at) in inside {
            if rng.chance(m.chance) {
                explosions.push(Explosion {
                    area: BlastArea::Circle {
                        at,
                        radius: m.blast.radius,
                    },
                    damage: m.blast.damage,
                    suppression: m.blast.suppression,
                    structure_damage: 0.0,
                    from: Blast::Mine {
                        structure: field.def.0,
                    },
                });
                spent.push(MineSpent { structure: id });
                break;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::core::events::Build;
    use crate::core::grid::{Cell, CellRect};
    use crate::forces::{Side, SquadOrder};
    use crate::output::PresentationEvent;
    use crate::testing::{TestWorld, at, step};
    use crate::world::World;

    /// A minefield of the defender over cells 10–17 × 0–7 (20–36 m), and a squad of `side`
    /// walking east through it along y = 8 m.
    fn world(side: Side, seed: u64) -> World {
        field(
            "minefield",
            (Cell { x: 10, y: 0 }, Cell { x: 17, y: 7 }),
            "rifle_squad",
            side,
            &[at(4.0, 6.0), at(4.0, 8.0), at(4.0, 10.0), at(6.0, 8.0)],
            seed,
        )
    }

    /// A field of `structure` of the defender over the cells `area`, and a squad of `unit`
    /// of `side` at `from` going to x = 48 m along their mean y.
    fn field(
        structure: &str,
        area: (Cell, Cell),
        unit: &str,
        side: Side,
        from: &[crate::core::math::Vec2],
        seed: u64,
    ) -> World {
        #[allow(clippy::cast_precision_loss)]
        let y = from.iter().map(|p| p.y).sum::<f32>() / from.len() as f32;
        let mut w = TestWorld::shipped()
            .seed(seed)
            .squad(unit, side, SquadOrder::MoveTo { to: at(48.0, y) }, from)
            .build();
        let mut builds = EventQueue::default();
        builds.push(Build {
            def: w.content.structure_id(structure).unwrap(),
            side: Side::Defender,
            footprint: crate::map::Footprint::Rect(CellRect {
                min: area.0,
                max: area.1,
            }),
            start: crate::core::events::StructureStart::Placed,
        });
        crate::map::build(
            &mut w.map,
            &w.content,
            &builds,
            &EventQueue::default(),
            &EventQueue::default(),
            &EventQueue::default(),
            &mut EventQueue::default(),
        );
        w
    }

    /// Runs `seconds`; returns how many mines went off and in which ticks.
    fn walk(w: &mut World, seconds: u32) -> Vec<u32> {
        let mut ticks = Vec::new();
        for t in 0..seconds * 20 {
            let out = step(w, &[]);
            let blasts = out
                .events
                .iter()
                .filter(|e| matches!(e, PresentationEvent::Explosion { .. }))
                .count();
            assert!(blasts <= 1, "{blasts} mines in one tick");
            if blasts == 1 {
                ticks.push(t);
            }
        }
        ticks
    }

    #[test]
    fn enemies_walking_through_set_off_mines_one_per_tick() {
        let mut total = 0;
        for seed in 1..=10 {
            let mut w = world(Side::Attacker, seed);
            total += walk(&mut w, 30).len();
        }
        assert!(total >= 10, "only {total} mines in 10 walks");
    }

    #[test]
    fn a_field_runs_out_of_mines_and_is_gone() {
        let mut w = world(Side::Attacker, 1);
        let def = w.content.structure_id("minefield").unwrap();
        // Certain to go off.
        w.content = {
            let mut c = crate::testing::shipped_content_def();
            if let crate::content::StructureEffectDef::Mines {
                chance,
                charges,
                blast,
                ..
            } = &mut c.structures[def.index()].effect
            {
                *chance = 10.0;
                *charges = 3;
                blast.damage = 0.0;
                blast.suppression = 0.0;
            }
            crate::content::Content::load(&c).unwrap()
        };
        let (id, _) = w.map.structures().iter().next().unwrap();
        // The field was built with the shipped charges; spend it down to 3.
        let charges = w.map.structure(id).unwrap().charges();
        let mut spent = EventQueue::default();
        for _ in 3..charges {
            spent.push(MineSpent { structure: id });
        }
        crate::map::build(
            &mut w.map,
            &w.content,
            &EventQueue::default(),
            &EventQueue::default(),
            &EventQueue::default(),
            &spent,
            &mut EventQueue::default(),
        );
        let went_off = walk(&mut w, 30);
        assert_eq!(went_off.len(), 3, "{went_off:?}");
        assert!(w.map.structures().is_empty());
    }

    #[test]
    fn own_soldiers_set_off_nothing() {
        for seed in 1..=5 {
            let mut w = world(Side::Defender, seed);
            assert_eq!(walk(&mut w, 30), [] as [u32; 0]);
            assert_eq!(w.map.structures().len(), 1);
        }
    }

    #[test]
    fn the_same_seed_gives_the_same_detonations() {
        let a = walk(&mut world(Side::Attacker, 7), 30);
        assert_eq!(a, walk(&mut world(Side::Attacker, 7), 30));
    }

    /// The AT field over cells 10–15 × 0–3 (20–32 m × 0–8 m).
    const AT_FIELD: (Cell, Cell) = (Cell { x: 10, y: 0 }, Cell { x: 15, y: 3 });

    #[test]
    fn infantry_walk_over_anti_tank_mines() {
        let feet = [at(4.0, 2.0), at(4.0, 4.0), at(4.0, 6.0), at(6.0, 4.0)];
        for seed in 1..=5 {
            let mut w = field(
                "at_mines",
                AT_FIELD,
                "rifle_squad",
                Side::Attacker,
                &feet,
                seed,
            );
            assert_eq!(walk(&mut w, 30), [] as [u32; 0]);
            assert_eq!(
                w.map
                    .structure(w.map.structures().iter().next().unwrap().0)
                    .unwrap()
                    .charges(),
                3
            );
            // They draw nothing from the rng: the walk goes as it would without the field.
            let mut bare = TestWorld::shipped()
                .seed(seed)
                .squad(
                    "rifle_squad",
                    Side::Attacker,
                    SquadOrder::MoveTo { to: at(48.0, 4.0) },
                    &feet,
                )
                .build();
            walk(&mut bare, 30);
            assert_eq!(w.rng.fingerprint(), bare.rng.fingerprint());
        }
    }

    #[test]
    fn a_vehicle_sets_off_anti_tank_mines() {
        let def = crate::testing::shipped_content()
            .structure_id("at_mines")
            .unwrap();
        for seed in 1..=5 {
            let mut w = field(
                "at_mines",
                AT_FIELD,
                "apc",
                Side::Attacker,
                &[at(4.0, 4.0)],
                seed,
            );
            let mut blasts = 0;
            let mut lost = 0;
            for _ in 0..30 * 20 {
                for e in step(&mut w, &[]).events {
                    match e {
                        PresentationEvent::Explosion {
                            from: Blast::Mine { structure },
                            ..
                        } => {
                            assert_eq!(structure, def.0);
                            blasts += 1;
                        }
                        PresentationEvent::Killed { .. } => lost += 1,
                        _ => {}
                    }
                }
            }
            assert!(blasts >= 1, "seed {seed}: the APC drove over unharmed");
            assert_eq!(lost, 1, "seed {seed}: one mine kills an APC");
        }
    }
}
