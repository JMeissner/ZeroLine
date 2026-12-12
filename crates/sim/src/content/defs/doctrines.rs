//! `content/doctrines.json`: how the enemy commander plays (plan M8, Decision 13; plan M17).
//!
//! A doctrine is built from slots: its `method` (how it attacks: where its efforts go and
//! how they move), its `target` (how it scores where to attack), its `timing` (when a
//! gathering launches), its `push` (how every push goes in), and its `support` (the
//! abilities it calls in).

use serde::{Deserialize, Serialize};

use crate::core::math::Scalar;

/// One doctrine.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[cfg_attr(feature = "ts", derive(tsify::Tsify))]
pub struct DoctrineDef {
    pub id: String,
    pub name: String,
    /// How often the commander decides, s.
    pub period: Scalar,
    pub method: MethodDef,
    pub target: TargetingDef,
    pub timing: TimingDef,
    pub push: PushDef,
    #[serde(default, skip_serializing_if = "CallInsDef::is_empty")]
    pub support: CallInsDef,
    /// How much it suits each situation, when a mission's phase gives the commander a pool
    /// to pick from (all 0 by default).
    #[serde(default, skip_serializing_if = "FitDef::is_neutral")]
    pub fit: FitDef,
    /// How it learns and adapts as the battle goes (none by default).
    #[serde(default, skip_serializing_if = "TraitsDef::is_empty")]
    pub traits: TraitsDef,
}

/// A doctrine's traits (plan M17): each is optional.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[cfg_attr(feature = "ts", derive(tsify::Tsify))]
pub struct TraitsDef {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub learns: Option<LearnsDef>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub adapts: Option<AdaptsDef>,
}

impl TraitsDef {
    fn is_empty(&self) -> bool {
        self.learns.is_none() && self.adapts.is_none()
    }
}

/// It learns from what it suffered: `fresh` is added to its `fresh` weight (it avoids the
/// sectors that cost it most, and says so), and after being shelled its staging zones are
/// `spread` times as wide.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[cfg_attr(feature = "ts", derive(tsify::Tsify))]
pub struct LearnsDef {
    pub fresh: Scalar,
    pub spread: Scalar,
}

/// It adapts mid-push: a gathering shifts once to another target that scores `shift` more
/// than its own (its own reinforced in sight); a target taken within `exploit` s of the
/// launch, it pushes straight on through.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[cfg_attr(feature = "ts", derive(tsify::Tsify))]
pub struct AdaptsDef {
    pub shift: Scalar,
    pub exploit: Scalar,
}

/// How much a doctrine suits each situation the commander can read (`ai::fit`): its fit is
/// `base` plus each weight × its feature (each 0–1). The pool's best fit is played.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields, default)]
#[cfg_attr(feature = "ts", derive(tsify::Tsify))]
pub struct FitDef {
    pub base: Scalar,
    /// The share of its squads that are armor.
    pub armor: Scalar,
    /// The share of the enemy it remembers that's anti-tank.
    pub anti_tank: Scalar,
    /// The share of the enemy it remembers that's MGs.
    pub mg: Scalar,
    /// 1 if its soldiers were shelled in the last minute.
    pub shelled: Scalar,
    /// Its spent pushes, up to 3, over 3.
    pub setbacks: Scalar,
    /// 1 if one of its abilities is ready.
    pub artillery: Scalar,
    /// How wide the front is: the sectors it could attack, up to 4, over 4.
    pub wide: Scalar,
    /// 1 for the doctrine it's playing (below 0: it likes to change).
    pub repeat: Scalar,
}

impl FitDef {
    fn is_neutral(&self) -> bool {
        *self == FitDef::default()
    }
}

