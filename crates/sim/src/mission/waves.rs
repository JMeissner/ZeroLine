//! The wave clock (plan M7, Decision 7). `reinforce` is its only writer.
//!
//! In the assault, wave 0 arrives at once (with the first tick of the assault). After that
//! the clock's progress grows by `1 / interval × (1 + momentum × waveSpeedup)` per tick,
//! and the next wave arrives when it reaches 1. Each group arrives at its entry, or at a
//! forward sector nearer its target (`territory::arrival`): its order's target, or for a
//! group without one (a doctrine commands it) the defender's home. The momentum is last
//! tick's.

use crate::content::Content;
use crate::core::clock::Tick;
use crate::core::events::EventQueue;
use crate::core::math::Scalar;
use crate::core::rng::Rng;
use crate::forces::Forces;
use crate::map::Map;
use crate::mission::{Group, Mission, Phase};
use crate::output::PresentationEvent;
use crate::territory::{self, Territory};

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

/// The clock's progress per tick.
#[allow(clippy::cast_precision_loss)] // intervals are at most 24,000 ticks
fn rate(mission: &Mission, momentum: Scalar, content: &Content) -> Scalar {
    let speedup = 1.0 + momentum * content.territory().wave_speedup;
    speedup / mission.interval.0.max(1) as Scalar
}

/// Runs the wave clock in the assault and spawns a wave that's due, pushing `WaveArrived`.
#[allow(clippy::too_many_arguments)] // the stores a wave touches, spelled out
pub fn reinforce(
    waves: &mut Waves,
    phase: Phase,
    mission: &Mission,
    territory: &Territory,
    content: &Content,
    map: &Map,
    clock: Tick,
    rng: &mut Rng,
    forces: &mut Forces,
    out: &mut EventQueue<PresentationEvent>,
) {
    let Phase::Assault { .. } = phase else {
        return;
    };
    let Waves::Coming { next, progress } = *waves else {
        return;
    };
    let progress = if next == 0 {
        1.0
    } else {
        progress + rate(mission, territory.momentum(), content)
    };
    if progress < 1.0 {
        *waves = Waves::Coming { next, progress };
        return;
    }
    let wave = &mission.waves[usize::from(next)];
    let supplied = territory.supplied(map);
    let forward = territory::forward(territory, &supplied, content, clock);
    let groups: Vec<Group> = wave
        .groups
        .iter()
        .map(|g| {
            let entry = map.entries[g.entry].at;
            let toward = mission.home.get(crate::setup::WAVE_SIDE.other());
            let to = g.order.to().unwrap_or(toward);
            g.at(territory::arrival(map, &forward, entry, to), to)
        })
        .collect();
    // The room at the entries was checked at load, on a map without structures; a group
    // that no longer fits spawns what it can.
    let _ = crate::forces::spawn_groups(&groups, "attack.waves", content, map, rng, forces);
    out.push(PresentationEvent::WaveArrived { wave: next });
    let after = usize::from(next) + 1;
    *waves = if after < mission.waves.len() {
        Waves::Coming {
            next: u16::try_from(after).expect("at most 1,000 waves"),
            progress: 0.0,
        }
    } else {
        Waves::Done
    };
}

#[cfg(test)]
mod tests;
