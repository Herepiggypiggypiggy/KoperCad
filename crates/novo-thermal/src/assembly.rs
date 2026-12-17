//! Assembly temperature-rise verification by calculation, in the spirit of
//! IEC 61439-1 (clause 10.10, limits of clause 9.2, loss data of the
//! conductor and busbar annexes). Pure numbers, no project types: the caller
//! lists the heat sources and the enclosure, this module adds them up, turns
//! the total into a temperature rise and says what it can and cannot claim.
//!
//! # What is exact, what is a model
//!
//! * Conductor losses are `I² ρ(T) L / S` with the copper law of the
//!   conductor annex (H): IEC 60228 resistivity at 20 °C, 0.4 %/K, at a 70 °C
//!   conductor. Bar losses use the same law and the skin factor of
//!   [`crate::busbar::skin_factor`] (the standard's displacement factor is
//!   not reproduced; eddy loss at high current is not included, as in the
//!   standard's own note). Exact for the typed numbers. The annex tables
//!   themselves are not reproduced and not compared to.
//! * A device loss is the maker's figure scaled with the square of the load
//!   (`P = P_rated (I / I_n)²`), or kept fixed for a drive's fixed loss. The
//!   maker figure always wins; the route (10.10.4.1 b) needs maker figures,
//!   so planning estimates keep it open. Without one, a
//!   circuit-breaker gets a **planning stand-in** (a fixed voltage drop per
//!   pole at rated current, [`FALLBACK_BREAKER_DROP_V`]), shaped like the
//!   fallback values the circuit-breaker standard gives but not copied from
//!   it. Anything else without a figure is listed as missing and the
//!   verification stays incomplete.
//! * The enclosure follows the surface-factor method the app already uses
//!   (`novo_layout::sizing`): mean air rise `P / (k Ae)`. The rise at the top
//!   is that times an assumed factor ([`DEFAULT_TOP_FACTOR`]), the outer
//!   surface rise is the share of the mean rise that falls over the outer
//!   film ([`crate::shell::INNER_FILM_SHARE`]). Both are assumptions, shown
//!   as such.
//! * The limits of Table 6 for operating means and touched surfaces are
//!   typed here as numbers (kelvin), not as text of the standard.
//!
//! Every report is an **estimate** and a calculation aid, never a
//! certificate: it cannot replace a test, a verification by comparison with a
//! tested reference design, or the engineer's reading of the standard.

use crate::busbar::{Bar, Material, skin_factor};
use crate::shell::INNER_FILM_SHARE;
use novo_layout::sizing::{Installation, Material as Wall};

/// Voltage drop per pole at rated current used as the planning stand-in for
/// a circuit-breaker with no maker loss figure, V. A model.
pub const FALLBACK_BREAKER_DROP_V: f64 = 0.12;
/// Conductor temperature the conductor loss is taken at, °C: the upper end
/// (insulation at its operating limit), so the loss is not underestimated.
pub const CONDUCTOR_TEMP_C: f64 = 70.0;
/// Default bar temperature for the busbar loss, °C: the temperature the
/// bare-bar annex tabulates its loss at.
pub const BUSBAR_TEMP_C: f64 = 70.0;
/// Highest design temperature of a bare copper bar, °C (clause K).
pub const BUSBAR_MAX_C: f64 = 90.0;
/// Highest rated frequency of the calculation routes, Hz (clause 10.10.4.1).
pub const MAX_FREQUENCY_HZ: f64 = 60.0;
/// Temperature coefficient of copper resistance the conductor annex (H) uses, 1/K.
pub const ANNEX_H_ALPHA: f64 = 0.004;
/// Ratio of the rise at the top of the enclosure to the mean air rise. An
/// assumption in the usual 1.0 to 1.5 range: tall closed boxes stratify more.
pub const DEFAULT_TOP_FACTOR: f64 = 1.35;
/// Air temperature inside at which a device is assumed to still work when its
/// maker names no limit, °C. The inside temperature the conductor tables
/// assume; an assumption.
pub const ASSUMED_DEVICE_AMBIENT_C: f64 = 55.0;
/// Highest ambient for normal service, °C (24 h average is lower, 35 °C).
pub const AMBIENT_MAX_C: f64 = 40.0;
/// Highest 24 h average ambient the temperature-rise limits hold for, °C (clauses 7.1.1, 9.2.1);
/// up to [`AMBIENT_RERATE_MAX_C`] the limits are adjusted (9.2.2).
pub const AMBIENT_AVG_MAX_C: f64 = 35.0;
pub const AMBIENT_RERATE_MAX_C: f64 = 50.0;
/// Largest assembly rated current the calculation route is meant for, A.
/// Largest rated current of the single-compartment calculation route (10.10.4.2), A.
pub const SINGLE_COMPARTMENT_MAX_A: f64 = 630.0;
/// Exponent of loss against air rise used to scale an enclosure maker's loss
/// capability to another rise (planning value; natural convection and radiation).
pub const CAPABILITY_RISE_EXPONENT: f64 = 1.25;
/// Open share of a horizontal partition the 1600 A route asks for (Annex L.4.3).
pub const PARTITION_MIN_OPEN: f64 = 0.5;

pub const CALCULATION_MAX_RATED_A: f64 = 1600.0;
/// Largest share of a device's rating the circuit may carry, for the
/// calculation route.
pub const MAX_LOAD_SHARE: f64 = 0.8;

/// Temperature-rise limit of terminals for external insulated conductors, K
/// (Table 6), the part the re-rating of a device is judged on.
pub const TERMINAL_RISE_LIMIT_K: f64 = 70.0;

/// Surface classes of Table 6 for the enclosure shell.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Surface {
    /// A part the operator touches in normal service.
    Touched,
    /// Exposed, but not touched in normal service.
    NotTouched,
}

/// Temperature-rise limit in kelvin for an enclosure surface. Metal or
/// insulating, touched or not.
pub fn surface_limit_k(surface: Surface, insulating: bool) -> f64 {
    match (surface, insulating) {
        (Surface::Touched, false) => 30.0,
        (Surface::Touched, true) => 40.0,
        (Surface::NotTouched, false) => 40.0,
        (Surface::NotTouched, true) => 50.0,
    }
}

/// Where a heat figure comes from, best first.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Source {
    /// The maker's figure (or the user's typed one).
    Maker,
    /// Computed from sizes and current by physics.
    Computed,
    /// The planning stand-in for a breaker; replace it with maker data.
    Fallback,
    /// A maker figure the project itself marks as a planning estimate.
    MakerEstimate,
    /// No figure: counted as 0 W and the verification is incomplete.
    Missing,
}

impl Source {
    pub fn label(self) -> &'static str {
        match self {
            Source::Maker => "maker data",
            Source::Computed => "computed",
            Source::Fallback => "fallback (estimate)",
            Source::MakerEstimate => "planning figure (estimate)",
            Source::Missing => "missing",
        }
    }
}

/// What kind of heat source a line is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Device,
    Conductor,
    Busbar,
}

/// One heat source as typed.
#[derive(Debug, Clone, PartialEq)]
pub struct Device {
    pub label: String,
    /// Loss at the rated current, W, all poles together. `None`: none known.
    pub rated_loss_w: Option<f64>,
    /// The loss figure is itself a planning estimate.
    pub loss_is_estimate: bool,
    pub rated_current_a: Option<f64>,
    /// Number of poles, for the breaker fallback.
    pub poles: u32,
    /// This device is a circuit-breaker (the fallback applies to it).
    pub is_breaker: bool,
    /// Share of the rated current it carries, before the diversity factor.
    /// `None`: not stated, taken at the rating (worst case) and flagged.
    pub load_share: Option<f64>,
    /// Highest air temperature the maker allows around it, °C.
    pub max_ambient_c: Option<f64>,
    /// The loss does not follow the load (a drive's fixed loss): not scaled.
    pub fixed_loss: bool,
    /// Forced-ventilated electronics: exempt from the 80 % rule (10.10.4.1 e).
    pub forced_ventilated: bool,
    /// Temperature rise of its hottest limited part (terminals) measured at
    /// the rated current at 35 °C ambient, K, from the maker or a test. With
    /// it the device is re-rated above 35 °C by clause 10.10.3.6.
    pub tested_rise_k: Option<f64>,
}

