//! The validated doctrines (`doctrines.json`), with times in ticks.

use crate::content::Content;
use crate::content::defs::{DoctrineDef, FireSupportDef, PlanDef, ResistanceDef, WeightsDef};
use crate::core::clock::Duration;
use crate::core::ids::{AbilityDefId, DoctrineId};
use crate::core::math::Scalar;

/// One doctrine's tuning, validated (plan M8, Decision 13).
#[derive(Clone, Debug, PartialEq)]
pub struct DoctrineTuning {
    pub id: String,
    pub name: String,
    pub plan: Plan,
    /// How often the commander decides (at least every tick).
    pub period: Duration,
    pub staging_min: Duration,
    pub staging_max: Duration,
    /// The staging zone's side, m.
    pub staging_size: Scalar,
    pub launch: Scalar,
    pub reserve: Scalar,
    pub commit_capture: Scalar,
    pub spent: Scalar,
    pub attack_max: Duration,
    pub memory: Duration,
    pub tie: Scalar,
    pub weights: WeightsDef,
    /// Where squads that lob their rounds fire from, and how far they scoot.
    pub fire_support: FireSupportDef,
    pub bombard: Option<Bombard>,
}

/// How the doctrine picks where to push, validated.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Plan {
    /// Pushes at once, at least 1.
    Steamroller {
        axes: usize,
    },
    Probe(Probing),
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

/// When to call in an area ability, validated.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Bombard {
    pub ability: AbilityDefId,
    /// The fewest seen enemy soldiers within its radius worth a cast.
    pub min: u32,
    /// No cast with an own soldier within `clear` × the radius of the aim point.
    pub clear: Scalar,
}

impl DoctrineTuning {
    /// `ability` resolves an ability id (a missing one was reported by the checks).
    pub fn new(
        def: &DoctrineDef,
        ability: impl Fn(&str) -> Option<AbilityDefId>,
    ) -> DoctrineTuning {
        DoctrineTuning {
            id: def.id.clone(),
            name: def.name.clone(),
            plan: match def.plan {
                PlanDef::Steamroller { axes } => Plan::Steamroller {
                    axes: usize::try_from(axes).unwrap_or(1).max(1),
                },
                PlanDef::Probe {
                    width,
                    squads,
                    time,
                    resistance,
                } => Plan::Probe(Probing {
                    width: usize::try_from(width).unwrap_or(1).max(1),
                    squads: usize::try_from(squads).unwrap_or(1).max(1),
                    time: Duration::from_seconds(time),
                    resistance,
                }),
            },
            period: Duration(Duration::from_seconds(def.period).0.max(1)),
            staging_min: Duration::from_seconds(def.staging.min),
            staging_max: Duration::from_seconds(def.staging.max),
            staging_size: def.staging.size,
            launch: def.launch,
            reserve: def.reserve,
            commit_capture: def.commit.capture,
            spent: def.spent,
            attack_max: Duration::from_seconds(def.attack.max),
            memory: Duration::from_seconds(def.memory),
            tie: def.tie,
            weights: def.weights,
            fire_support: def.fire_support,
            bombard: def.bombard.as_ref().and_then(|b| {
                Some(Bombard {
                    ability: ability(&b.ability)?,
                    min: b.min,
                    clear: b.clear,
                })
            }),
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
