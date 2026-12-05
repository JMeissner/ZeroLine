//! Wall-clock time per system of the tick, for `harness profile` (feature `profile`, off in
//! the game and in every other build). Diagnostics only: nothing in the world reads it, so
//! it can't change a replay. Without the feature, `span!` is its body and nothing else.

/// Runs `$body` and, with the feature, adds its time to `$name`'s entry for this tick.
#[cfg(feature = "profile")]
macro_rules! span {
    ($name:literal, $body:expr) => {{
        let start = $crate::profile::Start::now();
        let out = $body;
        $crate::profile::record($name, start);
        out
    }};
}

#[cfg(not(feature = "profile"))]
macro_rules! span {
    ($name:literal, $body:expr) => {
        $body
    };
}

pub(crate) use span;

#[cfg(feature = "profile")]
pub use timing::{Start, Timing, record, take};

#[cfg(feature = "profile")]
mod timing {
    use std::cell::RefCell;
    use std::time::{Duration, Instant};

    /// One system's time since the last `take`.
    #[derive(Clone, Copy, Debug)]
    pub struct Timing {
        pub system: &'static str,
        pub time: Duration,
    }

    thread_local! {
        static SPANS: RefCell<Vec<Timing>> = const { RefCell::new(Vec::new()) };
    }

    #[derive(Clone, Copy)]
    pub struct Start(Instant);

    impl Start {
        #[allow(clippy::disallowed_methods)] // diagnostics, never read by the simulation
        pub fn now() -> Start {
            Start(Instant::now())
        }
    }

    pub fn record(system: &'static str, start: Start) {
        let time = start.0.elapsed();
        SPANS.with(|s| {
            let mut s = s.borrow_mut();
            match s.iter_mut().find(|t| t.system == system) {
                Some(t) => t.time += time,
                None => s.push(Timing { system, time }),
            }
        });
    }

    /// The time per system since the last call, in the order they first ran; and resets.
    pub fn take() -> Vec<Timing> {
        SPANS.with(|s| std::mem::take(&mut *s.borrow_mut()))
    }
}
