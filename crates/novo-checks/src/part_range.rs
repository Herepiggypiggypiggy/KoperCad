//! A current stated on a protective device must be one its chosen part can have: inside the
//! setting range of an adjustable part, or the rating of a fixed one. A part that carries
//! neither figure leaves it unchecked, and that is said rather than passed over.

use novo_core::{DeviceId, Project, SymbolRole, Value};

use crate::calc_checks::{SETTING_MAX_A, SETTING_MIN_A, is_estimate};
use crate::checks::protects_against_overload;
use crate::{Context, Problem, ProblemKind, Severity};

const RATED_CURRENT_A: &str = "rated_current_a";
const SETTING_A: &str = "setting_a";

pub(crate) enum PartFit {
    Outside(String),
    Unknown(String),
}

/// What the parts of `device` say about the currents stated on it; `None` when nothing is
/// stated, no part is chosen or every stated current fits.
pub(crate) fn judge(project: &Project, device: DeviceId) -> Option<PartFit> {
    let d = project.device(device)?;
    let parts: Vec<_> = d.parts.iter().filter_map(|p| project.part(*p)).collect();
    let first = parts.first()?;
    // Planning estimates are not statements of the user's.
    let stated: Vec<f64> = [RATED_CURRENT_A, SETTING_A]
        .into_iter()
        .filter(|key| !is_estimate(&d.properties, key))
        .filter_map(|key| match d.properties.get(key)? {
            Value::Int(i) => Some(*i as f64),
            Value::Float(f) => Some(*f),
            _ => None,
        })
        .filter(|a| *a > 0.0)
        .collect();
    if stated.is_empty() {
        return None;
    }
    // The figure and the part it came from: a device may carry accessories without any.
    let figure = |key| {
        parts
            .iter()
            .find_map(|p| Some((crate::calc_checks::number(&p.properties, key)?, *p)))
    };
    let name = |p: &novo_core::Part| format!("{} {}", p.manufacturer, p.order_number);
    let tag = d.tag.to_string();
    let num = crate::calc::num;
    if let (Some((lo, part)), Some((hi, _))) = (figure(SETTING_MIN_A), figure(SETTING_MAX_A)) {
        let bad = stated.iter().find(|a| **a < lo - 1e-9 || **a > hi + 1e-9)?;
        return Some(PartFit::Outside(format!(
            "{tag}: {} A is stated, but its part {} can only be set from {} to {} A: choose a part that reaches {} A, or state a current in that range",
            num(*bad),
            name(part),
            num(lo),
            num(hi),
            num(*bad)
        )));
    }
    if let Some((rated, part)) = figure(RATED_CURRENT_A) {
        let bad = stated.iter().find(|a| (**a - rated).abs() > 1e-9)?;
        return Some(PartFit::Outside(format!(
            "{tag}: {} A is stated, but its part {} is rated {} A: choose the part with the rating you need",
            num(*bad),
            name(part),
            num(rated)
        )));
    }
    Some(PartFit::Unknown(format!(
        "{tag}: its part {} carries no rated current or setting range, so the {} A stated cannot be checked against it",
        name(first),
        num(stated[0])
    )))
}

pub(crate) fn run(cx: &Context<'_>, out: &mut Vec<Problem>) {
    let project = cx.project;
    let mut done = std::collections::BTreeSet::new();
    for symbol in project.symbols().filter(|s| protects_against_overload(s)) {
        let SymbolRole::Device { device, .. } = symbol.role else {
            continue;
        };
        if !done.insert(device) {
            continue;
        }
        let found = judge(project, device);
        // A rated current outside the adjustable range is `SettingOutsideRange`'s finding.
        if matches!(found, Some(PartFit::Outside(_)))
            && crate::checks::outside_setting_range(project, device).is_some()
        {
            continue;
        }
        let (message, severity) = match found {
            Some(PartFit::Outside(m)) => (m, Severity::Error),
            Some(PartFit::Unknown(m)) => (m, Severity::Info),
            None => continue,
        };
        let mut problem = Problem::new(ProblemKind::PartRange, vec![device.into()], message);
        problem.severity = severity;
        out.push(problem);
    }
}
