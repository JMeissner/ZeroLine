//! The ability sections of a snapshot (plan M9, Decision 13): the viewer's command points
//! and abilities (in the mission's order), every strike in flight (in every view: the
//! telegraph), the viewer's effects (every one for `View::All`), and every impact landing
//! within `INCOMING_TICKS` (in every view, as the telegraph is).

use crate::abilities::{Availability, Delivery, Impact, Origin, assets, delivery};
use crate::content::Action;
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
            incoming: incoming(src).count() as u32,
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
fn incoming<'a>(src: &'a Sources<'a>) -> impl Iterator<Item = (u32, Impact)> + 'a {
    let (now, until) = (src.clock, Tick(src.clock.0 + INCOMING_TICKS));
    src.abilities
        .strikes()
        .zip(0u32..)
        .flat_map(move |((id, s), i)| {
            let ability = src.content.ability(s.ability);
            s.impacts_between(ability, now, until)
                .filter_map(move |impact| {
                    let beat = usize::from(impact.beat);
                    match delivery(src.air, src.content, id, s, beat, now) {
                        Delivery::Lost => None,
                        Delivery::Overhead => Some(impact),
                        Delivery::Carried { spread, .. } => {
                            let Action::Impact {
                                place, index, of, ..
                            } = ability.timeline[beat].action
                            else {
                                return Some(impact);
                            };
                            let at =
                                s.impact_point_off(ability, place, index, of, impact.beat, spread);
                            Some(Impact { at, ..impact })
                        }
                    }
                })
                .map(move |impact| (i, impact))
        })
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
    let standing: Vec<_> = assets::of_side(src.abilities, src.map, def, side).collect();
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

/// The structure record's asset word for `id`: if it's one of the viewer's own standing
/// assets, its reload (capped), ammo left (255: unlimited) and the asset bit; else 0.
pub(super) fn asset_word(src: &Sources<'_>, view: View, id: StructureId) -> u32 {
    let View::Side { side } = view else {
        return 0;
    };
    let Some(s) = src
        .map
        .structure(id)
        .filter(|s| s.side == side && s.standing())
    else {
        return 0;
    };
    let def = src.mission.abilities.of(side).uses.iter().find_map(|&a| {
        src.content
            .ability(a)
            .assets
            .as_ref()
            .filter(|d| d.of_kind(s.def))
    });
    let Some(def) = def else {
        return 0;
    };
    let used = src.abilities.asset(id);
    let ready = used.ready_at.0.saturating_sub(src.clock.0).min(0xffff);
    let left = def.ammo_left(used.fired).min(255);
    ready | (left << 16) | (1 << 24)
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
