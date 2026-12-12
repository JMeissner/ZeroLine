//! The risk of a flight (plan M23): how much of an aircraft's health the anti-air the
//! commander knows of would take along its way. It's an estimate from public facts: each
//! known anti-air fires all the while the aircraft is within its reach, with its weapon's
//! chance to hit. Derived at every decision, never stored.
//!
//! A weapon with a longer range under a radar (the SAM battery) is taken to have one, until
//! the commander has seen a radar: then it counts as covered only by those it takes to be
//! standing. So knocking out the radar opens the sky again.

use crate::ai::picture::{Known, KnownAa, KnownBuilding};
use crate::ai::view::{AaKind, CommanderView, Flight};
use crate::content::{AirCare, Cue};
use crate::core::ids::StructureDefId;
use crate::core::math::{Scalar, Vec2};

/// A flight is sampled every this many m.
const STEP: Scalar = 40.0;

/// One known anti-air, as it threatens a flight.
#[derive(Clone, Copy, Debug)]
struct Site {
    at: Vec2,
    shooters: Scalar,
    kind: AaKind,
}

/// What the commander would silence to make a flight safer: where, and by how much its risk
/// would drop.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Danger {
    pub at: Vec2,
    pub risk: Scalar,
}

/// The anti-air and the radars a doctrine reckons with.
pub struct Threats {
    sites: Vec<Site>,
    /// Where each radar it takes to be standing is, and how far it reaches.
    radars: Vec<(Vec2, Scalar)>,
    radar_intel: RadarIntel,
    /// The most it risks.
    most: Scalar,
}

/// What it knows of the enemy's radars.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum RadarIntel {
    /// Never saw one: it reckons with one everywhere.
    Unknown,
    Seen,
}

impl Threats {
    /// What `known` holds that a doctrine as careful as `care` reckons with: nothing for one
    /// that isn't.
    pub fn new(view: &CommanderView<'_>, known: &Known, care: Option<AirCare>) -> Threats {
        let Some(care) = care else {
            return Threats {
                sites: Vec::new(),
                radars: Vec::new(),
                radar_intel: RadarIntel::Unknown,
                most: Scalar::MAX,
            };
        };
        let site = |k: &KnownAa| {
            Some(Site {
                at: k.at,
                shooters: Scalar::from(k.shooters),
                kind: view.aa_kind(k.unit)?,
            })
        };
        let radar = |b: &KnownBuilding| Some((b.at, view.radar(b.def)?));
        let is_radar = |def: StructureDefId| view.radar(def).is_some();
        Threats {
            sites: known
                .fresh_aa(view.clock(), care.memory)
                .filter_map(site)
                .collect(),
            radars: known.standing(view).filter_map(radar).collect(),
            radar_intel: if known.buildings().iter().any(|b| is_radar(b.def)) {
                RadarIntel::Seen
            } else {
                RadarIntel::Unknown
            },
            most: care.risk,
        }
    }

    /// Whether it knows of any anti-air.
    pub fn none(&self) -> bool {
        self.sites.is_empty()
    }

    /// Whether `flight` is worth its risk.
    pub fn allows(&self, view: &CommanderView<'_>, flight: &Flight) -> bool {
        self.risk(view, flight) <= self.most
    }

    /// The share of its health each aircraft of `flight` would lose on the way (over 1: more
    /// than it has).
    pub fn risk(&self, view: &CommanderView<'_>, flight: &Flight) -> Scalar {
        self.risks(view, flight, &self.radars).iter().sum()
    }

    /// What makes `flight` dangerous, the worst first: each anti-air in reach, and each radar
    /// whose loss would shorten theirs.
    pub fn dangers(&self, view: &CommanderView<'_>, flight: &Flight) -> Vec<Danger> {
        let each = self.risks(view, flight, &self.radars);
        let all: Scalar = each.iter().sum();
        let mut out: Vec<Danger> = self
            .sites
            .iter()
            .zip(&each)
            .map(|(s, &risk)| Danger { at: s.at, risk })
            .collect();
        for (i, &(at, _)) in self.radars.iter().enumerate() {
            let mut others = self.radars.clone();
            others.remove(i);
            let without: Scalar = self.risks(view, flight, &others).iter().sum();
            out.push(Danger {
                at,
                risk: all - without,
            });
        }
        out.retain(|d| d.risk > 0.0);
        out.sort_by(|a, b| b.risk.total_cmp(&a.risk));
        out
    }

    fn cue(&self, at: Vec2, radars: &[(Vec2, Scalar)]) -> Cue {
        let covered = radars.iter().any(|&(r, range)| (r - at).length() <= range);
        if covered || self.radar_intel == RadarIntel::Unknown {
            Cue::Radar
        } else {
            Cue::Alone
        }
    }

    /// The share of its health each site would take from an aircraft of `flight`, with those
    /// `radars` standing.
    fn risks(
        &self,
        view: &CommanderView<'_>,
        flight: &Flight,
        radars: &[(Vec2, Scalar)],
    ) -> Vec<Scalar> {
        let aircraft = view.aircraft(flight.aircraft);
        let speed = aircraft.speed.max(1.0);
        let bounds = view.bounds();
        // Where it is for how long, s.
        let mut spots: Vec<(Vec2, Scalar)> = flight.stay.into_iter().collect();
        for leg in flight.path.windows(2) {
            let length = (leg[1] - leg[0]).length();
            #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
            let steps = ((length / STEP).ceil() as u16).max(1); // a map's width of steps
            for i in 0..steps {
                let t = (Scalar::from(i) + 0.5) / Scalar::from(steps);
                let at = leg[0].lerp(leg[1], t);
                if bounds.contains(at) {
                    spots.push((at, length / Scalar::from(steps) / speed));
                }
            }
        }
        let health = aircraft.health.max(1.0);
        self.sites
            .iter()
            .map(|s| {
                let cue = self.cue(s.at, radars);
                // A hit takes no more than it has; those that fly together share the fire.
                let hit = s.kind.fire.damage.min(health) / health / Scalar::from(flight.count);
                let per_second = s.shooters * hit / s.kind.interval;
                let hits: Scalar = spots
                    .iter()
                    .filter_map(|&(at, seconds)| {
                        let slant = s.kind.fire.reach((at - s.at).length(), aircraft, cue)?;
                        Some(seconds * s.kind.fire.chance(slant, aircraft, cue))
                    })
                    .sum();
                hits * per_second
            })
            .collect()
    }
}

#[cfg(test)]
mod tests;