/// How a doctrine attacks.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "camelCase", deny_unknown_fields)]
#[cfg_attr(feature = "ts", derive(tsify::Tsify))]
pub enum MethodDef {
    /// Massed pushes (*Steamroller*): scores the candidates and masses on the best, on `axes`
    /// axes at once, each on its own target (1: one axis at a time).
    Mass {
        #[serde(default = "one_axis")]
        axes: u32,
    },
    /// Probes, then strikes (*Recon in force*): sends `squads` squads at each of up to
    /// `width` candidates for `time` s while the rest assemble, then pushes with everything
    /// on the one that resisted least.
    Probe {
        width: u32,
        squads: u32,
        /// How long the probes go in before the commander weighs what they found, s.
        time: Scalar,
        resistance: ResistanceDef,
    },
    /// *Broad front*: a push on every sector it can attack (at most `most`) at once, no
    /// reserve; new squads go to the attack that got furthest.
    Broad { most: u32 },
    /// *Hammer and anvil*: `anvil` of its squads fix the sector next to the target from a
    /// firing line at its edge, never going in, while the rest push on the target.
    PinAndFlank { anvil: Scalar },
    /// *Armored thrust*: a push on the target, whose vehicles race past it at the launch to
    /// the sector behind it; the infantry clears the target.
    Bypass,
    /// *Feint*: `decoy` of its squads mass openly on one sector and fix it, while the rest
    /// assemble opposite the real target, reported only `warning` s before they go in.
    Feint { decoy: Scalar, warning: Scalar },
    /// *Siege*: after the gathering its squads move up to a firing line and shell the target;
    /// they go in when the enemy seen there is down to `cracked` of what they saw when the
    /// siege began, or after `max` s.
    Siege { cracked: Scalar, max: Scalar },
    /// *Infiltrator*: groups of `squads` squads slip through cover toward sectors behind the
    /// line, up to `groups` at once; never a massed push.
    Infiltrate { squads: u32, groups: u32 },
}

fn one_axis() -> u32 {
    1
}

/// How much each finding of a probe counts toward its target's resistance (*Recon in force*):
/// the lowest resistance is where the push goes.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[cfg_attr(feature = "ts", derive(tsify::Tsify))]
pub struct ResistanceDef {
    /// The share of the probe's soldiers lost, 0–1.
    pub losses: Scalar,
    /// The enemy soldiers remembered in the target and half those next to it, against the
    /// most of any probed target, 0–1.
    pub seen: Scalar,
    /// The target's capture the probe reached, 0–1 (it counts against resistance).
    pub progress: Scalar,
}

/// How the doctrine scores where to attack (`ai::scoring`).
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[cfg_attr(feature = "ts", derive(tsify::Tsify))]
pub struct TargetingDef {
    pub weights: WeightsDef,
    /// How long a sighting of the enemy is remembered, s.
    pub memory: Scalar,
    /// Scores closer than this are a tie, which the rng breaks.
    pub tie: Scalar,
}

/// The weight of each term of a sector's score (`ai::scoring`).
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[cfg_attr(feature = "ts", derive(tsify::Tsify))]
pub struct WeightsDef {
    pub weakness: Scalar,
    pub depth: Scalar,
    pub reach: Scalar,
    pub persistence: Scalar,
    /// Armor keeps out of the way of the anti-tank weapons it has seen (0 by default).
    #[serde(default, skip_serializing_if = "is_zero")]
    pub armor_safety: Scalar,
    /// It avoids the sectors that cost it most (0 by default).
    #[serde(default, skip_serializing_if = "is_zero")]
    pub fresh: Scalar,
}

#[allow(clippy::trivially_copy_pass_by_ref)] // serde's skip_serializing_if signature
fn is_zero(v: &Scalar) -> bool {
    *v == 0.0
}

/// When a gathering launches.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[cfg_attr(feature = "ts", derive(tsify::Tsify))]
pub struct TimingDef {
    pub staging: StagingDef,
    /// The share of a push's squads that must stand in the staging zone before it launches.
    pub launch: Scalar,
    /// *Cooldown hunter*: when the push is due, a showy share goes first; the rest launch
    /// once a strike of the enemy's lands on it (its guns are reloading), or after `wait`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub bait: Option<BaitDef>,
}

/// The bait a push sends ahead before it launches.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[cfg_attr(feature = "ts", derive(tsify::Tsify))]
pub struct BaitDef {
    /// Its share of the squads in the zone.
    pub share: Scalar,
    /// The longest the rest wait for a strike, s.
    pub wait: Scalar,
}

/// The gathering before a push.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[cfg_attr(feature = "ts", derive(tsify::Tsify))]
pub struct StagingDef {
    /// The push launches no sooner than this after the report, s.
    pub min: Scalar,
    /// …and at the latest this long after it, s.
    pub max: Scalar,
    /// The staging zone's side, m.
    pub size: Scalar,
}

/// How every push goes in, whatever the method.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[cfg_attr(feature = "ts", derive(tsify::Tsify))]
pub struct PushDef {
    /// The share of the squads in the zone held back when the push launches.
    pub reserve: Scalar,
    pub commit: CommitDef,
    /// The push is spent when its fighting soldiers drop below this share of those launched.
    pub spent: Scalar,
    pub attack: AttackDef,
    /// Where squads whose weapon lobs (a mortar, a rocket truck) fire from in an attack.
    #[serde(rename = "fireSupport")]
    pub fire_support: FireSupportDef,
    /// How its anti-air units follow the push (plan M23); none: they go in with the rest.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub escort: Option<EscortDef>,
}

