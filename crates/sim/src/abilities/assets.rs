//! Assets (plan M15, Decisions 4 and 5): the standing structures an ability is cast from.
//! What each one has done with each ability is stored as facts (`AssetUse`: when it may
//! fire it again, how often it has); "reloading" and "ammo left" are derived here, and so is
//! which asset a cast takes. One building's abilities reload apart (plan M20).

use crate::abilities::Abilities;
use crate::content::Assets;
use crate::core::clock::{Duration, Tick};
use crate::core::ids::{AbilityDefId, StructureId};
use crate::core::math::Vec2;
use crate::forces::Side;
use crate::map::Map;

/// What an asset has done with one ability: when it may fire it again, and how often it has.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct AssetUse {
    pub ready_at: Tick,
    pub fired: u32,
}

/// One of a side's assets for an ability, as it stands now.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Asset {
    pub id: StructureId,
    /// Its middle, m.
    pub at: Vec2,
    pub ready_at: Tick,
    /// Casts left (`u32::MAX`: unlimited).
    pub left: u32,
}

impl Asset {
    /// How long until it may fire again at `now` (0: now).
    pub fn ready_in(&self, now: Tick) -> Duration {
        Duration(self.ready_at.0.saturating_sub(now.0))
    }

    pub fn empty(&self) -> bool {
        self.left == 0
    }
}

/// `side`'s standing assets of `assets`' kinds (`ability`'s), in slot order, as they stand
/// for `ability`. A site isn't one yet.
pub fn of_side<'a>(
    abilities: &'a Abilities,
    map: &'a Map,
    ability: AbilityDefId,
    assets: &'a Assets,
    side: Side,
) -> impl Iterator<Item = Asset> + 'a {
    map.structures().iter().filter_map(move |(id, s)| {
        if s.side != side || !assets.of_kind(s.def) || !s.standing() {
            return None;
        }
        let used = abilities.asset(id, ability);
        Some(Asset {
            id,
            at: map.footprint_center(&s.footprint),
            ready_at: used.ready_at,
            left: assets.ammo_left(used.fired),
        })
    })
}

/// Why no asset can take a cast, in the order a player asks: is there one at all, does one
/// reach, has one ammo, is one ready.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Refusal {
    NoAsset,
    OutOfRange,
    Empty,
    /// The soonest one in reach with ammo is ready in this long.
    Reloading(Duration),
}

/// The asset a cast at `at` takes (plan M15, Decision 4): of those in reach with ammo left,
/// ready and not `taken` by another cast this tick, the one with the most ammo left, then the
/// nearest, then the first in slot order. A taken asset is ready again `reload` from now.
pub fn pick(
    standing: &[Asset],
    assets: &Assets,
    at: Vec2,
    taken: &[StructureId],
    reload: Duration,
    now: Tick,
) -> Result<Asset, Refusal> {
    if standing.is_empty() {
        return Err(Refusal::NoAsset);
    }
    let in_reach: Vec<&Asset> = standing
        .iter()
        .filter(|a| assets.reaches(a.at, at))
        .collect();
    if in_reach.is_empty() {
        return Err(Refusal::OutOfRange);
    }
    let loaded: Vec<&Asset> = in_reach.into_iter().filter(|a| !a.empty()).collect();
    if loaded.is_empty() {
        return Err(Refusal::Empty);
    }
    let wait = |a: &Asset| {
        if taken.contains(&a.id) {
            reload
        } else {
            a.ready_in(now)
        }
    };
    let mut best: Option<&Asset> = None;
    for &a in loaded.iter().filter(|a| wait(a).0 == 0) {
        let better = best.is_none_or(|b| {
            a.left > b.left
                || (a.left == b.left && (a.at - at).length_squared() < (b.at - at).length_squared())
        });
        if better {
            best = Some(a);
        }
    }
    best.copied().ok_or_else(|| {
        let soonest = loaded.iter().map(|a| wait(a)).min().unwrap_or(reload);
        Refusal::Reloading(soonest)
    })
}

/// Whether an ability can be cast now, as the ability bar shows it (where it's aimed aside).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Availability {
    Ready,
    Reloading {
        in_ticks: Duration,
    },
    /// Every asset is out of ammo.
    Empty,
    /// The side has no asset standing.
    NoAsset,
}

impl Availability {
    /// The snapshot's code: 0 ready, 1 reloading, 2 empty, 3 no asset.
    pub fn code(self) -> u32 {
        match self {
            Availability::Ready => 0,
            Availability::Reloading { .. } => 1,
            Availability::Empty => 2,
            Availability::NoAsset => 3,
        }
    }

