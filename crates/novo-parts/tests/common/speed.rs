//! Wall-clock budgets for tests that guard against an algorithm getting slower.
//!
//! A single timed run on a shared CI runner measures the neighbours as much as
//! the code (a debug test once took 12 s instead of 2 s). So a budget is checked
//! against the best of several runs: noise only ever adds time, so the minimum is
//! the closest thing to the code's own cost, and a real regression is slow in every run.
//!
//! Two limits per budget: the `release` one is strict and is what the speed-budget
//! CI job enforces (`cargo test --release`, see `.github/workflows/perf.yml`); the
//! `debug` one is about ten times looser, and then gets [`DEBUG_SLACK`] on top, so a plain
//! `cargo test` stays meaningful but does not fail on a loaded shard. `KOPERCAD_SPEED_SCALE` multiplies both (for slow
//! hardware); it defaults to 1.
#![allow(dead_code)]

use std::time::{Duration, Instant};

/// How many runs are tried before the budget is declared broken.
const RUNS: usize = 5;

fn scale() -> f64 {
    std::env::var("KOPERCAD_SPEED_SCALE")
        .ok()
        .and_then(|v| v.parse::<f64>().ok())
        .filter(|s| *s > 0.0)
        .unwrap_or(1.0)
}

/// Parallel test shards on a shared runner make an unoptimised build several times slower
/// than a quiet machine (a 0.3 s search took 1.2 to 2.6 s in the five-run test above), so
/// the debug limit gets this much slack on top. The strict release run is the real guard.
const DEBUG_SLACK: f64 = 5.0;

/// The limit for this build profile.
pub fn limit(release: Duration, debug: Duration) -> Duration {
    let base = if cfg!(debug_assertions) {
        debug.mul_f64(DEBUG_SLACK)
    } else {
        release
    };
    base.mul_f64(scale())
}

/// Run `work` until one run is inside the budget (at most [`RUNS`] times) and return
/// the last result with the fastest time. Fails with all timings when none is.
pub fn within<T>(
    what: &str,
    release: Duration,
    debug: Duration,
    mut work: impl FnMut() -> T,
) -> (T, Duration) {
    let limit = limit(release, debug);
    let mut best = Duration::MAX;
    let mut all = Vec::new();
    loop {
        let t = Instant::now();
        let out = work();
        let took = t.elapsed();
        all.push(took);
        best = best.min(took);
        if best < limit {
            return (out, best);
        }
        assert!(
            all.len() < RUNS,
            "{what}: best of {} runs {best:?} is over the {limit:?} budget (runs {all:?})",
            all.len()
        );
    }
}
