//! Part of the former single-file `solver.rs`; no behaviour change.

use super::*;

impl FlowSolver {
    /// Advances one step of `dt` seconds.
    pub fn step(&mut self, dt: f64) -> StepInfo {
        self.tick_films();
        let old_t = self.t.clone();
        let old_vel = self.vel.clone();
        self.update_drag_rate();
        self.advance_temperature(dt);
        // In a closed box a uniform temperature offset is a pure pressure
        // gradient, so the Boussinesq term uses the volume mean as reference.
        self.t_buoyancy_ref = self.cfg.t_ref.unwrap_or_else(|| self.mean_temperature());
        let rhs: [Vec<f64>; 3] = std::array::from_fn(|c| self.momentum_rhs(c, dt));
        for (c, r) in rhs.iter().enumerate() {
            self.diffuse_velocity(c, r, dt);
        }
        self.predict_open_faces(dt);
        let iters = self.project(dt);
        self.time += dt;
        let max_accel = (0..3)
            .flat_map(|c| {
                self.vel[c]
                    .iter()
                    .zip(&old_vel[c])
                    .map(|(a, b)| (a - b).abs() / dt)
            })
            .fold(0.0, f64::max);
        let max_dtdt = self
            .t
            .iter()
            .zip(&old_t)
            .map(|(a, b)| (a - b).abs() / dt)
            .fold(0.0, f64::max);
        StepInfo {
            dt,
            max_accel,
            max_dtdt,
            pressure_iterations: iters,
        }
    }

    // ---- momentum ----------------------------------------------------

    /// Convection (negative) plus buoyancy of velocity component `c`, at the
    /// interior faces. Zero on the faces of the walls.
    pub(super) fn momentum_rhs(&self, c: usize, dt: f64) -> Vec<f64> {
        let m = &self.mesh;
        let mut out = vec![0.0; m.len(c)];
        let d = m.dims(c);
        let u = &self.vel;
        let sch = self.cfg.scheme;
        for_planes(&mut out, d[0] * d[1], |k, plane| {
            for j in 0..d[1] {
                for i in 0..d[0] {
                    let ix = [i, j, k];
                    if ix[c] == 0 || ix[c] == m.n[c] || self.open.afrac[c][m.idx(c, ix)] == 0.0 {
                        continue;
                    }
                    let mut conv = 0.0;
                    for b in 0..3 {
                        let (flux_lo, flux_hi, width);
                        if b == c {
                            let s = ix[c];
                            width = 0.5 * (m.dx[c][s - 1] + m.dx[c][s]);
                            let at = |q: usize| -> Sample {
                                (m.edges[c][q], u[c][m.idx(c, with(ix, c, q))])
                            };
                            let nb = |q: isize| -> Option<Sample> {
                                (q >= 0 && q <= m.n[c] as isize).then(|| at(q as usize))
                            };
                            let u_lo = 0.5 * (at(s - 1).1 + at(s).1);
                            let u_hi = 0.5 * (at(s).1 + at(s + 1).1);
                            let s = s as isize;
                            let phi_lo = face_value(
                                sch,
                                m.centre[c][(s - 1) as usize],
                                nb(s - 2),
                                nb(s - 1).unwrap(),
                                nb(s).unwrap(),
                                nb(s + 1),
                                u_lo > 0.0,
                            );
                            let phi_hi = face_value(
                                sch,
                                m.centre[c][s as usize],
                                nb(s - 1),
                                nb(s).unwrap(),
                                nb(s + 1).unwrap(),
                                nb(s + 2),
                                u_hi > 0.0,
                            );
                            flux_lo = u_lo * phi_lo;
                            flux_hi = u_hi * phi_hi;
                        } else {
                            let s = ix[b];
                            width = m.dx[b][s];
                            let flux_at = |e: usize| -> f64 {
                                if e == 0 || e == m.n[b] {
                                    return self.open_transverse_flux(c, b, e, ix);
                                }
                                // advecting velocity u_b at b-edge e, c-edge ix[c]
                                let (lo, hi) = (ix[c] - 1, ix[c]);
                                let w_lo = m.dx[c][hi] / (m.dx[c][lo] + m.dx[c][hi]);
                                let mut ia = with(ix, b, e);
                                ia[c] = lo;
                                let mut ib = ia;
                                ib[c] = hi;
                                let (va, vb) = (m.idx(b, ia), m.idx(b, ib));
                                let ub = w_lo * u[b][va] * self.open.afrac[b][va]
                                    + (1.0 - w_lo) * u[b][vb] * self.open.afrac[b][vb];
                                let at = |q: usize| -> Sample {
                                    (m.centre[b][q], u[c][m.idx(c, with(ix, b, q))])
                                };
                                let ll = (e >= 2).then(|| at(e - 2));
                                let uu = (e + 1 < m.n[b]).then(|| at(e + 1));
                                let phi = face_value(
                                    sch,
                                    m.edges[b][e],
                                    ll,
                                    at(e - 1),
                                    at(e),
                                    uu,
                                    ub > 0.0,
                                );
                                ub * phi
                            };
                            flux_lo = flux_at(s);
                            flux_hi = flux_at(s + 1);
                        }
                        conv += (flux_hi - flux_lo) / width;
                    }
                    // buoyancy: -g beta (T - Tref), T averaged to the face
                    let (lo, hi) = (with(ix, c, ix[c] - 1), ix);
                    let w_lo = m.dx[c][ix[c]] / (m.dx[c][ix[c] - 1] + m.dx[c][ix[c]]);
                    let tf = w_lo * self.t[m.cell(lo)] + (1.0 - w_lo) * self.t[m.cell(hi)];
                    let buoy = -self.cfg.gravity[c] * self.cfg.beta * (tf - self.t_buoyancy_ref);
                    plane[j * d[0] + i] = -conv + buoy;
                }
            }
        });
        self.add_interior_fans(c, dt, &mut out);
        out
    }

