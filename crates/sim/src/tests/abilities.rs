//! Abilities through the full pipeline (M9's done criterion, in code): a barrage, friendly
//! fire, an air strike, a drone, reloads and ammo (`assets`), the same code path for both sides,
//! abilities from content alone, the enemy's pre-bombardment, and whether intervening pays.
//! As with the matchups, the numbers encode the intent: when one fails, tune
//! `content/abilities.json` (then the mission's points), not the test.

use crate::core::math::{Scalar, Vec2, vec2};
use crate::forces::{Side, SquadOrder};
use crate::orders::{Command, Order, Target};
use crate::output::{PresentationEvent, View, Visual};
use crate::testing::{TestMap, TestWorld, at, step};
use crate::tests::matchups::line;
use crate::world::World;

mod assets;
mod buildings;
mod commander;
mod content;
mod credit;
mod lifts;
mod strikes;
mod watch;

const TICKS_PER_SECOND: u32 = 20;
const SEEDS: u64 = 20;

/// 200 × 80 m of open ground, with a road along y = 40 m, and an air entry, *West air*, at
/// the west edge's middle.
fn road() -> TestMap {
    let rows: Vec<String> = (0..40)
        .map(|y| {
            if y == 20 {
                "=".repeat(100)
            } else {
                ".".repeat(100)
            }
        })
        .collect();
    let rows: Vec<&str> = rows.iter().map(String::as_str).collect();
    TestMap::rows(&rows).air_entry("West air", vec2(0.0, 40.0))
}

/// `road`, where the defender (the player) has every shipped ability, and its buildings in
/// the north-west corner: an artillery gun, a drone station and an air control post.
fn open(seed: u64) -> TestWorld {
    with_buildings(TestWorld::shipped().seed(seed).map(road()).abilities(
        Side::Defender,
        &["artillery_barrage", "recon_drone", "air_strike"],
        (10, 5.0, 10),
    ))
}

/// The defender's gun, drone station and air control post in the north-west corner.
pub(super) fn with_buildings(t: TestWorld) -> TestWorld {
    t.structure("artillery_gun", Side::Defender, 0, 0)
        .structure("drone_station", Side::Defender, 4, 0)
        .structure("air_control_post", Side::Defender, 8, 0)
}

fn cast(w: &World, ability: &str, target: Target) -> Command {
    Command::new(Order::UseAbility {
        ability: w.content.ability_id(ability).unwrap(),
        target,
    })
}

fn point(p: Vec2) -> Target {
    Target::Point { at: p }
}

/// The soldiers (health, suppression) of every squad of `side`, in store order (a squad
/// with none left is gone).
fn soldiers(w: &World, side: Side) -> Vec<Vec<(Scalar, Scalar)>> {
    squads_of(w, side)
        .iter()
        .map(|&id| members(w, id))
        .collect()
}

fn squads_of(w: &World, side: Side) -> Vec<crate::core::ids::SquadId> {
    w.forces
        .squads
        .iter()
        .filter(|(_, s)| s.side == side)
        .map(|(id, _)| id)
        .collect()
}

/// A squad's soldiers (health, suppression); none once it's gone.
fn members(w: &World, squad: crate::core::ids::SquadId) -> Vec<(Scalar, Scalar)> {
    w.forces
        .agents
        .iter()
        .filter(|(_, a)| a.squad == squad)
        .map(|(_, a)| (a.health, a.suppression))
        .collect()
}

/// Steps `w`, the commands at their ticks (counted from now); returns every tick's events.
fn run(
    w: &mut World,
    ticks: u32,
    mut commands: Vec<(u32, Command)>,
) -> Vec<(u32, Vec<PresentationEvent>)> {
    let start = w.clock.0;
    let mut out = Vec::new();
    for _ in 0..ticks {
        let t = w.clock.0 - start;
        let now: Vec<Command> = commands
            .iter()
            .filter(|(at, _)| *at == t)
            .map(|(_, c)| c.clone())
            .collect();
        commands.retain(|(at, _)| *at != t);
        let events = step(w, &now).events;
        assert!(
            !events
                .iter()
                .any(|e| matches!(e, PresentationEvent::CommandRejected { .. })),
            "{events:?}"
        );
        out.push((t, events));
    }
    out
}

fn explosions(events: &[(u32, Vec<PresentationEvent>)]) -> Vec<(u32, Vec2)> {
    events
        .iter()
        .flat_map(|(t, es)| {
            es.iter().filter_map(move |e| match e {
                PresentationEvent::Explosion { at, .. } => Some((*t, *at)),
                _ => None,
            })
        })
        .collect()
}

