//! Zones: rectangles of cells the player draws for squads to hold. Written only by
//! `orders`. A squad holds a zone by its order (`SquadOrder::HoldZone`).
//!
//! What each squad holds is derived, never stored: the squads holding a zone (in store
//! order) split it along its long side, each a strip (its *share*) as long as its unit's
//! squad size is a part of the zone's total. A squad's *slots* spread its soldiers evenly
//! over its share, on cells its class can enter, no closer than its spacing.

use serde::{Deserialize, Serialize};
use slotmap::SlotMap;

use crate::content::{Content, MovementClass};
use crate::core::grid::{Cell, CellRect};
use crate::core::ids::{SquadId, ZoneId, key_from_parts, key_parts};
use crate::core::math::{Scalar, TAU, Vec2, vec2};
use crate::forces::{Side, Squads};
use crate::map::{CellArea, Map};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Zone {
    pub side: Side,
    pub area: CellArea,
}

impl Zone {
    pub fn rect(&self) -> CellRect {
        crate::map::cell_rect(self.area)
    }
}

/// How the client names a zone, as `SquadRef` names a squad.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[cfg_attr(feature = "ts", derive(tsify::Tsify))]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct ZoneRef {
    pub index: u32,
    pub version: u32,
}

impl ZoneRef {
    pub fn of(id: ZoneId) -> ZoneRef {
        let (index, version) = key_parts(id);
        ZoneRef { index, version }
    }
}

#[derive(Clone, Debug, Default)]
pub struct Zones {
    store: SlotMap<ZoneId, Zone>,
}

impl Zones {
    pub fn insert(&mut self, zone: Zone) -> ZoneId {
        self.store.insert(zone)
    }

    pub fn remove(&mut self, id: ZoneId) -> Option<Zone> {
        self.store.remove(id)
    }

    pub fn get(&self, id: ZoneId) -> Option<&Zone> {
        self.store.get(id)
    }

    /// Moves or resizes a zone in place: it keeps its ID, and its holders hold it there.
    pub fn set_area(&mut self, id: ZoneId, area: CellArea) {
        if let Some(zone) = self.store.get_mut(id) {
            zone.area = area;
        }
    }

    /// The live zone a ref names. A stale or invented ref finds nothing.
    pub fn find(&self, r: ZoneRef) -> Option<ZoneId> {
        key_from_parts(r.index, r.version).filter(|&id| self.store.contains_key(id))
    }

    /// The zone a ref names, with its ID.
    pub fn lookup(&self, r: ZoneRef) -> Option<(ZoneId, &Zone)> {
        let id = self.find(r)?;
        Some((id, &self.store[id]))
    }

    /// All zones in store order (deterministic).
    pub fn iter(&self) -> impl Iterator<Item = (ZoneId, &Zone)> {
        self.store.iter()
    }

    pub fn len(&self) -> usize {
        self.store.len()
    }

    pub fn is_empty(&self) -> bool {
        self.store.is_empty()
    }
}

/// The squads ordered to hold `zone`, in store order.
pub fn holders(zone: ZoneId, squads: &Squads) -> Vec<SquadId> {
    let r = ZoneRef::of(zone);
    squads
        .iter()
        .filter(|(_, s)| s.order.zone() == Some(r))
        .map(|(id, _)| id)
        .collect()
}

/// How many squads hold each zone, in zone store order.
pub fn holder_counts(zones: &Zones, squads: &Squads) -> Vec<(ZoneId, u32)> {
    let mut counts: Vec<(ZoneId, u32)> = zones.iter().map(|(id, _)| (id, 0)).collect();
    for (_, s) in squads.iter() {
        if let Some(zone) = s.order.zone()
            && let Some(id) = zones.find(zone)
            && let Some(c) = counts.iter_mut().find(|(z, _)| *z == id)
        {
            c.1 += 1;
        }
    }
    counts
}

/// Splits `area` along its long side into one strip per holder, each as long as its weight
/// (squad size) is a part of the total. Strips follow the order of `holders`, cover the
/// area without gaps, and are at least one cell long (a zone with more holders than cells
/// along its long side gives the last ones the last cell).
pub fn shares(area: CellArea, holders: &[(SquadId, u32)]) -> Vec<(SquadId, CellArea)> {
    let along_x = area.width >= area.height;
    let long = if along_x { area.width } else { area.height };
    let total: u64 = holders.iter().map(|&(_, w)| u64::from(w.max(1))).sum();
    let mut out = Vec::with_capacity(holders.len());
    let mut done: u64 = 0;
    let mut start: u32 = 0;
    for &(id, weight) in holders {
        done += u64::from(weight.max(1));
        // Round to the nearest cell: (2·long·done + total) / (2·total).
        let end = u32::try_from((2 * u64::from(long) * done + total) / (2 * total))
            .expect("at most the zone's length");
        let from = start.min(long - 1);
        let to = end.max(from + 1).min(long);
        let share = if along_x {
            CellArea {
                x: area.x + from,
                width: to - from,
                ..area
            }
        } else {
            CellArea {
                y: area.y + from,
                height: to - from,
                ..area
            }
        };
        out.push((id, share));
        start = to;
    }
    out
}

/// Each holder of `zone`'s share, in store order: `(squad, share)`.
pub fn shares_of(
    zone: ZoneId,
    zones: &Zones,
    squads: &Squads,
    content: &Content,
) -> Vec<(SquadId, CellArea)> {
    let Some(z) = zones.get(zone) else {
        return Vec::new();
    };
    let weighted: Vec<(SquadId, u32)> = holders(zone, squads)
        .into_iter()
        .map(|id| {
            let unit = squads.get(id).expect("a holder").unit;
            (id, content.unit(unit).squad_size)
        })
        .collect();
    shares(z.area, &weighted)
}

