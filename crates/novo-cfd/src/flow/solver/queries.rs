//! Part of the former single-file `solver.rs`; no behaviour change.

use super::*;

impl FlowSolver {
    /// Speed at the centre of cell `id` from its face velocities, m/s.
    pub(super) fn cell_speed(&self, id: usize) -> f64 {
        let m = &self.mesh;
        let ix = m.unindex(id);
        let c: Vec<f64> = (0..3)
            .map(|a| {
                0.5 * (self.vel[a][m.idx(a, ix)] + self.vel[a][m.idx(a, with(ix, a, ix[a] + 1))])
            })
            .collect();
        (c[0] * c[0] + c[1] * c[1] + c[2] * c[2]).sqrt()
    }

    /// Plate temperature of each rear column (`i + nx * j`), degrees C.
    pub fn plate_temps(&self) -> Option<&[f64]> {
        self.sheet.as_ref().map(|s| s.t.as_slice())
    }

    /// Heat from the cell in front of rear column `col` into the plate, W:
    /// `(through contact with solids standing on it, through the air film)`.
    pub fn plate_exchange_w(&self, col: usize) -> (f64, f64) {
        let Some(sh) = &self.sheet else {
            return (0.0, 0.0);
        };
        let id = self.mesh.cell([col % sh.geo.nx, col / sh.geo.nx, 0]);
        let dt = self.t[id] - sh.t[col];
        (
            sh.g_contact[col] * dt,
            (sh.g_col[col] - sh.g_contact[col]) * dt,
        )
    }

    pub fn pressure_levels(&self) -> usize {
        self.pressure.level_count()
    }

    /// Volume-weighted mean temperature, degrees C.
    pub fn mean_temperature(&self) -> f64 {
        let m = &self.mesh;
        let (mut sum, mut vol) = (0.0, 0.0);
        for k in 0..m.n[2] {
            for j in 0..m.n[1] {
                for i in 0..m.n[0] {
                    let v = m.volume([i, j, k]);
                    sum += v * self.t[m.cell([i, j, k])];
                    vol += v;
                }
            }
        }
        sum / vol
    }

    /// Largest stable step for the explicit convection, `cfl` about 0.5.
    pub fn max_dt(&self, cfl: f64) -> f64 {
        let m = &self.mesh;
        let mut rate: f64 = 1e-12;
        for c in 0..3 {
            let d = m.dims(c);
            let r = max_over_planes(d[2], m.len(c), |k| {
                let mut r: f64 = 0.0;
                for j in 0..d[1] {
                    for i in 0..d[0] {
                        let ix = [i, j, k];
                        let s = ix[c].min(m.n[c] - 1);
                        let h = m.dx[c][s];
                        r = r.max(self.vel[c][m.idx(c, ix)].abs() / h);
                    }
                }
                r
            });
            rate = rate.max(r);
        }
        cfl / rate
    }

    /// Largest cell divergence `|div u|` times the cell volume over the
    /// smallest face area scale: the net outflow of a cell relative to the
    /// largest face flux (0 = exactly divergence free).
    pub fn divergence_max(&self) -> f64 {
        let m = &self.mesh;
        let plane = |k: usize| -> (f64, f64) {
            let (mut worst, mut scale): (f64, f64) = (0.0, 1e-30);
            for j in 0..m.n[1] {
                for i in 0..m.n[0] {
                    let ix = [i, j, k];
                    let mut net = 0.0;
                    for a in 0..3 {
                        let mut hi = ix;
                        hi[a] += 1;
                        let (fl, fh) = (
                            self.vel[a][m.idx(a, ix)]
                                * m.area(a, ix)
                                * self.open.afrac[a][m.idx(a, ix)],
                            self.vel[a][m.idx(a, hi)]
                                * m.area(a, ix)
                                * self.open.afrac[a][m.idx(a, hi)],
                        );
                        net += fh - fl;
                        scale = scale.max(fl.abs()).max(fh.abs());
                    }
                    worst = worst.max(net.abs());
                }
            }
            (worst, scale)
        };
        // Both are maxima, so the plane order does not matter.
        let worst = max_over_planes(m.n[2], m.cells(), |k| plane(k).0).max(0.0);
        let scale = max_over_planes(m.n[2], m.cells(), |k| plane(k).1).max(1e-30);
        worst / scale
    }
}
