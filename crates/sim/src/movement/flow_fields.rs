//! The flow-field cache: one route (`movement::route`) per `(goal, movement class)` that
//! some squad's objective needs (`behavior::objective`: its order's target, its building,
//! its zone, or the rally point), plus one escape field per class and, per class, where it
//! can cross between chunks (`Crossings`). Derived data: not hashed, and only this module
//! writes it.
//!
//! A route's plan is made the tick a squad first needs it. Its fine fields are built where
//! the route's squads stand, then in the chunks they head into and the goal's, with at
//! most `WORK_PER_TICK` cells of work per tick, one at a time: first the ones a squad
//! stands in and waits for (in key and chunk order), then plans a map change made out of
//! date, then fine fields it made stale, most-used first, then the ones ahead. A fine field
//! no squad stands in or heads into is dropped. On a large map a chunk's field takes a
//! fraction of a millisecond, so a new order moves its squad the next tick; on a map of one
//! chunk (River town) a field is the whole map, about a tick's work, as before chunks.
//! Until its field is ready a squad stands (`behavior::steer`), or follows its old one, and
//! the movement guard keeps it out of the water.
//!
//! A map change makes stale only the fine fields of the chunks round it, and a route's plan
//! only if a crossing, or a crossing's cost within a chunk, changed.

use std::collections::{BTreeMap, BTreeSet};

use crate::behavior::objective;
use crate::content::Content;
use crate::core::events::{EventQueue, MapChanged};
use crate::core::grid::{Cell, Grid};
use crate::core::ids::{DestructibleId, MovementClassId, ZoneId};
use crate::core::math::Vec2;
use crate::forces::{Forces, PerSide, Squad};
use crate::map::{GroundKind, Map};
use crate::movement::chunks::{ChunkId, Chunks};
use crate::movement::costs::StepCosts;
use crate::movement::crossings::Crossings;
use crate::movement::escape::Escape;
use crate::movement::flow_field::{Build, FlowField};
use crate::movement::route::{Route, RouteView};
use crate::zones::Zones;

mod patch;
mod wanted;

use patch::{goals, patch};
use wanted::{ahead, drop_unwanted, first_missing, most_used, standing};

/// Cells of field building per tick (about 4 ms native, as much in WASM): what
/// `Build::advance` settles, plus a build's `size` / `SIZE_SHARE` to start it, plus a
/// plan's cells, nodes and ways (a busy tick makes about one plan on Hochdorf).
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

/// A route's fine field: a key and a chunk.
type Fine = (FieldKey, ChunkId);

#[derive(Clone, Debug)]
pub struct FlowFields {
    chunks: Chunks,
    /// Per class, in content order.
    costs: Vec<StepCosts>,
    crossings: Vec<Crossings>,
    escapes: Vec<Escape>,
    routes: BTreeMap<FieldKey, Route>,
    /// Routes whose plan a map change made out of date.
    replan: BTreeSet<FieldKey>,
    /// Fine fields built before a map change round their chunk, or before their route's
    /// plan was made again, waiting to be rebuilt.
    stale: BTreeSet<Fine>,
    /// The fine field being built, if one is: it goes on next tick.
    building: Option<(Fine, Build)>,
    /// The ground the fields were built on, to tell what a `MapChanged` changed.
    built_on: Grid<GroundKind>,
    /// How many fine fields have been built, ever (for tests and the bench).
    builds: u64,
}

impl FlowFields {
    /// No routes yet; escape fields and crossings for every class.
    pub fn new(content: &Content, map: &Map) -> FlowFields {
        let ground = map.ground();
        FlowFields::with_chunks(content, map, Chunks::new(ground.width(), ground.height()))
    }

    /// With chunks of a given size (for tests: small maps are one chunk otherwise).
    pub fn with_chunks(content: &Content, map: &Map, chunks: Chunks) -> FlowFields {
        let ground = map.ground();
        let kinds = ground.as_slice().iter().map(|g| g.kind()).collect();
        let costs: Vec<StepCosts> = content
            .classes()
            .map(|(_, c)| StepCosts::new(c, map.cell_size()))
            .collect();
        let crossings = costs
            .iter()
            .map(|c| Crossings::build(chunks, ground, c))
            .collect();
        let escapes = content
            .classes()
            .map(|(_, c)| Escape::build(ground, c))
            .collect();
        FlowFields {
            chunks,
            crossings,
            costs,
            escapes,
            routes: BTreeMap::new(),
            replan: BTreeSet::new(),
            stale: BTreeSet::new(),
            building: None,
            built_on: Grid::from_cells(ground.width(), ground.height(), ground.cell_size(), kinds),
            builds: 0,
        }
    }

