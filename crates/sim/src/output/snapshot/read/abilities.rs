//! Reading a snapshot's ability sections back: the viewer's command points and abilities,
//! the strikes and the viewer's effects.

use crate::core::math::{Vec2, vec2};
use crate::forces::Side;
use crate::output::snapshot::{LAYOUT, Snapshot, side_of};

/// The viewer's command points, read back.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CommandRecord {
    pub points: u8,
    pub max: u8,
    /// Toward the next point, × 255.
    pub progress: u8,
}

/// One of the viewer's abilities, read back.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct AbilityRecord {
    /// Index into the catalog's abilities.
    pub def: u16,
    /// Ticks until it's ready (0: now).
    pub ready: u32,
    /// 0 ready, 1 reloading, 2 empty, 3 no asset.
    pub availability: u8,
    /// Its assets ready and standing (0 without assets).
    pub assets_ready: u8,
    pub assets: u8,
    /// Ammo left over its assets (`u32::MAX`: unlimited, or no assets).
    pub ammo: u32,
}

/// One strike in flight, read back.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct StrikeRecord {
    pub side: Side,
    /// Index into the catalog's abilities.
    pub def: u16,
    pub from: Vec2,
    pub to: Vec2,
    /// Ticks to the first impact (0 once landing).
    pub first: u32,
    /// Ticks to the end.
    pub end: u32,
    /// Its gun, station or air entry; none from overhead.
    pub origin: Option<Vec2>,
}

/// One impact landing soon, read back.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct IncomingRecord {
    /// Its strike's index in the strike section.
    pub strike: u32,
    pub at: Vec2,
    /// Ticks until it lands.
    pub ticks: u32,
}

/// One of the viewer's effects, read back.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct EffectRecord {
    /// 1: a reveal.
    pub kind: u8,
    pub side: Side,
    pub at: Vec2,
    pub radius: f32,
    /// Ticks to the end.
    pub end: u32,
}

impl Snapshot {
    fn abilities_start(&self) -> usize {
        self.sectors_start()
            + self.count(LAYOUT.header.sector_count) * LAYOUT.sector.stride as usize
    }

    fn strikes_start(&self) -> usize {
        self.abilities_start()
            + self.count(LAYOUT.header.ability_count) * LAYOUT.ability.stride as usize
    }

    pub(super) fn effects_start(&self) -> usize {
        self.strikes_start()
            + self.count(LAYOUT.header.strike_count) * LAYOUT.strike.stride as usize
    }

    pub(super) fn incoming_start(&self) -> usize {
        self.effects_start()
            + self.count(LAYOUT.header.effect_count) * LAYOUT.effect.stride as usize
    }

    /// The impacts landing within `INCOMING_TICKS`.
    pub fn incoming(&self) -> impl Iterator<Item = IncomingRecord> + '_ {
        let r = LAYOUT.incoming;
        let start = self.incoming_start();
        (0..self.count(LAYOUT.header.incoming_count)).map(move |i| {
            let at = start + i * r.stride as usize;
            IncomingRecord {
                strike: self.word(at + r.strike as usize),
                at: vec2(self.float(at + r.x as usize), self.float(at + r.y as usize)),
                ticks: self.word(at + r.ticks as usize),
            }
        })
    }

    /// The viewer's command points (all 0 for `View::All`).
    #[allow(clippy::cast_possible_truncation)] // packed fields
    pub fn command(&self) -> CommandRecord {
        let v = self.word(LAYOUT.header.command as usize);
        CommandRecord {
            points: v as u8,
            max: (v >> 8) as u8,
            progress: (v >> 16) as u8,
        }
    }

    /// The viewer's abilities, in the mission's order.
    #[allow(clippy::cast_possible_truncation)] // packed fields
    pub fn abilities(&self) -> impl Iterator<Item = AbilityRecord> + '_ {
        let a = LAYOUT.ability;
        let start = self.abilities_start();
        (0..self.count(LAYOUT.header.ability_count)).map(move |i| {
            let at = start + i * a.stride as usize;
            let availability = self.word(at + a.availability as usize);
            AbilityRecord {
                def: self.word(at + a.def as usize) as u16,
                ready: self.word(at + a.ready as usize),
                availability: availability as u8,
                assets_ready: (availability >> 8) as u8,
                assets: (availability >> 16) as u8,
                ammo: self.word(at + a.ammo as usize),
            }
        })
    }

    /// Every strike in flight, in store order.
    #[allow(clippy::cast_possible_truncation)] // packed fields
    pub fn strikes(&self) -> impl Iterator<Item = StrikeRecord> + '_ {
        let s = LAYOUT.strike;
        let start = self.strikes_start();
        (0..self.count(LAYOUT.header.strike_count)).map(move |i| {
            let at = start + i * s.stride as usize;
            let f = |o: u32| self.float(at + o as usize);
            let info = self.word(at + s.info as usize);
            StrikeRecord {
                side: side_of(info as u8).expect("a packed side"),
                def: (info >> 8) as u16,
                from: vec2(f(s.from_x), f(s.from_y)),
                to: vec2(f(s.to_x), f(s.to_y)),
                first: self.word(at + s.first as usize),
                end: self.word(at + s.end as usize),
                origin: (info & (1 << 24) != 0).then(|| vec2(f(s.origin_x), f(s.origin_y))),
            }
        })
    }

    /// The viewer's effects (every one for `View::All`), in store order.
    #[allow(clippy::cast_possible_truncation)] // packed fields
    pub fn effects(&self) -> impl Iterator<Item = EffectRecord> + '_ {
        let e = LAYOUT.effect;
        let start = self.effects_start();
        (0..self.count(LAYOUT.header.effect_count)).map(move |i| {
            let at = start + i * e.stride as usize;
            let f = |o: u32| self.float(at + o as usize);
            let info = self.word(at + e.info as usize);
            EffectRecord {
                kind: info as u8,
                side: side_of((info >> 8) as u8).expect("a packed side"),
                at: vec2(f(e.x), f(e.y)),
                radius: f(e.radius),
                end: self.word(at + e.end as usize),
            }
        })
    }
}
