//! What agents want to do. M1 has only the `wander` stand-in; squad states arrive in M3–M5.

mod wander;

pub use wander::{WanderTuning, wander};
