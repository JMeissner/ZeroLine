//! Simulation time. There is no wall-clock time anywhere in `sim`; time is `Tick`.

use std::ops::Add;

use crate::core::math::Scalar;

/// The fixed simulation rate. The client decides how many ticks run per real second (speed).
pub const TICKS_PER_SECOND: u32 = 20;

/// Game time covered by one tick, in seconds.
#[allow(clippy::cast_precision_loss)] // 20 is exact in f32
pub const TICK_SECONDS: Scalar = 1.0 / TICKS_PER_SECOND as Scalar;

/// One simulation step (50 ms of game time at the fixed 20 Hz rate).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Tick(pub u32);

impl Tick {
    #[must_use]
    pub fn next(self) -> Tick {
        Tick(self.0 + 1)
    }

    /// The time from `earlier` to this tick (0 if `earlier` is later).
    pub fn since(self, earlier: Tick) -> Duration {
        Duration(self.0.saturating_sub(earlier.0))
    }
}

/// A length of game time, in ticks.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Duration(pub u32);

impl Duration {
    /// The duration closest to `seconds`, for converting content values (which are in seconds).
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    pub fn from_seconds(seconds: Scalar) -> Duration {
        // `as` saturates on overflow and maps NaN to 0, identically on every target.
        Duration((seconds.max(0.0) / TICK_SECONDS + 0.5) as u32)
    }

    /// In seconds.
    #[allow(clippy::cast_precision_loss)] // durations are far below 2^24 ticks
    pub fn seconds(self) -> Scalar {
        self.0 as Scalar * TICK_SECONDS
    }
}

impl Add for Duration {
    type Output = Duration;

    fn add(self, d: Duration) -> Duration {
        Duration(self.0 + d.0)
    }
}

impl Add<Duration> for Tick {
    type Output = Tick;

    fn add(self, d: Duration) -> Tick {
        Tick(self.0 + d.0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn next_advances_by_one() {
        assert_eq!(Tick(0).next(), Tick(1));
        assert_eq!(Tick(41).next(), Tick(42));
    }

    #[test]
    fn a_tick_is_50_ms() {
        assert!((TICK_SECONDS - 0.05).abs() < 1e-9);
    }

    #[test]
    fn seconds_round_to_the_nearest_tick() {
        assert_eq!(Duration::from_seconds(1.0), Duration(20));
        assert_eq!(Duration::from_seconds(0.3), Duration(6));
        assert_eq!(Duration::from_seconds(0.024), Duration(0));
        assert_eq!(Duration::from_seconds(-3.0), Duration(0));
        assert_eq!(Tick(10) + Duration(5), Tick(15));
        assert_eq!(Tick(15).since(Tick(10)), Duration(5));
        assert_eq!(Tick(5).since(Tick(10)), Duration(0));
    }
}
