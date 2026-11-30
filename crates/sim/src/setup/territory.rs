//! Checks of who holds what at the start (`territory`) and each side's `home`.

use crate::content::Content;
use crate::core::ids::SectorId;
use crate::core::math::Vec2;
use crate::forces::{PerSide, Side};
use crate::map::Map;
use crate::setup::FieldError;

/// Each side's starting sectors: every sector of the map named exactly once.
pub fn starting(
    territory: &PerSide<Vec<String>>,
    map: &Map,
) -> Result<PerSide<Vec<SectorId>>, FieldError> {
    let mut holder: Vec<Option<Side>> = vec![None; map.sectors.len()];
    let mut out: PerSide<Vec<SectorId>> = PerSide {
        defender: Vec::new(),
        attacker: Vec::new(),
    };
    for side in Side::BOTH {
        for (i, name) in territory.of(side).iter().enumerate() {
            let Some((id, _)) = map.sectors.iter().find(|(_, s)| s.name == *name) else {
                return Err(FieldError::new(
                    format!("territory.{}[{i}]", side.name()),
                    format!("no sector named \"{name}\""),
                ));
            };
            if holder[id.index()].is_some() {
                return Err(FieldError::new(
                    "territory",
                    format!("\"{name}\" is named twice"),
                ));
            }
            holder[id.index()] = Some(side);
            out.of_mut(side).push(id);
        }
    }
    if let Some((_, sector)) = map
        .sectors
        .iter()
        .zip(&holder)
        .find(|(_, h)| h.is_none())
        .map(|(s, _)| s)
    {
        return Err(FieldError::new(
            "territory",
            format!("\"{}\" has no holder", sector.name),
        ));
    }
    Ok(out)
}

/// Each side's home is on ground every movement class can enter.
pub fn home(home: &PerSide<Vec2>, content: &Content, map: &Map) -> Result<(), FieldError> {
    for side in Side::BOTH {
        let at = home.get(side);
        let field = format!("home.{}", side.name());
        let Some(kind) = map.ground_kind_at(at) else {
            return Err(FieldError::new(
                field,
                format!("({}, {}) is outside the map", at.x, at.y),
            ));
        };
        if let Some((_, class)) = content.classes().find(|(_, c)| !c.passable(kind)) {
            return Err(FieldError::new(
                field,
                format!("{} can't stand on {}", class.name, kind.name()),
            ));
        }
    }
    Ok(())
}