    /// The pressure jump of the fans inside the domain as a momentum source
    /// on velocity component `c`: the intercept `sign p_max / (rho width)` of
    /// the curve. Its slope is the implicit drag of [`Self::add_fan_drag_rate`].
    pub(super) fn add_interior_fans(&self, c: usize, _dt: f64, out: &mut [f64]) {
        for fan in self.cfg.interior_fans.iter().filter(|f| f.axis == c) {
            let Some(ff) = fan.resolve(&self.mesh) else {
                continue;
            };
            if fan.free_flow_m3s <= 0.0 || fan.max_pressure_pa <= 0.0 {
                continue;
            }
            let a0 = fan.sign * fan.max_pressure_pa / self.cfg.rho / ff.width;
            for &(id, _) in &ff.faces {
                if self.open.afrac[c][id] != 0.0 {
                    out[id] += a0;
                }
            }
        }
    }

    /// Flow through fan `i` of [`FlowConfig::interior_fans`] along its
    /// blowing direction, m3/s (negative = backwards), and the pressure the
    /// curve gives at that flow, Pa. `None` for a fan that does not fit the
    /// grid.
    pub fn interior_fan_state(&self, i: usize) -> Option<(f64, f64)> {
        let fan = self.cfg.interior_fans.get(i)?;
        let ff = fan.resolve(&self.mesh)?;
        let q: f64 = ff
            .faces
            .iter()
            .map(|&(id, a)| self.vel[fan.axis][id] * a)
            .sum::<f64>()
            * fan.sign;
        let p = fan.max_pressure_pa * (1.0 - q / fan.free_flow_m3s);
        Some((q, p))
    }

