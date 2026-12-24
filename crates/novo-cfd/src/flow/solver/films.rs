//! Part of the former single-file `solver.rs`; no behaviour change.

use super::*;

impl FlowSolver {
    /// Counts a step or iteration and refreshes the films every
    /// [`FILM_EVERY`].
    pub(crate) fn tick_films(&mut self) {
        self.tick_radiation();
        if self.cfg.device_length_m.is_empty() {
            return;
        }
        self.film_clock += 1;
        if self.film_clock.is_multiple_of(FILM_EVERY) {
            self.update_device_films();
        }
        self.update_film_reference();
    }

    /// Refreshes the heat the film reference moves from the devices to the
    /// first air cells: the film conducts `h_conv (T_surface - T_ref)`, the
    /// face already carries `h_conv (T_surface - T_air)`, so the cell gets
    /// `h_conv (T_air - T_ref)` more and the device gives the same.
    /// Relaxed halfway between calls; heat is conserved by construction.
    pub(super) fn update_film_reference(&mut self) {
        if self.film_faces.iter().all(|f| f.air_ref.is_none()) {
            return;
        }
        let m = &self.mesh;
        let mut q = vec![0.0; self.q_film.len()];
        for f in self.film_faces.iter().filter(|f| f.air_ref.is_some()) {
            let Some(([a, b], w)) = f.air_ref else {
                continue;
            };
            let t_ref = (1.0 - w) * self.t[a] + w * self.t[b];
            let h = self.cfg.device_film_h[f.slot];
            let h_c = (h - self.film_rad[f.slot]).max(0.0) * self.film_scale[f.slot];
            let hi_ix = m.unindex(f.hi);
            let dev = if f.air == f.hi {
                m.cell(with(hi_ix, f.axis, hi_ix[f.axis] - 1))
            } else {
                f.hi
            };
            let w_k = h_c * m.area(f.axis, hi_ix) * (self.t[f.air] - t_ref);
            q[f.air] += w_k / (self.c_cell[f.air] * m.volume(m.unindex(f.air)));
            q[dev] -= w_k / (self.c_cell[dev] * m.volume(m.unindex(dev)));
        }
        for (old, new) in self.q_film.iter_mut().zip(q) {
            *old = 0.5 * *old + 0.5 * new;
        }
    }

    /// Counts a step or iteration and refreshes the radiative heat on the
    /// first and then every [`RAD_EVERY`].
    pub(super) fn tick_radiation(&mut self) {
        let (Some(plan), Some(state)) = (self.cfg.radiation.clone(), self.rad_state.as_mut())
        else {
            return;
        };
        self.rad_clock += 1;
        if !(self.rad_clock - 1).is_multiple_of(RAD_EVERY) {
            return;
        }
        let walls = std::array::from_fn(|f| match self.cfg.faces[f].thermal {
            ThermalBc::Adiabatic => crate::rad::WallBc::Overall { u: 0.0, t_out: 0.0 },
            ThermalBc::Fixed(tw) => crate::rad::WallBc::Fixed(tw),
            ThermalBc::Convective { h, t_out } => crate::rad::WallBc::Overall { u: h, t_out },
            ThermalBc::Overall { u, t_out } => crate::rad::WallBc::Overall { u, t_out },
        });
        let inp = crate::rad::RadInputs {
            t_c: &self.t,
            sheet_t_c: self.sheet.as_ref().map(|s| s.t.as_slice()),
            walls,
        };
        self.rad_load = Some(plan.update(state, &inp));
    }

    /// Net radiative power of a mesh material (0 = enclosure wall), W;
    /// positive = gives off heat. Zero before the first update.
    pub fn radiation_power_w(&self, material: u16) -> f64 {
        self.rad_load.as_ref().map_or(0.0, |l| l.power_w(material))
    }

    /// Sets the surface film of every device from the present state: the
    /// 2D engine's correlation (natural plus forced convection and
    /// radiation), relaxed halfway as it does.
    pub fn update_device_films(&mut self) {
        for slot in 0..self.cfg.device_length_m.len() {
            let Some((t_dev, t_air, speed)) = self.device_film_state(slot) else {
                continue;
            };
            let exchange = self
                .cfg
                .device_rad_exchange
                .get(slot)
                .copied()
                .flatten()
                .filter(|_| self.cfg.device_emissivity > 0.0);
            let (rad_e, rad_view) = match exchange {
                Some(x) => (x, self.cfg.device_view / 0.5),
                None => (self.cfg.device_emissivity, self.cfg.device_view),
            };
            let h = novo_thermal::device_h(
                self.cfg.device_length_m[slot],
                t_dev,
                t_air,
                speed,
                rad_e,
                rad_view,
            );
            let old = self.cfg.device_film_h.get(slot).copied().unwrap_or(h);
            // radiation share of the film (the 2D engine's linearisation)
            let tf = 0.5 * (t_dev + t_air) + 273.15;
            let h_rad = 4.0 * rad_e * 5.670_374e-8 * tf.powi(3) * rad_view;
            self.set_device_film_split(slot, 0.5 * old + 0.5 * h, h_rad);
        }
    }