impl Device {
    pub fn new(label: &str) -> Device {
        Device {
            label: label.to_owned(),
            rated_loss_w: None,
            loss_is_estimate: false,
            rated_current_a: None,
            poles: 3,
            is_breaker: false,
            load_share: None,
            max_ambient_c: None,
            fixed_loss: false,
            forced_ventilated: false,
            tested_rise_k: None,
        }
    }
}

/// Insulated copper conductors of one run.
#[derive(Debug, Clone, PartialEq)]
pub struct ConductorRun {
    pub label: String,
    pub section_mm2: f64,
    pub length_m: f64,
    pub current_a: f64,
    /// Identical conductors this entry stands for.
    pub conductors: u32,
    /// 30 °C single-conductor current from the installation tables, A. With
    /// it the run's current is checked against the annex H limit
    /// ([`annex_h_current_a`]) for the air inside.
    pub i30_a: Option<f64>,
    pub grouping: Grouping,
}

/// A bare bar of the assembly.
#[derive(Debug, Clone, PartialEq)]
pub struct BusbarRun {
    pub label: String,
    pub bar: Bar,
    pub current_a: f64,
    pub frequency_hz: f64,
    pub temperature_c: f64,
    /// Number of bars carrying the same current (phases, N).
    pub bars: u32,
    /// Displacement factor `k3` of the bare-bar annex (K) for this bar size
    /// and arrangement, read from the licensed table. With it the loss
    /// follows the annex law ([`annex_k_loss_per_m`]); without it the bar's own
    /// skin factor is used.
    pub displacement_k3: Option<f64>,
    /// Current tabulated for this bar size at 55 °C air and 70 °C bar (K.1), A.
    /// With it the bar current is checked against the table current times
    /// the temperature factor ([`annex_k_k4`]).
    pub table_current_a: Option<f64>,
    /// Large face horizontal or a run vertical over 2 m: tabulated current
    /// derated by [`ANNEX_K_ORIENTATION_FACTOR`].
    pub derate_orientation: bool,
}

/// What the engineer states about the points of the calculation route that
/// cannot be read from the numbers. `None` is "not stated".
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Statements {
    /// The heat is spread over the assembly without a hot corner.
    pub even_distribution: Option<bool>,
    /// Mechanical parts leave the air free to circulate.
    pub air_circulation: Option<bool>,
    /// Conductors are sized for their current with the conductor annex.
    pub conductors_sized: Option<bool>,
    /// Currents above 200 A are laid out against eddy and hysteresis loss.
    pub large_currents_laid_out: Option<bool>,
    /// Every horizontal partition inside is at least half open, or there is
    /// none (the 1600 A route, Annex L.4.3).
    pub partitions_open: Option<bool>,
}

/// Everything the verification needs.
#[derive(Debug, Clone, PartialEq)]
pub struct Input {
    /// Outside size of the enclosure, mm.
    pub width_mm: f64,
    pub height_mm: f64,
    pub depth_mm: f64,
    pub wall: Wall,
    pub installation: Installation,
    /// Highest ambient around the assembly, °C.
    pub ambient_c: f64,
    /// Rated current of the assembly, A (None: not stated).
    pub rated_current_a: Option<f64>,
    /// Rated diversity factor (5.4): the share of every circuit's rating that
    /// flows at the same time; 1.0 loads everything to its rating. It scales
    /// the current of every circuit, so losses that follow the current scale
    /// with its square. It is not a loss factor: fixed device losses
    /// ([`Device::fixed_loss`]) ignore it.
    pub diversity: f64,
    /// Ratio of the air rise at the top of the enclosure to the mean rise.
    pub top_factor: f64,
    pub surface: Surface,
    /// Rated frequency of the assembly, Hz.
    pub frequency_hz: f64,
    pub devices: Vec<Device>,
    pub conductors: Vec<ConductorRun>,
    pub busbars: Vec<BusbarRun>,
    pub statements: Statements,
    /// Group rated currents of the incoming circuits, A (Annex L.1.2.3).
    pub incoming_group_a: Vec<f64>,
    /// Group rated current of the main busbars, A.
    pub main_busbar_group_a: Option<f64>,
    /// What the enclosure maker states for the single-compartment route
    /// (10.10.4.2): loss in W that it dissipates at the given air rise in K,
    /// for the installation type of this assembly. `None`: the route is not
    /// used and the surface-factor method of the other checks applies.
    pub enclosure_capability: Option<(f64, f64)>,
}

impl Input {
    pub fn new(width_mm: f64, height_mm: f64, depth_mm: f64) -> Input {
        Input {
            width_mm,
            height_mm,
            depth_mm,
            wall: Wall::Steel,
            installation: Installation::FreeStanding,
            ambient_c: 35.0,
            rated_current_a: None,
            diversity: 1.0,
            top_factor: DEFAULT_TOP_FACTOR,
            surface: Surface::NotTouched,
            frequency_hz: 50.0,
            devices: Vec::new(),
            conductors: Vec::new(),
            busbars: Vec::new(),
            statements: Statements::default(),
            incoming_group_a: Vec::new(),
            main_busbar_group_a: None,
            enclosure_capability: None,
        }
    }
}

/// One line of the loss table.
#[derive(Debug, Clone, PartialEq)]
pub struct LossLine {
    pub label: String,
    pub kind: Kind,
    pub source: Source,
    /// Heat at the verified load, W.
    pub loss_w: f64,
}

/// Result of one check.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Status {
    Pass,
    Fail,
    /// Cannot be told from the typed numbers: the engineer states it.
    NotStated,
}

/// One check with the numbers behind it.
#[derive(Debug, Clone, PartialEq)]
pub struct Check {
    pub id: &'static str,
    pub label: &'static str,
    pub status: Status,
    pub detail: String,
}

/// What the calculation can say about the assembly.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Verdict {
    /// All checks pass and every point is stated: the temperature rise is
    /// verified by calculation (an estimate; see the module docs).
    VerifiedByCalculation,
    /// A check fails: redesign, cool, or verify by test.
    Fails,
    /// Missing loss data or unstated points: no verdict yet.
    Incomplete,
}

impl Verdict {
    pub fn label(self) -> &'static str {
        match self {
            Verdict::VerifiedByCalculation => "Within limits by calculation (estimate)",
            Verdict::Fails => "Not verified: a check fails",
            Verdict::Incomplete => "Incomplete: data or statements missing",
        }
    }
}

/// The verification record's heat part.
#[derive(Debug, Clone, PartialEq)]
pub struct Report {
    pub lines: Vec<LossLine>,
    pub devices_w: f64,
    pub conductors_w: f64,
    pub busbars_w: f64,
    pub total_w: f64,
    pub surface_m2: f64,
    /// Mean air rise over the ambient, K.
    pub rise_mean_k: f64,
    /// Rise at the top, K (mean times the top factor).
    pub rise_top_k: f64,
    pub air_top_c: f64,
    /// Outer shell surface rise, K.
    pub surface_rise_k: f64,
    /// Total loss the shell can give off at the highest air temperature the
    /// weakest device allows, W.
    pub allowed_loss_w: f64,
    pub checks: Vec<Check>,
    pub verdict: Verdict,
    /// Names of the sources with no figure.
    pub missing: Vec<String>,
}

/// Copper resistivity at `t_c` as the conductor annex computes it, ohm·mm²/m
/// (IEC 60228 at 20 °C, 0.4 %/K).
fn annex_h_resistivity(t_c: f64) -> f64 {
    crate::wires::COPPER_RHO_20C * (1.0 + ANNEX_H_ALPHA * (t_c - 20.0))
}

