//! Part of the former single-file `solver.rs`; no behaviour change.

use super::*;

/// One Gauss-Seidel sweep of the plate sheet `sh` against cell temperatures
/// `t`; see [`FlowSolver::sheet_sweep`].
pub(super) fn sheet_sweep(
    m: &Mesh,
    sh: &mut Sheet,
    pl: &PlateSheet,
    t: &[f64],
    dt: f64,
    po: &[f64],
    rad: Option<&crate::rad::RadLoad>,
) -> f64 {
    let mut change: f64 = 0.0;
    let nx = sh.geo.nx;
    #[allow(clippy::needless_range_loop)]
    for c in 0..sh.t.len() {
        let area = sh.geo.area[c];
        if area <= 0.0 {
            continue;
        }
        let (i, j) = (c % nx, c / nx);
        let cap = pl.cap * area / dt;
        let g_out = pl.u_out * area;
        let (mut num, mut den) = (cap * po[c] + g_out * pl.t_out, cap + g_out);
        if let Some(r) = rad {
            num += r.sheet_s[c];
            den += r.sheet_g[c];
        }
        let mut link = |g: f64, other: usize| {
            num += g * sh.t[other];
            den += g;
        };
        if i + 1 < nx {
            link(sh.geo.g_x[c], c + 1);
        }
        if i > 0 {
            link(sh.geo.g_x[c - 1], c - 1);
        }
        if c + nx < sh.t.len() {
            link(sh.geo.g_y[c], c + nx);
        }
        if c >= nx {
            link(sh.geo.g_y[c - nx], c - nx);
        }
        num += sh.g_col[c] * t[m.cell([i, j, 0])];
        den += sh.g_col[c];
        let new = num / den;
        change = change.max((new - sh.t[c]).abs());
        sh.t[c] = new;
    }
    change
}

pub(super) fn with(mut ix: [usize; 3], axis: usize, v: usize) -> [usize; 3] {
    ix[axis] = v;
    ix
}

/// Harmonic mean of two diffusivities (exactly `a` when equal).
pub(super) fn harmonic(a: f64, b: f64) -> f64 {
    if a == b { a } else { 2.0 * a * b / (a + b) }
}

/// Mean of the wall-function values of `cells` on `face`, if any is set.
pub(super) fn wall_value(
    table: Option<&[[f64; 6]]>,
    m: &Mesh,
    cells: &[[usize; 3]],
    face: usize,
) -> Option<f64> {
    let table = table?;
    let (mut sum, mut count) = (0.0, 0);
    for c in cells {
        let v = table[m.cell(*c)][face];
        if !v.is_nan() {
            sum += v;
            count += 1;
        }
    }
    (count > 0).then_some(sum / count as f64)
}
