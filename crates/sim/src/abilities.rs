//! Abilities in flight (plan M9, Decisions 4, 5 and 8). `run` is the only writer of the
//! strikes, the cooldowns, the assets' use and the effects.
//!
//! A `Cast` (checked and paid for by `orders`) becomes a **strike**: the ability, its side,
//! its target, the tick it was cast and where it comes from. Each tick a strike does every
//! beat of its ability's timeline that has come due, counted from its start (a plane's
//! arrival), in order: an impact is an `Explosion` (M4's blasts, friend or foe), a reveal an
//! **effect** with a lifetime that `vision` reads. A strike past its last beat is removed;
//! so is an effect past `ends_at`.
//!
//! An ability cast from assets (plan M15) reloads the asset that fired and counts its shot
//! (`AssetUse`); one without them sets its side's cooldown.
//!
//! The runner has no state per primitive: "what happens next" is one index into a list
//! fixed at load.

pub mod assets;
mod beat;
mod strike;
#[cfg(test)]
mod tests;

pub use assets::{Asset, AssetUse, Availability};
pub use strike::{Impact, Strike, line_end};

use slotmap::{SecondaryMap, SlotMap};

use crate::content::Content;
use crate::core::clock::{Duration, Tick};
use crate::core::events::{Cast, EventQueue, Explosion};
use crate::core::ids::{AbilityDefId, EffectId, StrikeId, StructureId};
use crate::core::math::{Scalar, Vec2};
use crate::core::rng::Rng;
use crate::forces::{PerSide, Side};
use crate::map::Structures;
use crate::output::PresentationEvent;

/// The strikes in flight, when each side's abilities without assets are ready again, and
/// what each asset has done.
#[derive(Clone, Debug)]
pub struct Abilities {
    strikes: SlotMap<StrikeId, Strike>,
    /// Per ability (content order): the tick each side may use it again (abilities without
    /// assets).
    ready_at: Vec<PerSide<Tick>>,
    /// Per asset that has fired, in slot order: when it may fire again and how often it
    /// has. One that hasn't fired has no entry.
    assets: SecondaryMap<StructureId, AssetUse>,
}

/// Where a cast's reload goes (plan M15, Decision 6).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Reload {
    /// The side's cooldown for the ability (one without assets).
    Side,
    /// The asset that fired.
    Asset(StructureId),
}

/// Where a strike's shells, drone or plane come from (plan M15, Decision 6).
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Origin {
    Overhead,
    From { at: Vec2 },
}

impl Origin {
    /// The snapshot's code: 0 overhead, 1 from a point.
    pub fn code(self) -> u32 {
        match self {
            Origin::Overhead => 0,
            Origin::From { .. } => 1,
        }
    }

    /// The point it comes from, or `fallback` from overhead.
    pub fn point_or(self, fallback: Vec2) -> Vec2 {
        match self {
            Origin::Overhead => fallback,
            Origin::From { at } => at,
        }
    }
}

impl Abilities {
    /// Nothing in flight; every ability ready.
    pub fn new(content: &Content) -> Abilities {
        let ready = PerSide {
            defender: Tick(0),
            attacker: Tick(0),
        };
        Abilities {
            strikes: SlotMap::with_key(),
            ready_at: vec![ready; content.abilities().count()],
            assets: SecondaryMap::new(),
        }
    }

    /// What the asset `id` has done (nothing yet: ready, no shot fired).
    pub fn asset(&self, id: StructureId) -> AssetUse {
        self.assets.get(id).copied().unwrap_or_default()
    }

    /// Every asset that has fired, in slot order (for the state hash).
    pub fn asset_uses(&self) -> impl Iterator<Item = (StructureId, AssetUse)> + '_ {
        self.assets.iter().map(|(id, u)| (id, *u))
    }

    /// The strikes in flight, in slot order.
    pub fn strikes(&self) -> impl Iterator<Item = (StrikeId, &Strike)> {
        self.strikes.iter()
    }

    /// The tick `side` may use `ability` again.
    pub fn ready_at(&self, side: Side, ability: AbilityDefId) -> Tick {
        self.ready_at[ability.index()].get(side)
    }

    /// How long until `side` may use `ability` again (0: now).
    pub fn ready_in(&self, side: Side, ability: AbilityDefId, now: Tick) -> Duration {
        Duration(self.ready_at(side, ability).0.saturating_sub(now.0))
    }

    /// Every cooldown, per ability in content order (for the state hash).
    pub fn cooldowns(&self) -> &[PerSide<Tick>] {
        &self.ready_at
    }
}