/// How a push's anti-air units escort it (plan M23): `standoff` m behind its main body,
/// `spacing` m apart.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[cfg_attr(feature = "ts", derive(tsify::Tsify))]
pub struct EscortDef {
    /// m.
    pub standoff: Scalar,
    /// m.
    pub spacing: Scalar,
}

/// When the reserve goes in.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[cfg_attr(feature = "ts", derive(tsify::Tsify))]
pub struct CommitDef {
    /// The target's capture progress at which the reserve is committed, 0–1.
    pub capture: Scalar,
}

/// How long a push may run.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[cfg_attr(feature = "ts", derive(tsify::Tsify))]
pub struct AttackDef {
    /// A push that hasn't taken its target after this long is spent, s.
    pub max: Scalar,
}

/// Where a push's squads that lob their rounds fire from: `standoff` × their range back from
/// the target's rally point, toward the staging point; after each salvo they drive `scoot` m
/// across that line to fire from elsewhere ("shoot and scoot").
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[cfg_attr(feature = "ts", derive(tsify::Tsify))]
pub struct FireSupportDef {
    /// A share of the weapon's range, 0–1.
    pub standoff: Scalar,
    /// m.
    pub scoot: Scalar,
}

/// The abilities the commander calls in. Each is used only if the mission gives it to the
/// side; at most one cast a decision.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[cfg_attr(feature = "ts", derive(tsify::Tsify))]
pub struct CallInsDef {
    /// Shelling what it sees in the target while a push gathers and goes in; none: never.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub bombard: Option<BombardDef>,
    /// A line strike along what it sees in the target (when it isn't shelling).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub air_strike: Option<BombardDef>,
    /// A look at a sector it could attack that it hasn't seen for `stale` s (when it calls
    /// in nothing else).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub drone: Option<DroneDef>,
    /// What it flies at the groups of soldiers it sees in the target (a gunship, rockets, a
    /// bomb), the first that can before the next (plan M23).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub strafe: Vec<BombardDef>,
    /// What it flies at the vehicles and guns it sees in the target (a guided bomb, a
    /// loitering munition): `min` counts those.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub precision: Vec<BombardDef>,
    /// What it shells the anti-air it knows of with, when that keeps its aircraft away.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub suppress: Vec<StrikeAtDef>,
    /// What it strikes the buildings it knows of with: those abilities are cast from, and
    /// radars.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub hunt: Vec<StrikeAtDef>,
    /// Paratroopers behind the line it's going for.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub drop: Option<DropDef>,
    /// How much anti-air it flies into; none: it flies regardless.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub air: Option<AirCareDef>,
}

impl CallInsDef {
    fn is_empty(&self) -> bool {
        *self == CallInsDef::default()
    }
}

/// How careful the commander is with its aircraft (plan M23).
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[cfg_attr(feature = "ts", derive(tsify::Tsify))]
pub struct AirCareDef {
    /// The most it risks: how much of an aircraft's health the anti-air it knows of would
    /// take on the way, at most (1: all of it).
    pub risk: Scalar,
    /// How long it remembers anti-air it saw, s.
    pub memory: Scalar,
}

/// An ability the commander casts at something it knows of (plan M23).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[cfg_attr(feature = "ts", derive(tsify::Tsify))]
pub struct StrikeAtDef {
    /// An ability `id` with an area target and an impact.
    pub ability: String,
    /// No cast with an own soldier within `clear` × the radius of the aim point.
    pub clear: Scalar,
}

/// When the commander drops paratroopers (plan M23): at the rally point of a sector behind
/// one it's going through.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[cfg_attr(feature = "ts", derive(tsify::Tsify))]
pub struct DropDef {
    /// An ability `id` that drops a squad.
    pub ability: String,
    /// Only where it remembers at most this many enemy soldiers.
    pub most: u32,
}

/// When the commander sends its drone (plan M17).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[cfg_attr(feature = "ts", derive(tsify::Tsify))]
pub struct DroneDef {
    /// An ability `id` with an area target.
    pub ability: String,
    /// A sector seen less recently than this (or never) is worth a look, s.
    pub stale: Scalar,
}

/// When the commander calls in an area ability (plan M9, Decision 10).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[cfg_attr(feature = "ts", derive(tsify::Tsify))]
pub struct BombardDef {
    /// An ability `id` with an area target. Used only if the mission gives it to the side.
    pub ability: String,
    /// The fewest seen enemy soldiers within its radius worth a cast.
    pub min: u32,
    /// No cast with an own soldier within `clear` × the radius of the aim point.
    pub clear: Scalar,
}
