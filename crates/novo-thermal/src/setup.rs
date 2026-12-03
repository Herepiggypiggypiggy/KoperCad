//! Turns a [`Scenario`] into grid arrays: blockage, plate coverage, wall
//! conductances, device and opening cells. Everything in SI units from here.

use novo_layout::Rect;
use novo_layout::sizing::Installation;

use crate::model::*;
use crate::result::GridInfo;

/// Why a scenario was refused.
#[derive(Debug, Clone, PartialEq, thiserror::Error)]
pub enum Error {
    #[error("invalid thermal scenario: {0}")]
    Invalid(String),
}

/// Air properties at the ambient temperature.
#[derive(Debug, Clone, Copy)]
pub struct Air {
    pub rho: f64,
    pub cp: f64,
    pub k: f64,
    pub mu: f64,
    pub beta: f64,
    pub g: f64,
}

impl Air {
    pub fn at(ambient_c: f64) -> Air {
        let t = ambient_c + 273.15;
        Air {
            rho: 101_325.0 / (287.05 * t),
            cp: 1006.0,
            k: 0.026,
            mu: 1.85e-5,
            beta: 1.0 / t,
            g: 9.81,
        }
    }

    /// Heat capacity flow per volume flow, J/(m3 K).
    pub fn rho_cp(&self) -> f64 {
        self.rho * self.cp
    }
}

/// The six wall faces, in the order used for conductances.
pub const FRONT: usize = 0;
pub const REAR: usize = 1;
pub const LEFT: usize = 2;
pub const RIGHT: usize = 3;
pub const TOP: usize = 4;
pub const BOTTOM: usize = 5;

/// IEC 60890 surface factors per face, front, rear, left, right, top, bottom.
pub fn surface_factors(i: Installation) -> [f64; 6] {
    let pick = |covered: bool, free: f64, cov: f64| if covered { cov } else { free };
    [
        0.9,
        pick(i.rear_covered, 0.9, 0.5),
        pick(i.left_covered, 0.9, 0.5),
        pick(i.right_covered, 0.9, 0.5),
        pick(i.top_covered, 1.4, 0.7),
        if i.on_floor { 0.0 } else { 0.5 },
    ]
}

pub struct DeviceCells {
    /// Air cells under the footprint with their share of it (sums to 1).
    pub air: Vec<(usize, f64)>,
    /// Plate cells under the footprint with their share of the plate path.
    pub plate: Vec<(usize, f64)>,
    pub footprint_m2: f64,
    /// Footprint in the interior frame, mm, and height off the plate, mm.
    pub rect: Rect,
    pub height_mm: f64,
    pub exposed_m2: f64,
    /// Radiation exchange per m2 of exposed surface (emissivity and view to
    /// the walls folded in), from `radiation::device_radiation`; `None` =
    /// the plain `emissivity x view factor` of the parameters.
    pub rad_exchange: Option<f64>,
    /// Vertical extent of the footprint, m (for natural convection).
    pub length_m: f64,
    /// Share of the footprint on the plate, 0 to 1.
    pub plate_overlap: f64,
    pub capacity: f64,
    pub loss_w: f64,
}

#[derive(Debug, Clone, Copy)]
pub enum PortKind {
    Vent {
        a_eff_m2: f64,
    },
    Fan {
        q_max: f64,
        p_max: f64,
        intake: bool,
    },
}

#[derive(Debug, Clone, Copy)]
pub struct Port {
    pub cell: usize,
    pub kind: PortKind,
    /// Index in `Scenario::vents` or `Scenario::fans`.
    pub index: usize,
    pub is_fan: bool,
    /// Opening area share of this cell, m2.
    pub area_m2: f64,
}

/// Eddy diffusivity added per unit of fan flow per metre of air depth
/// (dimensionless). The 2D flow is depth averaged and has no momentum, so a
/// fan jet leaves a cold pool below the device and a plug-like stream; the 3D
/// CFD of the 600 x 800 x 300 mm box with a 60 to 240 m3/h intake fan shows a
/// box stirred by the jet. Planar jet entrainment scales with the flow per
/// unit width, `Q / depth`, so the term does too. Chosen from that CFD (60 m3/h:
/// 2D mean air rise 3.0 K against 3.3 K, one box, not measured), not from tests.
pub const JET_MIXING_COEFFICIENT: f64 = 0.25;
/// Upper end of the jet term, m2/s; more mixing no longer raises the mean.
pub const JET_MIXING_MAX: f64 = 0.06;

