//! The wave clock (plan M7, Decision 7) and the attack's fronts (M13). `reinforce` is the
//! only writer of both.
//!
//! In the assault, wave 0 arrives at once (with the first tick of the assault). After that
//! the clock's progress grows by `1 / interval × (1 + momentum × waveSpeedup)` per tick,
//! and the next wave arrives when it reaches 1. A group of the main front arrives at its
//! entry, or at a forward sector nearer its target that the player doesn't see
//! (`territory::arrival`): its order's target, or for a group without one (a doctrine
//! commands it) the defender's home. A group of a listed front is held while its front is
//! closed; when the attacker takes the front's sector, it opens and everything held arrives
//! at once, at its entries, as its later groups do. The momentum, the territory and the
//! fog are last tick's.

use crate::content::Content;
use crate::core::clock::Tick;
use crate::core::events::EventQueue;
use crate::core::ids::FrontId;
use crate::core::math::Scalar;
use crate::core::rng::Rng;
use crate::forces::{Forces, Side};
use crate::map::Map;
use crate::mission::{Group, Mission, Phase, WaveGroup};
use crate::output::PresentationEvent;
use crate::territory::{self, Territory};
use crate::vision::Vision;

/// How far the attack is.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Waves {
    /// Wave `next` comes when `progress` reaches 1 (wave 0: when the assault starts).
    Coming { next: u16, progress: Scalar },
    /// Every wave has arrived.
    Done,
}

impl Waves {
    /// Before the first wave, or `Done` for a mission without waves.
    pub fn new(mission: &Mission) -> Waves {
        if mission.waves.is_empty() {
            Waves::Done
        } else {
            Waves::Coming {
                next: 0,
                progress: 0.0,
            }
        }
    }

    /// How many waves have arrived, of `total`.
    pub fn arrived(self, total: usize) -> usize {
        match self {
            Waves::Coming { next, .. } => usize::from(next),
            Waves::Done => total,
        }
    }

    /// Ticks until the next wave at this momentum; `None` when none is coming, or the next
    /// one comes when the assault starts.
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)] // small, positive
    pub fn ticks_to_next(
        self,
        phase: Phase,
        mission: &Mission,
        momentum: Scalar,
        content: &Content,
    ) -> Option<u32> {
        match (self, phase) {
            (Waves::Coming { next, progress }, Phase::Assault { .. }) if next > 0 => {
                let rate = rate(mission, momentum, content);
                Some(((1.0 - progress).max(0.0) / rate).ceil() as u32)
            }
            (Waves::Coming { .. }, Phase::Assault { .. }) => Some(0),
            _ => None,
        }
    }
}

/// Each listed front of the attack (`Mission::fronts` order).
#[derive(Clone, Debug, PartialEq)]
pub struct Fronts(Vec<FrontState>);

#[derive(Clone, Debug, PartialEq)]
pub enum FrontState {
    /// Its groups wait here until it opens.
    Closed {
        held: Vec<WaveGroup>,
    },
    Open,
}

impl Fronts {
    /// Every front closed, nothing held.
    pub fn new(mission: &Mission) -> Fronts {
        Fronts(vec![
            FrontState::Closed { held: Vec::new() };
            mission.fronts.len()
        ])
    }

    pub fn states(&self) -> &[FrontState] {
        &self.0
    }

    /// Whether `front`'s groups come in (the main front's always do).
    pub fn open(&self, front: FrontId) -> bool {
        front == FrontId::MAIN || matches!(self.0.get(front.index() - 1), Some(FrontState::Open))
    }
}

/// The clock's progress per tick.
#[allow(clippy::cast_precision_loss)] // intervals are at most 24,000 ticks
fn rate(mission: &Mission, momentum: Scalar, content: &Content) -> Scalar {
    let speedup = 1.0 + momentum * content.territory().wave_speedup;
    speedup / mission.interval.0.max(1) as Scalar
}