    /// The route to a key's goal, once its plan is made.
    pub fn get(&self, key: &FieldKey) -> Option<RouteView<'_>> {
        self.routes.get(key).map(|r| r.view(&self.chunks))
    }

    /// A route's fine field over a chunk, if built (for tests).
    pub fn fine(&self, key: &FieldKey, chunk: ChunkId) -> Option<&FlowField> {
        self.routes.get(key).and_then(|r| r.fine(chunk))
    }

    pub fn chunks(&self) -> &Chunks {
        &self.chunks
    }

    pub fn escape(&self, class: MovementClassId) -> &Escape {
        &self.escapes[class.index()]
    }

    /// How many routes there are.
    pub fn len(&self) -> usize {
        self.routes.len()
    }

    pub fn is_empty(&self) -> bool {
        self.routes.is_empty()
    }

    pub fn keys(&self) -> impl Iterator<Item = &FieldKey> {
        self.routes.keys()
    }

    /// How many fine fields have been built, ever.
    pub fn builds(&self) -> u64 {
        self.builds
    }

    /// How many fine fields there are now.
    pub fn fine_count(&self) -> usize {
        self.routes.values().map(Route::fine_count).sum()
    }

    /// How many fine fields and plans still wait for a rebuild after a map change.
    pub fn stale_count(&self) -> usize {
        self.stale.len() + self.replan.len()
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

/// Brings the cache up to date: patches what a `MapChanged` touched (escape fields,
/// crossings; fine fields round it and plans that changed go stale), drops routes no squad
/// needs and fine fields no squad stands in or heads into, makes the missing plans, and
/// builds for `WORK_PER_TICK`.
pub fn update(
    fields: &mut FlowFields,
    map: &Map,
    content: &Content,
    forces: &Forces,
    home: &PerSide<Vec2>,
    zones: &Zones,
    changes: &EventQueue<MapChanged>,
) {
    update_within(
        fields,
        map,
        content,
        forces,
        home,
        zones,
        changes,
        WORK_PER_TICK,
    );
}

/// What a tick's building reads besides the cache.
struct Ground<'a> {
    map: &'a Map,
    zones: &'a Zones,
}

/// `update` with `work` cells of building instead of `WORK_PER_TICK` (for tests).
#[allow(clippy::too_many_arguments)] // update's reads, and the work
pub(crate) fn update_within(
    fields: &mut FlowFields,
    map: &Map,
    content: &Content,
    forces: &Forces,
    home: &PerSide<Vec2>,
    zones: &Zones,
    changes: &EventQueue<MapChanged>,
    work: u32,
) {
    patch(fields, map, content, changes);

    let chunks = fields.chunks;
    let (needed, standing) = standing(forces, &Ground { map, zones }, content, home, &chunks);

    let FlowFields {
        costs,
        crossings,
        routes,
        replan,
        stale,
        building,
        builds,
        ..
    } = fields;
    routes.retain(|key, _| needed.contains_key(key));
    replan.retain(|key| needed.contains_key(key));
    let g = Ground { map, zones };
    let mut budget = work;
    // Plans first: without one a route has no fine fields.
    for &key in needed.keys() {
        if routes.contains_key(&key) {
            continue;
        }
        if budget == 0 {
            break;
        }
        let class = key.class.index();
        let goals = goals(&key, &g, &costs[class]);
        let (route, cost) = Route::new(goals, map.ground(), &costs[class], &crossings[class]);
        budget = budget.saturating_sub(cost);
        routes.insert(key, route);
    }

    let ahead = ahead(routes, crossings, &standing);
    let wanted = |f: &Fine| standing.binary_search(f).is_ok() || ahead.binary_search(f).is_ok();
    drop_unwanted(routes, &wanted);
    stale.retain(|f| wanted(f) && routes.contains_key(&f.0));
    // A build no longer wanted stops.
    if building.as_ref().is_some_and(|(f, _)| !wanted(f)) {
        *building = None;
    }

    while budget > 0 {
        if building.is_none() {
            let mut next = first_missing(routes, &standing);
            if next.is_none() {
                // A plan out of date, most-used first: its fine fields go stale with it.
                if let Some(key) = replan
                    .iter()
                    .copied()
                    .min_by_key(|k| (std::cmp::Reverse(needed[k]), *k))
                {
                    replan.remove(&key);
                    let class = key.class.index();
                    let Some(route) = routes.get_mut(&key) else {
                        continue;
                    };
                    route.aim(goals(&key, &g, &costs[class]), &chunks);
                    let cost = route.replan(map.ground(), &costs[class], &crossings[class]);
                    budget = budget.saturating_sub(cost);
                    stale.extend(route.built().iter().map(|&c| (key, c)));
                    continue;
                }
                next = most_used(stale, &standing, &needed)
                    .or_else(|| first_missing(routes, &ahead))
                    .or_else(|| most_used(stale, &ahead, &needed));
            }
            let Some(fine) = next else {
                break;
            };
            // A start that wouldn't fit in what's left of this tick waits for the next.
            let cost = chunks.area(fine.1) / SIZE_SHARE;
            if cost > budget && budget < work {
                break;
            }
            let class = fine.0.class.index();
            let route = routes.get_mut(&fine.0).expect("wanted fields have routes");
            route.aim(goals(&fine.0, &g, &costs[class]), &chunks);
            let seeds = route.seeds(fine.1, &crossings[class]);
            let started = Build::start_in(chunks.rect(fine.1), &seeds, map.ground(), &costs[class]);
            budget = budget.saturating_sub(cost);
            *building = Some((fine, started));
        }
        let Some((_, build)) = building.as_mut() else {
            break;
        };
        budget -= build.advance(budget);
        if !build.done() {
            break;
        }
        let Some(((key, chunk), build)) = building.take() else {
            break;
        };
        if let Some(route) = routes.get_mut(&key) {
            route.set_fine(chunk, build.finish());
        }
        stale.remove(&(key, chunk));
        *builds += 1;
    }
}