/// Speed at the device surfaces from the fan flow, as a share of the flow
/// divided by the cross section of the box (depth times the smaller inner
/// side). The depth-averaged 2D flow has no jet, so a fan changed the air
/// temperature around a device but not its surface coefficient, while the 3D
/// solver's coefficient rises with the flow. Fitted on one box (600x800x300 mm),
/// held out on two others (`tests/fan_gain.rs`); a planning value, not
/// measured.
pub const JET_SPEED_COEFFICIENT: f64 = 3.0;

/// One face of an internal fan: the flow from cell `i` to cell `j` is
/// `sigma (p_i - p_j + force)` (straight-line fan curve, see
/// [`crate::model::CirculationFan`]).
#[derive(Debug, Clone, Copy)]
pub struct CircFace {
    pub i: usize,
    pub j: usize,
    pub sigma: f64,
    pub force: f64,
    /// Cross section of this share of the fan, m2.
    pub area: f64,
}

pub struct Setup {
    pub air: Air,
    pub ambient: f64,
    pub grid: GridInfo,
    pub nx: usize,
    pub ny: usize,
    /// Cell size, m.
    pub hx: f64,
    pub hy: f64,
    /// Air depth, m.
    pub depth: f64,
    pub block: Vec<f64>,
    pub plate_frac: Vec<f64>,
    pub plate_idx: Vec<Option<usize>>,
    pub plate_cells: Vec<usize>,
    /// Air to ambient through the walls, W/K per cell and face (rear is only
    /// the part not behind the plate).
    pub g_wall: Vec<[f64; 6]>,
    /// Air to plate, W/K per cell.
    pub g_ap: Vec<f64>,
    /// Plate to ambient through the rear wall, W/K per cell.
    pub g_pa: Vec<f64>,
    pub devices: Vec<DeviceCells>,
    /// Heatsink per device (same order as `devices`).
    pub sinks: Vec<Option<crate::forced::Heatsink>>,
    /// Faces of the in-plane circulation fans.
    pub circ: Vec<CircFace>,
    /// Per circulation fan (scenario order): its indices in `circ`; empty for
    /// a fan that blows across the depth (it only stirs).
    pub circ_of: Vec<Vec<usize>>,
    /// Heat released straight into the air, W per cell: the wires lying in
    /// ducts (`Obstacle::loss_w`), spread over the cells the duct covers.
    pub sources: Vec<(usize, f64)>,
    pub ports: Vec<Port>,
    pub params: Params,
    /// Extra eddy diffusivity from the fan jets, m2/s (see [`JET_MIXING_COEFFICIENT`]).
    pub jet_mixing_m2s: f64,
    /// Air speed the fan jets stir up around the devices, m/s (see [`JET_SPEED_COEFFICIENT`]).
    pub jet_speed_ms: f64,
    /// k times effective surface, W/K (IEC 60890 whole enclosure).
    pub k_ae: f64,
    /// The shell in use (the user's or the default of the enclosure).
    pub shell: crate::shell::ShellModel,
    /// Rise of the air each face sees (sun, lane H3), K; zeros without sun.
    pub face_offset: [f64; 6],
    pub on_plate: Vec<bool>,
    /// Heat capacity of an air cell, J/K, per cell (open volume).
    pub c_air: Vec<f64>,
    pub c_plate: Vec<f64>,
}

