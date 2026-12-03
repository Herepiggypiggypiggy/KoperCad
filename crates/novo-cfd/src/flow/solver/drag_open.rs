//! Part of the former single-file `solver.rs`; no behaviour change.

use super::*;

impl FlowSolver {
    pub(super) fn drag_rate_at(&self, c: usize, id: usize) -> f64 {
        self.drag_rate[c].get(id).copied().unwrap_or(0.0)
    }

    /// `F |u|` on every interior face from the cells either side.
    pub(super) fn update_drag_rate(&mut self) {
        if self.drag_cell.is_none() && !self.cfg.interior_fans.is_empty() {
            for r in &mut self.drag_rate {
                r.fill(0.0);
            }
        }
        self.update_cell_drag_rate();
        self.add_fan_drag_rate();
    }

    /// The linear drag of the fans inside the domain: the slope of the maker
    /// curve on the faces of the disk, taken implicitly (diffusion and
    /// projection) so the steady state meets the curve at any step size.
    pub(super) fn add_fan_drag_rate(&mut self) {
        for fan in &self.cfg.interior_fans {
            let Some(ff) = fan.resolve(&self.mesh) else {
                continue;
            };
            if fan.free_flow_m3s <= 0.0 || fan.max_pressure_pa <= 0.0 {
                continue;
            }
            let pk = fan.max_pressure_pa / self.cfg.rho;
            let k = pk / ((fan.free_flow_m3s / ff.area) * ff.width);
            for &(id, _) in &ff.faces {
                self.drag_rate[fan.axis][id] += k;
            }
        }
    }

    pub(super) fn update_cell_drag_rate(&mut self) {
        let Some(f) = &self.drag_cell else {
            return;
        };
        let m = &self.mesh;
        for c in 0..3 {
            let d = m.dims(c);
            for k in 0..d[2] {
                for j in 0..d[1] {
                    for i in 0..d[0] {
                        let ix = [i, j, k];
                        let id = m.idx(c, ix);
                        self.drag_rate[c][id] = if ix[c] == 0 || ix[c] == m.n[c] {
                            0.0
                        } else {
                            let lo = m.cell(with(ix, c, ix[c] - 1));
                            let hi = m.cell(ix);
                            0.5 * (f[c][lo] + f[c][hi]) * self.vel[c][id].abs()
                        };
                    }
                }
            }
        }
    }

    // ---- openings --------------------------------------------------------

    /// Share of the boundary face on side `upper` of axis `b` that is open,
    /// averaged over the two cells next to the velocity face `ix` of
    /// component `c`.
    pub(super) fn open_share(&self, b: usize, upper: bool, ix: [usize; 3], c: usize) -> f64 {
        if self.open.is_empty() {
            return 0.0;
        }
        let m = &self.mesh;
        let e = if upper { m.n[b] } else { 0 };
        let at = |q: usize| -> f64 {
            let mut f = with(ix, b, e);
            f[c] = q;
            self.open.afrac[b][m.idx(b, f)]
        };
        0.5 * (at(ix[c] - 1) + at(ix[c].min(m.n[c] - 1)))
    }

    /// Tangential momentum carried through an open face: the face velocity
    /// `u_b` times the component `c` of the air that crosses (zero for air
    /// coming in from rest, the adjacent value for air going out).
    pub(super) fn open_transverse_flux(&self, c: usize, b: usize, e: usize, ix: [usize; 3]) -> f64 {
        if self.open.is_empty() {
            return 0.0;
        }
        let m = &self.mesh;
        let (lo, hi) = (ix[c] - 1, ix[c]);
        let w_lo = m.dx[c][hi] / (m.dx[c][lo] + m.dx[c][hi]);
        let mut ia = with(ix, b, e);
        ia[c] = lo;
        let mut ib = ia;
        ib[c] = hi;
        let (va, vb) = (m.idx(b, ia), m.idx(b, ib));
        let ub = w_lo * self.vel[b][va] * self.open.afrac[b][va]
            + (1.0 - w_lo) * self.vel[b][vb] * self.open.afrac[b][vb];
        let inflow = if e == 0 { ub > 0.0 } else { ub < 0.0 };
        if inflow {
            return 0.0;
        }
        let edge = if e == 0 { 0 } else { m.n[b] - 1 };
        ub * self.vel[c][m.idx(c, with(ix, b, edge))]
    }

    /// Enthalpy flux `phi u T` through boundary face `e` (0 or n) of the
    /// cell `ix` along axis `a`, in the +axis direction.
    pub(super) fn open_enthalpy_flux(&self, a: usize, e: usize, ix: [usize; 3]) -> f64 {
        if self.open.is_empty() {
            return 0.0;
        }
        let m = &self.mesh;
        let v = m.idx(a, with(ix, a, e));
        let phi = self.open.afrac[a][v];
        if phi == 0.0 {
            return 0.0;
        }
        let u = self.vel[a][v];
        let inflow = if e == 0 { u > 0.0 } else { u < 0.0 };
        let tb = if inflow {
            self.t_in[self.open.patch_of[a][v]]
        } else {
            self.t[m.cell(ix)]
        };
        phi * u * tb
    }

    /// Open faces get the buoyancy of the air behind them as their
    /// predicted velocity (no convection or viscosity on the half cell).
    pub(super) fn predict_open_faces(&mut self, dt: f64) {
        for f in &self.open.faces {
            let g = self.cfg.gravity[f.axis];
            let acc = -g * self.cfg.beta * (self.t[f.cell] - self.t_buoyancy_ref);
            self.vel[f.axis][f.vel] += dt * acc;
        }
    }

    /// Before the pressure solve: the open faces' implicit law becomes an
    /// effective predicted velocity and a conductance to zero pressure.
    pub(super) fn set_open_faces(&mut self, dt: f64) {
        if self.open.is_empty() {
            return;
        }
        let mut g = vec![0.0; self.mesh.cells()];
        for (n, f) in self.open.faces.iter().enumerate() {
            let sgn = f.outward();
            let u_star = sgn * self.vel[f.axis][f.vel];
            let (r, pj) = self.open.law(f, self.open_speed[n], u_star, self.cfg.rho);
            let alpha = 1.0 / (1.0 + dt * r / f.dh);
            self.open_alpha[n] = alpha;
            g[f.cell] += f.area * alpha / f.dh;
            self.vel[f.axis][f.vel] = sgn * alpha * (u_star - dt * pj / f.dh);
        }
        self.pressure.set_open_conductance(&g);
    }

    /// After the pressure solve: the open faces' velocity from the cell
    /// pressure behind them.
    pub(super) fn finish_open_faces(&mut self, dt: f64) {
        for (n, f) in self.open.faces.iter().enumerate() {
            let sgn = f.outward();
            let u_out =
                sgn * self.vel[f.axis][f.vel] + self.open_alpha[n] * dt * self.p[f.cell] / f.dh;
            self.vel[f.axis][f.vel] = sgn * u_out;
            self.open_speed[n] = 0.5 * (self.open_speed[n] + u_out.abs());
        }
    }
}