/// Air-temperature factor `k1` of the conductor annex (H.2) for the air
/// inside the assembly, interpolated linearly between the tabulated 5 K
/// steps from 20 to 60 °C; clamped outside.
pub fn annex_h_k1(air_c: f64) -> f64 {
    const T: [f64; 9] = [20.0, 25.0, 30.0, 35.0, 40.0, 45.0, 50.0, 55.0, 60.0];
    const K: [f64; 9] = [1.12, 1.06, 1.00, 0.94, 0.87, 0.79, 0.71, 0.61, 0.50];
    interpolate(&T, &K, air_c)
}

/// Grouping factor `k2` of the conductor annex for two loaded three-phase
/// circuits: cables in trunking 0.8, touching in free air or on a perforated
/// tray 0.88, spaced by at least a cable diameter 1.0.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Grouping {
    Trunking,
    Touching,
    Spaced,
}

impl Grouping {
    pub fn k2(self) -> f64 {
        match self {
            Grouping::Trunking => 0.8,
            Grouping::Touching => 0.88,
            Grouping::Spaced => 1.0,
        }
    }
}

/// Current a conductor may carry inside the assembly, A: `I30 k1 k2`, with
/// `i30_a` the 30 °C single-conductor current from the installation
/// standard (read from the licensed tables, not stored here).
pub fn annex_h_current_a(i30_a: f64, air_c: f64, grouping: Grouping) -> f64 {
    i30_a * annex_h_k1(air_c) * grouping.k2()
}

fn interpolate(xs: &[f64], ys: &[f64], x: f64) -> f64 {
    let n = xs.len();
    if x <= xs[0] {
        return ys[0];
    }
    if x >= xs[n - 1] {
        return ys[n - 1];
    }
    let i = xs.iter().position(|v| *v > x).unwrap_or(n - 1);
    let f = (x - xs[i - 1]) / (xs[i] - xs[i - 1]);
    ys[i - 1] + f * (ys[i] - ys[i - 1])
}

/// Temperature-rise limit after the ambient correction of clause 9.2.1: the
/// tabulated limit holds for a 35 °C daily average; above that the permitted
/// rise shrinks so that ambient plus rise stays the same.
pub fn adjusted_limit_k(limit_k: f64, ambient_avg_c: f64) -> f64 {
    (limit_k - (ambient_avg_c - AMBIENT_AVG_MAX_C).max(0.0)).max(0.0)
}

/// Current a tested rating converts to at another permitted rise (10.10.3.6):
/// `I2 = I1 (dT2 / dT1)^0.61`, capped at the device's own rating when one is
/// given. Valid for devices whose loss follows the current squared.
pub fn rerate_current_a(i1_a: f64, rise1_k: f64, rise2_k: f64, own_rating_a: Option<f64>) -> f64 {
    if !(i1_a > 0.0 && rise1_k > 0.0 && rise2_k > 0.0) {
        return 0.0;
    }
    let i2 = i1_a * (rise2_k / rise1_k).powf(0.61);
    own_rating_a.map_or(i2, |r| i2.min(r))
}

/// Loss of insulated conductors, W: `n I² ρ(T) L / S`.
pub fn conductor_loss_w(run: &ConductorRun, temperature_c: f64) -> f64 {
    let ok = |v: f64| v.is_finite() && v > 0.0;
    if !(ok(run.section_mm2) && ok(run.length_m) && ok(run.current_a)) {
        return 0.0;
    }
    f64::from(run.conductors)
        * run.current_a
        * run.current_a
        * annex_h_resistivity(temperature_c)
        * run.length_m
        / run.section_mm2
}

/// Conductivity of copper in the bare-bar annex, m/(ohm·mm²).
pub const ANNEX_K_KAPPA: f64 = 56.0;

/// Loss per metre of one bare copper bar by the annex K law, W/m:
/// `I² k3 / (κ A) (1 + 0.004 (Tc − 20))`, with `area_m2` in square metres.
pub fn annex_k_loss_per_m(current_a: f64, k3: f64, area_m2: f64, bar_c: f64) -> f64 {
    let area_mm2 = area_m2 * 1.0e6;
    current_a * current_a * k3 / (ANNEX_K_KAPPA * area_mm2) * (1.0 + ANNEX_H_ALPHA * (bar_c - 20.0))
}

/// Temperature factor `k4` of the bare-bar annex (K.2) for the air inside and
/// the bar's design temperature, tabulated for bars at 70 °C and 90 °C and
/// air from 20 to 60 °C; linear in between and clamped outside. Multiply the
/// tabulated current of K.1 by it, then recompute the loss.
pub fn annex_k_k4(air_c: f64, bar_c: f64) -> f64 {
    const AIR: [f64; 9] = [20.0, 25.0, 30.0, 35.0, 40.0, 45.0, 50.0, 55.0, 60.0];
    const AT_70: [f64; 9] = [2.08, 1.94, 1.82, 1.69, 1.54, 1.35, 1.18, 1.00, 0.77];
    const AT_90: [f64; 9] = [2.49, 2.37, 2.26, 2.14, 2.03, 1.91, 1.77, 1.62, 1.48];
    let a = interpolate(&AIR, &AT_70, air_c);
    let b = interpolate(&AIR, &AT_90, air_c);
    let f = ((bar_c - 70.0) / 20.0).clamp(0.0, 1.0);
    a + f * (b - a)
}

/// Derating of a tabulated bar current when the large face lies horizontal
/// or the run is vertical for more than 2 m (annex K).
pub const ANNEX_K_ORIENTATION_FACTOR: f64 = 0.8;

/// Loss of bare copper bars, W: `n I² ρ(T) Fr L / A`.
pub fn busbar_loss_w(run: &BusbarRun) -> f64 {
    let b = run.bar;
    let area = b.area_m2();
    if !(area > 0.0 && b.length_m > 0.0 && run.current_a.is_finite() && run.current_a > 0.0) {
        return 0.0;
    }
    if let Some(k3) = run.displacement_k3 {
        return f64::from(run.bars.max(1))
            * annex_k_loss_per_m(run.current_a, k3, area, run.temperature_c)
            * b.length_m;
    }
    let fr = skin_factor(
        b.thickness_m,
        b.material.skin_depth(run.temperature_c, run.frequency_hz),
    );
    f64::from(run.bars.max(1))
        * run.current_a
        * run.current_a
        * b.material.rho(run.temperature_c)
        * fr
        * b.length_m
        / area
}

/// Planning loss of a circuit-breaker at rated current, W, all poles.
pub fn fallback_breaker_loss_w(rated_a: f64, poles: u32) -> f64 {
    f64::from(poles.max(1)) * FALLBACK_BREAKER_DROP_V * rated_a.max(0.0)
}

fn device_line(d: &Device, diversity: f64) -> (LossLine, f64) {
    let ratio = (d.load_share.unwrap_or(1.0) * diversity).max(0.0);
    let (rated, source) = match (d.rated_loss_w, d.rated_current_a) {
        (Some(p), _) if p.is_finite() && p >= 0.0 => (
            p,
            if d.loss_is_estimate {
                Source::MakerEstimate
            } else {
                Source::Maker
            },
        ),
        (_, Some(a)) if d.is_breaker && a > 0.0 => {
            (fallback_breaker_loss_w(a, d.poles), Source::Fallback)
        }
        _ => (0.0, Source::Missing),
    };
    (
        LossLine {
            label: d.label.clone(),
            kind: Kind::Device,
            source,
            loss_w: if d.fixed_loss {
                rated
            } else {
                rated * ratio * ratio
            },
        },
        ratio,
    )
}

fn stated(id: &'static str, label: &'static str, value: Option<bool>, what: &str) -> Check {
    let (status, detail) = match value {
        Some(true) => (Status::Pass, format!("Stated: {what}")),
        Some(false) => (Status::Fail, format!("Stated not met: {what}")),
        None => (Status::NotStated, format!("Not stated: {what}")),
    };
    Check {
        id,
        label,
        status,
        detail,
    }
}

