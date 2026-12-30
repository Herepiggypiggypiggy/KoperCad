//! The whole assembly study of a project: ratings, plate, short-circuit
//! assessment, built-in devices, design verification and routine records.

use novo_core::{Project, Value};

use super::breakers::{self, Finding as BreakerFinding};
use super::heat::{self, Verdict as HeatVerdict};
use super::plate::{self, Plate};
use super::ratings::Ratings;
use super::routine;
use super::short_circuit::{self, Assessment, Limiter};
use super::store;
use super::verification::{self, Evidence, Record, Row};
use crate::Severity;
use crate::protection::coordination::Rule as ProtRule;
use crate::protection::model::{self, Study};
use crate::protection::selectivity::Settings;

/// The result.
#[derive(Debug, Clone)]
pub struct Analysis {
    pub ratings: Ratings,
    pub plate: Plate,
    pub short_circuit: Assessment,
    pub devices: Vec<breakers::Row>,
    pub breaker_findings: Vec<BreakerFinding>,
    pub design: Vec<Row>,
    /// Total power loss of the devices that state one, W.
    pub loss_w: f64,
    /// Devices in that total whose figure no second reader has checked.
    pub loss_unconfirmed: usize,
    pub ratings_problems: Vec<String>,
}

/// Total of the `power_loss_w` of every device or its part, W.
pub fn device_loss_w(project: &Project) -> f64 {
    project
        .devices()
        .filter_map(|d| model::lookup(project, d.id, |p| model::number(p, "power_loss_w")))
        .filter(|w| w.is_finite() && *w > 0.0)
        .sum()
}

/// Devices whose loss comes from a part no second reader has checked.
pub fn unconfirmed_loss_devices(project: &Project) -> usize {
    project
        .devices()
        .filter(|d| novo_parts::loss_unconfirmed(project, d))
        .count()
}