    /// Sets the film coefficient of device `slot`, W/m2K, on every face it
    /// shares with air (see [`FlowConfig::device_film_h`]).
    pub fn set_device_film(&mut self, slot: usize, h: f64) {
        self.set_device_film_split(slot, h, 0.0);
    }

    /// As [`FlowSolver::set_device_film`], with `h_rad` of `h` being radiation.
    pub fn set_device_film_split(&mut self, slot: usize, h: f64, h_rad: f64) {
        if let Some(v) = self.cfg.device_film_h.get_mut(slot) {
            *v = h.max(1e-3);
        }
        if let Some(v) = self.film_rad.get_mut(slot) {
            *v = h_rad.clamp(0.0, 0.9 * h.max(1e-3));
        }
        let h_rad = self.film_rad.get(slot).copied().unwrap_or(0.0);
        for f in self.film_faces.iter().filter(|f| f.slot == slot) {
            let g = if f.air_ref.is_some() {
                h.max(1e-3)
            } else {
                film_conductance(h.max(1e-3), h_rad, f.y_air, self.cfg.conductivity)
            } * self.film_scale[slot];
            self.k_face[f.axis][f.hi] = f.dist / (f.r_dev + 1.0 / g);
        }
    }

    /// One Gauss-Seidel sweep of the plate sheet against the present cell
    /// temperatures, implicit over `dt` from the temperatures `po` at its
    /// start; returns the largest change, K.
    pub(crate) fn sheet_sweep(&mut self, dt: f64, po: &[f64]) -> f64 {
        match (self.sheet.as_mut(), self.cfg.plate.as_ref()) {
            (Some(sh), Some(pl)) => {
                sheet_sweep(&self.mesh, sh, pl, &self.t, dt, po, self.rad_load.as_ref())
            }
            _ => 0.0,
        }
    }

    /// Steady path: the sheet follows the cells over the pseudo step `dt`
    /// (a few sweeps; its capacity is small, so it is nearly algebraic).
    pub(crate) fn advance_sheet_pseudo(&mut self, dt: f64) {
        let Some(po) = self.sheet.as_ref().map(|s| s.t.clone()) else {
            return;
        };
        for _ in 0..20 {
            if self.sheet_sweep(dt, &po) < 1e-9 {
                break;
            }
        }
    }

    /// Plate sheet constants for the steady assembly: exchange with the cell
    /// in front of column (`i`, `j`), W/K, and the plate temperature there.
    pub(crate) fn sheet_coupling(&self, i: usize, j: usize) -> Option<(f64, f64)> {
        let sh = self.sheet.as_ref()?;
        let c = i + self.mesh.n[0] * j;
        Some((sh.g_col[c], sh.t[c]))
    }

    /// Mean temperature of device `slot` (weighted by its volume share),
    /// the mean of the air cells touching it and their mean speed, m/s; for
    /// the surface film. `None` without films or when it touches no air.
    pub fn device_film_state(&self, slot: usize) -> Option<(f64, f64, f64)> {
        let md = self.cfg.medium.as_ref()?;
        let m = &self.mesh;
        let (mut t_air, mut speed, mut w_air) = (0.0, 0.0, 0.0);
        let mut seen = std::collections::HashSet::new();
        for f in self.film_faces.iter().filter(|f| f.slot == slot) {
            if seen.insert(f.air) {
                // the film correlation is defined against the air outside the
                // boundary layer: read it at the reference distance
                t_air += match f.air_ref {
                    Some(([a, b], w)) => (1.0 - w) * self.t[a] + w * self.t[b],
                    None => self.t[f.air],
                };
                speed += self.cell_speed(f.air);
                w_air += 1.0;
            }
        }
        if w_air == 0.0 {
            return None;
        }
        let (mut tv, mut v) = (0.0, 0.0);
        for (id, s) in md.dev_slot.iter().enumerate() {
            if *s as usize == slot {
                let ix = m.unindex(id);
                let w = md.dev_frac[id] * m.volume(ix);
                tv += w * self.t[id];
                v += w;
            }
        }
        (v > 0.0).then_some((tv / v, t_air / w_air, speed / w_air))
    }

    /// Area of the faces between device `slot` and air that carry its film, m2.
    pub fn device_film_area_m2(&self, slot: usize) -> f64 {
        self.film_faces
            .iter()
            .filter(|f| f.slot == slot)
            .map(|f| self.mesh.area(f.axis, self.mesh.unindex(f.hi)))
            .sum()
    }

    /// Heat from device `slot` into the air through its film faces, W.
    pub fn device_film_w(&self, slot: usize) -> f64 {
        let m = &self.mesh;
        self.film_faces
            .iter()
            .filter(|f| f.slot == slot)
            .map(|f| {
                let hi_ix = m.unindex(f.hi);
                let dev = if f.air == f.hi {
                    m.cell(with(hi_ix, f.axis, hi_ix[f.axis] - 1))
                } else {
                    f.hi
                };
                self.k_face[f.axis][f.hi] / f.dist
                    * m.area(f.axis, hi_ix)
                    * (self.t[dev] - self.t[f.air])
            })
            .sum()
    }
}
