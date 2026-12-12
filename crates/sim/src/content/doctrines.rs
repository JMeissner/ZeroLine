//! The validated doctrines (`doctrines.json`), with times in ticks.

use crate::content::Content;
use crate::content::defs::{
    BombardDef, CallInsDef, DoctrineDef, EscortDef, FireSupportDef, FitDef, MethodDef,
    ResistanceDef, StrikeAtDef, WeightsDef,
};
use crate::core::clock::Duration;
use crate::core::ids::{AbilityDefId, DoctrineId};
use crate::core::math::Scalar;

/// One doctrine, validated (plan M8, Decision 13; plan M17): its slots.
#[derive(Clone, Debug, PartialEq)]
pub struct DoctrineTuning {
    pub id: String,
    pub name: String,
    /// How often the commander decides (at least every tick).
    pub period: Duration,
    pub method: Method,
    pub target: Targeting,
    pub timing: Timing,
    pub push: PushTuning,
    pub support: CallIns,
    pub fit: FitDef,
    pub traits: Traits,
}

/// A doctrine's traits, validated.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Traits {
    /// After being shelled, its staging zones are this many times as wide (its `fresh`
    /// weight already has what it learns).
    pub learns: Option<Learns>,
    pub adapts: Option<Adapts>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Learns {
    pub spread: Scalar,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Adapts {
    pub shift: Scalar,
    pub exploit: Duration,
}

/// How the doctrine attacks, validated.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Method {
    /// Massed pushes on `axes` axes at once, at least 1.
    Mass {
        axes: usize,
    },
    Probe(Probing),
    /// Pushes on every candidate, at most `most` at once.
    Broad {
        most: usize,
    },
    /// `anvil`: the share of its squads that fix the neighbour, 0–1.
    PinAndFlank {
        anvil: Scalar,
    },
    Bypass,
    /// `decoy`: its share, 0–1; `warning`: how long before the real push goes in its massing
    /// is reported.
    Feint {
        decoy: Scalar,
        warning: Duration,
    },
    Siege {
        cracked: Scalar,
        max: Duration,
    },
    Infiltrate {
        squads: usize,
        groups: usize,
    },
}

/// *Recon in force*'s probing, validated.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Probing {
    /// Candidates probed at once, at least 1.
    pub width: usize,
    /// Squads per probe, at least 1.
    pub squads: usize,
    pub time: Duration,
    pub resistance: ResistanceDef,
}

/// How the doctrine scores where to attack.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Targeting {
    pub weights: WeightsDef,
    pub memory: Duration,
    pub tie: Scalar,
}

/// When a gathering launches.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Timing {
    pub staging_min: Duration,
    pub staging_max: Duration,
    /// The staging zone's side, m.
    pub staging_size: Scalar,
    pub launch: Scalar,
    pub bait: Option<Bait>,
}

/// The bait a push sends ahead, validated.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Bait {
    pub share: Scalar,
    pub wait: Duration,
}

/// How every push goes in.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PushTuning {
    pub reserve: Scalar,
    pub commit_capture: Scalar,
    pub spent: Scalar,
    pub attack_max: Duration,
    /// Where squads that lob their rounds fire from, and how far they scoot.
    pub fire_support: FireSupportDef,
    /// How its anti-air units follow it; none: they go in with the rest.
    pub escort: Option<EscortDef>,
}

/// The abilities the commander calls in, validated.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct CallIns {
    pub bombard: Option<Bombard>,
    /// A line ability: the same rule, along a corridor.
    pub air_strike: Option<Bombard>,
    pub drone: Option<Drone>,
    /// Area abilities flown at groups of soldiers, in order of preference (plan M23).
    pub strafe: Vec<Bombard>,
    /// Area abilities flown at vehicles and guns (`min` counts those).
    pub precision: Vec<Bombard>,
    /// What it silences known anti-air with.
    pub suppress: Vec<StrikeAt>,
    /// What it strikes known buildings with.
    pub hunt: Vec<StrikeAt>,
    pub drop: Option<Drop>,
    /// How careful it is with its aircraft; none: not at all.
    pub air: Option<AirCare>,
}

/// How careful the commander is with its aircraft, validated.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct AirCare {
    /// The share of an aircraft's health it risks at most.
    pub risk: Scalar,
    pub memory: Duration,
}

/// An ability cast at something known, validated.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct StrikeAt {
    pub ability: AbilityDefId,
    pub clear: Scalar,
}

/// When to drop paratroopers, validated.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Drop {
    pub ability: AbilityDefId,
    pub most: u32,
}

/// When to send the drone, validated.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Drone {
    pub ability: AbilityDefId,
    pub stale: Duration,
}

/// When to call in an area ability, validated.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Bombard {
    pub ability: AbilityDefId,
    /// The fewest seen enemy soldiers within its radius worth a cast.
    pub min: u32,
    /// No cast with an own soldier within `clear` × the radius of the aim point.
    pub clear: Scalar,
}