/// Studies the project.
///
/// `heat_now` is the fingerprint of the heat calculation input as it stands
/// now (see [`heat::HeatResult::stale`]); the app computes it, this crate does
/// not know the heat engine.
pub fn analyse(project: &Project, heat_now: Option<&str>) -> Analysis {
    let ratings = store::read_ratings(project);
    let study = Study::read(project, &project.netlist());
    let (tables, _) = crate::protection::pairs::project_tables(project);
    let report = study.report(&tables, &Settings::default());
    let icu_fail = |tag: &str| {
        report.findings.iter().any(|f| {
            f.rule == ProtRule::BreakingCapacity
                && f.severity == Severity::Error
                && f.message.starts_with(&format!("{tag} "))
        })
    };
    let devices = breakers::rows(project, &study, &|d| {
        d.device.icu_a.is_finite().then(|| !icu_fail(&d.tag))
    });
    let breaker_findings = breakers::check(&devices);

    // The incoming device: one with nothing upstream and a let-through table.
    let limiter = study
        .devices
        .iter()
        .enumerate()
        .filter(|(i, _)| !study.has_upstream(*i))
        .find_map(|(_, d)| {
            let ik = study.supply_ka? * 1000.0;
            d.device
                .let_through
                .as_ref()?
                .at(ik)
                .map(|(peak, _)| Limiter {
                    cutoff_peak_ka: peak / 1000.0,
                })
        });
    let icw = ratings
        .number("icw")
        .map(|k| (k, ratings.number("icw_t").unwrap_or(1.0)));
    let sc = short_circuit::assess(study.supply_ka, icw, ratings.number("icc"), limiter);
    let loss_w = device_loss_w(project);

    let evidence = |id: &str| -> Option<Evidence> {
        match id {
            "short_circuit" => {
                if let Some((sev, msg)) = sc.findings.iter().find(|(s, _)| *s != Severity::Info) {
                    return Some(Evidence {
                        severity: *sev,
                        text: msg.clone(),
                    });
                }
                let ik = sc.ik_ka?;
                let peak = sc.peak_ka?;
                let by = match sc.covered_by? {
                    short_circuit::Rated::Icw { ka, t_s } => {
                        format!("Icw {} kA for {} s", super::num(ka), super::num(t_s))
                    }
                    short_circuit::Rated::Icc { ka } => format!("Icc {} kA", super::num(ka)),
                };
                let ex = sc
                    .exempt_why
                    .as_ref()
                    .map(|w| format!(" No test or assessment is needed: {w}."))
                    .unwrap_or_default();
                Some(Evidence::ok(format!(
                    "prospective {} kA (peak {} kA, n {}) is covered by {by}.{ex}",
                    super::num(ik),
                    super::num(peak),
                    super::num(sc.peak_factor.unwrap_or(0.0))
                )))
            }
            "devices" => {
                if devices.is_empty() {
                    return None;
                }
                let worst = breaker_findings.iter().map(|f| f.severity).min();
                match worst {
                    Some(Severity::Error) => {
                        let n = breaker_findings
                            .iter()
                            .filter(|f| f.severity == Severity::Error)
                            .count();
                        Some(Evidence::fail(format!(
                            "{n} device rating below the prospective current at its place"
                        )))
                    }
                    Some(Severity::Warning) => Some(Evidence::warn(
                        "device rating questions open (see the device table)",
                    )),
                    _ if study.supply_ka.is_none() => Some(Evidence::warn(
                        "no prospective short-circuit current entered, device ratings not compared",
                    )),
                    _ => Some(Evidence::ok(format!(
                        "{} protective devices checked against the prospective current",
                        devices.len()
                    ))),
                }
            }
            "dielectric" => match ratings.insulation_covers_operation()? {
                true => Some(Evidence::ok(format!(
                    "Ui {} V is not below Un {} V",
                    super::num(ratings.number("ui")?),
                    super::num(ratings.number("un")?)
                ))),
                false => Some(Evidence::fail("Ui is below Un")),
            },
            "temperature" => match heat::read(project) {
                Some(h) => {
                    let numbers = format!(
                        "{} W, air rise at the top {} K, shell rise {} K",
                        super::num(h.total_w),
                        super::num(h.rise_top_k),
                        super::num(h.surface_rise_k)
                    );
                    if h.stale(heat_now) {
                        return Some(Evidence::warn(format!(
                            "heat result is out of date, an input changed, recalculate ({numbers}, estimate)"
                        )));
                    }
                    match h.verdict {
                        HeatVerdict::Within => Some(Evidence::ok(format!(
                            "within limits by calculation ({numbers}, estimate)"
                        ))),
                        HeatVerdict::Fails => Some(Evidence::fail(format!(
                            "a heat check fails ({numbers}, estimate)"
                        ))),
                        HeatVerdict::Incomplete => Some(Evidence::warn(
                            "heat calculation incomplete: data or statements missing (state them in Check > Calculations > Assembly heat)",
                        )),
                    }
                }
                None if loss_w > 0.0 => Some(Evidence::warn(format!(
                    "device losses {} W are known; no temperature rise result yet",
                    super::num(loss_w)
                ))),
                None => None,
            },
            _ => None,
        }
    };
    let design = verification::rows(&|id| store::read_design(project, id), &evidence);

    let mut problems = Vec::new();
    for f in ratings.bad_numbers() {
        problems.push(format!("{} is not a number", f.label));
    }
    if ratings.insulation_covers_operation() == Some(false) {
        problems.push("Ui is below Un".into());
    }
    let plate = plate::plate(&ratings);
    Analysis {
        ratings,
        plate,
        short_circuit: sc,
        devices,
        breaker_findings,
        design,
        loss_w,
        loss_unconfirmed: unconfirmed_loss_devices(project),
        ratings_problems: problems,
    }
}

/// The routine record rows of a unit.
pub fn routine_rows(
    project: &Project,
    unit: &str,
) -> Vec<(&'static routine::Item, Option<Record>)> {
    routine::ITEMS
        .iter()
        .map(|i| (i, store::read_routine(project, unit, i.id)))
        .collect()
}

/// The ratings as stored values for the project info, for tests and the
/// app: `(key, value)`.
pub fn rating_properties(r: &Ratings) -> Vec<(String, Value)> {
    super::ratings::FIELDS
        .iter()
        .filter_map(|f| {
            r.entered(f.key)
                .map(|v| (super::ratings::key_of(f), Value::Text(v.to_string())))
        })
        .collect()
}
