//! A current stated on a protective device must be one its chosen part can have: inside the
//! setting range of an adjustable part, or the rating of a fixed one. A part that carries
//! neither figure leaves it unchecked, and that is said rather than passed over.

use novo_core::{DeviceId, Project, SymbolRole, Value};

use crate::calc_checks::{SETTING_MAX_A, SETTING_MIN_A, is_estimate};
use crate::checks::{is_adjustable, protects_against_overload};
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
    let stated: Vec<(&str, f64)> = [RATED_CURRENT_A, SETTING_A]
        .into_iter()
        .filter(|key| !is_estimate(&d.properties, key))
        .filter_map(|key| match d.properties.get(key)? {
            Value::Int(i) => Some((key, *i as f64)),
            Value::Float(f) => Some((key, *f)),
            _ => None,
        })
        .filter(|(_, a)| *a > 0.0)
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
        let (_, bad) = stated
            .iter()
            .find(|(_, a)| *a < lo - 1e-9 || *a > hi + 1e-9)?;
        return Some(PartFit::Outside(format!(
            "{tag}: {} A is stated, but its part {} can only be set from {} to {} A: choose a part that reaches {} A, or state a current in that range",
            num(*bad),
            name(part),
            num(lo),
            num(hi),
            num(*bad)
        )));
    }
    // A relay or breaker with a dial is not fixed at the one current its part states.
    let adjustable = project.symbols().any(|s| {
        matches!(s.role, SymbolRole::Device { device: of, .. } if of == device) && is_adjustable(s)
    });
    // The fuse's figure is the one checked; a holder's is only the largest it takes.
    let rated_parts = |holder: bool| {
        parts
            .iter()
            .filter(|p| is_holder(p) == holder)
            .filter_map(|p| {
                Some((
                    crate::calc_checks::number(&p.properties, RATED_CURRENT_A)?,
                    *p,
                ))
            })
            .min_by(|a, b| a.0.total_cmp(&b.0))
    };
    let holder = rated_parts(true);
    let rating = rated_parts(false).or(holder);
    // A current above the holder is wrong whatever sits in it.
    if let Some((most, part)) = holder.filter(|_| !adjustable)
        && let Some((_, a)) = stated.iter().find(|(_, a)| *a > most + 1e-9)
    {
        return Some(PartFit::Outside(format!(
            "{tag}: {} A is stated, but its part {} is a fuse holder rated {} A: choose a holder that takes it",
            num(*a),
            name(part),
            num(most)
        )));
    }
    if let Some((rated, part)) = rating.filter(|_| !adjustable) {
        if is_holder(part) {
            return Some(PartFit::Unknown(format!(
                "{tag}: its part {} is a fuse holder rated {} A, so the {} A stated cannot be checked against it",
                name(part),
                num(rated),
                num(stated[0].1)
            )));
        }
        // The dial of an electronic trip unit sets Ir anywhere up to the rating.
        let electronic = crate::protection::model::electronic_unit(project, device);
        let (_, bad) = stated.iter().find(|(key, a)| {
            if electronic && *key == SETTING_A {
                *a > rated + 1e-9
            } else {
                (*a - rated).abs() > 1e-9
            }
        })?;
        return Some(PartFit::Outside(format!(
            "{tag}: {} A is stated, but its part {} is rated {} A: choose the part with the rating you need",
            num(*bad),
            name(part),
            num(rated)
        )));
    }
    let missing = if adjustable {
        "no setting range"
    } else {
        "no rated current or setting range"
    };
    Some(PartFit::Unknown(format!(
        "{tag}: its part {} carries {missing}, so the {} A stated cannot be checked against it",
        name(first),
        num(stated[0].1)
    )))
}

/// Whether a part only holds a fuse link: its rating is a ceiling, not the fuse's.
fn is_holder(part: &novo_core::Part) -> bool {
    let text = format!("{} {}", part.type_number, part.description).to_lowercase();
    [
        "fuse holder",
        "fuse-holder",
        "fuseholder",
        "fuse block",
        "fuse base",
        "fuse carrier",
        "fuse terminal",
        "fuse socket",
        "fuse switch",
        "fuse-switch",
        "fuse disconnector",
        "with fuses",
        "disconnector with fuse",
    ]
    .iter()
    .any(|w| text.contains(w))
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
