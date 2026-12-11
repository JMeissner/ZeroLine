//! The ability sections of a snapshot (plan M9, Decision 13): the viewer's command points
//! and abilities (in the mission's order), every strike in flight (in every view: the
//! telegraph), the viewer's effects (every one for `View::All`), and every impact landing
//! within `INCOMING_TICKS` (in every view, as the telegraph is).

use crate::abilities::{Availability, Delivery, Impact, Origin, Sighting, assets, delivery};
use crate::core::clock::Tick;
use crate::core::ids::{AbilityDefId, StructureId};
use crate::forces::Side;
use crate::output::snapshot::pack::{Sources, float, unit_byte, word};
use crate::output::snapshot::{INCOMING_TICKS, View};

/// The header's ability, strike and effect counts.
#[allow(clippy::struct_field_names)]
pub(super) struct Counts {
    pub abilities: u32,
    pub strikes: u32,
    pub effects: u32,
    pub incoming: u32,
}

impl Counts {
    #[allow(clippy::cast_possible_truncation)] // a handful of each
    pub(super) fn of(src: &Sources<'_>, view: View) -> Counts {
        Counts {
            abilities: uses(src, view).len() as u32,
            strikes: src.abilities.strikes().count() as u32,
            effects: src
                .effects
                .iter()
                .filter(|(_, e)| own(view, e.side))
                .count() as u32,
            incoming: incoming(src).len() as u32,
        }
    }
}

/// Whether `side`'s things are the viewer's (everything is `All`'s).
fn own(view: View, side: Side) -> bool {
    match view {
        View::All => true,
        View::Side { side: me } => me == side,
    }
}

/// The viewer's abilities, in the mission's order (none for `All`).
fn uses<'a>(src: &Sources<'a>, view: View) -> &'a [AbilityDefId] {
    match view {
        View::Side { side } => &src.mission.abilities.of(side).uses,
        View::All => &[],
    }
}

/// The viewer's command points: points, max and progress × 255 (0 for `All`).
pub(super) fn command_word(src: &Sources<'_>, view: View) -> u32 {
    let View::Side { side } = view else {
        return 0;
    };
    let max = src.mission.abilities.of(side).points.max;
    src.economy.points(side).min(255)
        | (max.min(255) << 8)
        | (unit_byte(src.economy.progress(side, src.mission)) << 16)
}

/// Every impact landing in the next `INCOMING_TICKS`, with its strike's index in the strike
/// section (store order), in strike then timeline order: none of a carrier shot down, and a
/// damaged carrier's where it will land (plan M18).
///
/// A `largest` impact is where it would land now (plan M20): its strike's side picks it from
/// what it sees, as it will when it lands.
fn incoming<'a>(src: &'a Sources<'a>) -> Vec<(u32, Impact)> {
    let (now, until) = (src.clock, Tick(src.clock.0 + INCOMING_TICKS));
    let seen = Sighting {
        forces: src.forces,
        vision: src.vision,
        content: src.content,
    };
    let mut out = Vec::new();
    for ((id, s), i) in src.abilities.strikes().zip(0u32..) {
        let ability = src.content.ability(s.ability);
        for impact in s.impacts_between(ability, now, until, &seen) {
            let beat = usize::from(impact.beat);
            let impact = match delivery(src.air, src.content, id, s, beat, now) {
                Delivery::Lost => continue,
                Delivery::Overhead => impact,
                Delivery::Carried { spread, .. } => Impact {
                    at: s.impact_point_off(ability, impact.beat, spread, &seen),
                    ..impact
                },
            };
            out.push((i, impact));
        }
    }
    out
}

/// One of the viewer's abilities: when it's ready, its availability word and its ammo left
/// (plan M15, Decision 11).
fn ability_words(src: &Sources<'_>, side: Side, a: AbilityDefId) -> [u32; 3] {
    let Some(def) = &src.content.ability(a).assets else {
        let ready = src.abilities.ready_in(side, a, src.clock);
        let availability = if ready.0 == 0 {
            Availability::Ready
        } else {
            Availability::Reloading { in_ticks: ready }
        };
        return [ready.0, availability.code(), u32::MAX];
    };
    let standing: Vec<_> = assets::of_side(src.abilities, src.map, a, def, side).collect();
    let availability = assets::availability(&standing, src.clock);
    let count = |n: usize| u32::try_from(n.min(255)).unwrap_or(255);
    let ready = standing
        .iter()
        .filter(|s| !s.empty() && s.ready_in(src.clock).0 == 0)
        .count();
    let ammo = standing
        .iter()
        .fold(0u32, |sum, s| sum.saturating_add(s.left));
    [
        availability.ticks(),
        availability.code() | (count(ready) << 8) | (count(standing.len()) << 16),
        ammo,
    ]
}