/// Where `count` soldiers stand in `share`: rows and columns in the strip's proportions,
/// on cells `class` can enter, at least `spacing` apart. A point on ground the class can't
/// enter moves to the nearest free cell of the share; if the share is too small for that,
/// the soldiers stand on hex rings around its center instead. Ordered along the strip.
#[allow(clippy::cast_precision_loss, clippy::cast_possible_truncation)]
#[allow(clippy::cast_sign_loss)] // small counts
pub fn slots(
    share: CellArea,
    count: u32,
    spacing: Scalar,
    map: &Map,
    class: &MovementClass,
) -> Vec<Vec2> {
    if count == 0 {
        return Vec::new();
    }
    let cs = map.cell_size();
    let origin = vec2(share.x as Scalar, share.y as Scalar) * cs;
    let size = vec2(share.width as Scalar, share.height as Scalar) * cs;
    let along_x = size.x >= size.y;
    let (long, short) = if along_x {
        (size.x, size.y)
    } else {
        (size.y, size.x)
    };
    let soldiers = count as Scalar;
    let mut rows = ((soldiers * short / long).sqrt() + 0.5).floor().max(1.0) as u32;
    let cols = count.div_ceil(rows);
    rows = count.div_ceil(cols);
    let (step_long, step_short) = (long / cols as Scalar, short / rows as Scalar);
    let fits = step_long >= spacing && (rows == 1 || step_short >= spacing);
    let passable = |p: Vec2| map.ground_kind_at(p).is_some_and(|k| class.passable(k));
    let center = origin + size * 0.5;
    if fits {
        let mut points: Vec<Vec2> = Vec::with_capacity(count as usize);
        for i in 0..count {
            let (col, row) = (i % cols, i / cols);
            let along = (col as Scalar + 0.5) * step_long;
            let across = (row as Scalar + 0.5) * step_short;
            let ideal = origin
                + if along_x {
                    vec2(along, across)
                } else {
                    vec2(across, along)
                };
            let free = |p: Vec2| points.iter().all(|q| (*q - p).length() >= spacing);
            let point = if passable(ideal) && free(ideal) {
                Some(ideal)
            } else {
                nearest_free(share, ideal, map, class, &points, spacing)
            };
            match point {
                Some(p) => points.push(p),
                None => return hex_slots(center, count, spacing, map, class),
            }
        }
        points
    } else {
        hex_slots(center, count, spacing, map, class)
    }
}

/// The center of the cell of `share` nearest `to` that `class` can enter and that is at
/// least `spacing` from every point in `taken`.
fn nearest_free(
    share: CellArea,
    to: Vec2,
    map: &Map,
    class: &MovementClass,
    taken: &[Vec2],
    spacing: Scalar,
) -> Option<Vec2> {
    let mut best: Option<(Scalar, Vec2)> = None;
    for y in share.y..share.y + share.height {
        for x in share.x..share.x + share.width {
            let cell = Cell { x, y };
            if !class.passable(map.ground().get(cell).kind()) {
                continue;
            }
            let p = map.cell_center(cell);
            if taken.iter().any(|q| (*q - p).length() < spacing) {
                continue;
            }
            let d = (p - to).length();
            if best.is_none_or(|(b, _)| d < b) {
                best = Some((d, p));
            }
        }
    }
    best.map(|(_, p)| p)
}

/// `count` points on hex rings around `center`, `spacing` apart, on ground `class` can
/// enter (the center first). Points beyond the furthest ring repeat the center.
fn hex_slots(
    center: Vec2,
    count: u32,
    spacing: Scalar,
    map: &Map,
    class: &MovementClass,
) -> Vec<Vec2> {
    let mut points: Vec<Vec2> = hex_points(center, spacing)
        .filter(|&p| map.ground_kind_at(p).is_some_and(|k| class.passable(k)))
        .take(count as usize)
        .collect();
    points.resize(count as usize, center);
    points
}

/// The furthest hex ring tried.
const MAX_RINGS: u32 = 12;

/// `center`, then hex rings around it, `spacing` apart, in a fixed order.
pub fn hex_points(center: Vec2, spacing: Scalar) -> impl Iterator<Item = Vec2> {
    std::iter::once(center).chain((1..=MAX_RINGS).flat_map(move |ring| {
        (0..6).flat_map(move |side| {
            #[allow(clippy::cast_precision_loss)] // small counts
            let corner = |s: u32| Vec2::from_angle(TAU * s as Scalar / 6.0);
            let (a, b) = (corner(side), corner(side + 1));
            (0..ring).map(move |step| {
                #[allow(clippy::cast_precision_loss)]
                let t = step as Scalar / ring as Scalar;
                #[allow(clippy::cast_precision_loss)]
                let r = ring as Scalar * spacing;
                center + a.lerp(b, t) * r
            })
        })
    }))
}

/// The area in meters: `(min, max)` corners.
#[allow(clippy::cast_precision_loss)] // map sides are at most 1,024 cells
pub fn bounds(area: CellArea, cell_size: Scalar) -> (Vec2, Vec2) {
    let min = vec2(area.x as Scalar, area.y as Scalar) * cell_size;
    let max = vec2(
        (area.x + area.width) as Scalar,
        (area.y + area.height) as Scalar,
    ) * cell_size;
    (min, max)
}

#[cfg(test)]
mod tests;
