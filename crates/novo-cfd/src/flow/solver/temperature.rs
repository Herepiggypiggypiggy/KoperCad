//! Part of the former single-file `solver.rs`; no behaviour change.

use super::*;

impl FlowSolver {
    pub(super) fn advance_temperature(&mut self, dt: f64) {
        let m = &self.mesh;
        let sch = self.cfg.scheme;
        let n = m.n;
        let mut rhs = vec![0.0; m.cells()];
        for k in 0..n[2] {
            for j in 0..n[1] {
                for i in 0..n[0] {
                    let ix = [i, j, k];
                    let mut conv = 0.0;
                    for a in 0..3 {
                        let face = |e: usize| -> f64 {
                            if e == 0 || e == n[a] {
                                return self.open_enthalpy_flux(a, e, ix);
                            }
                            let v = m.idx(a, with(ix, a, e));
                            let ua = self.vel[a][v];
                            if ua == 0.0 {
                                return 0.0;
                            }
                            let at = |q: usize| -> Sample {
                                (m.centre[a][q], self.t[m.cell(with(ix, a, q))])
                            };
                            let ll = (e >= 2).then(|| at(e - 2));
                            let uu = (e + 1 < n[a]).then(|| at(e + 1));
                            self.open.afrac[a][v]
                                * ua
                                * face_value(sch, m.edges[a][e], ll, at(e - 1), at(e), uu, ua > 0.0)
                        };
                        conv += (face(ix[a] + 1) - face(ix[a])) / m.dx[a][ix[a]];
                    }
                    let id = m.cell(ix);
                    rhs[id] = -conv * self.conv_scale[id]
                        + self.heat_scale * self.q_cell[id]
                        + self.q_film[id];
                }
            }
        }
        let old = self.t.clone();
        let plate_old = self.sheet.as_ref().map(|s| s.t.clone());
        let (nu_t, wall_alpha) = (self.nu_t.as_deref(), self.wall_alpha.as_deref());
        let pr_t = self.cfg.prandtl_t;
        // conductivity of a cell with the eddy part added
        let k_eff =
            |id: usize| self.k_cell[id] + nu_t.map_or(0.0, |v| self.c_cell[id] * v[id] / pr_t);
        for _ in 0..200 {
            let mut change: f64 = 0.0;
            let mut scale: f64 = 1e-30;
            for k in 0..n[2] {
                for j in 0..n[1] {
                    for i in 0..n[0] {
                        let ix = [i, j, k];
                        let id = m.cell(ix);
                        let (kc, cc) = (self.k_cell[id], self.c_cell[id]);
                        let (mut a_sum, mut a_nb) = (0.0, 0.0);
                        for a in 0..3 {
                            let s = ix[a];
                            let w = m.dx[a][s];
                            for upper in [false, true] {
                                let face = 2 * a + upper as usize;
                                if (!upper && s == 0) || (upper && s + 1 == n[a]) {
                                    // wall function: replaces kc / cc (alpha) on this face
                                    let a_wall = wall_value(wall_alpha, m, &[ix], face);
                                    let kc = a_wall.map_or(kc, |aw| aw * cc);
                                    // an opening takes its share of the face off the wall
                                    let mut closed = 1.0
                                        - self.open.afrac[a]
                                            [m.idx(a, with(ix, a, if upper { n[a] } else { 0 }))];
                                    if a == 2 && !upper {
                                        closed *= self.rear_bare(i, j);
                                    }
                                    match self.cfg.faces[2 * a + upper as usize].thermal {
                                        ThermalBc::Adiabatic => {}
                                        ThermalBc::Fixed(tw) => {
                                            let cw = closed * kc / (cc * 0.5 * w * w);
                                            a_sum += cw;
                                            a_nb += cw * tw;
                                        }
                                        ThermalBc::Convective { h, t_out } => {
                                            // half cell in series with the film
                                            let r = 0.5 * w / kc + 1.0 / h;
                                            let cw = closed / (cc * r * w);
                                            a_sum += cw;
                                            a_nb += cw * t_out;
                                        }
                                        ThermalBc::Overall { u, t_out } => {
                                            let cw = closed * u / (cc * w);
                                            a_sum += cw;
                                            a_nb += cw * t_out;
                                        }
                                    }
                                } else {
                                    let q = if upper { s + 1 } else { s - 1 };
                                    let dist = (m.centre[a][q] - m.centre[a][s]).abs();
                                    let nb = m.cell(with(ix, a, q));
                                    // one conductance for the face, the same from both
                                    // cells so the heat leaving one enters the other
                                    let (lo, hi) = if upper { (id, nb) } else { (nb, id) };
                                    let (lo_ix, hi_ix) = if upper {
                                        (ix, with(ix, a, q))
                                    } else {
                                        (with(ix, a, q), ix)
                                    };
                                    let mut kf = self.k_face[a][hi];
                                    let (c_lo, c_hi) = (self.c_cell[lo], self.c_cell[hi]);
                                    let (w_lo, w_hi) = (m.dx[a][lo_ix[a]], m.dx[a][hi_ix[a]]);
                                    let wall_lo = wall_value(wall_alpha, m, &[lo_ix], 2 * a + 1);
                                    let wall_hi = wall_value(wall_alpha, m, &[hi_ix], 2 * a);
                                    if let Some(aw) = wall_lo {
                                        kf = dist
                                            / (0.5 * w_lo / (aw * c_lo)
                                                + 0.5 * w_hi / self.k_cell[hi]);
                                    } else if let Some(aw) = wall_hi {
                                        kf = dist
                                            / (0.5 * w_hi / (aw * c_hi)
                                                + 0.5 * w_lo / self.k_cell[lo]);
                                    } else if nu_t.is_some() && !self.film_mask[a][hi] {
                                        let eff = harmonic(k_eff(lo), k_eff(hi));
                                        let mol = harmonic(self.k_cell[lo], self.k_cell[hi]);
                                        kf *= eff / mol;
                                    }
                                    let cn = kf / (cc * dist * w);
                                    a_sum += cn;
                                    a_nb += cn * self.t[nb];
                                }
                            }
                        }
                        if k == 0
                            && let Some(sh) = &self.sheet
                        {
                            let col = i + n[0] * j;
                            let cw = sh.g_col[col] / (cc * m.volume(ix));
                            a_sum += cw;
                            a_nb += cw * sh.t[col];
                        }
                        if let Some(r) = &self.rad_load {
                            let cv = 1.0 / (cc * m.volume(ix));
                            a_sum += r.cell_g[id] * cv;
                            a_nb += r.cell_s[id] * cv;
                        }
                        let new = (old[id] / dt + rhs[id] + a_nb) / (1.0 / dt + a_sum);
                        change = change.max((new - self.t[id]).abs());
                        scale = scale.max(new.abs());
                        self.t[id] = new;
                    }
                }
            }
            if let (Some(sh), Some(pl), Some(po)) = (
                self.sheet.as_mut(),
                self.cfg.plate.as_ref(),
                plate_old.as_ref(),
            ) {
                change = change.max(sheet_sweep(
                    m,
                    sh,
                    pl,
                    &self.t,
                    dt,
                    po,
                    self.rad_load.as_ref(),
                ));
            }
            if change <= 1e-12 * scale {
                break;
            }
        }
    }
}