fn validate(s: &Scenario) -> Result<(), Error> {
    let e = &s.enclosure;
    let bad = |msg: &str| Err(Error::Invalid(msg.to_string()));
    let finite = |v: f64| v.is_finite();
    if !(finite(e.width_mm) && finite(e.height_mm) && finite(e.depth_mm) && finite(e.wall_mm)) {
        return bad("enclosure size is not a number");
    }
    // A negative wall or a size over 20 m (typed by mistake) would grow the
    // grid until the run seems to hang; refuse it plainly instead.
    if e.wall_mm < 0.0 || e.width_mm > 20_000.0 || e.height_mm > 20_000.0 || e.depth_mm > 20_000.0 {
        return bad("enclosure size or wall thickness is out of range");
    }
    if e.interior_width_mm() < 50.0 || e.interior_height_mm() < 50.0 || e.interior_depth_mm() < 20.0
    {
        return bad("enclosure interior is too small");
    }
    if !finite(s.ambient_c) || !(-60.0..=120.0).contains(&s.ambient_c) {
        return bad("ambient temperature is out of range");
    }
    for o in &s.obstacles {
        if !(finite(o.loss_w) && o.loss_w >= 0.0) {
            return bad("an obstacle's heat is negative or not a number");
        }
    }
    for d in &s.devices {
        if !(finite(d.loss_w) && d.loss_w >= 0.0) {
            return bad("a device loss is negative or not a number");
        }
        if !(d.footprint.w > 0.0 && d.footprint.h > 0.0) {
            return bad("a device has no footprint");
        }
        if !(finite(d.footprint.x) && finite(d.footprint.y)) {
            return bad("a device position is not a number");
        }
    }
    for f in &s.fans {
        if !(f.free_flow_m3h > 0.0 && f.max_pressure_pa > 0.0) {
            return bad("a fan needs a positive free flow and maximum pressure");
        }
    }
    let (iw, ih) = (e.interior_width_mm(), e.interior_height_mm());
    for f in &s.params.circulation_fans {
        if !(finite(f.free_flow_m3h)
            && finite(f.max_pressure_pa)
            && f.free_flow_m3h > 0.0
            && f.max_pressure_pa > 0.0)
        {
            return bad("a circulation fan needs a positive free flow and maximum pressure");
        }
        if !(finite(f.diameter_mm) && f.diameter_mm > 0.0)
            || !(finite(f.installed_factor)
                && f.installed_factor > 0.0
                && f.installed_factor <= 1.5)
        {
            return bad("a circulation fan needs a size and an installed factor above 0");
        }
        if !(finite(f.x_mm) && finite(f.y_mm))
            || !(0.0..=iw).contains(&f.x_mm)
            || !(0.0..=ih).contains(&f.y_mm)
        {
            return bad("a circulation fan lies outside the enclosure");
        }
    }
    for (_, h) in &s.params.heatsinks {
        let ok = h.fins >= 2
            && [
                h.fin_height_mm,
                h.fin_thickness_mm,
                h.gap_mm,
                h.length_mm,
                h.k_w_mk,
            ]
            .iter()
            .all(|v| finite(*v) && *v > 0.0);
        if !ok {
            return bad("a heatsink needs two fins or more and positive sizes");
        }
    }
    for v in &s.vents {
        if !(v.free_area_fraction > 0.0 && v.free_area_fraction <= 1.0) {
            return bad("a vent needs a free area between 0 and 1");
        }
    }
    let openings = s
        .vents
        .iter()
        .map(|v| &v.opening)
        .chain(s.fans.iter().map(|f| &f.opening));
    for o in openings {
        if !(o.width_mm > 0.0 && o.height_mm > 0.0) {
            return bad("an opening has no size");
        }
    }
    Ok(())
}

/// Overlap area of two rectangles in mm2.
fn overlap(a: &Rect, b: &Rect) -> f64 {
    let ox = (a.right().min(b.right()) - a.x.max(b.x)).max(0.0);
    let oy = (a.bottom().min(b.bottom()) - a.y.max(b.y)).max(0.0);
    ox * oy
}

/// The grid of one scenario: how many cells, how big, how deep.
struct Mesh {
    nx: usize,
    ny: usize,
    hx_mm: f64,
    hy_mm: f64,
    hx: f64,
    hy: f64,
    depth: f64,
    n: usize,
    w_mm: f64,
    h_mm: f64,
}

