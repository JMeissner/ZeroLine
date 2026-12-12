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
//! An ability cast from assets (plan M15) reloads the asset that fired for that ability and
//! counts its shot (`AssetUse`, per asset and ability: an air control post's strikes each
//! reload on their own); one without them sets its side's cooldown.
//!
//! An ability with a carrier (plan M18) launches its aircraft (`Launch`, for `air::fly`),
//! and each of its beats is delivered by one of them: a beat whose carrier is shot down or
//! gone doesn't happen, a damaged carrier's impact lands off its point, and a reveal lasts
//! only while its carrier flies.
//!
//! A loiter (plan M21) holds its strike at that beat until its seeker finds a vehicle to
//! dive on (`Strike::dive`); the beats after it then count from the dive's end. Found none
//! by the loiter's end, or its carrier lost, the strike is over.
//!
//! A lift (plan M22) asks for its squad to board at its pickup (`Embark`) and to be let out
//! at its spot (`Handling::SetDown`); a squad that isn't at the pickup ends the strike and
//! sends the helicopter home. A drop asks for a jump (`Landing::Jump`). `forces` and `air` do
//! both.
//!
//! The runner has no state per primitive: "what happens next" is one index into a list
//! fixed at load, and a loiter's dive.

pub mod assets;
mod beat;
pub mod largest;
mod lift;
pub mod loiter;
mod strike;
#[cfg(test)]
mod tests;

pub use assets::{Asset, AssetUse, Availability};
pub use largest::Sighting;
pub use strike::{Aimed, Dive, Impact, Strike, line_end};

use std::collections::BTreeMap;

use slotmap::SlotMap;

use crate::air::{Air, Carried};
use crate::content::{Ability, Action, Content};
use crate::core::clock::{Duration, Tick};
use crate::core::events::{Cast, Embark, EventQueue, Explosion, Handling, Landing, Launch};
use crate::core::ids::{AbilityDefId, AircraftId, EffectId, StrikeId, StructureId};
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
    /// Per asset and ability it has fired, in key order: when it may fire that ability again
    /// and how often it has. One that hasn't fired it has no entry.
    assets: BTreeMap<(StructureId, AbilityDefId), AssetUse>,
}

/// Where a cast's reload goes (plan M15, Decision 6): the side's, or the asset's for the
/// cast's ability.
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
            assets: BTreeMap::new(),
        }
    }

    /// What the asset `id` has done with `ability` (nothing yet: ready, no shot fired).
    pub fn asset(&self, id: StructureId, ability: AbilityDefId) -> AssetUse {
        self.assets.get(&(id, ability)).copied().unwrap_or_default()
    }

    /// Every asset and ability it has fired, in key order (for the state hash).
    pub fn asset_uses(&self) -> impl Iterator<Item = (StructureId, AbilityDefId, AssetUse)> + '_ {
        self.assets.iter().map(|(&(id, a), u)| (id, a, *u))
    }

    /// The strikes in flight, in slot order.
    pub fn strikes(&self) -> impl Iterator<Item = (StrikeId, &Strike)> {
        self.strikes.iter()
    }

    pub fn strike(&self, id: StrikeId) -> Option<&Strike> {
        self.strikes.get(id)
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

/// A condition with a lifetime (code rule 3): it holds until `ends_at`, or, carried by an
/// aircraft, until that's shot down.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Effect {
    pub side: Side,
    pub kind: EffectKind,
    pub ends_at: Tick,
    pub source: EffectSource,
}

/// What an effect comes from (plan M18).
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum EffectSource {
    /// Nothing that can be shot down.
    Overhead,
    /// This aircraft (a drone): the effect ends when it's shot down.
    Carried(AircraftId),
}

/// How a strike's beat is delivered (plan M18).
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Delivery {
    /// By nothing that flies (shells), or before its carriers took off.
    Overhead,
    /// By this aircraft, its impact up to `spread` m off its point.
    Carried { by: AircraftId, spread: Scalar },
    /// Its carrier is shot down or gone: the beat doesn't happen.
    Lost,
}

/// Which of its carriers delivers `ability`'s `beat`-th beat, if it has carriers: an impact
/// by its place among the impacts, anything else the first.
pub fn carrier_of(ability: &Ability, beat: usize) -> Option<u8> {
    let carrier = ability.carrier?;
    Some(match ability.timeline.get(beat)?.action {
        Action::Impact { .. } => {
            let before = ability.timeline[..beat]
                .iter()
                .filter(|b| matches!(b.action, Action::Impact { .. }))
                .count();
            carrier.of_impact(u16::try_from(before).unwrap_or(u16::MAX))
        }
        Action::Reveal { .. }
        | Action::Patrol { .. }
        | Action::Loiter { .. }
        | Action::Pickup { .. }
        | Action::SetDown { .. }
        | Action::Drop { .. } => 0,
    })
}

