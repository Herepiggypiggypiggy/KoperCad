//! Stencil storage and Gauss-Seidel sweeps for the steady path.

use rayon::prelude::*;

/// One linear equation of a field point:
/// `diag x = rhs + sum_b lo[b] x[id - stride_b] + hi[b] x[id + stride_b]`.
/// `diag == 0` marks a point that is not solved (wall face, solid).
#[derive(Debug, Clone, Copy, Default)]
pub(super) struct Coef {
    pub diag: f64,
    pub rhs: f64,
    /// Deferred correction of the scheme, added to the right side after blending
    /// with the previous iteration's.
    pub defer: f64,
    pub lo: [f64; 3],
    pub hi: [f64; 3],
}

/// Below this many points a loop runs on the calling thread.
const MIN_POINTS: usize = 4096;

/// Below this many points a Gauss-Seidel sweep stays on the calling thread: a sweep
/// is short and two thread hand-overs per sweep cost more than they save.
const SWEEP_MIN_POINTS: usize = 16384;

/// Calls `f(k, plane)` for every k-plane of `out`.
pub(super) fn par_planes<T, F>(out: &mut [T], plane_len: usize, f: F)
where
    T: Send,
    F: Fn(usize, &mut [T]) + Sync + Send,
{
    if plane_len == 0 {
        return;
    }
    if out.len() < MIN_POINTS {
        for (k, p) in out.chunks_mut(plane_len).enumerate() {
            f(k, p);
        }
    } else {
        out.par_chunks_mut(plane_len)
            .enumerate()
            .for_each(|(k, p)| f(k, p));
    }
}

/// Strides of a field with `d` points per axis.
pub(super) fn strides(d: [usize; 3]) -> [usize; 3] {
    [1, d[0], d[0] * d[1]]
}

/// One Gauss-Seidel sweep over `x`. The k-planes are visited in two colours
/// (even planes, then odd planes; odd then even when not `forward`): a point
/// only touches the planes next to its own, so every plane of a colour runs on
/// its own thread, and inside a plane the points are updated in index order
/// with fresh values (reversed when not `forward`, which keeps a forward and a
/// backward sweep each other's transpose). The result does not depend on the
/// number of threads. Returns the largest change.
pub(super) fn sweep(coef: &[Coef], x: &mut [f64], d: [usize; 3], forward: bool) -> f64 {
    let (nx, ny, nz) = (d[0], d[1], d[2]);
    let plane_len = nx * ny;
    if plane_len == 0 {
        return 0.0;
    }
    let parallel = x.len() >= SWEEP_MIN_POINTS;
    let mut change: f64 = 0.0;
    let colours = if forward { [0, 1] } else { [1, 0] };
    for colour in colours {
        let mut mine: Vec<(usize, &mut [f64])> = Vec::with_capacity(nz / 2 + 1);
        let mut other: Vec<&[f64]> = vec![&[]; nz];
        for (k, p) in x.chunks_mut(plane_len).enumerate() {
            if k % 2 == colour {
                mine.push((k, p));
            } else {
                let shared: &[f64] = p;
                other[k] = shared;
            }
        }
        let other = &other;
        let work = |(k, plane): &mut (usize, &mut [f64])| -> f64 {
            let k = *k;
            let base = k * plane_len;
            let below: &[f64] = if k > 0 { other[k - 1] } else { &[] };
            let above: &[f64] = if k + 1 < nz { other[k + 1] } else { &[] };
            let mut ch: f64 = 0.0;
            for jj in 0..ny {
                let j = if forward { jj } else { ny - 1 - jj };
                for ii in 0..nx {
                    let i = if forward { ii } else { nx - 1 - ii };
                    let l = j * nx + i;
                    let c = &coef[base + l];
                    if c.diag <= 0.0 {
                        continue;
                    }
                    let mut s = c.rhs;
                    if c.lo[0] != 0.0 {
                        s += c.lo[0] * plane[l - 1];
                    }
                    if c.hi[0] != 0.0 {
                        s += c.hi[0] * plane[l + 1];
                    }
                    if c.lo[1] != 0.0 {
                        s += c.lo[1] * plane[l - nx];
                    }
                    if c.hi[1] != 0.0 {
                        s += c.hi[1] * plane[l + nx];
                    }
                    if c.lo[2] != 0.0 {
                        s += c.lo[2] * below[l];
                    }
                    if c.hi[2] != 0.0 {
                        s += c.hi[2] * above[l];
                    }
                    let new = s / c.diag;
                    ch = ch.max((new - plane[l]).abs());
                    plane[l] = new;
                }
            }
            ch
        };
        let ch = if parallel {
            mine.par_iter_mut().map(work).reduce(|| 0.0, f64::max)
        } else {
            mine.iter_mut().map(work).fold(0.0, f64::max)
        };
        change = change.max(ch);
    }
    change
}

/// Largest `|rhs + sum nb - diag x|` and the largest `diag |x|`: the equation
/// residual and its natural scale.
pub(super) fn residual(coef: &[Coef], x: &[f64], d: [usize; 3]) -> (f64, f64) {
    let st = strides(d);
    let (mut r, mut s): (f64, f64) = (0.0, 0.0);
    for k in 0..d[2] {
        for j in 0..d[1] {
            for i in 0..d[0] {
                let id = k * st[2] + j * st[1] + i;
                let c = &coef[id];
                if c.diag <= 0.0 {
                    continue;
                }
                let mut v = c.rhs - c.diag * x[id];
                for b in 0..3 {
                    if c.lo[b] != 0.0 {
                        v += c.lo[b] * x[id - st[b]];
                    }
                    if c.hi[b] != 0.0 {
                        v += c.hi[b] * x[id + st[b]];
                    }
                }
                r = r.max(v.abs());
                s = s.max(c.diag * x[id].abs());
            }
        }
    }
    (r, s)
}

/// Folds the deferred correction into `rhs`: `lambda` of the new one and the
/// rest of the previous iteration's (damps the chatter of limited schemes).
pub(super) fn apply_defer(coef: &mut [Coef], prev: &mut [f64], lambda: f64) {
    coef.par_iter_mut()
        .zip(prev.par_iter_mut())
        .for_each(|(c, p)| {
            let d = lambda * c.defer + (1.0 - lambda) * *p;
            *p = d;
            c.rhs -= d;
        });
}