/// The viewer's abilities cast from `id`, if it's one of the viewer's own standing assets,
/// in mission order: each with its ticks until ready and its casts left (`u32::MAX`:
/// unlimited). Each reloads apart (plan M20).
fn asset_uses(src: &Sources<'_>, view: View, id: StructureId) -> Vec<(AbilityDefId, u32, u32)> {
    let View::Side { side } = view else {
        return Vec::new();
    };
    let Some(s) = src
        .map
        .structure(id)
        .filter(|s| s.side == side && s.standing())
    else {
        return Vec::new();
    };
    uses(src, view)
        .iter()
        .filter_map(|&a| {
            let def = src.content.ability(a).assets.as_ref()?;
            def.of_kind(s.def).then(|| {
                let used = src.abilities.asset(id, a);
                (
                    a,
                    used.ready_at.0.saturating_sub(src.clock.0),
                    def.ammo_left(used.fired),
                )
            })
        })
        .collect()
}

/// The structure record's asset word for `id`: if it's one of the viewer's own standing
/// assets, its reload (capped), ammo left (255: unlimited) and the asset bit; else 0. With
/// several of the viewer's abilities cast from it, the soonest ready and the most ammo left.
pub(super) fn asset_word(src: &Sources<'_>, view: View, id: StructureId) -> u32 {
    let uses = asset_uses(src, view, id);
    let Some(ready) = uses.iter().map(|&(_, r, _)| r).min() else {
        return 0;
    };
    let left = uses.iter().map(|&(_, _, l)| l).max().unwrap_or(0);
    ready.min(0xffff) | (left.min(255) << 16) | (1 << 24)
}

/// The asset section (plan M20): for each of `structures` (the structure section, in its
/// order) that's one of the viewer's own standing assets, a record per ability of the
/// viewer's cast from it. Returns how many.
#[allow(clippy::cast_possible_truncation)] // a handful of structures
pub(super) fn asset_records(
    src: &Sources<'_>,
    view: View,
    structures: &[StructureId],
    bytes: &mut Vec<u8>,
) -> u32 {
    let mut count = 0;
    for (i, &id) in structures.iter().enumerate() {
        for (a, ready, left) in asset_uses(src, view, id) {
            word(bytes, i as u32);
            word(bytes, u32::from(a.0));
            word(bytes, ready);
            word(bytes, left);
            count += 1;
        }
    }
    count
}

/// The ability, strike, effect and incoming records, in that order.
pub(super) fn sections(src: &Sources<'_>, view: View, bytes: &mut Vec<u8>) {
    if let View::Side { side } = view {
        for &a in uses(src, view) {
            word(bytes, u32::from(a.0));
            for w in ability_words(src, side, a) {
                word(bytes, w);
            }
        }
    }
    for (_, s) in src.abilities.strikes() {
        let ability = src.content.ability(s.ability);
        let (from, to) = s.span(ability);
        let origin = s.origin.point_or(from);
        word(
            bytes,
            u32::from(s.side as u8)
                | (u32::from(s.ability.0) << 8)
                | (u32::from(matches!(s.origin, Origin::From { .. })) << 24),
        );
        for v in [from.x, from.y, to.x, to.y] {
            float(bytes, v);
        }
        word(bytes, s.until_first(ability, src.clock).0);
        word(bytes, s.until_end(ability, src.clock).0);
        float(bytes, origin.x);
        float(bytes, origin.y);
    }
    for (_, e) in src.effects.iter().filter(|(_, e)| own(view, e.side)) {
        let crate::abilities::EffectKind::Reveal { at, radius } = e.kind;
        word(bytes, e.kind.code() | (u32::from(e.side as u8) << 8));
        float(bytes, at.x);
        float(bytes, at.y);
        float(bytes, radius);
        word(bytes, e.ends_at.0.saturating_sub(src.clock.0));
    }
    for (strike, impact) in incoming(src) {
        word(bytes, strike);
        float(bytes, impact.at.x);
        float(bytes, impact.at.y);
        word(bytes, impact.tick.0 - src.clock.0);
    }
}
