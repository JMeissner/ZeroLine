//! The mission a map gets before anyone writes one (`content/missions/starter.json`): the
//! map editor's Test play, a new mission in the editor and `harness mission new`. The
//! attacker holds the sectors its entries lie in (unless that's every sector), the defender
//! the rest and deploys there; every wave comes in at every entry. The defender holds the
//! sector of its home: the rally point farthest from the first entry, with its command post
//! on the nearest clear ground beside it.

use serde::{Deserialize, Serialize};

use crate::core::grid::Cell;
use crate::core::ids::SectorId;
use crate::core::math::{Scalar, Vec2, vec2};
use crate::forces::{PerSide, Side, SquadOrder};
use crate::map::{GroundKind, Map};
use crate::setup::{
    AbilitiesDef, Attack, Briefing, CommandPostDef, MissionSetup, ObjectiveDef, Prep, ScoreDef,
    Start, SuppliesDef, WaveDef, WaveGroupDef,
};

/// What a starter mission is made from, besides the map.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[cfg_attr(feature = "ts", derive(tsify::Tsify))]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct StarterTemplate {
    pub briefing: Briefing,
    pub budget: u32,
    /// Unit ids for sale.
    pub units: Vec<String>,
    /// Structure ids for sale.
    pub structures: Vec<String>,
    /// The most of a structure for sale the player may have at once (`Prep::limits`).
    #[serde(default, skip_serializing_if = "std::collections::BTreeMap::is_empty")]
    #[cfg_attr(feature = "ts", tsify(optional, type = "Record<string, number>"))]
    pub limits: std::collections::BTreeMap<String, u32>,
    /// The enemy commander's (`doctrines.json`). On a map where every sector has an entry
    /// there's no ground to stage on: the waves assault the defender's home instead.
    pub doctrine: String,
    /// Seconds between waves.
    pub interval: Scalar,
    /// Per wave, the groups each entry sends.
    pub waves: Vec<Vec<StarterGroup>>,
    #[serde(default)]
    pub abilities: AbilitiesDef,
    /// What kills pay and how many squads may stand (`MissionSetup::supplies`).
    #[serde(default)]
    pub supplies: SuppliesDef,
    /// Seconds to hold the home sector.
    pub hold: Scalar,
    pub score: ScoreDef,
}

/// `count` squads of `unit`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[cfg_attr(feature = "ts", derive(tsify::Tsify))]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct StarterGroup {
    pub unit: String,
    pub count: u32,
}

/// The starter mission for `map`.
pub fn starter(map: &Map, t: &StarterTemplate) -> MissionSetup {
    let sectors: Vec<SectorId> = map.sectors.iter().map(|(id, _)| id).collect();
    let mut entered: Vec<SectorId> = map
        .entries
        .iter()
        .map(|e| map.sectors.sector_at(e.at))
        .collect();
    entered.sort_by_key(|s| s.index());
    entered.dedup();
    let attacker: Vec<SectorId> = if entered.len() < sectors.len() {
        entered
    } else {
        Vec::new()
    };
    let defender: Vec<SectorId> = sectors
        .iter()
        .copied()
        .filter(|s| !attacker.contains(s))
        .collect();
    let names = |list: &[SectorId]| -> Vec<String> {
        list.iter()
            .map(|&s| map.sectors.get(s).name.clone())
            .collect()
    };

    let bounds = map.bounds();
    let first_entry = map
        .entries
        .first()
        .map_or(vec2(bounds.width / 2.0, bounds.height / 2.0), |e| e.at);
    // The defender's rally point farthest from the first entry (the first of equals).
    let mut home: Option<(Scalar, SectorId)> = None;
    for &s in &defender {
        let d = (map.rally_point(s) - first_entry).length_squared();
        if home.is_none_or(|(best, _)| d > best) {
            home = Some((d, s));
        }
    }
    let home_sector = home.map(|(_, s)| s);
    let defender_home = home_sector.map_or(first_entry, |s| map.rally_point(s));

    let doctrine = !attacker.is_empty();
    let order = (!doctrine).then_some(SquadOrder::Assault { to: defender_home });
    let waves = t
        .waves
        .iter()
        .map(|groups| WaveDef {
            groups: map
                .entries
                .iter()
                .flat_map(|e| {
                    groups.iter().map(move |g| WaveGroupDef {
                        unit: g.unit.clone(),
                        count: g.count,
                        from: e.name.clone(),
                        or: Vec::new(),
                        order,
                    })
                })
                .collect(),
        })
        .collect();
    let defender_names = names(&defender);
    MissionSetup {
        player: Side::Defender,
        home: PerSide {
            defender: defender_home,
            attacker: first_entry,
        },
        territory: PerSide {
            defender: defender_names.clone(),
            attacker: names(&attacker),
        },
        attack: Attack {
            doctrine: doctrine.then(|| t.doctrine.clone()),
            phases: Vec::new(),
            generate: None,
            interval: t.interval,
            fronts: Vec::new(),
            waves,
        },
        abilities: t.abilities.clone(),
        command_post: home_sector.map(|s| CommandPostDef {
            at: post_near(map, s, defender_home),
        }),
        supplies: t.supplies,
        briefing: Some(t.briefing.clone()),
        objective: home_sector.map(|s| ObjectiveDef::HoldTheLine {
            keep: vec![map.sectors.get(s).name.clone()],
            seconds: t.hold,
        }),
        score: home_sector.map(|_| t.score),
        start: Start::Prep(Prep {
            budget: t.budget,
            deploy: defender_names,
            units: t.units.clone(),
            structures: t.structures.clone(),
            limits: t.limits.clone(),
            defense: crate::setup::Defense::default(),
        }),
    }
}

