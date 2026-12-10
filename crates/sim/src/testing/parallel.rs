//! Many battles at once, for the tests that play one per seed. Each battle is its own `Sim`
//! on one thread, so the simulation stays single-threaded and deterministic; only the test
//! spreads its independent battles over the machine's cores.

use std::num::NonZero;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::thread;

/// Runs `run` on every item, on as many threads as the machine has, and returns the results
/// in the items' order. A panic in one run is the test's panic.
pub fn in_parallel<I: Sync, T: Send>(items: &[I], run: impl Fn(&I) -> T + Sync) -> Vec<T> {
    let next = AtomicUsize::new(0);
    let workers = thread::available_parallelism()
        .map_or(1, NonZero::get)
        .min(items.len());
    let mut done: Vec<(usize, T)> = thread::scope(|scope| {
        let handles: Vec<_> = (0..workers)
            .map(|_| {
                scope.spawn(|| {
                    let mut mine = Vec::new();
                    loop {
                        let i = next.fetch_add(1, Ordering::Relaxed);
                        let Some(item) = items.get(i) else { break mine };
                        mine.push((i, run(item)));
                    }
                })
            })
            .collect();
        handles
            .into_iter()
            .flat_map(|h| {
                h.join()
                    .unwrap_or_else(|panic| std::panic::resume_unwind(panic))
            })
            .collect()
    });
    done.sort_by_key(|(i, _)| *i);
    done.into_iter().map(|(_, result)| result).collect()
}

/// Seeds `1..=n`, for `in_parallel`.
pub fn seeds(n: u64) -> Vec<u64> {
    (1..=n).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn results_come_back_in_the_items_order() {
        let squares = in_parallel(&seeds(50), |&s| s * s);
        assert_eq!(squares, (1..=50).map(|s| s * s).collect::<Vec<_>>());
    }
}
