//! The catalog: display data for the client, built from the validated content, so the
//! client has one loader and one source of truth (architecture §4.5).

use serde::Serialize;

use crate::content::Content;
use crate::core::math::Scalar;

/// Units and movement classes in content order: a squad's `unit` in the snapshot is an
/// index into `units`.
#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "ts", derive(tsify::Tsify))]
pub struct Catalog {
    pub units: Vec<CatalogUnit>,
    pub movement_classes: Vec<CatalogClass>,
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
}

#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "ts", derive(tsify::Tsify))]
pub struct CatalogClass {
    pub id: String,
    pub name: String,
}

impl Catalog {
    pub fn new(content: &Content) -> Catalog {
        Catalog {
            units: content
                .units()
                .map(|(_, u)| CatalogUnit {
                    id: u.id.clone(),
                    name: u.name.clone(),
                    squad_size: u.squad_size,
                    radius: u.radius,
                    movement: u.movement.0,
                })
                .collect(),
            movement_classes: content
                .classes()
                .map(|(_, c)| CatalogClass {
                    id: c.id.clone(),
                    name: c.name.clone(),
                })
                .collect(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::shipped_content;

    #[test]
    fn lists_units_and_classes_in_content_order() {
        let catalog = Catalog::new(&shipped_content());
        assert_eq!(catalog.units[0].name, "Rifle squad");
        assert_eq!(catalog.units[5].id, "light_armor");
        assert_eq!(catalog.units[5].movement, 1);
        assert_eq!(catalog.movement_classes[1].name, "Vehicle");
        let json = serde_json::to_value(&catalog).unwrap();
        assert_eq!(json["units"][0]["squadSize"], 10);
    }
}