    /// Solves `u/dt - nu L u = u_old/dt + rhs` by Gauss-Seidel.
    pub(super) fn diffuse_velocity(&mut self, c: usize, rhs: &[f64], dt: f64) {
        let m = &self.mesh;
        let d = m.dims(c);
        let nu = self.cfg.nu;
        let (nu_t, wall_nu) = (self.nu_t.as_deref(), self.wall_nu.as_deref());
        let nu_cell = |cell: [usize; 3]| nu + nu_t.map_or(0.0, |v| v[m.cell(cell)]);
        let old = self.vel[c].clone();
        let rhs_total: Vec<f64> = old.iter().zip(rhs).map(|(o, r)| o / dt + r).collect();
        for _ in 0..200 {
            let mut change: f64 = 0.0;
            let mut scale: f64 = 1e-30;
            for k in 0..d[2] {
                for j in 0..d[1] {
                    for i in 0..d[0] {
                        let ix = [i, j, k];
                        if ix[c] == 0 || ix[c] == m.n[c] || self.open.afrac[c][m.idx(c, ix)] == 0.0
                        {
                            continue;
                        }
                        let id = m.idx(c, ix);
                        let (mut a_sum, mut a_nb) = (self.drag_rate_at(c, id), 0.0);
                        for b in 0..3 {
                            let s = ix[b];
                            if b == c {
                                let w = 0.5 * (m.dx[c][s - 1] + m.dx[c][s]);
                                let nu_lo = nu_cell(with(ix, c, s - 1));
                                let nu_hi = nu_cell(ix);
                                let (cl, cu) =
                                    (nu_lo / (m.dx[c][s - 1] * w), nu_hi / (m.dx[c][s] * w));
                                a_sum += cl + cu;
                                a_nb += cl * self.vel[c][m.idx(c, with(ix, c, s - 1))]
                                    + cu * self.vel[c][m.idx(c, with(ix, c, s + 1))];
                            } else {
                                let w = m.dx[b][s];
                                // the two cells beside this sample along c
                                let side = |t: usize| {
                                    [
                                        with(with(ix, b, t), c, ix[c] - 1),
                                        with(with(ix, b, t), c, ix[c]),
                                    ]
                                };
                                let nu_here = {
                                    let [a, a2] = side(s);
                                    0.5 * (nu_cell(a) + nu_cell(a2))
                                };
                                for upper in [false, true] {
                                    let face = 2 * b + upper as usize;
                                    if (!upper && s == 0) || (upper && s + 1 == m.n[b]) {
                                        let bc = self.cfg.faces[face];
                                        if !bc.slip {
                                            let closed = 1.0 - self.open_share(b, upper, ix, c);
                                            let nu_w = wall_value(wall_nu, m, &side(s), face)
                                                .unwrap_or(nu);
                                            let cw = closed * nu_w / (0.5 * w * w);
                                            a_sum += cw;
                                            a_nb += cw * bc.wall_velocity[c];
                                        }
                                    } else {
                                        let q = if upper { s + 1 } else { s - 1 };
                                        let nbr = m.idx(c, with(ix, b, q));
                                        if self.open.afrac[c][nbr] == 0.0 {
                                            // a solid next door: no-slip wall half a cell away
                                            let nu_w = wall_value(wall_nu, m, &side(s), face)
                                                .unwrap_or(nu);
                                            a_sum += nu_w / (0.5 * w * w);
                                        } else {
                                            let dist = (m.centre[b][q] - m.centre[b][s]).abs();
                                            let nu_there = {
                                                let [a, a2] = side(q);
                                                0.5 * (nu_cell(a) + nu_cell(a2))
                                            };
                                            let cn = harmonic(nu_here, nu_there) / (dist * w);
                                            a_sum += cn;
                                            a_nb += cn * self.vel[c][nbr];
                                        }
                                    }
                                }
                            }
                        }
                        let new = (rhs_total[id] + a_nb) / (1.0 / dt + a_sum);
                        change = change.max((new - self.vel[c][id]).abs());
                        scale = scale.max(new.abs());
                        self.vel[c][id] = new;
                    }
                }
            }
            if change <= 1e-12 * scale {
                break;
            }
        }
    }

    // ---- pressure projection -------------------------------------------

    pub(super) fn project(&mut self, dt: f64) -> usize {
        // Porous drag acts inside the projection: the velocity correction of
        // a face is dt / (1 + dt d) times the pressure gradient, so a steady
        // state balances the drag exactly, however large dt d is.
        let porous = self.drag_cell.is_some() || !self.cfg.interior_fans.is_empty();
        if porous {
            let m = &self.mesh;
            let coupling: [Vec<f64>; 3] = std::array::from_fn(|a| {
                self.open.afrac[a]
                    .iter()
                    .zip(&self.drag_rate[a])
                    .map(|(af, d)| af / (1.0 + dt * d))
                    .collect()
            });
            self.pressure.set_coupling(m, &coupling);
        }
        self.set_open_faces(dt);
        let m = &self.mesh;
        let af = &self.open.afrac;
        let mut b = vec![0.0; m.cells()];
        let vel = &self.vel;
        for_planes(&mut b, m.n[0] * m.n[1], |k, plane| {
            for j in 0..m.n[1] {
                for i in 0..m.n[0] {
                    let ix = [i, j, k];
                    let mut net = 0.0;
                    for a in 0..3 {
                        let (hi, lo) = (m.idx(a, with(ix, a, ix[a] + 1)), m.idx(a, ix));
                        net += (vel[a][hi] * af[a][hi] - vel[a][lo] * af[a][lo]) * m.area(a, ix);
                    }
                    plane[j * m.n[0] + i] = -net / dt;
                }
            }
        });
        let iters = self
            .pressure
            .solve(&b, &mut self.p, self.cfg.pressure_tol, 200);
        let (p, drag) = (&self.p, &self.drag_rate);
        for a in 0..3 {
            let d = m.dims(a);
            for_planes(&mut self.vel[a], d[0] * d[1], |k, plane| {
                for j in 0..d[1] {
                    for i in 0..d[0] {
                        let ix = [i, j, k];
                        if ix[a] == 0 || ix[a] == m.n[a] || af[a][m.idx(a, ix)] == 0.0 {
                            continue;
                        }
                        let lo = with(ix, a, ix[a] - 1);
                        let dist = m.centre[a][ix[a]] - m.centre[a][ix[a] - 1];
                        let g = if porous {
                            1.0 / (1.0 + dt * drag[a][m.idx(a, ix)])
                        } else {
                            1.0
                        };
                        plane[j * d[0] + i] -= g * dt * (p[m.cell(ix)] - p[m.cell(lo)]) / dist;
                    }
                }
            });
        }
        self.finish_open_faces(dt);
        iters
    }

    // ---- porous drag -------------------------------------------------
}