/// Runs the verification.
pub fn verify(input: &Input) -> Report {
    let mut lines = Vec::new();
    let mut max_ratio: f64 = 0.0;
    let mut load_unstated = 0usize;
    for d in &input.devices {
        let (line, ratio) = device_line(d, input.diversity);
        if d.rated_current_a.is_some() && !d.forced_ventilated {
            if d.load_share.is_none() {
                load_unstated += 1;
            } else {
                max_ratio = max_ratio.max(ratio);
            }
        }
        lines.push(line);
    }
    let div2 = input.diversity.max(0.0).powi(2);
    for c in &input.conductors {
        lines.push(LossLine {
            label: c.label.clone(),
            kind: Kind::Conductor,
            source: Source::Computed,
            loss_w: conductor_loss_w(c, CONDUCTOR_TEMP_C) * div2,
        });
    }
    for b in &input.busbars {
        lines.push(LossLine {
            label: b.label.clone(),
            kind: Kind::Busbar,
            source: Source::Computed,
            loss_w: busbar_loss_w(b) * div2,
        });
    }
    let sum = |k: Kind| -> f64 {
        lines
            .iter()
            .filter(|l| l.kind == k)
            .map(|l| l.loss_w)
            .sum::<f64>()
            + 0.0
    };
    let (devices_w, conductors_w, busbars_w) =
        (sum(Kind::Device), sum(Kind::Conductor), sum(Kind::Busbar));
    let total_w = devices_w + conductors_w + busbars_w;
    let missing: Vec<String> = lines
        .iter()
        .filter(|l| l.source == Source::Missing)
        .map(|l| l.label.clone())
        .collect();

    let surface_m2 = novo_layout::sizing::effective_surface(
        input.width_mm,
        input.height_mm,
        input.depth_mm,
        input.installation,
    );
    let k = input.wall.k();
    let rise_mean_k = if k * surface_m2 > 0.0 {
        total_w / (k * surface_m2)
    } else {
        f64::INFINITY
    };
    let rise_top_k = rise_mean_k * input.top_factor.max(1.0);
    let air_top_c = input.ambient_c + rise_top_k;
    let surface_rise_k = rise_mean_k * (1.0 - INNER_FILM_SHARE);
    let weakest = input
        .devices
        .iter()
        .map(|d| d.max_ambient_c.unwrap_or(ASSUMED_DEVICE_AMBIENT_C))
        .fold(ASSUMED_DEVICE_AMBIENT_C, f64::min);
    let weakest = if input.devices.is_empty() {
        ASSUMED_DEVICE_AMBIENT_C
    } else {
        weakest
    };
    let allowed_rise_top = (weakest - input.ambient_c).max(0.0);
    let allowed_loss_w = k * surface_m2 * allowed_rise_top / input.top_factor.max(1.0);

    let mut checks = Vec::new();
    let estimates = lines
        .iter()
        .filter(|l| matches!(l.source, Source::Fallback | Source::MakerEstimate))
        .count();
    checks.push(Check {
        id: "loss-data",
        label: "Loss data from the makers (10.10.4.1 b)",
        status: if missing.is_empty() && estimates == 0 {
            Status::Pass
        } else {
            Status::NotStated
        },
        detail: if !missing.is_empty() {
            format!("No loss figure for {}", missing.join(", "))
        } else if estimates > 0 {
            format!(
                "{estimates} figure(s) are planning estimates: the route needs the makers' data"
            )
        } else {
            "All device figures are maker data, the rest computed".to_owned()
        },
    });
    // Above 35 C every device with a rating needs its tested rise and every
    // conductor run its I30: then both are re-rated by their checks below.
    let unrated: Vec<String> = input
        .devices
        .iter()
        .filter(|d| d.rated_current_a.is_some() && d.tested_rise_k.is_none() && !d.fixed_loss)
        .map(|d| d.label.clone())
        .chain(
            input
                .conductors
                .iter()
                .filter(|c| c.i30_a.is_none())
                .map(|c| c.label.clone()),
        )
        .collect();
    let (ambient_status, ambient_detail) = if input.ambient_c <= AMBIENT_AVG_MAX_C {
        (
            Status::Pass,
            format!(
                "Ambient {:.0} °C, the limits hold up to {AMBIENT_AVG_MAX_C:.0} °C 24 h average (9.2.1)",
                input.ambient_c
            ),
        )
    } else if input.ambient_c <= AMBIENT_RERATE_MAX_C {
        if unrated.is_empty() {
            (
                Status::Pass,
                format!(
                    "Ambient {:.0} °C is above {AMBIENT_AVG_MAX_C:.0} °C average: the surface limits are cut by {:.0} K (9.2.1); devices are re-rated (10.10.3.6) and conductors use the air factor, see the checks below",
                    input.ambient_c,
                    input.ambient_c - AMBIENT_AVG_MAX_C
                ),
            )
        } else {
            (
                Status::NotStated,
                format!(
                    "Ambient {:.0} °C is above {AMBIENT_AVG_MAX_C:.0} °C average: the surface limits are cut by {:.0} K (9.2.1); not re-rated for lack of a tested rise or I30: {}",
                    input.ambient_c,
                    input.ambient_c - AMBIENT_AVG_MAX_C,
                    unrated.join(", ")
                ),
            )
        }
    } else {
        (
            Status::Fail,
            format!(
                "Ambient {:.0} °C is above the {AMBIENT_RERATE_MAX_C:.0} °C the adjustment covers (9.2.2)",
                input.ambient_c
            ),
        )
    };
    checks.push(Check {
        id: "ambient",
        label: "Ambient within the limits' basis",
        status: ambient_status,
        detail: ambient_detail,
    });
    checks.push(Check {
        id: "frequency",
        label: "Rated frequency up to 60 Hz (10.10.4.1 a)",
        status: if input.frequency_hz <= MAX_FREQUENCY_HZ {
            Status::Pass
        } else {
            Status::Fail
        },
        detail: format!("{:.0} Hz", input.frequency_hz),
    });
    checks.push(match input.rated_current_a {
        Some(a) if a <= CALCULATION_MAX_RATED_A => Check {
            id: "rated-current",
            label: "Rated current within the calculation route (10.10.4.3)",
            status: Status::Pass,
            detail: format!("{a:.0} A, route up to {CALCULATION_MAX_RATED_A:.0} A"),
        },
        Some(a) => Check {
            id: "rated-current",
            label: "Rated current within the calculation route (10.10.4.3)",
            status: Status::Fail,
            detail: format!(
                "{a:.0} A is above {CALCULATION_MAX_RATED_A:.0} A: verify by test or comparison"
            ),
        },
        None => Check {
            id: "rated-current",
            label: "Rated current within the calculation route (10.10.4.3)",
            status: Status::NotStated,
            detail: "Rated current of the assembly not stated".to_owned(),
        },
    });
    checks.push(Check {
        id: "load-share",
        label: "Circuit current within 80 % of the device rating (10.10.4.1 e)",
        status: if max_ratio > MAX_LOAD_SHARE + 1.0e-9 {
            Status::Fail
        } else if load_unstated > 0 {
            Status::NotStated
        } else {
            Status::Pass
        },
        detail: format!(
            "Highest stated load {:.0} % of rating (limit {:.0} %){}",
            max_ratio * 100.0,
            MAX_LOAD_SHARE * 100.0,
            if load_unstated > 0 {
                format!(
                    "; {load_unstated} device(s) have no stated load and are taken at their rating"
                )
            } else {
                String::new()
            }
        ),
    });
    checks.push(stated(
        "even-heat",
        "Heat evenly distributed (10.10.4.1 c)",
        input.statements.even_distribution,
        "no hot corner in the assembly",
    ));
    checks.push(stated(
        "air-circulation",
        "Air circulation not impeded (10.10.4.1 d)",
        input.statements.air_circulation,
        "mechanical parts leave the air free",
    ));
    checks.push(stated(
        "conductors-sized",
        "Conductors at least 125 % of the circuit current (10.10.4.1 f)",
        input.statements.conductors_sized,
        "cross-sections follow the conductor annex or the maker's larger size",
    ));
    checks.push(stated(
        "large-currents",
        "Currents above 200 A laid out (10.10.4.1 g)",
        input.statements.large_currents_laid_out,
        "eddy and hysteresis loss kept small",
    ));
    for d in &input.devices {
        if let (Some(rated), Some(rise1)) = (d.rated_current_a, d.tested_rise_k)
            && !d.fixed_loss
        {
            let rise2 = adjusted_limit_k(TERMINAL_RISE_LIMIT_K, input.ambient_c);
            let i2 = rerate_current_a(rated, rise1, rise2, Some(rated));
            let load = rated * d.load_share.unwrap_or(1.0) * input.diversity;
            checks.push(Check {
                id: "device-rerate",
                label: "Device current within its re-rated value (10.10.3.6)",
                status: if load <= i2 + 1.0e-9 {
                    Status::Pass
                } else {
                    Status::Fail
                },
                detail: format!(
                    "{}: {load:.1} A against {i2:.1} A (rating {rated:.0} A, tested rise {rise1:.0} K, permitted {rise2:.0} K)",
                    d.label
                ),
            });
        }
    }
    for c in &input.conductors {
        if let Some(i30) = c.i30_a {
            let limit = annex_h_current_a(i30, air_top_c, c.grouping);
            checks.push(Check {
                id: "conductor-current",
                label: "Conductor current within the annex H value",
                status: if c.current_a * input.diversity <= limit {
                    Status::Pass
                } else {
                    Status::Fail
                },
                detail: format!(
                    "{}: {:.1} A against {:.1} A (I30 {i30:.1} A, air {air_top_c:.0} °C, {:?})",
                    c.label,
                    c.current_a * input.diversity,
                    limit,
                    c.grouping
                ),
            });
        }
    }
    for b in &input.busbars {
        if let Some(table) = b.table_current_a {
            let derate = if b.derate_orientation {
                ANNEX_K_ORIENTATION_FACTOR
            } else {
                1.0
            };
            let limit = table * derate * annex_k_k4(air_top_c, b.temperature_c);
            checks.push(Check {
                id: "busbar-current",
                label: "Bar current within the annex K value",
                status: if b.current_a * input.diversity <= limit {
                    Status::Pass
                } else {
                    Status::Fail
                },
                detail: format!(
                    "{}: {:.0} A against {:.0} A (table {table:.0} A, air {air_top_c:.0} °C, bar {:.0} °C)",
                    b.label,
                    b.current_a * input.diversity,
                    limit,
                    b.temperature_c
                ),
            });
        }
    }
    let hottest_bar = input
        .busbars
        .iter()
        .map(|b| b.temperature_c)
        .fold(f64::NEG_INFINITY, f64::max);
    if hottest_bar.is_finite() {
        checks.push(Check {
            id: "busbar-temp",
            label: "Bar design temperature within its limit (clause K)",
            status: if hottest_bar <= BUSBAR_MAX_C {
                Status::Pass
            } else {
                Status::Fail
            },
            detail: format!(
                "Hottest bar assumed at {hottest_bar:.0} °C, limit {BUSBAR_MAX_C:.0} °C"
            ),
        });
    }
    checks.push(Check {
        id: "air-top",
        label: "Air at the top within the weakest device",
        status: if air_top_c <= weakest {
            Status::Pass
        } else {
            Status::Fail
        },
        detail: format!(
            "Estimated {air_top_c:.1} °C (ambient {:.0} + {rise_top_k:.1} K) against {weakest:.0} °C; the weakest device without a maker limit is taken at {ASSUMED_DEVICE_AMBIENT_C:.0} °C",
            input.ambient_c
        ),
    });
    let sl = adjusted_limit_k(
        surface_limit_k(input.surface, input.wall == Wall::Plastic),
        input.ambient_c,
    );
    checks.push(Check {
        id: "surface",
        label: "Enclosure surface within its limit",
        status: if surface_rise_k <= sl {
            Status::Pass
        } else {
            Status::Fail
        },
        detail: format!("Estimated surface rise {surface_rise_k:.1} K, limit {sl:.0} K"),
    });

    if let Some(ina) = assembly_rated_current_a(&input.incoming_group_a, input.main_busbar_group_a)
    {
        let over = input.rated_current_a.is_some_and(|a| a > ina + 1.0e-9);
        checks.push(Check {
            id: "assembly-rating",
            label: "Rated current of the assembly from the group currents (Annex L, estimate)",
            status: if over { Status::Fail } else { Status::Pass },
            detail: format!(
                "Lower of the incoming groups ({:.0} A) and the main busbars ({}) is {ina:.0} A{}",
                input.incoming_group_a.iter().sum::<f64>(),
                input
                    .main_busbar_group_a
                    .map_or("not stated".to_owned(), |b| format!("{b:.0} A")),
                match input.rated_current_a {
                    Some(a) if over => format!("; the stated {a:.0} A is above it"),
                    _ => String::new(),
                }
            ),
        });
    }
    if input
        .rated_current_a
        .is_some_and(|a| a > SINGLE_COMPARTMENT_MAX_A && a <= CALCULATION_MAX_RATED_A)
    {
        checks.push(Check {
            id: "partitions",
            label: "Horizontal partitions at least half open (Annex L.4.3)",
            status: match input.statements.partitions_open {
                Some(true) => Status::Pass,
                Some(false) => Status::Fail,
                None => Status::NotStated,
            },
            detail: format!(
                "Above {SINGLE_COMPARTMENT_MAX_A:.0} A the route needs partitions with at least {:.0} % open area, or none",
                PARTITION_MIN_OPEN * 100.0
            ),
        });
    }
    if let Some(maker) = input.enclosure_capability {
        let within = input
            .rated_current_a
            .is_some_and(|a| a <= SINGLE_COMPARTMENT_MAX_A);
        checks.push(Check {
            id: "single-compartment",
            label: "Single compartment route (10.10.4.2)",
            status: match input.rated_current_a {
                None => Status::NotStated,
                Some(_) if !within => Status::Fail,
                Some(_) => {
                    let permitted = (weakest - input.ambient_c).max(0.0);
                    if total_w <= capability_at_rise_w(maker, permitted) {
                        Status::Pass
                    } else {
                        Status::Fail
                    }
                }
            },
            detail: {
                let permitted = (weakest - input.ambient_c).max(0.0);
                format!(
                    "Losses {total_w:.0} W against what the enclosure dissipates at the permitted rise {permitted:.0} K: {:.0} W (maker {:.0} W at {:.0} K, estimate{}); route limit {SINGLE_COMPARTMENT_MAX_A:.0} A",
                    capability_at_rise_w(maker, permitted),
                    maker.0,
                    maker.1,
                    if permitted > maker.1 { ", not extrapolated above the maker's rise" } else { "" }
                )
            },
        });
    }

    let verdict = if checks.iter().any(|c| c.status == Status::Fail) {
        Verdict::Fails
    } else if checks.iter().any(|c| c.status == Status::NotStated) {
        Verdict::Incomplete
    } else {
        Verdict::VerifiedByCalculation
    };
    Report {
        lines,
        devices_w,
        conductors_w,
        busbars_w,
        total_w,
        surface_m2,
        rise_mean_k,
        rise_top_k,
        air_top_c,
        surface_rise_k,
        allowed_loss_w,
        checks,
        verdict,
        missing,
    }
}