/// The temporary conditions on the battlefield.
#[derive(Clone, Debug, Default)]
pub struct Effects {
    effects: SlotMap<EffectId, Effect>,
}

impl Effects {
    /// Every effect, in slot order.
    pub fn iter(&self) -> impl Iterator<Item = (EffectId, &Effect)> {
        self.effects.iter()
    }

    pub fn len(&self) -> usize {
        self.effects.len()
    }

    pub fn is_empty(&self) -> bool {
        self.effects.is_empty()
    }
}

/// A condition with a lifetime (code rule 3): it holds until `ends_at`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Effect {
    pub side: Side,
    pub kind: EffectKind,
    pub ends_at: Tick,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum EffectKind {
    /// `side` sees everything within `radius` of `at`, forest and buildings included.
    Reveal { at: Vec2, radius: Scalar },
}

impl EffectKind {
    /// The snapshot's kind code.
    pub fn code(self) -> u32 {
        match self {
            EffectKind::Reveal { .. } => 1,
        }
    }
}

/// `side`'s cooldown for `ability` if cast now: the attacker's is shortened by the momentum
/// (plan M9, Decision 2).
#[allow(clippy::cast_precision_loss, clippy::cast_possible_truncation)]
#[allow(clippy::cast_sign_loss)] // a cooldown of at most 12,000 ticks, divided by ≥ 1
pub fn cooldown(
    content: &Content,
    ability: AbilityDefId,
    side: Side,
    momentum: Scalar,
) -> Duration {
    let base = content.ability(ability).cooldown;
    match side {
        Side::Defender => base,
        Side::Attacker => {
            let speedup = 1.0 + momentum.max(0.0) * content.territory().ability_speedup;
            Duration((base.0 as Scalar / speedup + 0.5) as u32)
        }
    }
}

/// One tick of abilities: ends the effects past their time, forgets the assets that are
/// gone, starts this tick's casts (the reload of their side or asset, the asset's shot,
/// `StrikeCalled`, a seed from `rng` each), does every strike's due beats in slot order, and
/// removes the strikes that have played their last.
#[allow(clippy::too_many_arguments)] // the stores a strike touches, spelled out
pub fn run(
    abilities: &mut Abilities,
    effects: &mut Effects,
    content: &Content,
    structures: &Structures,
    momentum: Scalar,
    clock: Tick,
    casts: &EventQueue<Cast>,
    rng: &mut Rng,
    explosions: &mut EventQueue<Explosion>,
    out: &mut EventQueue<PresentationEvent>,
) {
    effects.effects.retain(|_, e| e.ends_at > clock);
    abilities
        .assets
        .retain(|id, _| structures.get(id).is_some());
    for cast in casts {
        let ready = clock + cooldown(content, cast.ability, cast.side, momentum);
        match cast.reload {
            Reload::Side => *abilities.ready_at[cast.ability.index()].of_mut(cast.side) = ready,
            Reload::Asset(id) => {
                let used = abilities
                    .assets
                    .entry(id)
                    .map(slotmap::secondary::Entry::or_default);
                if let Some(used) = used {
                    used.ready_at = ready;
                    used.fired += 1;
                }
            }
        }
        let strike = Strike {
            ability: cast.ability,
            side: cast.side,
            target: cast.target,
            origin: cast.origin,
            cast: clock,
            next: 0,
            seed: u64::from(rng.next_u32()),
        };
        out.push(PresentationEvent::StrikeCalled {
            side: cast.side,
            ability: cast.ability.0,
            at: strike.center(content.ability(cast.ability)),
        });
        abilities.strikes.insert(strike);
    }
    for (_, strike) in &mut abilities.strikes {
        let ability = content.ability(strike.ability);
        let start = strike.start(ability);
        while let Some(b) = ability.timeline.get(usize::from(strike.next))
            && start + b.at <= clock
        {
            beat::play(
                strike,
                ability,
                b.action,
                strike.next,
                clock,
                explosions,
                effects,
            );
            strike.next += 1;
        }
    }
    abilities
        .strikes
        .retain(|_, s| usize::from(s.next) < content.ability(s.ability).timeline.len());
}
