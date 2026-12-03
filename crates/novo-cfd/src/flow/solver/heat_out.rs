//! Part of the former single-file `solver.rs`; no behaviour change.

use super::*;

impl FlowSolver {
    /// Heat leaving through the thermal wall conditions of domain face
    /// `face` (index of [`Face`]), W; positive = out of the domain.
    pub fn wall_heat_w(&self, face: usize) -> f64 {
        let m = &self.mesh;
        let (a, upper) = (face / 2, face % 2 == 1);
        let (b, c) = super::super::mesh::other_axes(a);
        let bc = self.cfg.faces[face].thermal;
        let mut sum = 0.0;
        for kc in 0..m.n[c] {
            for jb in 0..m.n[b] {
                let mut ix = [0; 3];
                ix[a] = if upper { m.n[a] - 1 } else { 0 };
                ix[b] = jb;
                ix[c] = kc;
                let edge = if upper { m.n[a] } else { 0 };
                let mut closed = 1.0 - self.open.afrac[a][m.idx(a, with(ix, a, edge))];
                if face == 4 {
                    closed *= self.rear_bare(ix[0], ix[1]);
                }
                let id = m.cell(ix);
                let (t, k) = (self.t[id], self.k_cell[id]);
                let half = 0.5 * m.dx[a][ix[a]];
                let g = match bc {
                    ThermalBc::Adiabatic => 0.0,
                    ThermalBc::Fixed(tw) => k / half * (t - tw),
                    ThermalBc::Convective { h, t_out } => (t - t_out) / (half / k + 1.0 / h),
                    ThermalBc::Overall { u, t_out } => u * (t - t_out),
                };
                sum += closed * g * m.area(a, ix);
            }
        }
        if let Some(r) = &self.rad_load {
            sum += r.wall_out_w[face];
        }
        if face == 4
            && let (Some(sh), Some(pl)) = (&self.sheet, &self.cfg.plate)
        {
            sum +=
                sh.t.iter()
                    .zip(&sh.geo.area)
                    .map(|(t, a)| pl.u_out * a * (t - pl.t_out))
                    .sum::<f64>();
        }
        sum
    }

    /// Share of the rear face above column (`i`, `j`) that the plate sheet
    /// does not cover (1 without a sheet).
    pub(super) fn rear_bare(&self, i: usize, j: usize) -> f64 {
        self.cfg
            .plate
            .as_ref()
            .map_or(1.0, |p| 1.0 - p.cover[i + self.mesh.n[0] * j])
    }

    /// Inner surface temperature of domain face `face` (index of [`Face`]) in every cell of
    /// that face, degrees C, from the air next to it and the face's thermal condition: through
    /// an overall coefficient the wall's heat flux is `u (t_air - t_out)` and the inner film
    /// `h_in` (W/m2K, the shell's inner film) takes its share of it. Layout: faces on x run
    /// `j + ny * k`, on y `i + nx * k`, on z `i + nx * j`. NaN where the face is not a closed
    /// wall of air: an opening, a solid standing on it, or the rear face under the plate.
    /// `material` is the cell material (0 = air). `stack` is `(u, h_in, t_out)` of the wall panel
    /// from the shell model (panel coefficient, inner film, outside air); with an overall
    /// condition and no `stack` (a face that gives off no heat) it reads the air.
    pub fn wall_surface_temps(
        &self,
        face: usize,
        stack: Option<(f64, f64, f64)>,
        material: &[u16],
    ) -> Vec<f32> {
        self.wall_surface_temps_both(face, stack.map(|(u, h, t)| (u, h, f64::NAN, t)), material)
            .0
    }