/// Rated current of the assembly InA (Annex L.1.2.3): the lower of the sum
/// of the group rated currents of the incoming circuits and the group rated
/// current of the main busbars. `None` while neither is stated.
pub fn assembly_rated_current_a(
    incoming_group_a: &[f64],
    main_busbar_group_a: Option<f64>,
) -> Option<f64> {
    let sum: f64 = incoming_group_a.iter().filter(|a| **a > 0.0).sum();
    let incoming = (sum > 0.0).then_some(sum);
    match (incoming, main_busbar_group_a.filter(|a| *a > 0.0)) {
        (Some(i), Some(b)) => Some(i.min(b)),
        (Some(i), None) => Some(i),
        (None, b) => b,
    }
}

/// Loss in W an enclosure dissipates at the permitted air rise `rise_k`,
/// from the maker's point `(loss_w, rise_k)`: scaled with
/// [`CAPABILITY_RISE_EXPONENT`] below the maker's rise, never extrapolated
/// above it.
pub fn capability_at_rise_w(maker: (f64, f64), rise_k: f64) -> f64 {
    let (p0, t0) = maker;
    if t0 <= 0.0 || rise_k <= 0.0 {
        return 0.0;
    }
    p0 * (rise_k / t0).min(1.0).powf(CAPABILITY_RISE_EXPONENT)
}