/// How the `beat`-th beat of strike `id` is delivered, by last tick's aircraft. On its cast's
/// own tick its carriers haven't taken off yet: it's delivered from overhead.
pub fn delivery(
    air: &Air,
    content: &Content,
    id: StrikeId,
    strike: &Strike,
    beat: usize,
    clock: Tick,
) -> Delivery {
    let ability = content.ability(strike.ability);
    match carrier_of(ability, beat) {
        None => Delivery::Overhead,
        Some(_) if strike.cast == clock => Delivery::Overhead,
        Some(k) => match air.carried(content, id, k) {
            Carried::Flying { id, spread } => Delivery::Carried { by: id, spread },
            Carried::Lost => Delivery::Lost,
        },
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum EffectKind {
    /// `side` sees everything within `radius` of `at`, forest and buildings included.
    Reveal { at: Vec2, radius: Scalar },
    /// `side` sees the enemy vehicles whose middle is within `radius` of `at` (plan M21),
    /// not the ground between them.
    Sweep { at: Vec2, radius: Scalar },
}

impl EffectKind {
    /// The snapshot's kind code.
    pub fn code(self) -> u32 {
        match self {
            EffectKind::Reveal { .. } => 1,
            EffectKind::Sweep { .. } => 2,
        }
    }

    /// Where it is and how far it reaches.
    pub fn area(self) -> (Vec2, Scalar) {
        match self {
            EffectKind::Reveal { at, radius } | EffectKind::Sweep { at, radius } => (at, radius),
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

/// Where a tick of abilities puts what it starts.
pub struct RunOut<'a> {
    /// For `air::fly`: this tick's carriers, and what a lift asks of its helicopter.
    pub launches: &'a mut EventQueue<Launch>,
    pub handling: &'a mut EventQueue<Handling>,
    pub explosions: &'a mut EventQueue<Explosion>,
    /// For `forces`: squads that board, and jumps.
    pub embarks: &'a mut EventQueue<Embark>,
    pub landings: &'a mut EventQueue<Landing>,
    pub out: &'a mut EventQueue<PresentationEvent>,
}

/// One tick of abilities: ends the effects past their time (and those whose carrier was
/// shot down), forgets the assets that are gone, starts this tick's casts (the reload of
/// their side or asset, the asset's shot, `StrikeCalled`, a seed from `rng` each, a `Launch`
/// for one with a carrier), does every strike's due beats in slot order (those of a lost
/// carrier skipped; a `largest` impact aimed at what `seen` shows its side), and removes the
/// strikes that have played their last.
#[allow(clippy::too_many_arguments)] // the stores a strike touches, spelled out
pub fn run(
    abilities: &mut Abilities,
    effects: &mut Effects,
    content: &Content,
    structures: &Structures,
    air: &Air,
    seen: &Sighting<'_>,
    momentum: Scalar,
    clock: Tick,
    casts: &EventQueue<Cast>,
    rng: &mut Rng,
    w: &mut RunOut<'_>,
) {
    effects.effects.retain(|_, e| {
        e.ends_at > clock
            && match e.source {
                EffectSource::Overhead => true,
                EffectSource::Carried(id) => air.flying(id),
            }
    });
    abilities
        .assets
        .retain(|&(id, _), _| structures.get(id).is_some());
    for cast in casts {
        let ready = clock + cooldown(content, cast.ability, cast.side, momentum);
        match cast.reload {
            Reload::Side => *abilities.ready_at[cast.ability.index()].of_mut(cast.side) = ready,
            Reload::Asset(id) => {
                let used = abilities.assets.entry((id, cast.ability)).or_default();
                used.ready_at = ready;
                used.fired += 1;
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
            dive: Dive::Pending,
        };
        w.out.push(PresentationEvent::StrikeCalled {
            side: cast.side,
            ability: cast.ability.0,
            at: strike.center(content.ability(cast.ability)),
        });
        let id = abilities.strikes.insert(strike);
        if content.ability(cast.ability).carrier.is_some() {
            w.launches.push(Launch { strike: id });
        }
    }
    for (id, strike) in &mut abilities.strikes {
        let ability = content.ability(strike.ability);
        let over = u16::try_from(ability.timeline.len()).unwrap_or(u16::MAX);
        while let Some(b) = ability.timeline.get(usize::from(strike.next))
            && let Some(when) = strike.beat_at(ability, usize::from(strike.next))
            && when <= clock
        {
            let by = delivery(air, content, id, strike, usize::from(strike.next), clock);
            if let Action::Loiter { lasts } = b.action {
                match loiter::seek(strike, ability, by, air, seen, clock) {
                    loiter::Seek::Found(dive) => strike.dive = dive,
                    loiter::Seek::Searching if clock < when + lasts => break,
                    loiter::Seek::Searching | loiter::Seek::Lost => {
                        strike.next = over;
                        break;
                    }
                }
            } else if matches!(b.action, Action::Pickup { .. }) {
                if !lift::board(strike, ability, by, seen, w) {
                    strike.next = over;
                    break;
                }
            } else {
                beat::play(strike, ability, b.action, by, air, seen, clock, effects, w);
            }
            strike.next += 1;
        }
    }
    abilities
        .strikes
        .retain(|_, s| usize::from(s.next) < content.ability(s.ability).timeline.len());
}
