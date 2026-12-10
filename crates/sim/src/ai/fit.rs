//! Which doctrine of a pool suits the situation (plan M17): the commander reads a few
//! features off what it has seen and suffered (fog-fair), and each doctrine's `fit` weighs
//! them. The best fit is played; its biggest term is why, for the radio and the debrief.

use serde::Serialize;

use crate::ai::ledger::Ledger;
use crate::ai::picture::{Picture, Role};
use crate::ai::scoring;
use crate::ai::view::CommanderView;
use crate::content::FitDef;
use crate::core::clock::Duration;
use crate::core::math::Scalar;

/// How long after a strike landed on its soldiers it counts as shelled.
pub const SHELLED_FOR: Duration = Duration(60 * crate::core::clock::TICKS_PER_SECOND);
/// Setbacks count up to this many.
const SETBACKS: u32 = 3;
/// The front counts as wide from this many candidates.
const WIDE: usize = 4;

/// What the commander reads off the situation, each 0–1.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Situation {
    pub armor: Scalar,
    pub anti_tank: Scalar,
    pub mg: Scalar,
    pub shelled: Scalar,
    pub setbacks: Scalar,
    pub artillery: Scalar,
    pub wide: Scalar,
}

/// Why the commander plays the doctrine it plays.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "ts", derive(tsify::Tsify))]
pub enum Why {
    /// The mission's plan names it.
    Plan,
    /// It suits the doctrine whatever the situation (`base`).
    Habit,
    Armor,
    AntiTank,
    Mg,
    Shelled,
    Setbacks,
    Artillery,
    Wide,
    /// It wants a change.
    Change,
}

impl Situation {
    /// The situation now: its free squads' armor, the enemy it remembers within `memory`,
    /// what it suffered, its `setbacks`, its abilities, and the candidates.
    #[allow(clippy::cast_precision_loss)] // counts are small
    pub fn read(
        view: &CommanderView<'_>,
        picture: &Picture,
        ledger: &Ledger,
        memory: Duration,
        setbacks: u32,
    ) -> Situation {
        let now = view.clock();
        let free: Vec<_> = view.own_squads().filter(|s| !s.shaken()).collect();
        let armor = if free.is_empty() {
            0.0
        } else {
            free.iter().filter(|s| view.unit(s.unit).armored()).count() as Scalar
                / free.len() as Scalar
        };
        let (mut all, mut at, mut mg) = (0u32, 0u32, 0u32);
        for s in view.sectors() {
            all += u32::from(picture.remembered(s, now, memory));
            at += u32::from(picture.remembered_role(s, Role::AntiTank, now, memory));
            mg += u32::from(picture.remembered_role(s, Role::Mg, now, memory));
        }
        let share = |n: u32| {
            if all == 0 {
                0.0
            } else {
                n as Scalar / all as Scalar
            }
        };
        let shelled = ledger.shelled(now, SHELLED_FOR);
        let candidates = scoring::candidates(view).len().min(WIDE);
        Situation {
            armor,
            anti_tank: share(at),
            mg: share(mg),
            shelled: if shelled { 1.0 } else { 0.0 },
            setbacks: setbacks.min(SETBACKS) as Scalar / SETBACKS as Scalar,
            artillery: if view.abilities().any(|a| a.ready) {
                1.0
            } else {
                0.0
            },
            wide: candidates as Scalar / WIDE as Scalar,
        }
    }

    /// How well a doctrine of `fit` suits it (`worn`: 1 for the one it plays now, less for
    /// those it played before, 0 for the rest), and why: its biggest term, if any is above 0.
    pub fn fit(&self, fit: &FitDef, worn: Scalar) -> (Scalar, Why) {
        let terms = [
            (fit.armor * self.armor, Why::Armor),
            (fit.anti_tank * self.anti_tank, Why::AntiTank),
            (fit.mg * self.mg, Why::Mg),
            (fit.shelled * self.shelled, Why::Shelled),
            (fit.setbacks * self.setbacks, Why::Setbacks),
            (fit.artillery * self.artillery, Why::Artillery),
            (fit.wide * self.wide, Why::Wide),
        ];
        let repeat = fit.repeat * worn;
        let total = fit.base + repeat + terms.iter().map(|(v, _)| v).sum::<Scalar>();
        // The biggest term first; ties: the first listed.
        let why = terms
            .iter()
            .fold(
                (0.0, Why::Habit),
                |best, &(v, w)| {
                    if v > best.0 { (v, w) } else { best }
                },
            )
            .1;
        let why = if why == Why::Habit && worn == 0.0 && fit.repeat < 0.0 {
            Why::Change
        } else {
            why
        };
        (total, why)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_fit_is_base_plus_each_weighed_feature_and_why_is_the_biggest() {
        let s = Situation {
            armor: 0.5,
            anti_tank: 0.1,
            mg: 0.0,
            shelled: 1.0,
            setbacks: 2.0 / 3.0,
            artillery: 1.0,
            wide: 0.5,
        };
        let fit = FitDef {
            base: 0.2,
            armor: 1.0,
            anti_tank: -2.0,
            shelled: 0.3,
            ..FitDef::default()
        };
        let (total, why) = s.fit(&fit, 0.0);
        assert!((total - (0.2 + 0.5 - 0.2 + 0.3)).abs() < 1e-6, "{total}");
        assert_eq!(why, Why::Armor);
        // Playing it: `repeat` counts.
        let tired = FitDef {
            repeat: -0.5,
            ..fit
        };
        assert!((s.fit(&tired, 1.0).0 - (total - 0.5)).abs() < 1e-6);
        // One it played before: worn by half, half the penalty.
        assert!((s.fit(&tired, 0.5).0 - (total - 0.25)).abs() < 1e-6);
        // Nothing above 0: habit, or a change for one that doesn't like to repeat itself.
        assert_eq!(
            Situation::default().fit(&FitDef::default(), 0.0).1,
            Why::Habit
        );
        let changing = FitDef {
            repeat: -1.0,
            ..FitDef::default()
        };
        assert_eq!(Situation::default().fit(&changing, 0.0).1, Why::Change);
    }
}
