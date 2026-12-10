//! Ties the Simulate motor start window to what the drawing says and to the starting estimate
//! of Calculations.
//!
//! Opening the window on a motor takes the starting method, the load torque, the load inertia
//! and the supply from the same drawing properties the estimate reads (`start_method`,
//! `load_torque_ratio`, `load_inertia_kgm2`, `supply.short_circuit_ka`), so the two start from
//! one situation. After a run the window sets the estimate beside the simulation: the estimate
//! uses typical locked-rotor values and a simple torque curve, the simulation a circuit fitted
//! to the nameplate, and where they part by a third the pair says so.

use novo_checks::calc::tables::TableSet;
use novo_checks::calc_view::{self, calc_sheet};
use novo_core::{Project, SymbolId, Value};

use super::StarterChoice;

/// Share by which estimate and simulation may differ before the pair is flagged.
pub(super) const AGREE: f64 = 0.35;

/// What the drawing says about a motor's start, each part only when stated.
#[derive(Debug, Default, PartialEq)]
pub(super) struct Seed {
    pub starter: Option<StarterChoice>,
    /// A drive has no counterpart in the simulation window.
    pub drive: bool,
    /// Percent of rated torque.
    pub load_percent: Option<f64>,
    /// Multiple of the motor's own inertia.
    pub load_inertia: Option<f64>,
    pub ik_ka: Option<f64>,
}

fn number(value: &Value) -> Option<f64> {
    match value {
        Value::Float(v) => Some(*v),
        Value::Int(v) => Some(*v as f64),
        Value::Text(t) => t.trim().replace(',', ".").parse().ok(),
        _ => None,
    }
}

/// The starting situation the drawing states for `motor`.
pub(super) fn seed_of(project: &Project, motor: SymbolId) -> Seed {
    let mut seed = Seed::default();
    let Some(device) = project
        .symbol(motor)
        .and_then(|s| s.device())
        .and_then(|d| project.device(d))
    else {
        return seed;
    };
    let stated = |key: &str| device.properties.get(key).and_then(number);
    if let Some(Value::Text(text)) = device.properties.get("start_method") {
        match novo_checks::calc::start::Method::parse(text) {
            Some(novo_checks::calc::start::Method::Dol) => {
                seed.starter = Some(StarterChoice::Direct)
            }
            Some(novo_checks::calc::start::Method::StarDelta) => {
                seed.starter = Some(StarterChoice::StarDelta);
            }
            Some(novo_checks::calc::start::Method::Autotransformer { .. }) => {
                seed.starter = Some(StarterChoice::AutoTransformer);
            }
            Some(novo_checks::calc::start::Method::Soft { .. }) => {
                seed.starter = Some(StarterChoice::SoftStart);
            }
            Some(novo_checks::calc::start::Method::Drive { .. }) => seed.drive = true,
            None => {}
        }
    }
    seed.load_percent = stated("load_torque_ratio")
        .filter(|v| *v > 0.0)
        .map(|v| v * 100.0);
    if let (Some(j), Some(kw)) = (
        stated("load_inertia_kgm2").filter(|v| *v > 0.0),
        stated("power_kw").filter(|v| *v > 0.0),
    ) {
        seed.load_inertia = Some((j / super::inertia_of_power(kw * 1000.0)).min(50.0));
    }
    seed.ik_ka = project
        .info()
        .properties
        .get("supply.short_circuit_ka")
        .and_then(number)
        .filter(|v| *v > 0.0);
    seed
}

/// The Calculations estimate for one starting method of a motor.
#[derive(Debug, Clone, PartialEq)]
pub(super) struct Estimate {
    pub start_time_s: Option<f64>,
    pub stalls: bool,
    pub peak_a: f64,
}

fn method_key(starter: StarterChoice) -> &'static str {
    match starter {
        StarterChoice::Direct => "dol",
        StarterChoice::StarDelta => "star-delta",
        StarterChoice::AutoTransformer => "autotransformer",
        StarterChoice::SoftStart => "soft",
    }
}

/// The estimate of Calculations > Motor starters for `starter`, `None` when the project states
/// no supply or the motor no size.
pub(super) fn estimate_of(
    project: &Project,
    motor: SymbolId,
    starter: StarterChoice,
) -> Option<Estimate> {
    let device = project.symbol(motor)?.device()?;
    let sheet = calc_sheet(
        project,
        &project.netlist(),
        calc_view::StarterChoice::default(),
        &TableSet::builtin(),
    );
    let entry = sheet
        .starters
        .into_iter()
        .find(|s| s.motor == device)?
        .starting?;
    let o = entry
        .compared
        .iter()
        .find(|o| o.method.key() == method_key(starter))?;
    let run = o.run.as_ref()?;
    Some(Estimate {
        start_time_s: run.reached.then_some(run.time_s),
        stalls: !run.reached,
        peak_a: o.line_a,
    })
}

/// How far two numbers lie apart, as a share of the larger.
pub(super) fn apart(a: f64, b: f64) -> f64 {
    let m = a.abs().max(b.abs());
    if m <= f64::EPSILON {
        0.0
    } else {
        (a - b).abs() / m
    }
}

/// Whether estimate and simulation disagree on getting up to speed or on the current.
pub(super) fn disagree(
    estimate: &Estimate,
    sim_time: Option<f64>,
    sim_stalled: bool,
    sim_peak_a: f64,
) -> bool {
    if estimate.stalls != sim_stalled {
        return true;
    }
    let time = match (estimate.start_time_s, sim_time) {
        (Some(a), Some(b)) => apart(a, b) > AGREE,
        (None, None) => false,
        _ => true,
    };
    time || apart(estimate.peak_a, sim_peak_a) > AGREE
}
