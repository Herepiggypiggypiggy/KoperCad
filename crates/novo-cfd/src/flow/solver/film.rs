//! Part of the former single-file `solver.rs`; no behaviour change.

use super::*;

/// Distance from a device surface at which the air temperature is read for
/// the convective film, m. The film correlation is defined against the air
/// outside the boundary layer; reading it at a fixed distance, not at the
/// first cell, keeps the housing temperature from drifting with the mesh
/// (lane H6, `docs/thermal-validation.md`).
pub const FILM_REF_M: f64 = 0.03;

/// The cells that enclose the distance `FILM_REF_M` from a device surface,
/// walking away from it along `axis` in direction `dir` from the air cell
/// `ix`; the weight is that of the second cell. `None` when the air cell is
/// already at or beyond it.
pub(super) fn film_reference(
    mesh: &Mesh,
    md: &crate::solids::Medium,
    ix: [usize; 3],
    axis: usize,
    dir: isize,
    y_air: f64,
    d_ref: f64,
) -> Option<([usize; 2], f64)> {
    if y_air >= d_ref {
        return None;
    }
    let mut prev = (mesh.cell(ix), y_air);
    let mut pos = ix[axis] as isize;
    loop {
        pos += dir;
        if pos < 0 || pos as usize >= mesh.n[axis] {
            return Some(([prev.0, prev.0], 0.0));
        }
        let cur = mesh.cell(with(ix, axis, pos as usize));
        if md.fluid_frac[cur] < 0.5 {
            return Some(([prev.0, prev.0], 0.0));
        }
        let y = prev.1
            + (mesh.centre[axis][pos as usize] - mesh.centre[axis][(pos - dir) as usize]).abs();
        if y >= d_ref {
            let w = (d_ref - prev.1) / (y - prev.1);
            return Some(([prev.0, cur], w));
        }
        prev = (cur, y);
    }
}

/// Conductance per area from a device surface to the centre of an air cell
/// `y` away, W/m2K, for a surface film `h` that is defined against the air
/// outside the boundary layer.
///
/// A cell centre outside the layer (`y` over the layer depth `2 k / h`, the
/// quadratic temperature profile of natural convection) sees the film as it
/// is. A cell centre inside it already sits partly in the layer the film
/// stands for, so the film acts against a temperature that is further out:
/// `h / (1 - (1 - y / delta)^2)`, which runs to plain conduction `k / y` as
/// the mesh resolves the layer. Without it a fine mesh counts the layer twice.
pub(super) fn film_conductance(h: f64, h_rad: f64, y: f64, k: f64) -> f64 {
    let h_c = (h - h_rad).max(1e-3);
    let delta = 2.0 * k / h_c;
    let conv = if y >= delta {
        h_c
    } else {
        h_c / (1.0 - (1.0 - y / delta).powi(2))
    };
    conv + h_rad
}