/// How many clear cells a side the command post gets: its own and one all round.
const POST_CELLS: u32 = 6;
/// How far from the home it stands at least, m: squads gather at the home.
const POST_CLEAR: Scalar = 16.0;

/// The middle of the nearest square of clear ground (`POST_CELLS` a side) in `sector` to
/// `home`, not closer than `POST_CLEAR`; the home itself if there's none (the mission's
/// check then says so).
#[allow(clippy::cast_precision_loss)] // a few cells
fn post_near(map: &Map, sector: SectorId, home: Vec2) -> Vec2 {
    let ground = map.ground();
    let half = POST_CELLS as Scalar / 2.0 * map.cell_size();
    let clear = |corner: Cell| {
        (0..POST_CELLS).all(|dy| {
            (0..POST_CELLS).all(|dx| {
                let cell = Cell {
                    x: corner.x + dx,
                    y: corner.y + dy,
                };
                matches!(ground.get(cell).kind(), GroundKind::Open | GroundKind::Hill)
                    && map.sectors.sector_at(map.cell_center(cell)) == sector
            })
        })
    };
    let mut best: Option<(Scalar, Vec2)> = None;
    for y in 0..(ground.height() + 1).saturating_sub(POST_CELLS) {
        for x in 0..(ground.width() + 1).saturating_sub(POST_CELLS) {
            let middle = vec2(x as Scalar, y as Scalar) * map.cell_size() + vec2(half, half);
            let d = (middle - home).length();
            if d >= POST_CLEAR && best.is_none_or(|(b, _)| d < b) && clear(Cell { x, y }) {
                best = Some((d, middle));
            }
        }
    }
    best.map_or(home, |(_, p)| p)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::{TestMap, shipped_content};

    fn template() -> StarterTemplate {
        serde_json::from_str(include_str!("../../../../content/missions/starter.json"))
            .expect("content/missions/starter.json is a starter template")
    }

    #[test]
    fn the_attacker_holds_where_its_entries_are_and_the_defender_holds_its_home() {
        let row = "W".repeat(40) + &"E".repeat(40);
        let sectors = vec![row.as_str(); 40];
        let map = Map::load(
            &TestMap::open(80, 40)
                .sectors(&sectors)
                .entry("East road", vec2(150.0, 40.0))
                .build(),
        )
        .unwrap();
        let setup = starter(&map, &template());
        assert_eq!(setup.territory.attacker, ["Sector E"]);
        assert_eq!(setup.territory.defender, ["Sector W"]);
        assert_eq!(setup.attack.doctrine.as_deref(), Some("steamroller"));
        assert!(
            matches!(&setup.objective, Some(ObjectiveDef::HoldTheLine { keep, .. }) if keep == &["Sector W"])
        );
        assert!(
            setup
                .attack
                .waves
                .iter()
                .all(|w| w.groups.iter().all(|g| g.from == "East road"))
        );
        assert_eq!(setup.check(&shipped_content(), &map), Vec::new());
    }

    #[test]
    fn with_an_entry_in_every_sector_the_waves_assault_the_home() {
        let map = Map::load(
            &TestMap::open(80, 40)
                .entry("Gate", vec2(10.0, 40.0))
                .build(),
        )
        .unwrap();
        let setup = starter(&map, &template());
        assert_eq!(setup.territory.attacker, Vec::<String>::new());
        assert_eq!(setup.attack.doctrine, None);
        assert!(matches!(
            setup.attack.waves[0].groups[0].order,
            Some(SquadOrder::Assault { .. })
        ));
        assert_eq!(setup.check(&shipped_content(), &map), Vec::new());
    }
}
