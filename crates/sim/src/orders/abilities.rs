//! `useAbility` (plan M9, Decision 6; plan M15, Decision 4): the same order for both sides.
//! Checked in this order, so the reason is the one a player expects: phase, ownership,
//! target shape, place, then the asset (is there one, does one reach, has one ammo, is one
//! ready) or, for an ability without assets, readiness; then points. There's no sight
//! check: firing into the fog is allowed. A lift (plan M22) checks its squad and its spot for
//! the place (`lift::aim`), and orders the squad to hold where it's picked up.

use crate::abilities::assets::{self, Refusal};
use crate::abilities::{Aimed, Origin, Reload, cooldown};
use crate::content::{ApproachDef, Assets, TargetDef};
use crate::core::clock::{Duration, TICKS_PER_SECOND};
use crate::core::events::Cast;
use crate::core::ids::AbilityDefId;
use crate::core::math::Vec2;
use crate::forces::{Side, SquadOrder};
use crate::mission::Phase;
use crate::orders::{Reads, Target, Writes, lift};

/// The shortest drag that gives a line a heading, m.
const HEADING: f32 = 0.5;

pub(super) fn use_ability(
    ability: AbilityDefId,
    target: Target,
    side: Side,
    r: &Reads<'_>,
    w: &mut Writes<'_>,
) -> Result<(), String> {
    if !matches!(r.phase, Phase::Assault { .. }) {
        return Err("The assault hasn't started".into());
    }
    if ability.index() >= r.content.abilities().count() {
        return Err(format!("no such ability: {}", ability.0));
    }
    let def = r.content.ability(ability);
    if !r.mission.grants(side, ability) {
        return Err(format!("You don't have {}", def.name));
    }
    let (at, aimed) = match (def.target, target) {
        (TargetDef::Area { .. }, Target::Point { at }) => (at, Aimed::Point { at }),
        (TargetDef::Line { .. }, Target::Line { from, toward }) => {
            (from, Aimed::Line { from, toward })
        }
        (TargetDef::Lift { .. }, Target::Lift { squad, to }) => {
            (to, lift::aim(def, squad, to, side, r, w)?)
        }
        (TargetDef::Area { .. }, _) => return Err(format!("{} needs a point", def.name)),
        (TargetDef::Line { .. }, _) => return Err(format!("{} needs a line", def.name)),
        (TargetDef::Lift { .. }, _) => {
            return Err(format!("{} needs a squad and a spot", def.name));
        }
    };
    if !at.is_finite() || r.map.cell_at(at).is_none() {
        return Err("Outside the map".into());
    }
    if let Target::Line { from, toward } = target
        && !(toward.is_finite() && (toward - from).length() >= HEADING)
    {
        return Err(format!("Drag to aim {}", def.name));
    }
    let reload = cooldown(r.content, ability, side, r.momentum);
    let (reload_to, asset_at) = if let Some(assets) = &def.assets {
        let a = take_asset(ability, assets, at, side, reload, r, w)?;
        (Reload::Asset(a.id), Some(a.at))
    } else {
        let queued = w
            .events
            .cast
            .iter()
            .any(|c| c.side == side && c.ability == ability);
        let wait = if queued {
            reload
        } else {
            r.abilities.ready_in(side, ability, r.clock)
        };
        if wait.0 > 0 {
            return Err(format!("{} ready in {}", def.name, clock_text(wait)));
        }
        (Reload::Side, None)
    };
    let origin = match def.approach {
        ApproachDef::None => Origin::Overhead,
        ApproachDef::Asset | ApproachDef::Takeoff { .. } => {
            asset_at.map_or(Origin::Overhead, |at| Origin::From { at })
        }
        ApproachDef::AirEntry { .. } => Origin::From {
            at: air_entry(side, at, r).ok_or_else(|| format!("No air entry for {}", def.name))?,
        },
    };
    w.economy.spend_points(side, def.cost)?;
    if let Aimed::Lift { squad, .. } = aimed
        && let Some(s) = w.squads.get_mut(squad)
    {
        s.order = SquadOrder::Hold;
    }
    w.events.cast.push(Cast {
        side,
        ability,
        target: aimed,
        reload: reload_to,
        origin,
    });
    Ok(())
}

/// The asset a cast at `at` takes (`assets::pick`), or why none can, in words.
fn take_asset(
    ability: AbilityDefId,
    assets: &Assets,
    at: Vec2,
    side: Side,
    reload: Duration,
    r: &Reads<'_>,
    w: &Writes<'_>,
) -> Result<crate::abilities::Asset, String> {
    let standing: Vec<_> = assets::of_side(r.abilities, r.map, ability, assets, side).collect();
    // Taken by another cast of the same ability this tick (another ability from the same
    // building reloads apart).
    let taken: Vec<_> = w
        .events
        .cast
        .iter()
        .filter(|c| c.ability == ability)
        .filter_map(|c| match c.reload {
            Reload::Asset(id) => Some(id),
            Reload::Side => None,
        })
        .collect();
    let name = &r.content.structure(assets.structures[0]).name;
    assets::pick(&standing, assets, at, &taken, reload, r.clock).map_err(|why| match why {
        Refusal::NoAsset => {
            let can_build = side == r.mission.player
                && assets
                    .structures
                    .iter()
                    .any(|&k| r.mission.sells_structure(k));
            if can_build {
                format!("Build {} {name} first", article(name))
            } else {
                format!("No {name} left")
            }
        }
        Refusal::OutOfRange => format!("Out of range of your {name}s"),
        Refusal::Empty => format!("Your {name}s are out of ammo"),
        Refusal::Reloading(wait) => format!("{name} ready in {}", clock_text(wait)),
    })
}

/// `side`'s air entry nearest `at` (the first of equals).
fn air_entry(side: Side, at: Vec2, r: &Reads<'_>) -> Option<Vec2> {
    let mut best: Option<Vec2> = None;
    for &i in &r.mission.abilities.of(side).air_entries {
        let p = r.map.air_entries.get(i)?.at;
        if best.is_none_or(|b| (p - at).length_squared() < (b - at).length_squared()) {
            best = Some(p);
        }
    }
    best
}

/// "a" or "an", by the word's first letter.
fn article(word: &str) -> &'static str {
    match word.chars().next().map(|c| c.to_ascii_lowercase()) {
        Some('a' | 'e' | 'i' | 'o' | 'u') => "an",
        _ => "a",
    }
}

/// `m:ss`, rounded up to the second.
fn clock_text(d: Duration) -> String {
    let seconds = d.0.div_ceil(TICKS_PER_SECOND);
    format!("{}:{:02}", seconds / 60, seconds % 60)
}