impl Mesh {
    fn of(s: &Scenario) -> Mesh {
        let p = &s.params;
        let e = &s.enclosure;
        let (w_mm, h_mm) = (e.interior_width_mm(), e.interior_height_mm());
        let mut cell = p.cell_mm.max(2.0);
        // The grid is never under 4 x 4, so a cap below 16 cells (or a cell as wide as the box)
        // must stop the coarsening too, or it would never end.
        while (w_mm / cell).round().max(4.0) * (h_mm / cell).round().max(4.0) > p.max_cells as f64
            && cell < w_mm.max(h_mm)
        {
            cell *= 1.2;
        }
        let nx = (w_mm / cell).round().max(4.0) as usize;
        let ny = (h_mm / cell).round().max(4.0) as usize;
        let (hx_mm, hy_mm) = (w_mm / nx as f64, h_mm / ny as f64);
        let n = nx * ny;
        let depth = e.interior_depth_mm() / 1000.0;
        let (hx, hy) = (hx_mm / 1000.0, hy_mm / 1000.0);
        Mesh {
            nx,
            ny,
            hx_mm,
            hy_mm,
            hx,
            hy,
            depth,
            n,
            w_mm,
            h_mm,
        }
    }

    /// Cells a rectangle touches, with the share of the cell it covers.
    fn cells_of(&self, rect: &Rect) -> Vec<(usize, f64)> {
        let (nx, ny, hx_mm, hy_mm) = (self.nx, self.ny, self.hx_mm, self.hy_mm);
        let cell_rect = |c: usize, r: usize| Rect {
            x: c as f64 * hx_mm,
            y: r as f64 * hy_mm,
            w: hx_mm,
            h: hy_mm,
        };
        let cell_area_mm2 = hx_mm * hy_mm;
        let c0 = (rect.x / hx_mm).floor().max(0.0) as usize;
        let c1 = ((rect.right() / hx_mm).ceil() as usize).min(nx);
        let r0 = (rect.y / hy_mm).floor().max(0.0) as usize;
        let r1 = ((rect.bottom() / hy_mm).ceil() as usize).min(ny);
        let mut out = Vec::new();
        for r in r0..r1 {
            for c in c0..c1 {
                let a = overlap(&cell_rect(c, r), rect);
                if a > 0.0 {
                    out.push((r * nx + c, a / cell_area_mm2));
                }
            }
        }
        out
    }
}

/// Where the plate is: cover share per cell, and the cells it covers.
struct PlateCells {
    frac: Vec<f64>,
    idx: Vec<Option<usize>>,
    cells: Vec<usize>,
    on: Vec<bool>,
}

/// Wall conductances of every cell and the IEC 60890 reference.
struct Walls {
    g_wall: Vec<[f64; 6]>,
    g_ap: Vec<f64>,
    g_pa: Vec<f64>,
    k_ae: f64,
}

impl Setup {
    pub fn new(s: &Scenario) -> Result<Setup, Error> {
        validate(s)?;
        let p = &s.params;
        let m = Mesh::of(s);
        let (nx, ny, hx, hy, depth) = (m.nx, m.ny, m.hx, m.hy, m.depth);
        let grid = GridInfo {
            cols: nx,
            rows: ny,
            cell_w_mm: m.hx_mm,
            cell_h_mm: m.hy_mm,
            width_mm: m.w_mm,
            height_mm: m.h_mm,
        };
        let air = Air::at(s.ambient_c);
        let block = blockage(s, &m);
        let PlateCells {
            frac: plate_frac,
            idx: plate_idx,
            cells: plate_cells,
            on: on_plate,
        } = plate_cells(s, &m);
        let shell = s.shell();
        let Walls {
            g_wall,
            g_ap,
            g_pa,
            k_ae,
        } = walls(s, &m, &plate_frac, &shell);
        let devices = device_cells(s, &m, &plate_frac, &plate_idx)?;
        let sources = obstacle_sources(s, &m);
        let ports = opening_ports(s, &m)?;
        let (circ, circ_of, stir_flow_m3s) = circulation(s, &m);
        let sinks = heatsinks(s);
        let (c_air, c_plate) = capacities(s, &m, &air, &shell, &block, &plate_frac);
        let (jet_mixing_m2s, jet_speed_ms) = jets(s, &m, stir_flow_m3s);

        Ok(Setup {
            air,
            ambient: s.ambient_c,
            grid,
            nx,
            ny,
            hx,
            hy,
            depth,
            block,
            plate_frac,
            plate_idx,
            plate_cells,
            g_wall,
            g_ap,
            g_pa,
            devices,
            sinks,
            circ,
            circ_of,
            sources,
            ports,
            params: p.clone(),
            jet_mixing_m2s,
            jet_speed_ms,
            k_ae,
            face_offset: shell.outside.sun_offset_k,
            shell,
            on_plate,
            c_air,
            c_plate,
        })
    }

