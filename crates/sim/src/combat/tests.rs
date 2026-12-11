//! Tests of target choice, fire and blasts.

use super::*;
use crate::core::events::Blast;
use crate::core::ids::DestructibleId;
use crate::core::math::{Vec2, vec2};
use crate::forces::{Side, SquadOrder};
use crate::testing::{TestMap, TestWorld, at, rect, shipped_content, step};
use crate::world::World;

/// `n` soldiers in a north–south line at `x`.
#[allow(clippy::cast_precision_loss)]
fn line(x: f32, n: usize) -> Vec<Vec2> {
    (0..n).map(|i| vec2(x, 30.0 + i as f32 * 2.0)).collect()
}

fn squad_of(w: &World, side: Side, unit: &str) -> SquadId {
    let unit = w.content.unit_id(unit).unwrap();
    w.forces
        .squads
        .iter()
        .find(|(_, s)| s.side == side && s.unit == unit)
        .map(|(id, _)| id)
        .unwrap()
}

/// One tick of `fire` only, returning its hits and events.
fn fire_once(w: &mut World) -> (Vec<Hit>, Vec<PresentationEvent>) {
    fire(
        &mut w.combat,
        &w.forces,
        &w.rosters,
        &w.map,
        &w.vision,
        &w.air,
        &w.content,
        w.clock,
        &mut w.rng,
        &mut w.events.hits,
        &mut w.events.air_hits,
        &mut w.events.fired,
        &mut w.events.explosions,
        &mut w.events.out,
    );
    w.events.fired.clear();
    w.events.explosions.clear();
    (
        w.events.hits.drain().collect(),
        w.events.out.drain().collect(),
    )
}

fn candidates(w: &World, side: Side, unit: &str) -> Vec<SquadId> {
    w.combat.candidates(squad_of(w, side, unit)).to_vec()
}

#[test]
fn a_rifle_squad_never_picks_an_apc() {
    let mut w = TestWorld::shipped()
        .map(TestMap::open(100, 40))
        .squad(
            "rifle_squad",
            Side::Defender,
            SquadOrder::Hold,
            &line(20.0, 10),
        )
        .squad("apc", Side::Attacker, SquadOrder::Hold, &line(100.0, 2))
        .build();
    fire_once(&mut w);
    assert_eq!(candidates(&w, Side::Defender, "rifle_squad"), []);
    assert_eq!(candidates(&w, Side::Attacker, "apc").len(), 1);
}

#[test]
fn an_at_team_prefers_armor_over_a_closer_rifle_squad() {
    let mut w = TestWorld::shipped()
        .map(TestMap::open(100, 40))
        .squad("at_team", Side::Defender, SquadOrder::Hold, &line(20.0, 3))
        // Scores: rifles (60 m) ~29 m gap × 2; armor (70 m) ~47 m gap × 1.
        .squad(
            "rifle_squad",
            Side::Attacker,
            SquadOrder::Hold,
            &line(60.0, 10),
        )
        .squad("apc", Side::Attacker, SquadOrder::Hold, &line(70.0, 2))
        .build();
    fire_once(&mut w);
    let armor = squad_of(&w, Side::Attacker, "apc");
    let rifles = squad_of(&w, Side::Attacker, "rifle_squad");
    assert_eq!(candidates(&w, Side::Defender, "at_team"), [armor, rifles]);
}

#[test]
fn hidden_or_distant_squads_are_not_candidates() {
    // A house between the defender and the first attacker; the second is out of range.
    let map = TestMap::open(120, 40).building("House", rect(20, 10, 4, 20), 4);
    let mut w = TestWorld::shipped()
        .map(map)
        .squad(
            "rifle_squad",
            Side::Defender,
            SquadOrder::Hold,
            &line(20.0, 10),
        )
        .squad("mg_team", Side::Attacker, SquadOrder::Hold, &line(80.0, 4))
        .squad(
            "rifle_squad",
            Side::Attacker,
            SquadOrder::Hold,
            &line(230.0, 10),
        )
        .build();
    fire_once(&mut w);
    assert_eq!(candidates(&w, Side::Defender, "rifle_squad"), []);
}

