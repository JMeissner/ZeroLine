//! What a map change does to the cache, and the cells a route leads to.

use crate::content::Content;
use crate::core::events::{EventQueue, MapChanged};
use crate::core::grid::{Cell, CellRect};
use crate::map::Map;
use crate::map::seats;
use crate::movement::chunks::ChunkId;
use crate::movement::costs::StepCosts;
use crate::movement::crossings::Repair;
use crate::movement::flow_fields::{FieldKey, FlowFields, Goal, Ground};

/// Patches the cache for the map's changes: escape fields and crossings of the classes
/// whose costs changed; the fine fields round each change go stale (a build there starts
/// again), and so does every plan of a class whose crossings changed.
pub(super) fn patch(
    fields: &mut FlowFields,
    map: &Map,
    content: &Content,
    changes: &EventQueue<MapChanged>,
) {
    let touched = touched_areas(fields, map, changes);
    for (class, _) in content.classes() {
        let areas = &touched[class.index()];
        if areas.is_empty() {
            continue;
        }
        for change in changes {
            fields.escapes[class.index()].repair(map.ground(), content.class(class), change.area);
        }
        for &area in areas {
            let costs = &fields.costs[class.index()];
            if fields.crossings[class.index()].repair(area, map.ground(), costs) == Repair::Replan {
                fields
                    .replan
                    .extend(fields.routes.keys().filter(|k| k.class == class));
            }
            let near: Vec<ChunkId> = fields.chunks.near(area).collect();
            for (&key, route) in fields.routes.iter().filter(|(k, _)| k.class == class) {
                for &chunk in &near {
                    if route.fine(chunk).is_some() {
                        fields.stale.insert((key, chunk));
                    }
                }
            }
            // A build on ground that changed since it started starts again.
            if fields
                .building
                .as_ref()
                .is_some_and(|((k, c), _)| k.class == class && near.contains(c))
            {
                fields.building = None;
            }
        }
    }
}

/// The cells a route leads to.
pub(super) fn goals(key: &FieldKey, g: &Ground<'_>, costs: &StepCosts) -> Vec<Cell> {
    let ground = g.map.ground();
    match key.goal {
        Goal::Cell(goal) => vec![goal],
        Goal::Building(building) => {
            let area = g.map.destructible(building).area;
            seats::ring(area, ground.width(), ground.height())
                .into_iter()
                .filter(|&c| costs.passable(ground.get(c).kind()))
                .collect()
        }
        Goal::Zone(zone) => g.zones.get(zone).map_or_else(Vec::new, |z| {
            crate::map::structures::cells(z.rect())
                .filter(|&c| costs.passable(ground.get(c).kind()))
                .collect()
        }),
    }
}

/// Per class, the changed areas where its costs changed. Records the new ground.
pub(super) fn touched_areas(
    fields: &mut FlowFields,
    map: &Map,
    changes: &EventQueue<MapChanged>,
) -> Vec<Vec<CellRect>> {
    let mut touched = vec![Vec::new(); fields.costs.len()];
    for change in changes {
        let area = change.area;
        let mut classes = vec![false; fields.costs.len()];
        for y in area.min.y..=area.max.y {
            for x in area.min.x..=area.max.x {
                let cell = Cell { x, y };
                let before = *fields.built_on.get(cell);
                let now = map.ground().get(cell).kind();
                if before == now {
                    continue;
                }
                for (class, costs) in fields.costs.iter().enumerate() {
                    if costs.step(before, false) != costs.step(now, false) {
                        classes[class] = true;
                    }
                }
                *fields.built_on.get_mut(cell) = now;
            }
        }
        for (class, hit) in classes.into_iter().enumerate() {
            if hit {
                touched[class].push(area);
            }
        }
    }
    touched
}