/// What `reinforce` reads.
pub struct Ground<'a> {
    pub phase: Phase,
    /// The entry the enemy commander chose for the wave due next, if it chose one.
    pub route: Option<usize>,
    pub clock: Tick,
    pub mission: &'a Mission,
    pub territory: &'a Territory,
    pub vision: &'a Vision,
    pub content: &'a Content,
    pub map: &'a Map,
}

/// Opens the fronts whose sector fell (their held groups arrive), runs the wave clock in the
/// assault and spawns a wave that's due, pushing `WaveArrived`.
pub fn reinforce(
    waves: &mut Waves,
    fronts: &mut Fronts,
    g: &Ground<'_>,
    rng: &mut Rng,
    forces: &mut Forces,
    out: &mut EventQueue<PresentationEvent>,
) {
    let Phase::Assault { .. } = g.phase else {
        return;
    };
    let mut released: Vec<Group> = Vec::new();
    for (rule, state) in g.mission.fronts.iter().zip(&mut fronts.0) {
        if let FrontState::Closed { held } = state
            && g.territory.holder(rule.opens) == Side::Attacker
        {
            released.extend(held.iter().map(|w| at_entry(w, g)));
            *state = FrontState::Open;
        }
    }
    spawn(&released, g, rng, forces);
    let Waves::Coming { next, progress } = *waves else {
        return;
    };
    let progress = if next == 0 {
        1.0
    } else {
        progress + rate(g.mission, g.territory.momentum(), g.content)
    };
    if progress < 1.0 {
        *waves = Waves::Coming { next, progress };
        return;
    }
    let wave = &g.mission.waves[usize::from(next)];
    let supplied = g.territory.supplied(g.map);
    // A forward sector takes a wave only where the player doesn't see its rally point.
    let player = g.mission.player;
    let hidden: Vec<bool> = territory::forward(g.territory, &supplied, g.content, g.clock)
        .into_iter()
        .zip(g.map.rally_points())
        .map(|(f, r)| f && !g.vision.sees(player, r.at))
        .collect();
    let mut groups: Vec<Group> = Vec::new();
    for w in &wave.groups {
        if fronts.open(w.front) {
            groups.push(if w.front == FrontId::MAIN {
                // The commander's choice, where the mission lets this group go there.
                let entry = match g.route {
                    Some(e) if e < 64 && w.entries & (1 << e) != 0 => e,
                    _ => w.entry,
                };
                let entry = g.map.entries[entry].at;
                let to = target(w, g);
                w.at(territory::arrival(g.map, &hidden, entry, to), to)
            } else {
                at_entry(w, g)
            });
        } else if let Some(FrontState::Closed { held }) = fronts.0.get_mut(w.front.index() - 1) {
            held.push(*w);
        }
    }
    spawn(&groups, g, rng, forces);
    out.push(PresentationEvent::WaveArrived { wave: next });
    let after = usize::from(next) + 1;
    *waves = if after < g.mission.waves.len() {
        Waves::Coming {
            next: u16::try_from(after).expect("at most 1,000 waves"),
            progress: 0.0,
        }
    } else {
        Waves::Done
    };
}

/// Where a group heads: its order's target, or the defender's home.
fn target(w: &WaveGroup, g: &Ground<'_>) -> crate::core::math::Vec2 {
    let toward = g.mission.home.get(crate::setup::WAVE_SIDE.other());
    w.order.to().unwrap_or(toward)
}

/// The group, arriving at its entry.
fn at_entry(w: &WaveGroup, g: &Ground<'_>) -> Group {
    w.at(g.map.entries[w.entry].at, target(w, g))
}

fn spawn(groups: &[Group], g: &Ground<'_>, rng: &mut Rng, forces: &mut Forces) {
    if groups.is_empty() {
        return;
    }
    // The room at the entries was checked at load, on a map without structures; a group
    // that no longer fits spawns what it can.
    let _ = crate::forces::spawn_groups(groups, "attack.waves", g.content, g.map, rng, forces);
}

#[cfg(test)]
mod tests;