#[test]
#[allow(clippy::float_cmp)] // untouched: exactly full health, no suppression
fn a_barrage_hits_what_is_in_the_circle_and_nothing_outside() {
    let target = vec2(60.0, 40.0);
    let mut hurt = 0;
    for seed in 1..=SEEDS {
        let mut w = open(seed)
            .squad(
                "rifle_squad",
                Side::Attacker,
                SquadOrder::Hold,
                &line(60.0, 40.0, 10),
            )
            .squad(
                "rifle_squad",
                Side::Attacker,
                SquadOrder::Hold,
                &line(125.0, 40.0, 10),
            )
            .build();
        let barrage = cast(&w, "artillery_barrage", point(target));
        let [hit, outside] = squads_of(&w, Side::Attacker)[..] else {
            unreachable!()
        };
        let mut pinned = false;
        let mut events = Vec::new();
        let warning = 8 * TICKS_PER_SECOND;
        let id = w.content.ability_id("artillery_barrage").unwrap();
        let lasts = w.content.ability(id).lasts().0;
        for t in 0..lasts + TICKS_PER_SECOND {
            let now = if t == 0 {
                vec![barrage.clone()]
            } else {
                Vec::new()
            };
            events.push((t, step(&mut w, &now).events));
            for side in Side::BOTH {
                let strikes = crate::output::snapshot(&w, View::of(side))
                    .strikes()
                    .count();
                let flying = t < lasts;
                assert_eq!(strikes, usize::from(flying), "seed {seed}, tick {t}");
            }
            pinned |= crate::output::snapshot(&w, View::All)
                .agents()
                .any(|a| a.pos.x < 90.0 && a.visual == Visual::Pinned);
        }
        let blasts = explosions(&events);
        assert_eq!(blasts.first().map(|b| b.0), Some(warning), "seed {seed}");
        let lost = members(&w, hit).len() < 10;
        hurt += usize::from(lost && pinned);
        let outside = members(&w, outside);
        assert_eq!(outside.len(), 10, "seed {seed}");
        assert!(
            outside.iter().all(|&(h, s)| h == 100.0 && s == 0.0),
            "seed {seed}: the squad outside was hit"
        );
    }
    assert!(hurt >= 18, "lost soldiers and pinned in {hurt} of {SEEDS}");
}

#[test]
fn friendly_fire_is_real() {
    let mut w = open(1)
        .squad(
            "mg_team",
            Side::Defender,
            SquadOrder::Hold,
            &line(60.0, 40.0, 4),
        )
        .build();
    let barrage = cast(&w, "artillery_barrage", point(vec2(60.0, 40.0)));
    run(&mut w, 15 * TICKS_PER_SECOND, vec![(0, barrage)]);
    let team = &soldiers(&w, Side::Defender);
    assert!(
        team.is_empty() || team[0].len() < 4 || team[0].iter().any(|&(h, _)| h < 100.0),
        "{team:?}"
    );
}

#[test]
#[allow(clippy::float_cmp)] // untouched: exactly full health
fn an_air_strike_destroys_armor_on_the_line_and_spares_armor_off_it() {
    let mut destroyed = 0;
    for seed in 1..=SEEDS {
        let mut w = open(seed)
            .squad(
                "apc",
                Side::Attacker,
                SquadOrder::Hold,
                &[at(60.0, 40.0), at(70.0, 40.0)],
            )
            .squad(
                "apc",
                Side::Attacker,
                SquadOrder::Hold,
                &[at(95.0, 41.0), at(105.0, 39.0)],
            )
            .squad(
                "apc",
                Side::Attacker,
                SquadOrder::Hold,
                &[at(80.0, 60.0), at(90.0, 60.0)],
            )
            .build();
        let strike = cast(
            &w,
            "air_strike",
            Target::Line {
                from: vec2(55.0, 40.0),
                toward: vec2(56.0, 40.0),
            },
        );
        run(&mut w, 10 * TICKS_PER_SECOND, vec![(0, strike)]);
        let squads = soldiers(&w, Side::Attacker);
        let off = squads.last().unwrap();
        assert_eq!(off.len(), 2, "seed {seed}");
        assert!(off.iter().all(|&(h, _)| h == 400.0), "seed {seed}: {off:?}");
        destroyed += usize::from(squads.len() == 1);
    }
    assert!(
        destroyed >= 18,
        "both on the line destroyed in {destroyed} of {SEEDS}"
    );
}