    pub fn n(&self) -> usize {
        self.nx * self.ny
    }

    /// Heat of everything in the cabinet at full load, W: devices and wires.
    pub fn total_loss_w(&self) -> f64 {
        self.devices.iter().map(|d| d.loss_w).sum::<f64>()
            + self.sources.iter().map(|s| s.1).sum::<f64>()
    }
}
/// Blockage: how much of each cell the obstacles and devices fill.
fn blockage(s: &Scenario, m: &Mesh) -> Vec<f64> {
    let e = &s.enclosure;
    let n = m.n;
    let mut block = vec![0.0; n];
    for ob in &s.obstacles {
        for (i, f) in m.cells_of(&ob.rect) {
            block[i] += f * ob.blockage().clamp(0.0, 1.0);
        }
    }
    for d in &s.devices {
        let b = (d.height() / e.interior_depth_mm()).clamp(0.0, 1.0);
        for (i, f) in m.cells_of(&d.footprint) {
            block[i] += f * b;
        }
    }
    for b in &mut block {
        *b = b.min(1.0);
    }
    block
}

/// The plate: its cover share per cell; cells under 5 % are left off it.
fn plate_cells(s: &Scenario, m: &Mesh) -> PlateCells {
    let e = &s.enclosure;
    let n = m.n;
    let mut plate_frac = vec![0.0; n];
    for (i, f) in m.cells_of(&e.plate) {
        plate_frac[i] = f.min(1.0);
    }
    let mut plate_idx = vec![None; n];
    let mut plate_cells = Vec::new();
    let mut on_plate = vec![false; n];
    for i in 0..n {
        if plate_frac[i] > 0.05 {
            plate_idx[i] = Some(plate_cells.len());
            plate_cells.push(i);
            on_plate[i] = true;
        } else {
            plate_frac[i] = 0.0;
        }
    }
    PlateCells {
        frac: plate_frac,
        idx: plate_idx,
        cells: plate_cells,
        on: on_plate,
    }
}

/// Walls: conductance k b A of the outside faces, spread over the
/// cells next to each face, so the sum is the IEC 60890 k times the
/// effective surface.
fn walls(s: &Scenario, m: &Mesh, plate_frac: &[f64], shell: &crate::shell::ShellModel) -> Walls {
    let p = &s.params;
    let e = &s.enclosure;
    let nx = m.nx;
    let ny = m.ny;
    let hx = m.hx;
    let hy = m.hy;
    let n = m.n;
    let k = e.material.k() * p.wall_k_scale;
    let b = surface_factors(e.installation);
    let (wo, ho, do_) = (
        e.width_mm / 1000.0,
        e.height_mm / 1000.0,
        e.depth_mm / 1000.0,
    );
    // IEC 60890 reference: material k times effective surface.
    let k_ae = k
        * (b[FRONT] * wo * ho
            + b[REAR] * wo * ho
            + b[LEFT] * do_ * ho
            + b[RIGHT] * do_ * ho
            + b[TOP] * wo * do_
            + b[BOTTOM] * wo * do_);
    // What the solver uses: the layered shell (equal to the IEC value for
    // the default shell, see `crate::shell`).
    let gf = shell.conductances_w_per_k(e, p.wall_k_scale);
    let mut g_wall = vec![[0.0; 6]; n];
    let mut g_ap = vec![0.0; n];
    let mut g_pa = vec![0.0; n];
    let cell_share = 1.0 / n as f64;
    let h_in = p.h_in;
    for r in 0..ny {
        for c in 0..nx {
            let i = r * nx + c;
            let g = &mut g_wall[i];
            g[FRONT] = gf[FRONT] * cell_share;
            let g_rear = gf[REAR] * cell_share;
            if plate_frac[i] > 0.0 {
                let f = plate_frac[i];
                g[REAR] = g_rear * (1.0 - f);
                // Air to plate and plate to outside in series equal the
                // rear coefficient of the covered part, exactly. With a
                // setback the plate reaches the wall through the air gap
                // instead of the wall's inner film.
                let kb = g_rear / (hx * hy);
                let h_air = h_in.max(1.2 * kb);
                g_ap[i] = h_air * hx * hy * f;
                let g_plate_out = shell.plate_to_outside_or(kb, h_air);
                g_pa[i] = g_plate_out * hx * hy * f;
            } else {
                g[REAR] = g_rear;
            }
            if c == 0 {
                g[LEFT] = gf[LEFT] / ny as f64;
            }
            if c == nx - 1 {
                g[RIGHT] = gf[RIGHT] / ny as f64;
            }
            if r == 0 {
                g[TOP] = gf[TOP] / nx as f64;
            }
            if r == ny - 1 {
                g[BOTTOM] = gf[BOTTOM] / nx as f64;
            }
        }
    }
    Walls {
        g_wall,
        g_ap,
        g_pa,
        k_ae,
    }
}

