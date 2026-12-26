//! Progress bar fraction and sparkline geometry.

use novo_cfd::{Fidelity, Progress, Residuals};

use crate::app::heat::progress::{fraction, preparing_label, push, spark_points};

fn progress(fidelity: Fidelity, residual: f64, converged: bool) -> Progress {
    Progress {
        fidelity,
        iteration: 3,
        residuals: Residuals {
            momentum: residual,
            continuity: residual / 2.0,
            energy: residual / 10.0,
        },
        converged,
        elapsed_s: 1.0,
        energy_balance_rel: 0.0,
        monitor_drift_k: 0.0,
    }
}

const LEVELS: [Fidelity; 3] = [Fidelity::Coarse, Fidelity::Medium, Fidelity::Fine];

#[test]
fn the_bar_only_moves_forward_through_levels() {
    let start = fraction(&LEVELS, &progress(Fidelity::Coarse, 1.0, false));
    let mid = fraction(&LEVELS, &progress(Fidelity::Coarse, 1e-2, false));
    let done = fraction(&LEVELS, &progress(Fidelity::Coarse, 1e-9, true));
    let next = fraction(&LEVELS, &progress(Fidelity::Medium, 1.0, false));
    assert!(start < 0.01, "{start}");
    assert!(start < mid && mid < done);
    assert!((done - next).abs() < 0.01, "{done} vs {next}");
    assert_eq!(
        fraction(&LEVELS, &progress(Fidelity::Fine, 1e-9, true)),
        1.0
    );
}

#[test]
fn a_rising_residual_does_not_leave_the_bar_range() {
    let f = fraction(&LEVELS, &progress(Fidelity::Fine, 50.0, false));
    assert!((0.0..=1.0).contains(&f));
}

#[test]
fn the_sparkline_falls_with_the_residual() {
    let mut h = Vec::new();
    for r in [1.0, 0.1, 0.01] {
        push(&mut h, &progress(Fidelity::Coarse, r, false));
    }
    let pts = spark_points(&h, 90.0, 16.0);
    assert_eq!(pts.len(), 3);
    assert_eq!(pts[0], (0.0, 0.0));
    assert!(pts[2].1 > pts[1].1 && pts[1].1 > pts[0].1);
    assert!((pts[2].0 - 90.0).abs() < 1e-4);
}

#[test]
fn history_is_capped_and_ignores_bad_values() {
    let mut h = Vec::new();
    push(&mut h, &progress(Fidelity::Coarse, f64::NAN, false));
    push(&mut h, &progress(Fidelity::Coarse, 0.0, false));
    assert!(h.is_empty());
    for _ in 0..1000 {
        push(&mut h, &progress(Fidelity::Coarse, 1.0, false));
    }
    assert_eq!(h.len(), 400);
}

#[test]
fn before_the_first_iteration_the_bar_says_what_it_is_doing() {
    let text = preparing_label("Meshing", 29.4);
    assert!(text.contains("meshing"), "{text}");
    assert!(text.contains("29 s"), "{text}");
    assert!(!text.contains("starting"), "{text}");
    // No stage named yet: it still says it is working, not that it is meshing.
    assert!(preparing_label("", 3.0).starts_with("setting up"));
}

#[test]
fn a_level_whose_residual_sits_still_still_advances_with_the_time_it_has_used() {
    let mut p = progress(Fidelity::Coarse, 1.0, false);
    p.elapsed_s = 90.0;
    let half = fraction(&LEVELS, &p);
    // Half the coarse budget (180 s) of the first of three levels: about a sixth.
    assert!((half - 1.0 / 6.0).abs() < 0.01, "{half}");
    p.elapsed_s = 100_000.0;
    assert!(fraction(&LEVELS, &p) < 1.0 / 3.0, "never claims the level is done");
}
