//! Part of the former single-file `solver.rs`; no behaviour change.

use super::*;

impl FlowSolver {
    pub fn new(mesh: Mesh, cfg: FlowConfig, t_init: f64) -> FlowSolver {
        let vel = std::array::from_fn(|c| vec![0.0; mesh.len(c)]);
        let cells = mesh.cells();
        let mut open = OpenSet::resolve(&mesh, &cfg.openings);
        let rho_cp_air = cfg.conductivity / cfg.alpha;
        let (c_cell, k_cell, conv_scale, mut q_cell) = match &cfg.medium {
            Some(md) => {
                assert_eq!(md.cells(), cells, "medium and mesh differ in size");
                md.block_faces(&mesh, &mut open.afrac);
                let c: Vec<f64> = (0..cells).map(|i| md.cell_rho_cp(i, rho_cp_air)).collect();
                let k: Vec<f64> = (0..cells).map(|i| md.cell_k(i, cfg.conductivity)).collect();
                let sc = c.iter().map(|c| rho_cp_air / c).collect();
                let q = (0..cells).map(|i| md.heat_w_m3(i) / c[i]).collect();
                (c, k, sc, q)
            }
            None => (
                vec![rho_cp_air; cells],
                vec![cfg.conductivity; cells],
                vec![1.0; cells],
                vec![0.0; cells],
            ),
        };
        if let Some(h) = &cfg.heat_source {
            for (q, h) in q_cell.iter_mut().zip(h) {
                *q += h;
            }
        }
        let k_face = std::array::from_fn(|a| {
            let mut kf = vec![0.0; cells];
            for k in 0..mesh.n[2] {
                for j in 0..mesh.n[1] {
                    for i in 0..mesh.n[0] {
                        let ix = [i, j, k];
                        if ix[a] == 0 {
                            continue;
                        }
                        let (dl, du) = (0.5 * mesh.dx[a][ix[a] - 1], 0.5 * mesh.dx[a][ix[a]]);
                        let kl = k_cell[mesh.cell(with(ix, a, ix[a] - 1))];
                        let ku = k_cell[mesh.cell(ix)];
                        kf[mesh.cell(ix)] = (dl + du) / (dl / kl + du / ku);
                    }
                }
            }
            kf
        });
        let mut k_face = k_face;
        let cfg_film_len = cfg.device_film_h.len();
        let mut film_faces = Vec::new();
        let mut film_scale = Vec::new();
        if let Some(md) = cfg
            .medium
            .as_ref()
            .filter(|_| !cfg.device_film_h.is_empty())
        {
            for a in 0..3 {
                for k in 0..mesh.n[2] {
                    for j in 0..mesh.n[1] {
                        for i in 0..mesh.n[0] {
                            let hi_ix = [i, j, k];
                            if hi_ix[a] == 0 {
                                continue;
                            }
                            let (lo, hi) =
                                (mesh.cell(with(hi_ix, a, hi_ix[a] - 1)), mesh.cell(hi_ix));
                            let dev_is_lo = md.dev_frac[lo] >= 0.5 && md.fluid_frac[hi] >= 0.5;
                            let dev_is_hi = md.dev_frac[hi] >= 0.5 && md.fluid_frac[lo] >= 0.5;
                            if !dev_is_lo && !dev_is_hi {
                                continue;
                            }
                            let (dc, dix) = if dev_is_lo {
                                (lo, with(hi_ix, a, hi_ix[a] - 1))
                            } else {
                                (hi, hi_ix)
                            };
                            let slot = md.dev_slot[dc] as usize;
                            if slot >= cfg.device_film_h.len() {
                                continue;
                            }
                            let air_ix = if dev_is_lo {
                                hi_ix
                            } else {
                                with(hi_ix, a, hi_ix[a] - 1)
                            };
                            let y_air_f = 0.5 * mesh.dx[a][air_ix[a]];
                            film_faces.push(FilmFace {
                                air_ref: film_reference(
                                    &mesh,
                                    md,
                                    air_ix,
                                    a,
                                    if dev_is_lo { 1 } else { -1 },
                                    y_air_f,
                                    FILM_REF_M,
                                ),
                                axis: a,
                                hi,
                                dist: mesh.centre[a][hi_ix[a]] - mesh.centre[a][hi_ix[a] - 1],
                                r_dev: 0.5 * mesh.dx[a][dix[a]] / k_cell[dc],
                                slot,
                                air: if dev_is_lo { hi } else { lo },
                                y_air: 0.5
                                    * mesh.dx[a][if dev_is_lo { hi_ix[a] } else { hi_ix[a] - 1 }],
                            });
                        }
                    }
                }
            }
            let mut stair = vec![0.0; cfg.device_film_h.len()];
            for f in &film_faces {
                stair[f.slot] += mesh.area(f.axis, mesh.unindex(f.hi));
            }
            film_scale = stair
                .iter()
                .enumerate()
                .map(|(i, a)| match cfg.device_exposed_m2.get(i) {
                    Some(t) if *t > 0.0 && *a > 0.0 => t / a,
                    _ => 1.0,
                })
                .collect();
            for f in &film_faces {
                let h = cfg.device_film_h[f.slot];
                let g = if f.air_ref.is_some() {
                    h
                } else {
                    film_conductance(h, 0.0, f.y_air, cfg.conductivity)
                };
                k_face[f.axis][f.hi] = f.dist / (f.r_dev + 1.0 / (g * film_scale[f.slot]));
            }
        }
        let mut film_mask: [Vec<bool>; 3] = std::array::from_fn(|_| vec![false; cells]);
        for f in &film_faces {
            film_mask[f.axis][f.hi] = true;
        }
        let sheet = cfg.plate.as_ref().map(|pl| {
            let geo = SheetGeometry::new(
                pl,
                &mesh.dx[0],
                &mesh.dx[1],
                &mesh.centre[0],
                &mesh.centre[1],
            );
            let cols = geo.area.len();
            let mut g_col = vec![0.0; cols];
            let mut g_contact = vec![0.0; cols];
            // contact area of each device: grid steps against the true foot
            let mut base = vec![0.0; cfg.device_contact_m2.len()];
            if let Some(md) = cfg.medium.as_ref() {
                for c in 0..cols {
                    let slot = md.dev_slot[mesh.cell([c % geo.nx, c / geo.nx, 0])] as usize;
                    if slot < base.len() {
                        base[slot] += geo.area[c];
                    }
                }
            }
            for c in 0..cols {
                let id = mesh.cell([c % geo.nx, c / geo.nx, 0]);
                let fluid = cfg.medium.as_ref().map_or(1.0, |md| md.fluid_frac[id]);
                let slot = cfg
                    .medium
                    .as_ref()
                    .map_or(usize::MAX, |md| md.dev_slot[id] as usize);
                let scale = match (cfg.device_contact_m2.get(slot), base.get(slot)) {
                    (Some(t), Some(b)) if *t > 0.0 && *b > 0.0 => t / b,
                    _ => 1.0,
                };
                g_contact[c] = geo.area[c] * pl.h_contact * (1.0 - fluid) * scale;
                g_col[c] = g_contact[c] + geo.area[c] * pl.h_air * fluid;
            }
            Sheet {
                geo,
                t: vec![t_init; cols],
                g_col,
                g_contact,
            }
        });
        let drag_cell = cfg
            .medium
            .as_ref()
            .filter(|md| md.has_drag())
            .map(|md| md.drag.clone());
        let has_drag = drag_cell.is_some() || !cfg.interior_fans.is_empty();
        let drag_rate = std::array::from_fn(|c| vec![0.0; if has_drag { mesh.len(c) } else { 0 }]);
        let pressure = PressureSolver::with_openness(&mesh, Some(&open.afrac));
        let t_in = cfg
            .openings
            .iter()
            .map(|p| p.inflow_c.unwrap_or(cfg.t_ref.unwrap_or(t_init)))
            .collect();
        let nf = open.faces.len();
        FlowSolver {
            open,
            open_speed: vec![0.0; nf],
            open_alpha: vec![1.0; nf],
            t_in,
            c_cell,
            k_cell,
            k_face,
            conv_scale,
            q_cell,
            q_film: vec![0.0; cells],
            drag_cell,
            drag_rate,
            sheet,
            film_faces,
            film_mask,
            film_scale,
            film_clock: 0,
            film_rad: vec![0.0; cfg_film_len],
            rad_state: cfg.radiation.as_ref().map(|p| p.state()),
            rad_load: None,
            rad_clock: 0,
            vel,
            p: vec![0.0; cells],
            t: vec![t_init; cells],
            time: 0.0,
            heat_scale: 1.0,
            nu_t: None,
            wall_nu: None,
            wall_alpha: None,
            t_buoyancy_ref: t_init,
            pressure,
            mesh,
            cfg,
        }
    }

    /// Chooses the ordering of the pressure smoother (see [`Smoother`]);
    /// red-black runs on all threads of the current rayon pool.
    pub fn set_pressure_smoother(&mut self, smoother: Smoother) {
        self.pressure.set_smoother(smoother);
    }
}
