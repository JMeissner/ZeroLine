//! The validated doctrines (`doctrines.json`), with times in ticks.

use crate::content::Content;
use crate::content::defs::{DoctrineDef, WeightsDef};
use crate::core::clock::Duration;
use crate::core::ids::DoctrineId;
use crate::core::math::Scalar;

/// One doctrine's tuning, validated (*Steamroller*'s, plan M8, Decision 13).
#[derive(Clone, Debug, PartialEq)]
pub struct DoctrineTuning {
    pub id: String,
    pub name: String,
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
}

impl DoctrineTuning {
    pub fn new(def: &DoctrineDef) -> DoctrineTuning {
        DoctrineTuning {
            id: def.id.clone(),
            name: def.name.clone(),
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