/// Every device: its cells in the air and on the plate, and its heat capacity.
fn device_cells(
    s: &Scenario,
    m: &Mesh,
    plate_frac: &[f64],
    plate_idx: &[Option<usize>],
) -> Result<Vec<DeviceCells>, Error> {
    // Radiation of every device to the walls from the computed view
    // factors (see `radiation::device_exchanges`).
    let rad = crate::radiation::device_exchanges(s);

    // Devices.
    let mut devices = Vec::new();
    for d in &s.devices {
        let foot_mm2 = d.footprint.area();
        let cells = m.cells_of(&d.footprint);
        let total: f64 = cells.iter().map(|c| c.1).sum();
        if total <= 0.0 {
            return Err(Error::Invalid(format!(
                "device {} is outside the enclosure",
                d.id
            )));
        }
        let air_w: Vec<(usize, f64)> = cells.iter().map(|&(i, f)| (i, f / total)).collect();
        // Plate path: footprint share over plate cells.
        let mut plate_w: Vec<(usize, f64)> = cells
            .iter()
            .filter(|&&(i, _)| plate_idx[i].is_some())
            .map(|&(i, f)| (i, f * plate_frac[i]))
            .collect();
        let ptotal: f64 = plate_w.iter().map(|c| c.1).sum();
        let plate_overlap = (ptotal / total).clamp(0.0, 1.0);
        for c in &mut plate_w {
            c.1 /= ptotal.max(1e-12);
        }
        let footprint_m2 = foot_mm2 / 1.0e6;
        let perimeter_m = 2.0 * (d.footprint.w + d.footprint.h) / 1000.0;
        let exposed_m2 = footprint_m2 + perimeter_m * d.height() / 1000.0;
        let capacity = d
            .heat_capacity_j_per_k
            .unwrap_or(500.0 * footprint_m2 * 100.0)
            .max(1.0);
        devices.push(DeviceCells {
            air: air_w,
            plate: plate_w,
            footprint_m2,
            rect: d.footprint,
            height_mm: d.height(),
            exposed_m2,
            rad_exchange: rad[devices.len()],
            length_m: (d.footprint.h / 1000.0).max(0.02),
            plate_overlap,
            capacity,
            loss_w: d.loss_w,
        });
    }
    Ok(devices)
}

fn obstacle_sources(s: &Scenario, m: &Mesh) -> Vec<(usize, f64)> {
    // Heat released inside obstacles (wires in a duct) goes into the air
    // of the cells under them, by the share of the footprint in each.
    let mut sources: Vec<(usize, f64)> = Vec::new();
    for ob in s.obstacles.iter().filter(|o| o.loss_w > 0.0) {
        let cells = m.cells_of(&ob.rect);
        let total: f64 = cells.iter().map(|c| c.1).sum();
        if total > 0.0 {
            sources.extend(cells.iter().map(|&(i, f)| (i, ob.loss_w * f / total)));
        }
    }
    sources
}