    /// Ticks until it's ready (0 unless reloading).
    pub fn ticks(self) -> u32 {
        match self {
            Availability::Reloading { in_ticks } => in_ticks.0,
            Availability::Ready | Availability::Empty | Availability::NoAsset => 0,
        }
    }
}

/// The availability of an ability cast from `standing` at `now`.
pub fn availability(standing: &[Asset], now: Tick) -> Availability {
    if standing.is_empty() {
        return Availability::NoAsset;
    }
    let soonest = standing
        .iter()
        .filter(|a| !a.empty())
        .map(|a| a.ready_in(now))
        .min();
    match soonest {
        None => Availability::Empty,
        Some(Duration(0)) => Availability::Ready,
        Some(in_ticks) => Availability::Reloading { in_ticks },
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::content::{AmmoDef, ReachDef};
    use crate::core::ids::StructureDefId;
    use crate::core::math::vec2;
    use slotmap::SlotMap;

    /// A gun's rules: 100 m, 5 rounds.
    fn guns() -> Assets {
        Assets {
            structures: vec![StructureDefId(0)],
            reach: ReachDef::Within { range: 100.0 },
            ammo: AmmoDef::Rounds { count: 5 },
        }
    }

    /// Assets at these `(x, ready_at, left)`, ids in slot order.
    fn standing(at: &[(f32, u32, u32)]) -> Vec<Asset> {
        let mut ids: SlotMap<StructureId, ()> = SlotMap::with_key();
        at.iter()
            .map(|&(x, ready, left)| Asset {
                id: ids.insert(()),
                at: vec2(x, 0.0),
                ready_at: Tick(ready),
                left,
            })
            .collect()
    }

    fn pick_at(s: &[Asset], x: f32, taken: &[StructureId]) -> Result<usize, Refusal> {
        let a = pick(s, &guns(), vec2(x, 0.0), taken, Duration(900), Tick(100))?;
        Ok(s.iter().position(|b| b.id == a.id).unwrap())
    }

    #[test]
    fn the_most_ammo_then_the_nearest_then_the_first() {
        let s = standing(&[(0.0, 0, 3), (50.0, 0, 4), (90.0, 0, 4)]);
        assert_eq!(pick_at(&s, 80.0, &[]), Ok(2), "most ammo, nearer");
        assert_eq!(pick_at(&s, 40.0, &[]), Ok(1), "most ammo, nearer");
        let s = standing(&[(0.0, 0, 4), (20.0, 0, 4)]);
        assert_eq!(pick_at(&s, 10.0, &[]), Ok(0), "a tie: the first");
        assert_eq!(pick_at(&s, 10.0, &[s[0].id]), Ok(1), "the first is taken");
    }

    #[test]
    fn each_refusal_in_its_order() {
        assert_eq!(pick_at(&[], 0.0, &[]), Err(Refusal::NoAsset));
        let s = standing(&[(0.0, 0, 5)]);
        assert_eq!(pick_at(&s, 150.0, &[]), Err(Refusal::OutOfRange));
        // In reach but empty, though the one out of reach is full.
        let s = standing(&[(0.0, 0, 0), (300.0, 0, 5)]);
        assert_eq!(pick_at(&s, 50.0, &[]), Err(Refusal::Empty));
        // Loaded, reloading: the soonest in reach; a taken one is ready a reload from now.
        let s = standing(&[(0.0, 340, 2), (10.0, 160, 2), (300.0, 100, 5)]);
        assert_eq!(
            pick_at(&s, 50.0, &[]),
            Err(Refusal::Reloading(Duration(60)))
        );
        let s = standing(&[(0.0, 0, 2)]);
        assert_eq!(
            pick_at(&s, 50.0, &[s[0].id]),
            Err(Refusal::Reloading(Duration(900)))
        );
    }

    #[test]
    fn availability_from_what_stands() {
        assert_eq!(availability(&[], Tick(0)), Availability::NoAsset);
        let empty = standing(&[(0.0, 0, 0)]);
        assert_eq!(availability(&empty, Tick(0)), Availability::Empty);
        let reloading = standing(&[(0.0, 300, 1), (0.0, 0, 0)]);
        assert_eq!(
            availability(&reloading, Tick(100)),
            Availability::Reloading {
                in_ticks: Duration(200)
            }
        );
        let ready = standing(&[(0.0, 300, 1), (0.0, 50, 1)]);
        assert_eq!(availability(&ready, Tick(100)), Availability::Ready);
    }
}
