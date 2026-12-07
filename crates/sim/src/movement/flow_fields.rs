//! The flow-field cache: one field per `(goal, movement class)` that some squad's objective
//! needs (`behavior::objective`: its order's target, its building, its zone, or the rally
//! point),
//! plus one escape field per class. Derived data: not hashed, and only this module
//! writes it.
//!
//! Fields are built with at most `WORK_PER_TICK` cells of work per tick, one at a time: the
//! ones a squad waits for first (in key order), then the ones a `MapChanged` made stale,
//! most-used first. On River town a field takes about a tick's work; on a large map one
//! spreads over many ticks (Hochdorf: about a second), so a new order or a blown bridge never stalls a tick. Until
//! its field is ready a squad stands (`behavior::steer`), or follows its old field, and the
//! movement guard keeps it out of the water.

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
use crate::movement::flow_field::{Build, FlowField};
use crate::zones::Zones;

/// Cells of field building per tick (about 4 ms native, as much in WASM): what
/// `Build::advance` settles, plus a build's `size` / `SIZE_SHARE` to start it.
const WORK_PER_TICK: u32 = 60_000;
/// Starting a build costs about one cell of work per this many cells.
const SIZE_SHARE: u32 = 8;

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
    /// The field being built, if one is: it goes on next tick.
    building: Option<(FieldKey, Build)>,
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
            building: None,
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

    /// Whether a field is being built (it goes on next tick).
    pub fn building(&self) -> bool {
        self.building.is_some()
    }
}

/// The field a squad's objective needs, if any.
pub fn key_of(
    squad: &Squad,
    home: &PerSide<Vec2>,
    zones: &Zones,
    content: &Content,
    map: &Map,
) -> Option<FieldKey> {
    objective(squad, home, zones, map, content).map(|d| FieldKey {
        goal: d.goal,
        class: content.unit(squad.unit).movement,
    })
}

/// Brings the cache up to date: marks fields stale whose class's costs a `MapChanged`
/// touched (and rebuilds that class's escape field), drops fields no squad needs, and
/// builds for `WORK_PER_TICK`: the field being built, then the missing ones, then the stale
/// ones, most-used first.
pub fn update(
    fields: &mut FlowFields,
    map: &Map,
    content: &Content,
    squads: &Squads,
    home: &PerSide<Vec2>,
    zones: &Zones,
    changes: &EventQueue<MapChanged>,
) {
    update_within(
        fields,
        map,
        content,
        squads,
        home,
        zones,
        changes,
        WORK_PER_TICK,
    );
}

/// `update` with `work` cells of building instead of `WORK_PER_TICK` (for tests).
#[allow(clippy::too_many_arguments)] // update's reads, and the work
pub(crate) fn update_within(
    fields: &mut FlowFields,
    map: &Map,
    content: &Content,
    squads: &Squads,
    home: &PerSide<Vec2>,
    zones: &Zones,
    changes: &EventQueue<MapChanged>,
    work: u32,
) {
    let touched = touched_classes(fields, map, changes);
    for (class, _) in content.classes().filter(|(c, _)| touched[c.index()]) {
        for change in changes {
            fields.escapes[class.index()].repair(map.ground(), content.class(class), change.area);
        }
    }
    let FlowFields {
        costs,
        fields: cache,
        stale,
        building,
        builds,
        ..
    } = fields;
    stale.extend(cache.keys().filter(|k| touched[k.class.index()]));

    // How many squads need each field.
    let mut needed: BTreeMap<FieldKey, u32> = BTreeMap::new();
    for key in squads
        .iter()
        .filter_map(|(_, s)| key_of(s, home, zones, content, map))
    {
        *needed.entry(key).or_default() += 1;
    }
    cache.retain(|key, _| needed.contains_key(key));
    stale.retain(|key| needed.contains_key(key));
    // A build on ground that changed since it started starts again.
    if building
        .as_ref()
        .is_some_and(|(key, _)| !needed.contains_key(key) || touched[key.class.index()])
    {
        *building = None;
    }

    let mut budget = work;
    while budget > 0 {
        if building.is_none() {
            let missing = needed.keys().find(|k| !cache.contains_key(k)).copied();
            // Most-used first; ties in key order.
            let most_used = || {
                stale
                    .iter()
                    .copied()
                    .min_by_key(|k| (std::cmp::Reverse(needed[k]), *k))
            };
            let Some(key) = missing.or_else(most_used) else {
                break;
            };
            // A start that wouldn't fit in what's left of this tick waits for the next.
            let cost = map.ground().width() * map.ground().height() / SIZE_SHARE;
            if cost > budget && budget < work {
                break;
            }
            let started = start(&key, map, zones, costs);
            budget = budget.saturating_sub(cost);
            *building = Some((key, started));
        }
        let Some((_, build)) = building.as_mut() else {
            break;
        };
        budget -= build.advance(budget);
        if !build.done() {
            break;
        }
        let Some((key, build)) = building.take() else {
            break;
        };
        cache.insert(key, build.finish());
        stale.remove(&key);
        *builds += 1;
    }
}

/// The build of `key`'s field, started.
fn start(key: &FieldKey, map: &Map, zones: &Zones, costs: &[StepCosts]) -> Build {
    let costs = &costs[key.class.index()];
    let ground = map.ground();
    match key.goal {
        Goal::Cell(goal) => Build::start(&[goal], ground, costs),
        Goal::Building(building) => {
            let area = map.destructible(building).area;
            let doors: Vec<Cell> = seats::ring(area, ground.width(), ground.height())
                .into_iter()
                .filter(|&c| costs.passable(ground.get(c).kind()))
                .collect();
            Build::start(&doors, ground, costs)
        }
        Goal::Zone(zone) => {
            let cells: Vec<Cell> = zones.get(zone).map_or_else(Vec::new, |z| {
                crate::map::structures::cells(z.rect())
                    .filter(|&c| costs.passable(ground.get(c).kind()))
                    .collect()
            });
            Build::start(&cells, ground, costs)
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