#[test]
fn shots_wait_for_the_aim_then_come_one_interval_apart() {
    // One rifleman against engineers out of their carbines' reach (90 m), who can't die.
    let mut w = TestWorld::shipped()
        .tune(|c| {
            let engineers = c.units.iter_mut().find(|u| u.id == "engineers").unwrap();
            engineers.health = 1e9;
        })
        .map(TestMap::open(80, 40))
        .squad(
            "rifle_squad",
            Side::Defender,
            SquadOrder::Hold,
            &[at(10.0, 40.0)],
        )
        .squad(
            "engineers",
            Side::Attacker,
            SquadOrder::Hold,
            &line(110.0, 6),
        )
        .build();
    let rifle = w
        .content
        .weapon_of(w.content.unit_id("rifle_squad").unwrap())
        .clone();
    let mut ticks = Vec::new();
    for tick in 0..30 * 20 {
        for e in step(&mut w, &[]).events {
            if matches!(
                e,
                PresentationEvent::Shot {
                    side: Side::Defender,
                    ..
                }
            ) {
                ticks.push(tick);
            }
        }
    }
    assert!(ticks[0] >= rifle.aim.0, "{ticks:?}");
    #[allow(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        clippy::cast_precision_loss
    )]
    let (lo, hi) = (
        (rifle.interval.0 as f32 * 0.85) as u32,
        (rifle.interval.0 as f32 * 1.15).ceil() as u32 + 1,
    );
    let gaps: Vec<u32> = ticks.windows(2).map(|p| p[1] - p[0]).collect();
    assert!(gaps.len() >= 8, "{ticks:?}");
    assert!(gaps.iter().all(|g| (lo..=hi).contains(g)), "{gaps:?}");
}

#[test]
fn misses_are_zero_damage_hits_and_every_shot_is_a_hit() {
    let mut w = TestWorld::shipped()
        .map(TestMap::open(80, 40))
        .squad("mg_team", Side::Defender, SquadOrder::Hold, &line(10.0, 4))
        .squad(
            "rifle_squad",
            Side::Attacker,
            SquadOrder::Hold,
            &line(140.0, 10),
        )
        .build();
    let (mut shots, mut hits, mut misses) = (0, 0, 0);
    for _ in 0..200 {
        for e in step(&mut w, &[]).events {
            if let PresentationEvent::Shot { hit, .. } = e {
                shots += 1;
                if hit {
                    hits += 1;
                } else {
                    misses += 1;
                }
            }
        }
    }
    assert!(hits > 0 && misses > 0, "{hits} {misses}");
    assert_eq!(shots, hits + misses);
    // The hits pushed for one tick match its shots.
    let (h, e) = fire_once(&mut w);
    let shot_count = e
        .iter()
        .filter(|x| matches!(x, PresentationEvent::Shot { .. }))
        .count();
    assert_eq!(h.len(), shot_count);
    assert!(h.iter().all(|x| x.damage >= 0.0));
}

#[test]
fn a_dead_target_is_dropped() {
    let mut w = TestWorld::shipped()
        .map(TestMap::open(80, 40))
        .squad(
            "rifle_squad",
            Side::Defender,
            SquadOrder::Hold,
            &[at(10.0, 40.0)],
        )
        .squad(
            "rifle_squad",
            Side::Attacker,
            SquadOrder::Hold,
            &line(60.0, 2),
        )
        .build();
    let shooter = w.forces.agents.iter().next().unwrap().0;
    let attackers: Vec<AgentId> = w.forces.agents.iter().skip(1).map(|(id, _)| id).collect();
    fire_once(&mut w);
    w.combat.aims.insert(
        shooter,
        Aim::Engaging {
            target: attackers[0],
            next_shot: w.clock,
        },
    );
    w.forces.agents.remove(attackers[0]);
    w.rosters.rebuild(&w.forces.agents);
    fire_once(&mut w);
    match w.combat.aim(shooter) {
        Some(Aim::Engaging { target, .. }) => assert_eq!(target, attackers[1]),
        other => panic!("expected a new target, got {other:?}"),
    }
}

#[test]
fn a_blast_hits_everyone_inside_once_and_nobody_outside() {
    let w = TestWorld::shipped()
        .map(TestMap::open(40, 40))
        .squad(
            "rifle_squad",
            Side::Attacker,
            SquadOrder::Hold,
            &[at(10.0, 10.0), at(14.0, 10.0), at(30.0, 10.0)],
        )
        .build();
    let mut explosions = EventQueue::default();
    explosions.push(Explosion {
        area: crate::core::events::BlastArea::Circle {
            at: at(10.0, 10.0),
            radius: 5.0,
        },
        damage: 70.0,
        suppression: 0.5,
        structure_damage: 0.0,
        from: Blast::Mine { structure: 0 },
    });
    let mut hits = EventQueue::default();
    let mut out = EventQueue::default();
    explode(
        &w.spatial,
        &w.map,
        &w.content,
        &explosions,
        &EventQueue::default(),
        &mut hits,
        &mut out,
    );
    let targets: Vec<AgentId> = hits.iter().map(|h| h.target).collect();
    let ids: Vec<AgentId> = w.forces.agents.iter().map(|(id, _)| id).collect();
    assert_eq!(targets, ids[..2]);
    assert!(hits.iter().all(|h| h.source
        == Cause::Blast {
            from: Blast::Mine { structure: 0 }
        }
        && (h.damage - 70.0).abs() < 1e-6));
    assert_eq!(out.len(), 1);
    let _ = DestructibleId(0);
}