/// Openings: the port cells of every vent and fan.
fn opening_ports(s: &Scenario, m: &Mesh) -> Result<Vec<Port>, Error> {
    let p = &s.params;
    let nx = m.nx;
    let ny = m.ny;
    let hx_mm = m.hx_mm;
    let hy_mm = m.hy_mm;
    let mut ports = Vec::new();
    let mut add_opening =
        |o: &Opening, index: usize, is_fan: bool, kind_of: &dyn Fn(f64) -> PortKind| {
            let area_total = o.area_m2();
            let cells: Vec<(usize, f64)> = match o.placement {
                Placement::Top { x_mm } => span_cells(x_mm, o.width_mm, hx_mm, nx),
                Placement::Bottom { x_mm } => span_cells(x_mm, o.width_mm, hx_mm, nx)
                    .into_iter()
                    .map(|(c, f)| ((ny - 1) * nx + c, f))
                    .collect(),
                Placement::Left { y_mm } => span_cells(y_mm, o.width_mm, hy_mm, ny)
                    .into_iter()
                    .map(|(r, f)| (r * nx, f))
                    .collect(),
                Placement::Right { y_mm } => span_cells(y_mm, o.width_mm, hy_mm, ny)
                    .into_iter()
                    .map(|(r, f)| (r * nx + nx - 1, f))
                    .collect(),
                Placement::Front { x_mm, y_mm } => {
                    let rect = Rect {
                        x: x_mm - o.width_mm / 2.0,
                        y: y_mm - o.height_mm / 2.0,
                        w: o.width_mm,
                        h: o.height_mm,
                    };
                    let cs = m.cells_of(&rect);
                    let tot: f64 = cs.iter().map(|c| c.1).sum();
                    cs.into_iter()
                        .map(|(i, f)| (i, f / tot.max(1e-12)))
                        .collect()
                }
            };
            for (cell, share) in cells {
                let a = area_total * share;
                ports.push(Port {
                    cell,
                    kind: kind_of(share),
                    index,
                    is_fan,
                    area_m2: a,
                });
            }
        };
    for (i, v) in s.vents.iter().enumerate() {
        let cd = p.discharge_coefficient;
        let fa = v.free_area_fraction;
        let area = v.opening.area_m2();
        add_opening(&v.opening, i, false, &|share| PortKind::Vent {
            a_eff_m2: cd * fa * area * share,
        });
    }
    for (i, f) in s.fans.iter().enumerate() {
        let q = f.free_flow_m3h / 3600.0;
        let intake = f.mode == FanMode::Intake;
        add_opening(&f.opening, i, true, &|share| PortKind::Fan {
            q_max: q * share,
            p_max: f.max_pressure_pa,
            intake,
        });
    }
    if ports.iter().any(|pt| match pt.kind {
        PortKind::Vent { a_eff_m2 } => a_eff_m2 <= 0.0,
        PortKind::Fan { .. } => false,
    }) {
        return Err(Error::Invalid("a vent has no free area".into()));
    }
    Ok(ports)
}

fn circulation(s: &Scenario, m: &Mesh) -> (Vec<CircFace>, Vec<Vec<usize>>, f64) {
    let p = &s.params;
    let nx = m.nx;
    let ny = m.ny;
    let hx_mm = m.hx_mm;
    let hy_mm = m.hy_mm;
    let hx = m.hx;
    let hy = m.hy;
    let depth = m.depth;
    // Circulation fans: a straight-line curve on the faces under the disc.
    let mut circ: Vec<CircFace> = Vec::new();
    let mut circ_of: Vec<Vec<usize>> = Vec::new();
    let mut stir_flow_m3s = 0.0;
    for f in &p.circulation_fans {
        let (q, pm) = (f.q_max_m3s(), f.p_max_pa());
        let mut idx = Vec::new();
        use crate::model::BlowDirection as B;
        let mut put = |i: usize, j: usize, share: f64, sign: f64, area: f64| {
            idx.push(circ.len());
            circ.push(CircFace {
                i,
                j,
                sigma: q * share / pm,
                force: sign * pm,
                area,
            });
        };
        match f.direction {
            B::Right | B::Left => {
                let col = ((f.x_mm / hx_mm).floor().max(0.0) as usize).min(nx - 2);
                let sign = if f.direction == B::Right { 1.0 } else { -1.0 };
                for (r, share) in span_cells(f.y_mm, f.diameter_mm, hy_mm, ny) {
                    let i = r * nx + col;
                    put(i, i + 1, share, sign, hy * depth);
                }
            }
            B::Down | B::Up => {
                let row = ((f.y_mm / hy_mm).floor().max(0.0) as usize).min(ny - 2);
                let sign = if f.direction == B::Down { 1.0 } else { -1.0 };
                for (c, share) in span_cells(f.x_mm, f.diameter_mm, hx_mm, nx) {
                    let i = row * nx + c;
                    put(i, i + nx, share, sign, hx * depth);
                }
            }
            B::ToDoor | B::ToPlate => stir_flow_m3s += q,
        }
        circ_of.push(idx);
    }
    (circ, circ_of, stir_flow_m3s)
}