/// Plain-text form of a report for pasting or for the verification record.
pub fn report_text(input: &Input, r: &Report) -> String {
    let mut out = String::from("Assembly temperature rise by calculation (estimate)\n");
    out.push_str(&format!(
        "Enclosure {:.0} x {:.0} x {:.0} mm, effective surface {:.2} m2, ambient {:.0} C, diversity {:.2}\n",
        input.width_mm, input.height_mm, input.depth_mm, r.surface_m2, input.ambient_c, input.diversity
    ));
    for l in &r.lines {
        out.push_str(&format!(
            "  {:<24} {:>8.1} W  {}\n",
            l.label,
            l.loss_w,
            l.source.label()
        ));
    }
    out.push_str(&format!(
        "Total {:.1} W (devices {:.1}, conductors {:.1}, busbars {:.1})\n",
        r.total_w, r.devices_w, r.conductors_w, r.busbars_w
    ));
    out.push_str(&format!(
        "Mean air rise {:.1} K, top {:.1} K (air {:.1} C), surface {:.1} K\n",
        r.rise_mean_k, r.rise_top_k, r.air_top_c, r.surface_rise_k
    ));
    for c in &r.checks {
        let s = match c.status {
            Status::Pass => "pass",
            Status::Fail => "FAIL",
            Status::NotStated => "open",
        };
        out.push_str(&format!("[{s}] {}: {}\n", c.label, c.detail));
    }
    out.push_str(&format!("Result: {}\n", r.verdict.label()));
    out
}

