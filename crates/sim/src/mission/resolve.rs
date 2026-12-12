//! Ending the battle (plan M10, Decisions 3 and 9): a verdict of `objectives::judge` turns
//! the phase into `Resolved`, and `MissionResolved` tells everyone the result. The result
//! is derived from the frozen world (`result`), so the score and the debrief never drift
//! from the field behind them.

use serde::Serialize;

use crate::core::clock::Tick;
use crate::core::events::EventQueue;
use crate::forces::Forces;
use crate::map::Map;
use crate::mission::{Mission, Phase};
use crate::objectives::{Outcome, Verdict};
use crate::output::PresentationEvent;
use crate::record::{Breach, Counts, Record, Timed, breach};
use crate::score::{self, ScoreCard};
use crate::supplies::Supplies;
use crate::territory::Territory;

/// How the battle ended and how it went.
#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "ts", derive(tsify::Tsify))]
pub struct MissionResult {
    pub outcome: Outcome,
    /// The tick the assault started.
    pub since: u32,
    /// The tick it was decided (the end of the deciding tick).
    pub at: u32,
    /// How long the assault lasted, s.
    pub held: f32,
    /// A win's score; none for a loss.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub card: Option<ScoreCard>,
    /// The first sector the player lost, and what led there; none if none fell.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub breach: Option<Breach>,
    pub counts: Counts,
    pub moments: Vec<Timed>,
}

/// What the result is derived from.
pub struct Reads<'a> {
    pub mission: &'a Mission,
    pub record: &'a Record,
    pub territory: &'a Territory,
    pub forces: &'a Forces,
    pub map: &'a Map,
    pub supplies: &'a Supplies,
    pub clock: Tick,
}

/// Ends the battle on the first verdict, if there is one: the phase becomes `Resolved` at
/// the end of this tick, and `MissionResolved` goes to everyone.
pub fn resolve(
    phase: &mut Phase,
    verdicts: &EventQueue<Verdict>,
    r: &Reads<'_>,
    out: &mut EventQueue<PresentationEvent>,
) {
    let (Some(v), Phase::Assault { since }) = (verdicts.iter().next(), *phase) else {
        return;
    };
    *phase = Phase::Resolved {
        since,
        at: r.clock.next(),
        outcome: v.outcome,
    };
    if let Some(result) = result(*phase, r) {
        out.push(PresentationEvent::MissionResolved {
            result: Box::new(result),
        });
    }
}

/// The result of a resolved battle; `None` before it's over.
pub fn result(phase: Phase, r: &Reads<'_>) -> Option<MissionResult> {
    let Phase::Resolved { since, at, outcome } = phase else {
        return None;
    };
    let held = at.since(since);
    let card = match (outcome, &r.mission.objective) {
        (Outcome::Won { reason }, Some(objective)) => Some(score::card(&score::Reads {
            mission: r.mission,
            objective,
            record: r.record,
            territory: r.territory,
            forces: r.forces,
            map: r.map,
            supplies: r.supplies.stock(r.mission.player),
            held,
            reason,
        })),
        _ => None,
    };
    Some(MissionResult {
        outcome,
        since: since.0,
        at: at.0,
        held: held.seconds(),
        card,
        breach: breach(r.record, r.map, r.mission.player),
        counts: *r.record.counts(),
        moments: r.record.moments().to_vec(),
    })
}