#[test]
fn a_drone_shows_a_squad_in_a_forest_for_twenty_seconds() {
    // A forest at x = 100–180 m; an attacker squad 30 m inside it.
    let rows: Vec<String> = (0..40)
        .map(|_| {
            (0..100)
                .map(|x| if (50..90).contains(&x) { 'T' } else { '.' })
                .collect()
        })
        .collect();
    let rows: Vec<&str> = rows.iter().map(String::as_str).collect();
    let mut w = open(1)
        .map(TestMap::rows(&rows))
        .squad(
            "rifle_squad",
            Side::Defender,
            SquadOrder::Hold,
            &line(60.0, 40.0, 10),
        )
        .squad(
            "rifle_squad",
            Side::Attacker,
            SquadOrder::Hold,
            &line(130.0, 40.0, 10),
        )
        .build();
    let visible = |w: &World| {
        crate::output::snapshot(w, View::of(Side::Defender))
            .agents()
            .filter(|a| a.side == Side::Attacker as u8)
            .count()
    };
    assert_eq!(visible(&w), 0);
    let drone = cast(&w, "recon_drone", point(vec2(130.0, 40.0)));
    let mut seen = Vec::new();
    for t in 0..30 * TICKS_PER_SECOND {
        let now = if t == 0 {
            vec![drone.clone()]
        } else {
            Vec::new()
        };
        step(&mut w, &now);
        seen.push(visible(&w) > 0);
    }
    let first = seen.iter().position(|s| *s).unwrap();
    let last = seen.iter().rposition(|s| *s).unwrap();
    let warning = 4 * TICKS_PER_SECOND as usize;
    let period = crate::vision::VISION_PERIOD as usize;
    assert!((warning..=warning + period).contains(&first), "{first}");
    assert!(
        (warning + 400..=warning + 400 + period).contains(&last),
        "{last}"
    );
    assert!(seen[first..=last].iter().all(|s| *s));
}

/// The reasons of the tick's rejected commands.
fn reasons(out: &crate::output::TickOutput) -> Vec<String> {
    out.events
        .iter()
        .filter_map(|e| match e {
            PresentationEvent::CommandRejected { reason, .. }
            | PresentationEvent::CommanderRejected { reason, .. } => Some(reason.clone()),
            _ => None,
        })
        .collect()
}

#[test]
fn a_gun_reloads_and_has_five_barrages() {
    let mut w = open(1)
        .abilities(Side::Defender, &["artillery_barrage"], (0, 60.0, 0))
        .build();
    let barrage = cast(&w, "artillery_barrage", point(vec2(150.0, 20.0)));
    let cast_now = |w: &mut World| reasons(&step(w, std::slice::from_ref(&barrage)));
    let wait = |w: &mut World, until: u32| {
        while w.clock.0 < until {
            step(w, &[]);
        }
    };
    assert_eq!(cast_now(&mut w), Vec::<String>::new(), "it costs nothing");
    assert_eq!(cast_now(&mut w), ["Artillery gun ready in 1:05"]);
    wait(&mut w, 65 * TICKS_PER_SECOND - 1);
    assert_eq!(cast_now(&mut w), ["Artillery gun ready in 0:01"]);
    // Ready exactly 65 s after the cast; four more barrages, then it's empty.
    for i in 1..5 {
        assert_eq!(cast_now(&mut w), Vec::<String>::new(), "barrage {}", i + 1);
        wait(&mut w, (i + 1) * 65 * TICKS_PER_SECOND);
    }
    assert_eq!(cast_now(&mut w), ["Your Artillery guns are out of ammo"]);
    // The empty gun still stands.
    let gun = w.content.structure_id("artillery_gun").unwrap();
    assert!(w.map.structures().iter().any(|(_, s)| s.def == gun));
}

#[test]
fn momentum_halves_the_attackers_reload() {
    let ready = |momentum: Scalar| {
        let mut w = open(1)
            .abilities(Side::Attacker, &["artillery_barrage"], (0, 20.0, 0))
            .structure("artillery_gun", Side::Attacker, 90, 0)
            .build();
        let first = crate::core::ids::SectorId(0);
        let control = *w.territory.control(first);
        w.territory.set(first, control, momentum);
        let c = cast(&w, "artillery_barrage", point(vec2(150.0, 20.0)));
        // The commander's command, through the pipeline.
        w.events.commander.push(c);
        let out = step(&mut w, &[]);
        assert_eq!(reasons(&out), Vec::<String>::new());
        let (gun, _) = w
            .map
            .structures()
            .iter()
            .find(|(_, s)| s.side == Side::Attacker)
            .unwrap();
        let used = w
            .abilities
            .asset(gun, w.content.ability_id("artillery_barrage").unwrap());
        assert_eq!(used.fired, 1);
        used.ready_at.0
    };
    assert_eq!(ready(0.0), 65 * TICKS_PER_SECOND);
    assert_eq!(ready(1.0), 65 * TICKS_PER_SECOND / 2);
}