fn heatsinks(s: &Scenario) -> Vec<Option<crate::forced::Heatsink>> {
    let p = &s.params;
    let sinks: Vec<Option<crate::forced::Heatsink>> = s
        .devices
        .iter()
        .map(|d| {
            p.heatsinks
                .iter()
                .find(|(id, _)| *id == d.id)
                .map(|(_, h)| *h)
        })
        .collect();
    sinks
}

/// Heat capacities of the air cells and the plate cells.
fn capacities(
    s: &Scenario,
    m: &Mesh,
    air: &Air,
    shell: &crate::shell::ShellModel,
    block: &[f64],
    plate_frac: &[f64],
) -> (Vec<f64>, Vec<f64>) {
    let p = &s.params;
    let e = &s.enclosure;
    let hx = m.hx;
    let hy = m.hy;
    let depth = m.depth;
    let n = m.n;
    let rho_cp = air.rho_cp();
    // The walls store heat too; their temperature is taken to follow the
    // air next to them, so their capacity sits on the air cells. The
    // layers of the shell give the capacity (lane H5 resolves it in time).
    let wall_c = shell.capacity_j_per_k(e) / n as f64;
    let c_air: Vec<f64> = (0..n)
        .map(|i| rho_cp * hx * hy * depth * (1.0 - block[i]).max(0.02) + wall_c)
        .collect();
    let c_plate: Vec<f64> = (0..n)
        .map(|i| 7850.0 * 490.0 * p.plate_thickness_mm / 1000.0 * hx * hy * plate_frac[i])
        .collect();
    (c_air, c_plate)
}

fn jets(s: &Scenario, m: &Mesh, stir_flow_m3s: f64) -> (f64, f64) {
    let e = &s.enclosure;
    let depth = m.depth;
    // A fan jet stirs the box far beyond what the depth-averaged flow shows.
    // Intake and exhaust fans pass the same air, so the larger side counts.
    let fan_flow = |mode: FanMode| -> f64 {
        s.fans
            .iter()
            .filter(|f| f.mode == mode)
            .map(|f| f.free_flow_m3h / 3600.0)
            .sum()
    };
    let fan_flow_m3s = fan_flow(FanMode::Intake).max(fan_flow(FanMode::Exhaust)) + stir_flow_m3s;
    let jet_mixing_m2s = (JET_MIXING_COEFFICIENT * fan_flow_m3s / depth).min(JET_MIXING_MAX);

    let cross_m2 = depth * (e.width_mm.min(e.height_mm) / 1000.0);
    let jet_speed_ms = if cross_m2 > 0.0 {
        JET_SPEED_COEFFICIENT * fan_flow_m3s / cross_m2
    } else {
        0.0
    };
    (jet_mixing_m2s, jet_speed_ms)
}

/// Cells along a wall covered by a span, with the share of the span each
/// takes.
fn span_cells(centre_mm: f64, width_mm: f64, cell_mm: f64, count: usize) -> Vec<(usize, f64)> {
    let (a, b) = (centre_mm - width_mm / 2.0, centre_mm + width_mm / 2.0);
    let c0 = (a / cell_mm).floor().max(0.0) as usize;
    let c1 = ((b / cell_mm).ceil() as usize).min(count);
    let mut out = Vec::new();
    for c in c0..c1 {
        let lo = (c as f64 * cell_mm).max(a);
        let hi = ((c + 1) as f64 * cell_mm).min(b);
        if hi > lo {
            out.push((c, hi - lo));
        }
    }
    let total: f64 = out.iter().map(|e| e.1).sum();
    if total <= 0.0 {
        // Off the wall: use the nearest end cell.
        let c = if centre_mm < 0.0 { 0 } else { count - 1 };
        return vec![(c, 1.0)];
    }
    out.into_iter().map(|(c, l)| (c, l / total)).collect()
}