#[test]
fn the_same_world_fires_the_same_shots() {
    let run = || {
        let mut w = TestWorld::shipped()
            .map(TestMap::open(80, 40))
            .squad(
                "rifle_squad",
                Side::Defender,
                SquadOrder::Hold,
                &line(10.0, 10),
            )
            .squad(
                "rifle_squad",
                Side::Attacker,
                SquadOrder::Hold,
                &line(110.0, 10),
            )
            .build();
        (0..300)
            .flat_map(|_| step(&mut w, &[]).events)
            .collect::<Vec<_>>()
    };
    let a = run();
    assert!(a.len() > 20);
    assert_eq!(a, run());
}

/// One fearless rifleman (defender) 60 m from three engineers who can't die and can't
/// reach him.
fn range_world() -> World {
    TestWorld::shipped()
        .tune(|c| {
            let rifles = c.units.iter_mut().find(|u| u.id == "rifle_squad").unwrap();
            rifles.nerve = 10.0;
            let engineers = c.units.iter_mut().find(|u| u.id == "engineers").unwrap();
            engineers.health = 1e9;
            engineers.cover = 0.0;
            let carbine = c.weapons.iter_mut().find(|w| w.id == "carbine").unwrap();
            carbine.range = 30.0;
        })
        .map(TestMap::open(80, 40))
        .squad(
            "rifle_squad",
            Side::Defender,
            SquadOrder::Hold,
            &[at(10.0, 40.0)],
        )
        .squad(
            "engineers",
            Side::Attacker,
            SquadOrder::Hold,
            &line(70.0, 3),
        )
        .build()
}

fn defender_shots(w: &mut World, ticks: u32, each: impl Fn(&mut World)) -> u32 {
    let mut shots = 0;
    for _ in 0..ticks {
        each(w);
        for e in step(w, &[]).events {
            if matches!(
                e,
                PresentationEvent::Shot {
                    side: Side::Defender,
                    ..
                }
            ) {
                shots += 1;
            }
        }
    }
    shots
}

#[test]
fn a_routed_squad_fires_no_shot() {
    let mut w = range_world();
    let rifles = squad_of(&w, Side::Defender, "rifle_squad");
    let shots = defender_shots(&mut w, 400, |w| {
        let s = w.forces.squads.get_mut(rifles).unwrap();
        s.state = crate::behavior::SquadState::Routed {
            since: crate::core::clock::Tick(0),
            to: crate::territory::Rally::Home,
        };
        s.morale = 0.0;
    });
    assert_eq!(shots, 0);
    assert!(defender_shots(&mut range_world(), 400, |_| {}) > 0);
}

#[test]
fn a_pinned_soldier_fires_again_once_his_suppression_drops() {
    let mut w = range_world();
    let pinned = w.content.combat().suppression.pinned;
    let shooter = w.forces.agents.iter().next().unwrap().0;
    let pin = |w: &mut World| w.forces.agents.get_mut(shooter).unwrap().suppression = 1.0;
    assert_eq!(defender_shots(&mut w, 300, pin), 0);
    // Left alone, he calms down below the threshold, then fires.
    let mut fired = false;
    for _ in 0..600 {
        let calm = w.forces.agents.get(shooter).unwrap().suppression < pinned;
        if defender_shots(&mut w, 1, |_| {}) > 0 {
            assert!(calm, "fired while pinned");
            fired = true;
        }
    }
    assert!(fired, "never fired again");
}

#[test]
fn a_pinned_target_is_harder_to_hit() {
    let rate = |pin: bool| {
        let mut w = range_world();
        let (mut hits, mut shots) = (0u32, 0u32);
        for _ in 0..6000 {
            if pin {
                let targets: Vec<AgentId> =
                    w.forces.agents.iter().skip(1).map(|(id, _)| id).collect();
                for t in targets {
                    w.forces.agents.get_mut(t).unwrap().suppression = 1.0;
                }
            }
            for e in step(&mut w, &[]).events {
                if let PresentationEvent::Shot {
                    hit,
                    side: Side::Defender,
                    ..
                } = e
                {
                    shots += 1;
                    hits += u32::from(hit);
                }
            }
        }
        #[allow(clippy::cast_precision_loss)]
        let r = hits as f32 / shots.max(1) as f32;
        r
    };
    let (open, prone) = (rate(false), rate(true));
    let cover = shipped_content().combat().suppression.prone_cover;
    assert!(prone < open * (1.0 - cover / 2.0), "{prone} vs {open}");
}

mod anti_air;
mod at_gun;
mod mortar;
mod radar;
mod salvo;
mod sniper;