impl CallIns {
    fn new(s: &CallInsDef, ability: &impl Fn(&str) -> Option<AbilityDefId>) -> CallIns {
        let bombard = |b: &BombardDef| {
            Some(Bombard {
                ability: ability(&b.ability)?,
                min: b.min,
                clear: b.clear,
            })
        };
        let strike_at = |s: &StrikeAtDef| {
            Some(StrikeAt {
                ability: ability(&s.ability)?,
                clear: s.clear,
            })
        };
        CallIns {
            bombard: s.bombard.as_ref().and_then(bombard),
            air_strike: s.air_strike.as_ref().and_then(bombard),
            strafe: s.strafe.iter().filter_map(bombard).collect(),
            precision: s.precision.iter().filter_map(bombard).collect(),
            suppress: s.suppress.iter().filter_map(strike_at).collect(),
            hunt: s.hunt.iter().filter_map(strike_at).collect(),
            drop: s.drop.as_ref().and_then(|d| {
                Some(Drop {
                    ability: ability(&d.ability)?,
                    most: d.most,
                })
            }),
            air: s.air.map(|a| AirCare {
                risk: a.risk,
                memory: Duration::from_seconds(a.memory),
            }),
            drone: s.drone.as_ref().and_then(|d| {
                Some(Drone {
                    ability: ability(&d.ability)?,
                    stale: Duration::from_seconds(d.stale),
                })
            }),
        }
    }
}

impl DoctrineTuning {
    /// `ability` resolves an ability id (a missing one was reported by the checks).
    pub fn new(
        def: &DoctrineDef,
        ability: impl Fn(&str) -> Option<AbilityDefId>,
    ) -> DoctrineTuning {
        let count = |n: u32| usize::try_from(n).unwrap_or(1).max(1);
        let t = &def.timing;
        let p = &def.push;
        DoctrineTuning {
            id: def.id.clone(),
            name: def.name.clone(),
            period: Duration(Duration::from_seconds(def.period).0.max(1)),
            method: match def.method {
                MethodDef::Mass { axes } => Method::Mass { axes: count(axes) },
                MethodDef::Probe {
                    width,
                    squads,
                    time,
                    resistance,
                } => Method::Probe(Probing {
                    width: count(width),
                    squads: count(squads),
                    time: Duration::from_seconds(time),
                    resistance,
                }),
                MethodDef::Broad { most } => Method::Broad { most: count(most) },
                MethodDef::PinAndFlank { anvil } => Method::PinAndFlank { anvil },
                MethodDef::Bypass => Method::Bypass,
                MethodDef::Feint { decoy, warning } => Method::Feint {
                    decoy,
                    warning: Duration::from_seconds(warning),
                },
                MethodDef::Siege { cracked, max } => Method::Siege {
                    cracked,
                    max: Duration::from_seconds(max),
                },
                MethodDef::Infiltrate { squads, groups } => Method::Infiltrate {
                    squads: count(squads),
                    groups: count(groups),
                },
            },
            target: Targeting {
                weights: WeightsDef {
                    fresh: def.target.weights.fresh + def.traits.learns.map_or(0.0, |l| l.fresh),
                    ..def.target.weights
                },
                memory: Duration::from_seconds(def.target.memory),
                tie: def.target.tie,
            },
            timing: Timing {
                staging_min: Duration::from_seconds(t.staging.min),
                staging_max: Duration::from_seconds(t.staging.max),
                staging_size: t.staging.size,
                launch: t.launch,
                bait: t.bait.map(|b| Bait {
                    share: b.share,
                    wait: Duration::from_seconds(b.wait),
                }),
            },
            push: PushTuning {
                reserve: p.reserve,
                commit_capture: p.commit.capture,
                spent: p.spent,
                attack_max: Duration::from_seconds(p.attack.max),
                fire_support: p.fire_support,
                escort: p.escort,
            },
            support: CallIns::new(&def.support, &ability),
            fit: def.fit,
            traits: Traits {
                learns: def.traits.learns.map(|l| Learns { spread: l.spread }),
                adapts: def.traits.adapts.map(|a| Adapts {
                    shift: a.shift,
                    exploit: Duration::from_seconds(a.exploit),
                }),
            },
        }
    }
}

impl Content {
    /// A doctrine's tuning.
    pub fn doctrine(&self, id: DoctrineId) -> &DoctrineTuning {
        &self.doctrines[id.index()]
    }

    /// All doctrines, in file order.
    pub fn doctrines(&self) -> impl Iterator<Item = (DoctrineId, &DoctrineTuning)> {
        (0u8..).map(DoctrineId).zip(&self.doctrines)
    }

    pub fn doctrine_id(&self, id: &str) -> Option<DoctrineId> {
        self.doctrines().find(|(_, d)| d.id == id).map(|(i, _)| i)
    }
}
