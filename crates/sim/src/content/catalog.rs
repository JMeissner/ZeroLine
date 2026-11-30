//! The catalog: display data for the client, built from the validated content, so the
//! client has one loader and one source of truth (architecture §4.5).

use serde::Serialize;

use crate::content::{Content, Look, StructureEffect};
use crate::core::math::Scalar;
use crate::forces::Side;
use crate::mission::{CommanderKind, Mission};

/// Units, weapons, movement classes and structures in content order: a squad's `unit` in
/// the snapshot is an index into `units`, a shot's `weapon` an index into `weapons`, a
/// structure's `def` an index into `structures`. And the mission's rules.
#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "ts", derive(tsify::Tsify))]
pub struct Catalog {
    pub units: Vec<CatalogUnit>,
    pub weapons: Vec<CatalogWeapon>,
    pub movement_classes: Vec<CatalogClass>,
    pub structures: Vec<CatalogStructure>,
    /// The grid the snapshot's fog bits are on.
    pub sight_grid: SightGridInfo,
    pub mission: CatalogMission,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "ts", derive(tsify::Tsify))]
pub struct CatalogStructure {
    pub id: String,
    pub name: String,
    pub cost: u32,
    /// Footprint in cells, unturned.
    pub width: u32,
    pub height: u32,
    /// `"ground"` (sandbags, a roadblock) or `"mines"`.
    pub effect: String,
    /// The kinds of ground it may stand on (`"open"`, `"bridge"`, …).
    pub on: Vec<String>,
}

/// What the player may do in prep, and the attack that comes.
#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "ts", derive(tsify::Tsify))]
pub struct CatalogMission {
    /// The side the player commands.
    pub player: Side,
    /// The prep budget at the start.
    pub budget: u32,
    /// Indices into the map's sectors: where the player may deploy and build.
    pub deploy: Vec<u16>,
    /// Indices into `units`: the units for sale.
    pub units: Vec<u16>,
    /// Indices into `structures`: the structures for sale.
    pub structures: Vec<u16>,
    /// How many waves the attack has.
    pub waves: u32,
    /// Seconds between waves at momentum 0.
    pub wave_interval: Scalar,
    /// The name of the doctrine commanding the attack (`Steamroller`); none when the waves
    /// are scripted.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub doctrine: Option<String>,
}

/// The size of the sight grid: one fog bit per cell, row by row.
#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "ts", derive(tsify::Tsify))]
pub struct SightGridInfo {
    pub width: u32,
    pub height: u32,
    /// m.
    pub cell_size: Scalar,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "ts", derive(tsify::Tsify))]
pub struct CatalogWeapon {
    pub id: String,
    pub name: String,
    /// m.
    pub range: Scalar,
    pub look: Look,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "ts", derive(tsify::Tsify))]
pub struct CatalogUnit {
    pub id: String,
    pub name: String,
    pub squad_size: u32,
    /// Body radius, m.
    pub radius: Scalar,
    /// Index into `movementClasses`.
    pub movement: u8,
    pub health: Scalar,
    pub armor: u8,
    /// m.
    pub sight: Scalar,
    /// Index into `weapons`.
    pub weapon: u16,
    /// Whether it can be ordered into a building.
    pub garrison: bool,
    pub cost: u32,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "ts", derive(tsify::Tsify))]
pub struct CatalogClass {
    pub id: String,
    pub name: String,
}

impl Catalog {
    pub fn new(content: &Content, sight_grid: SightGridInfo, mission: &Mission) -> Catalog {
        Catalog {
            units: content
                .units()
                .map(|(_, u)| CatalogUnit {
                    id: u.id.clone(),
                    name: u.name.clone(),
                    squad_size: u.squad_size,
                    radius: u.radius,
                    movement: u.movement.0,
                    health: u.health,
                    armor: u.armor,
                    sight: u.sight,
                    weapon: u.weapon.0,
                    garrison: u.garrison,
                    cost: u.cost,
                })
                .collect(),
            weapons: content
                .weapons()
                .map(|(_, w)| CatalogWeapon {
                    id: w.id.clone(),
                    name: w.name.clone(),
                    range: w.range,
                    look: w.look,
                })
                .collect(),
            movement_classes: content
                .classes()
                .map(|(_, c)| CatalogClass {
                    id: c.id.clone(),
                    name: c.name.clone(),
                })
                .collect(),
            structures: content
                .structures()
                .map(|(_, s)| CatalogStructure {
                    id: s.id.clone(),
                    name: s.name.clone(),
                    cost: s.cost,
                    width: s.width,
                    height: s.height,
                    effect: match s.effect {
                        StructureEffect::Ground(_) => "ground",
                        StructureEffect::Mines(_) => "mines",
                    }
                    .into(),
                    on: s.allowed().map(|k| k.name().to_owned()).collect(),
                })
                .collect(),
            sight_grid,
            mission: CatalogMission {
                player: mission.player,
                budget: mission.budget,
                deploy: mission.deploy_sectors.iter().map(|s| s.0).collect(),
                units: mission.units.iter().map(|u| u.0).collect(),
                structures: mission.structures.iter().map(|s| s.0).collect(),
                waves: u32::try_from(mission.waves.len()).unwrap_or(u32::MAX),
                wave_interval: mission.interval.seconds(),
                doctrine: match mission.commander {
                    CommanderKind::Scripted => None,
                    CommanderKind::Doctrine(id) => Some(content.doctrine(id).name.clone()),
                },
            },
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::shipped_content;

    #[test]
    fn lists_units_and_classes_in_content_order() {
        let grid = SightGridInfo {
            width: 160,
            height: 100,
            cell_size: 4.0,
        };
        let w = crate::testing::TestWorld::shipped()
            .prep(1500, crate::testing::rect(0, 0, 5, 5))
            .build();
        let catalog = Catalog::new(&shipped_content(), grid, &w.mission);
        assert_eq!(catalog.units[0].name, "Rifle squad");
        assert_eq!(catalog.units[5].id, "light_armor");
        assert_eq!(catalog.units[5].movement, 1);
        assert_eq!(catalog.movement_classes[1].name, "Vehicle");
        let json = serde_json::to_value(&catalog).unwrap();
        assert_eq!(json["units"][0]["squadSize"], 10);
        assert_eq!(
            catalog.weapons[usize::from(catalog.units[1].weapon)].id,
            "mg"
        );
        assert_eq!(json["weapons"][4]["look"], "rocket");
        assert_eq!(json["sightGrid"]["cellSize"], 4.0);
        assert_eq!(json["units"][0]["garrison"], true);
        assert_eq!(json["units"][5]["garrison"], false);
        assert_eq!(json["units"][1]["cost"], 120);
        assert_eq!(json["structures"][0]["name"], "Sandbag position");
        assert_eq!(json["structures"][2]["effect"], "mines");
        assert_eq!(json["structures"][1]["on"][2], "bridge");
        assert_eq!(json["mission"]["budget"], 1500);
        assert_eq!(json["mission"]["player"], "defender");
        assert_eq!(json["mission"]["units"].as_array().unwrap().len(), 6);
        assert_eq!(json["mission"]["waves"], 0);
        assert_eq!(json["mission"]["waveInterval"], 60.0);
        assert_eq!(json["mission"]["doctrine"], serde_json::Value::Null);
        let w = crate::testing::TestWorld::shipped()
            .doctrine("steamroller")
            .build();
        let catalog = Catalog::new(&shipped_content(), grid, &w.mission);
        assert_eq!(catalog.mission.doctrine.as_deref(), Some("Steamroller"));
    }
}
