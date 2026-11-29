//! Simulation time. There is no wall-clock time anywhere in `sim`; time is `Tick`.

/// One simulation step (50 ms of game time at the fixed 20 Hz rate).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Tick(pub u32);

impl Tick {
    #[must_use]
    pub fn next(self) -> Tick {
        Tick(self.0 + 1)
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
}
