//! The flow-field cache: one field per `(goal, movement class)` that some squad's objective
//! needs (`behavior::objective`: its order's target, its building, its zone, or its rally
//! point),
//! plus one escape field per class. Derived data: not hashed, and only this module
//! writes it.
//!
//! A field a new order needs is built at once. Fields a `MapChanged` made stale are rebuilt
//! a few per tick, most-used first, so blowing a bridge doesn't stall one tick; until then a
//! squad follows its old field, and the movement guard keeps it out of the water.

use std::collections::{BTreeMap, BTreeSet};

use crate::behavior::objective;
use crate::content::Content;
use crate::core::events::{EventQueue, MapChanged};
use crate::core::grid::{Cell, Grid};
use crate::core::ids::{DestructibleId, MovementClassId, ZoneId};
use crate::core::math::Vec2;
use crate::forces::{PerSide, Squad, Squads};
use crate::map::{GroundKind, Map, seats};
use crate::movement::costs::StepCosts;
use crate::movement::escape::Escape;
use crate::movement::flow_field::FlowField;
use crate::zones::Zones;

/// The most stale fields rebuilt in one tick (a build is about 2 ms native).
const REBUILDS_PER_TICK: usize = 2;

/// Where a field leads. `Sector` comes with M7/M8, as another multi-cell goal.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Goal {
    Cell(Cell),
    /// The cells next to a building, so each soldier walks to the nearest door.
    Building(DestructibleId),
    /// The cells of a zone, so each soldier walks to its nearest edge. A zone's area never
    /// changes and its ID is never reused, so the field stays right while it's needed.
    Zone(ZoneId),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct FieldKey {
    pub goal: Goal,
    pub class: MovementClassId,
}

#[derive(Clone, Debug)]
pub struct FlowFields {
    /// Per class, in content order.
    costs: Vec<StepCosts>,
    escapes: Vec<Escape>,
    fields: BTreeMap<FieldKey, FlowField>,
    /// Fields built before a map change that touched their class, waiting to be rebuilt.
    stale: BTreeSet<FieldKey>,
    /// The ground the fields were built on, to tell what a `MapChanged` changed.
    built_on: Grid<GroundKind>,
    /// How many fields have been built, ever (for tests and the bench).
    builds: u64,
}

impl FlowFields {
    /// No fields yet; escape fields for every class.
    pub fn new(content: &Content, map: &Map) -> FlowFields {
        let ground = map.ground();
        let kinds = ground.as_slice().iter().map(|g| g.kind()).collect();
        FlowFields {
            costs: content
                .classes()
                .map(|(_, c)| StepCosts::new(c, map.cell_size()))
                .collect(),
            escapes: content
                .classes()
                .map(|(_, c)| Escape::build(ground, c))
                .collect(),
            fields: BTreeMap::new(),
            stale: BTreeSet::new(),
            built_on: Grid::from_cells(ground.width(), ground.height(), ground.cell_size(), kinds),
            builds: 0,
        }
    }

    pub fn get(&self, key: &FieldKey) -> Option<&FlowField> {
        self.fields.get(key)
    }

    pub fn escape(&self, class: MovementClassId) -> &Escape {
        &self.escapes[class.index()]
    }

    pub fn len(&self) -> usize {
        self.fields.len()
    }

    pub fn is_empty(&self) -> bool {
        self.fields.is_empty()
    }

    pub fn keys(&self) -> impl Iterator<Item = &FieldKey> {
        self.fields.keys()
    }

    pub fn builds(&self) -> u64 {
        self.builds
    }

    /// How many fields still wait for a rebuild after a map change.
    pub fn stale_count(&self) -> usize {
        self.stale.len()
    }
}

/// The field a squad's objective needs, if any.
pub fn key_of(
    squad: &Squad,
    rally: &PerSide<Vec2>,
    zones: &Zones,
    content: &Content,
    map: &Map,
) -> Option<FieldKey> {
    objective(squad, rally, zones, map).map(|d| FieldKey {
        goal: d.goal,
        class: content.unit(squad.unit).movement,
    })
}

/// Brings the cache up to date: marks fields stale whose class's costs a `MapChanged`
/// touched (and rebuilds that class's escape field), drops fields no squad needs, builds
/// the missing ones, and rebuilds up to `REBUILDS_PER_TICK` stale ones, most-used first.
pub fn update(
    fields: &mut FlowFields,
    map: &Map,
    content: &Content,
    squads: &Squads,
    rally: &PerSide<Vec2>,
    zones: &Zones,
    changes: &EventQueue<MapChanged>,
) {
    let touched = touched_classes(fields, map, changes);
    for (class, _) in content.classes().filter(|(c, _)| touched[c.index()]) {
        fields.escapes[class.index()] = Escape::build(map.ground(), content.class(class));
    }
    let FlowFields {
        costs,
        fields: cache,
        stale,
        builds,
        ..
    } = fields;
    stale.extend(cache.keys().filter(|k| touched[k.class.index()]));

    // How many squads need each field.
    let mut needed: BTreeMap<FieldKey, u32> = BTreeMap::new();
    for key in squads
        .iter()
        .filter_map(|(_, s)| key_of(s, rally, zones, content, map))
    {
        *needed.entry(key).or_default() += 1;
    }
    cache.retain(|key, _| needed.contains_key(key));
    stale.retain(|key| needed.contains_key(key));

    for key in needed.keys() {
        cache.entry(*key).or_insert_with(|| {
            *builds += 1;
            build(key, map, zones, costs)
        });
    }

    let mut queue: Vec<FieldKey> = stale.iter().copied().collect();
    // Most-used first; the sort is stable, so ties stay in key order.
    queue.sort_by_key(|k| std::cmp::Reverse(needed[k]));
    for key in queue.into_iter().take(REBUILDS_PER_TICK) {
        cache.insert(key, build(&key, map, zones, costs));
        stale.remove(&key);
        *builds += 1;
    }
}

fn build(key: &FieldKey, map: &Map, zones: &Zones, costs: &[StepCosts]) -> FlowField {
    let costs = &costs[key.class.index()];
    let ground = map.ground();
    match key.goal {
        Goal::Cell(goal) => FlowField::build(&[goal], ground, costs),
        Goal::Building(building) => {
            let area = map.destructible(building).area;
            let doors: Vec<Cell> = seats::ring(area, ground.width(), ground.height())
                .into_iter()
                .filter(|&c| costs.passable(ground.get(c).kind()))
                .collect();
            FlowField::build(&doors, ground, costs)
        }
        Goal::Zone(zone) => {
            let cells: Vec<Cell> = zones.get(zone).map_or_else(Vec::new, |z| {
                crate::map::structures::cells(z.rect())
                    .filter(|&c| costs.passable(ground.get(c).kind()))
                    .collect()
            });
            FlowField::build(&cells, ground, costs)
        }
    }
}

/// Which classes' costs changed anywhere in the changed areas. Records the new ground.
fn touched_classes(
    fields: &mut FlowFields,
    map: &Map,
    changes: &EventQueue<MapChanged>,
) -> Vec<bool> {
    let mut touched = vec![false; fields.costs.len()];
    for change in changes {
        let area = change.area;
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
                        touched[class] = true;
                    }
                }
                *fields.built_on.get_mut(cell) = now;
            }
        }
    }
    touched
}