    /// Inner and outer surface temperature of face `face`, see [`FlowSolver::wall_surface_temps`].
    /// `stack` is `(u, h_in, h_out, t_out)`: the outer surface sits `u (t_air - t_out) / h_out`
    /// above the outside air. Without a stack, or on a wall with another thermal condition, the
    /// outer surface reads the same as the inner one.
    pub fn wall_surface_temps_both(
        &self,
        face: usize,
        stack: Option<(f64, f64, f64, f64)>,
        material: &[u16],
    ) -> (Vec<f32>, Vec<f32>) {
        let m = &self.mesh;
        let (a, upper) = (face / 2, face % 2 == 1);
        let (b, c) = super::super::mesh::other_axes(a);
        let bc = self.cfg.faces[face].thermal;
        let mut out = vec![f32::NAN; m.n[b] * m.n[c]];
        let mut outer = out.clone();
        for kc in 0..m.n[c] {
            for jb in 0..m.n[b] {
                let mut ix = [0; 3];
                ix[a] = if upper { m.n[a] - 1 } else { 0 };
                ix[b] = jb;
                ix[c] = kc;
                let edge = if upper { m.n[a] } else { 0 };
                let open = self.open.afrac[a][m.idx(a, with(ix, a, edge))];
                let bare = if face == 4 {
                    self.rear_bare(ix[0], ix[1])
                } else {
                    1.0
                };
                let id = m.cell(ix);
                if open > 0.5 || bare < 0.5 || material.get(id).is_some_and(|&mt| mt != 0) {
                    continue;
                }
                let (t, k) = (self.t[id], self.k_cell[id]);
                let half = 0.5 * m.dx[a][ix[a]];
                let mut outside = None;
                let surface = match bc {
                    ThermalBc::Adiabatic => t,
                    ThermalBc::Fixed(tw) => tw,
                    ThermalBc::Convective { h, t_out } => {
                        let q = (t - t_out) / (half / k + 1.0 / h);
                        t - q * half / k
                    }
                    ThermalBc::Overall { .. } => match stack {
                        Some((u, h_in, h_out, t_out)) => {
                            if h_out.is_finite() {
                                outside = Some(t_out + u * (t - t_out) / h_out.max(u * 1.05));
                            }
                            t - u * (t - t_out) / h_in.max(u * 1.05)
                        }
                        None => t,
                    },
                };
                out[jb + m.n[b] * kc] = surface as f32;
                outer[jb + m.n[b] * kc] = outside.unwrap_or(surface) as f32;
            }
        }
        (out, outer)
    }

    /// Heat carried out through the openings relative to `t_ref`, W.
    pub fn open_heat_out_w(&self, t_ref: f64) -> f64 {
        let rho_cp = self.cfg.conductivity / self.cfg.alpha;
        self.open
            .faces
            .iter()
            .map(|f| {
                let u = f.outward() * self.vel[f.axis][f.vel];
                let tb = if u < 0.0 {
                    self.t_in[f.patch]
                } else {
                    self.t[f.cell]
                };
                rho_cp * u * f.area * (tb - t_ref)
            })
            .sum()
    }

    /// Heat stored in the grid relative to `t_ref`, J.
    pub fn stored_heat_j(&self, t_ref: f64) -> f64 {
        let m = &self.mesh;
        let mut sum = 0.0;
        for k in 0..m.n[2] {
            for j in 0..m.n[1] {
                for i in 0..m.n[0] {
                    let ix = [i, j, k];
                    let id = m.cell(ix);
                    sum += self.c_cell[id] * m.volume(ix) * (self.t[id] - t_ref);
                }
            }
        }
        if let (Some(sh), Some(pl)) = (&self.sheet, &self.cfg.plate) {
            sum +=
                sh.t.iter()
                    .zip(&sh.geo.area)
                    .map(|(t, a)| pl.cap * a * (t - t_ref))
                    .sum::<f64>();
        }
        sum
    }

    /// Volume flow out through patch `patch`, m3/s (negative = in).
    pub fn patch_flow_m3s(&self, patch: usize) -> f64 {
        self.open
            .faces
            .iter()
            .filter(|f| f.patch == patch)
            .map(|f| f.outward() * self.vel[f.axis][f.vel] * f.area)
            .sum()
    }

    /// Enthalpy carried out through all openings, W, relative to 0 degrees C
    /// (the net mass flow is zero at steady state, so the zero is
    /// immaterial there). Air going in carries its inflow temperature.
    pub fn open_enthalpy_out_w(&self) -> f64 {
        let rho_cp = self.cfg.conductivity / self.cfg.alpha;
        self.open
            .faces
            .iter()
            .map(|f| {
                let u = f.outward() * self.vel[f.axis][f.vel];
                let tb = if u < 0.0 {
                    self.t_in[f.patch]
                } else {
                    self.t[f.cell]
                };
                rho_cp * u * f.area * tb
            })
            .sum()
    }

    // ---- energy --------------------------------------------------------
}
