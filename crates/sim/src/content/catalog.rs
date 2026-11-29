//! The catalog: display data for the client, built from the validated content, so the
//! client has one loader and one source of truth (architecture §4.5).

use serde::Serialize;

use crate::content::{Content, Look};
use crate::core::math::Scalar;

/// Units, weapons and movement classes in content order: a squad's `unit` in the snapshot
/// is an index into `units`, a shot's `weapon` an index into `weapons`.
#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "ts", derive(tsify::Tsify))]
pub struct Catalog {
    pub units: Vec<CatalogUnit>,
    pub weapons: Vec<CatalogWeapon>,
    pub movement_classes: Vec<CatalogClass>,
    /// The grid the snapshot's fog bits are on.
    pub sight_grid: SightGridInfo,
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
}

#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "ts", derive(tsify::Tsify))]
pub struct CatalogClass {
    pub id: String,
    pub name: String,
}

impl Catalog {
    pub fn new(content: &Content, sight_grid: SightGridInfo) -> Catalog {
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
            sight_grid,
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
        let catalog = Catalog::new(&shipped_content(), grid);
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
    }
}