/// Copper bar helper for callers that only know width, thickness, length.
pub fn copper_bar(width_mm: f64, thickness_mm: f64, length_m: f64) -> Bar {
    Bar {
        material: Material::COPPER,
        width_m: width_mm / 1000.0,
        thickness_m: thickness_mm / 1000.0,
        length_m,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn close(a: f64, b: f64, tol: f64) {
        assert!((a - b).abs() <= tol, "{a} vs {b}");
    }

    fn box_2000() -> Input {
        // 600 x 2000 x 400 free standing steel: Ae = 1.8*2*(0.6+0.4) + 1.4*0.24
        Input::new(600.0, 2000.0, 400.0)
    }

    #[test]
    fn conductor_loss_matches_hand_value() {
        // 10 mm2, 1 m, 50 A, one conductor, copper at 70 C:
        // R = 0.017241 * (1 + 0.004*50) / 10 = 2.0689e-3 ohm (annex H law), P = 2500 R.
        let run = ConductorRun {
            label: "w".into(),
            section_mm2: 10.0,
            length_m: 1.0,
            current_a: 50.0,
            conductors: 1,
            i30_a: None,
            grouping: Grouping::Trunking,
        };
        close(conductor_loss_w(&run, 70.0), 5.172, 0.005);
        let three = ConductorRun {
            conductors: 3,
            ..run
        };
        close(conductor_loss_w(&three, 70.0), 15.517, 0.01);
    }

    #[test]
    fn busbar_loss_matches_hand_value() {
        // 50 x 5 mm copper, 1 m, 400 A, 80 C: rho = 1.7241e-8 * (1 + 0.00393*60)
        let run = BusbarRun {
            label: "L1".into(),
            bar: copper_bar(50.0, 5.0, 1.0),
            current_a: 400.0,
            frequency_hz: 50.0,
            temperature_c: 80.0,
            bars: 1,
            displacement_k3: None,
            table_current_a: None,
            derate_orientation: false,
        };
        let rho = 1.7241e-8 * (1.0 + 0.00393 * 60.0);
        let dc = 400.0_f64.powi(2) * rho / 250e-6;
        let p = busbar_loss_w(&run);
        assert!(p >= dc && p < dc * 1.001, "{p} vs {dc}");
        close(dc, 13.64, 0.02);
    }

    #[test]
    fn busbar_skin_effect_raises_thick_bars() {
        let mut run = BusbarRun {
            label: "L1".into(),
            bar: copper_bar(100.0, 30.0, 1.0),
            current_a: 1000.0,
            frequency_hz: 50.0,
            temperature_c: 80.0,
            bars: 1,
            displacement_k3: None,
            table_current_a: None,
            derate_orientation: false,
        };
        let ac = busbar_loss_w(&run);
        run.frequency_hz = 0.0;
        let dc = busbar_loss_w(&run);
        assert!(ac > dc * 1.05);
    }

    #[test]
    fn device_loss_scales_with_load_squared_and_maker_wins() {
        let mut d = Device::new("QF1");
        d.is_breaker = true;
        d.rated_current_a = Some(100.0);
        d.rated_loss_w = Some(30.0);
        d.load_share = Some(0.5);
        let (l, _) = device_line(&d, 1.0);
        close(l.loss_w, 7.5, 1e-9);
        assert_eq!(l.source, Source::Maker);
        // Diversity multiplies the share: 0.5 * 0.8 = 0.4, loss 30 * 0.16.
        let (l, _) = device_line(&d, 0.8);
        close(l.loss_w, 4.8, 1e-9);
    }

    #[test]
    fn breaker_fallback_is_marked_and_other_devices_are_missing() {
        let mut q = Device::new("QF1");
        q.is_breaker = true;
        q.rated_current_a = Some(100.0);
        let (l, _) = device_line(&q, 1.0);
        assert_eq!(l.source, Source::Fallback);
        close(l.loss_w, 3.0 * 0.12 * 100.0, 1e-9);
        let mut k = Device::new("KM1");
        k.rated_current_a = Some(25.0);
        let (l, _) = device_line(&k, 1.0);
        assert_eq!(l.source, Source::Missing);
        assert_eq!(l.loss_w, 0.0);
    }

    #[test]
    fn rise_follows_the_surface_factor_method() {
        let mut i = box_2000();
        let mut d = Device::new("load");
        d.rated_loss_w = Some(200.0);
        i.devices.push(d);
        let r = verify(&i);
        close(r.surface_m2, 3.936, 1e-9);
        // 200 / (5.5 * 3.936) = 9.239 K
        close(r.rise_mean_k, 9.239, 0.001);
        close(r.rise_top_k, 9.239 * 1.35, 0.01);
        close(r.surface_rise_k, 9.239 * 0.5, 0.001);
        close(r.total_w, 200.0, 1e-9);
    }

    #[test]
    fn complete_data_and_statements_verify() {
        let mut i = box_2000();
        i.rated_current_a = Some(400.0);
        i.statements = Statements {
            even_distribution: Some(true),
            air_circulation: Some(true),
            conductors_sized: Some(true),
            large_currents_laid_out: Some(true),
            partitions_open: None,
        };
        let mut d = Device::new("QF1");
        d.rated_loss_w = Some(40.0);
        d.rated_current_a = Some(250.0);
        d.load_share = Some(0.6);
        i.devices.push(d);
        let r = verify(&i);
        assert_eq!(r.verdict, Verdict::VerifiedByCalculation, "{:?}", r.checks);
    }

    #[test]
    fn missing_data_or_statements_leave_it_incomplete() {
        let mut i = box_2000();
        i.devices.push(Device::new("KM1"));
        let r = verify(&i);
        assert_eq!(r.verdict, Verdict::Incomplete);
        assert_eq!(r.missing, vec!["KM1".to_owned()]);
    }

    #[test]
    fn hot_assembly_fails_air_and_surface() {
        let mut i = box_2000();
        i.statements = Statements {
            even_distribution: Some(true),
            air_circulation: Some(true),
            conductors_sized: Some(true),
            large_currents_laid_out: Some(true),
            partitions_open: None,
        };
        i.rated_current_a = Some(400.0);
        i.surface = Surface::Touched;
        let mut d = Device::new("drive");
        d.rated_loss_w = Some(1500.0);
        i.devices.push(d);
        let r = verify(&i);
        assert_eq!(r.verdict, Verdict::Fails);
        let failing: Vec<_> = r
            .checks
            .iter()
            .filter(|c| c.status == Status::Fail)
            .map(|c| c.id)
            .collect();
        assert!(failing.contains(&"air-top") && failing.contains(&"surface"));
    }

    #[test]
    fn overloaded_device_and_big_assembly_fail() {
        let mut i = box_2000();
        i.rated_current_a = Some(2500.0);
        let mut d = Device::new("QF1");
        d.rated_loss_w = Some(10.0);
        d.rated_current_a = Some(100.0);
        d.load_share = Some(0.9);
        i.devices.push(d);
        let r = verify(&i);
        let fails: Vec<_> = r
            .checks
            .iter()
            .filter(|c| c.status == Status::Fail)
            .map(|c| c.id)
            .collect();
        assert!(fails.contains(&"load-share") && fails.contains(&"rated-current"));
    }

    #[test]
    fn allowed_loss_is_where_the_air_check_flips() {
        let mut i = box_2000();
        i.rated_current_a = Some(100.0);
        let mut d = Device::new("x");
        d.rated_loss_w = Some(1.0);
        i.devices.push(d);
        let base = verify(&i);
        let w = base.allowed_loss_w;
        i.devices[0].rated_loss_w = Some(w * 0.99);
        let air = |i: &Input| {
            verify(i)
                .checks
                .iter()
                .find(|c| c.id == "air-top")
                .unwrap()
                .status
        };
        assert_eq!(air(&i), Status::Pass);
        i.devices[0].rated_loss_w = Some(w * 1.01);
        assert_eq!(air(&i), Status::Fail);
    }

    #[test]
    fn plastic_shell_gets_the_insulating_limit() {
        assert_eq!(surface_limit_k(Surface::Touched, false), 30.0);
        assert_eq!(surface_limit_k(Surface::Touched, true), 40.0);
        assert_eq!(surface_limit_k(Surface::NotTouched, false), 40.0);
    }

    #[test]
    fn an_unstated_load_is_open_not_failed() {
        let mut i = box_2000();
        let mut d = Device::new("QF1");
        d.rated_loss_w = Some(10.0);
        d.rated_current_a = Some(100.0);
        i.devices.push(d);
        let c = verify(&i)
            .checks
            .into_iter()
            .find(|c| c.id == "load-share")
            .unwrap();
        assert_eq!(c.status, Status::NotStated);
        assert!(c.detail.contains("no stated load"));
    }

    #[test]
    fn fixed_loss_ignores_load_and_diversity() {
        let mut d = Device::new("drive");
        d.rated_loss_w = Some(100.0);
        d.load_share = Some(0.5);
        d.fixed_loss = true;
        let (l, _) = device_line(&d, 0.8);
        close(l.loss_w, 100.0, 1e-9);
    }

    #[test]
    fn planning_figures_keep_the_loss_data_condition_open() {
        let mut i = box_2000();
        let mut q = Device::new("QF1");
        q.is_breaker = true;
        q.rated_current_a = Some(63.0);
        q.load_share = Some(0.5);
        i.devices.push(q);
        let c = verify(&i)
            .checks
            .into_iter()
            .find(|c| c.id == "loss-data")
            .unwrap();
        assert_eq!(c.status, Status::NotStated);
        assert!(c.detail.contains("planning"));
    }

    #[test]
    fn ambient_above_35_needs_rerating_and_above_50_fails() {
        let st = |t: f64| {
            let mut d = Device::new("QF");
            d.rated_current_a = Some(63.0);
            let mut i = box_2000();
            i.devices.push(d);
            i.ambient_c = t;
            verify(&i)
                .checks
                .into_iter()
                .find(|c| c.id == "ambient")
                .unwrap()
                .status
        };
        assert_eq!(st(35.0), Status::Pass);
        assert_eq!(st(42.0), Status::NotStated);
        assert_eq!(st(55.0), Status::Fail);
    }

    #[test]
    fn frequency_busbar_temperature_and_forced_ventilation() {
        let mut i = box_2000();
        i.frequency_hz = 400.0;
        i.busbars.push(BusbarRun {
            label: "L1".into(),
            bar: copper_bar(50.0, 5.0, 1.0),
            current_a: 100.0,
            frequency_hz: 50.0,
            temperature_c: 95.0,
            bars: 1,
            displacement_k3: None,
            table_current_a: None,
            derate_orientation: false,
        });
        let r = verify(&i);
        let failing: Vec<_> = r
            .checks
            .iter()
            .filter(|c| c.status == Status::Fail)
            .map(|c| c.id)
            .collect();
        assert!(failing.contains(&"frequency") && failing.contains(&"busbar-temp"));
        // A forced-ventilated device is exempt from the 80 % rule.
        let mut j = box_2000();
        let mut d = Device::new("drive");
        d.rated_loss_w = Some(10.0);
        d.rated_current_a = Some(100.0);
        d.load_share = Some(1.0);
        d.forced_ventilated = true;
        j.devices.push(d);
        let c = verify(&j)
            .checks
            .into_iter()
            .find(|c| c.id == "load-share")
            .unwrap();
        assert_eq!(c.status, Status::Pass);
    }

    #[test]
    fn annex_h_k1_follows_the_table_and_interpolates() {
        close(annex_h_k1(30.0), 1.00, 1e-12);
        close(annex_h_k1(55.0), 0.61, 1e-12);
        close(annex_h_k1(42.5), 0.83, 1e-12);
        close(annex_h_k1(10.0), 1.12, 1e-12);
        close(annex_h_k1(80.0), 0.50, 1e-12);
        // 2.5 mm2 style number: I30 = 20 A in trunking at 55 C.
        close(
            annex_h_current_a(20.0, 55.0, Grouping::Trunking),
            20.0 * 0.61 * 0.8,
            1e-9,
        );
    }

    #[test]
    fn limits_shrink_with_the_ambient_and_rerating_follows_the_exponent() {
        close(adjusted_limit_k(70.0, 35.0), 70.0, 1e-12);
        close(adjusted_limit_k(70.0, 45.0), 60.0, 1e-12);
        close(adjusted_limit_k(30.0, 70.0), 0.0, 1e-12);
        // Half the permitted rise: current 0.5^0.61 = 0.655 of the tested one.
        close(rerate_current_a(100.0, 40.0, 20.0, None), 65.5, 0.1);
        close(
            rerate_current_a(100.0, 40.0, 80.0, Some(110.0)),
            110.0,
            1e-9,
        );
    }

    #[test]
    fn a_warm_room_cuts_the_surface_limit() {
        let mut i = box_2000();
        i.surface = Surface::Touched;
        i.ambient_c = 35.0;
        let mut d = Device::new("x");
        d.rated_loss_w = Some(300.0);
        i.devices.push(d);
        let rise = verify(&i).surface_rise_k;
        assert!(rise > 0.0);
        let limit = |t: f64| {
            let mut j = i.clone();
            j.ambient_c = t;
            let r = verify(&j);
            r.checks
                .into_iter()
                .find(|c| c.id == "surface")
                .unwrap()
                .detail
        };
        assert!(limit(35.0).contains("limit 30 K"));
        assert!(limit(45.0).contains("limit 20 K"));
    }

    #[test]
    fn annex_k_law_and_k4_table() {
        // 20 x 10 mm, 300 A, k3 = 1.0, bar at 70 C:
        // 90000 / (56 * 200) * (1 + 0.004*50) = 8.0357 * 1.2 W/m.
        close(annex_k_loss_per_m(300.0, 1.0, 200e-6, 70.0), 9.643, 0.001);
        close(annex_k_k4(55.0, 70.0), 1.00, 1e-12);
        close(annex_k_k4(60.0, 90.0), 1.48, 1e-12);
        close(annex_k_k4(20.0, 90.0), 2.49, 1e-12);
        close(annex_k_k4(37.5, 70.0), (1.69 + 1.54) / 2.0, 1e-12);
        // A bar at 80 C is halfway between the two columns.
        close(annex_k_k4(55.0, 80.0), (1.00 + 1.62) / 2.0, 1e-12);
        let run = BusbarRun {
            label: "L1".into(),
            bar: copper_bar(20.0, 10.0, 2.0),
            current_a: 300.0,
            frequency_hz: 50.0,
            temperature_c: 70.0,
            bars: 3,
            displacement_k3: Some(1.0),
            table_current_a: None,
            derate_orientation: false,
        };
        close(busbar_loss_w(&run), 3.0 * 2.0 * 9.643, 0.01);
    }

    #[test]
    fn annex_h_and_k_current_checks_use_the_factors() {
        let mut i = box_2000();
        i.ambient_c = 35.0;
        let mut d = Device::new("x");
        d.rated_loss_w = Some(20.0);
        i.devices.push(d);
        let air = verify(&i).air_top_c;
        // Conductor: I30 = 20 A in trunking.
        let limit = annex_h_current_a(20.0, air, Grouping::Trunking);
        i.conductors.push(ConductorRun {
            label: "w".into(),
            section_mm2: 2.5,
            length_m: 1.0,
            current_a: limit * 0.5,
            conductors: 3,
            i30_a: Some(20.0),
            grouping: Grouping::Trunking,
        });
        i.busbars.push(BusbarRun {
            label: "b".into(),
            bar: copper_bar(20.0, 10.0, 1.0),
            current_a: 1000.0,
            frequency_hz: 50.0,
            temperature_c: 70.0,
            bars: 1,
            displacement_k3: Some(1.0),
            table_current_a: Some(300.0),
            derate_orientation: true,
        });
        let r = verify(&i);
        let st = |id: &str| r.checks.iter().find(|c| c.id == id).unwrap().status;
        assert_eq!(st("conductor-current"), Status::Pass);
        assert_eq!(st("busbar-current"), Status::Fail);
        i.conductors[0].current_a = limit * 1.1;
        let r = verify(&i);
        assert_eq!(
            r.checks
                .iter()
                .find(|c| c.id == "conductor-current")
                .unwrap()
                .status,
            Status::Fail
        );
    }

    #[test]
    fn devices_are_rerated_above_35_c_and_the_ambient_check_becomes_computed() {
        let mut i = box_2000();
        i.ambient_c = 45.0;
        let mut d = Device::new("QF1");
        d.rated_loss_w = Some(10.0);
        d.rated_current_a = Some(100.0);
        d.load_share = Some(0.78);
        i.devices.push(d);
        let st = |i: &Input, id: &str| {
            verify(i)
                .checks
                .into_iter()
                .find(|c| c.id == id)
                .unwrap()
                .status
        };
        // No tested rise: the ambient check stays open.
        assert_eq!(st(&i, "ambient"), Status::NotStated);
        // Tested rise 60 K at 100 A; permitted at 45 C is 60 K: I2 = 100 A, 78 A passes.
        i.devices[0].tested_rise_k = Some(60.0);
        assert_eq!(st(&i, "ambient"), Status::Pass);
        assert_eq!(st(&i, "device-rerate"), Status::Pass);
        // Tested rise 30 K: 60/30 = 2 -> 100 * 2^0.61 capped at the rating 100 A: passes.
        // Tested rise 70 K: (60/70)^0.61 = 0.911 -> 91.1 A; 78 A passes, 95 A fails.
        i.devices[0].tested_rise_k = Some(70.0);
        assert_eq!(st(&i, "device-rerate"), Status::Pass);
        i.devices[0].load_share = Some(0.95);
        assert_eq!(st(&i, "device-rerate"), Status::Fail);
    }

    #[test]
    fn text_report_names_the_result() {
        let mut i = box_2000();
        let mut d = Device::new("load");
        d.rated_loss_w = Some(50.0);
        i.devices.push(d);
        let r = verify(&i);
        let t = report_text(&i, &r);
        assert!(t.contains("Result:") && t.contains("estimate") && t.contains("load"));
    }

    #[test]
    fn the_assembly_rating_is_the_lower_of_the_incoming_groups_and_the_busbars() {
        assert_eq!(assembly_rated_current_a(&[], None), None);
        assert_eq!(assembly_rated_current_a(&[100.0, 60.0], None), Some(160.0));
        assert_eq!(
            assembly_rated_current_a(&[100.0, 60.0], Some(125.0)),
            Some(125.0)
        );
        assert_eq!(assembly_rated_current_a(&[300.0], Some(630.0)), Some(300.0));
        // A stated rating above the group currents fails.
        let mut i = Input::new(800.0, 1200.0, 300.0);
        i.rated_current_a = Some(250.0);
        i.incoming_group_a = vec![100.0, 60.0];
        i.main_busbar_group_a = Some(125.0);
        let r = verify(&i);
        let c = r.checks.iter().find(|c| c.id == "assembly-rating").unwrap();
        assert_eq!(c.status, Status::Fail);
        i.rated_current_a = Some(125.0);
        let r = verify(&i);
        assert_eq!(
            r.checks
                .iter()
                .find(|c| c.id == "assembly-rating")
                .unwrap()
                .status,
            Status::Pass
        );
    }

    #[test]
    fn above_630_a_the_route_asks_for_half_open_partitions() {
        let mut i = Input::new(800.0, 2000.0, 400.0);
        i.rated_current_a = Some(1000.0);
        let find = |i: &Input| {
            verify(i)
                .checks
                .into_iter()
                .find(|c| c.id == "partitions")
                .map(|c| c.status)
        };
        assert_eq!(find(&i), Some(Status::NotStated));
        i.statements.partitions_open = Some(true);
        assert_eq!(find(&i), Some(Status::Pass));
        i.statements.partitions_open = Some(false);
        assert_eq!(find(&i), Some(Status::Fail));
        // At or below 630 A the point does not arise.
        i.rated_current_a = Some(630.0);
        assert_eq!(find(&i), None);
    }

    #[test]
    fn the_single_compartment_route_compares_losses_with_what_the_enclosure_dissipates() {
        // Maker: 100 W at a 30 K air rise. Weakest device 55 C, ambient 35 C: 20 K allowed.
        let capability = capability_at_rise_w((100.0, 30.0), 20.0);
        assert!((capability - 100.0 * (20.0f64 / 30.0).powf(1.25)).abs() < 1e-9);
        assert!(capability < 100.0 * 20.0 / 30.0, "below the linear value");
        // Never above the maker's point.
        assert_eq!(capability_at_rise_w((100.0, 30.0), 50.0), 100.0);
        assert_eq!(capability_at_rise_w((100.0, 30.0), 0.0), 0.0);
        let mut i = Input::new(600.0, 800.0, 250.0);
        i.rated_current_a = Some(100.0);
        i.enclosure_capability = Some((100.0, 30.0));
        let mut d = Device::new("K1");
        d.rated_loss_w = Some(20.0);
        d.rated_current_a = Some(25.0);
        d.max_ambient_c = Some(55.0);
        d.load_share = Some(0.8);
        i.devices.push(d);
        let status = |i: &Input| {
            verify(i)
                .checks
                .into_iter()
                .find(|c| c.id == "single-compartment")
                .unwrap()
                .status
        };
        assert_eq!(status(&i), Status::Pass);
        i.devices[0].rated_loss_w = Some(100.0);
        assert_eq!(status(&i), Status::Fail);
        // Rated current above the route limit fails whatever the losses.
        i.devices[0].rated_loss_w = Some(5.0);
        i.rated_current_a = Some(800.0);
        assert_eq!(status(&i), Status::Fail);
    }
}
