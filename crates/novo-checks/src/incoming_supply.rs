//! The incoming switch or main fuse against the project: does the estimated demand fit its rated
//! current, and can it take the supply's fault current. Reads project properties that the
//! builders of a board and of a motor control centre keep, and says "not known" for any figure
//! the comparison needs and does not have, so a missing figure never reads as a pass.
//!
//! | Key | Where | Meaning |
//! | --- | --- | --- |
//! | `incoming.rated_a` | project | rated current of the incoming switch or main fuse, A (a board without it falls back to `board.main_a`) |
//! | `incoming.demand_a` | project | estimated demand current on it, A (fallback `board.demand_a`) |
//! | `incoming.rating_ka` | project | short-circuit rating of the device, kA (breaking capacity, or short-time withstand) |
//! | `incoming.rating_basis` | project | what that rating is (`Icw, 1 s`, `planning breaking capacity`) |
//! | `incoming.device` | project | the product tag of the device (`Q1`), where the problem is marked |
//! | `supply.short_circuit_ka` (or the transformer data) | project | the fault current to compare |
//!
//! Nothing is checked in a project that keeps no incoming rating: there is no device to compare.
//! Every demand is an estimate and the message says so; the rating stays a planning value until
//! the data sheet of the real device is read.

use novo_core::{AnyId, Project, Properties, Value};

use crate::{Context, Problem, ProblemKind, Severity};

pub const INCOMING_RATED_A: &str = "incoming.rated_a";
pub const INCOMING_DEMAND_A: &str = "incoming.demand_a";
pub const INCOMING_RATING_KA: &str = "incoming.rating_ka";
pub const INCOMING_RATING_BASIS: &str = "incoming.rating_basis";
pub const INCOMING_DEVICE: &str = "incoming.device";

/// A number kept as a number or as text.
pub(crate) fn figure(props: &Properties, key: &str) -> Option<f64> {
    match props.get(key)? {
        Value::Int(i) => Some(*i as f64),
        Value::Float(f) => Some(*f),
        Value::Text(t) => t.trim().parse().ok(),
        _ => None,
    }
    .filter(|v: &f64| v.is_finite() && *v > 0.0)
}

fn num(a: f64) -> String {
    crate::calc::num(a)
}

/// The main fuse of a board that keeps one: the figure the incoming check reads
/// (`incoming.rated_a`, else `board.main_a`), and for the oldest boards the text of its wizard
/// answer `board.config.main_a`.
pub(crate) fn main_fuse_a(props: &Properties) -> Option<f64> {
    // Only a board that keeps a main fuse has one: an MCC lineup also writes `incoming.rated_a`,
    // but that is the rating of its incoming switch, and no fuse is stated.
    let kept = figure(props, "board.main_a").or_else(|| figure(props, "board.config.main_a"))?;
    Some(figure(props, INCOMING_RATED_A).unwrap_or(kept))
}

/// Whether a device is where the main fuse's current enters the board: the one `incoming.device`
/// names (the main switch-disconnector), the one described as the main switch, or the selective
/// main residual current device behind it (TT).
pub(crate) fn is_main_device(props: &Properties, d: &novo_core::Device) -> bool {
    crate::calc_checks::text(props, INCOMING_DEVICE)
        .is_some_and(|code| d.tag.product.last().is_some_and(|p| p == code))
        || d.description == "Main switch"
        || d.description.starts_with("Main residual current device")
}

pub(crate) fn run(cx: &Context<'_>, out: &mut Vec<Problem>) {
    let project = cx.project;
    let props = &project.info().properties;
    let Some(rated) = figure(props, INCOMING_RATED_A).or_else(|| figure(props, "board.main_a"))
    else {
        return;
    };
    let mut say = |severity: Severity, text: String| {
        let mut p = Problem::new(ProblemKind::IncomingSupply, marks(project, props), text);
        p.severity = severity;
        out.push(p);
    };
    match figure(props, INCOMING_DEMAND_A).or_else(|| figure(props, "board.demand_a")) {
        Some(demand) if demand > rated => say(
            Severity::Warning,
            format!(
                "The estimated demand of {} A is above the {} A of the incoming switch or main \
                 fuse ({:.0} %). Choose a larger one, or lower the connected load or the \
                 diversity. The demand is an estimate (planning value).",
                num(demand),
                num(rated),
                demand / rated * 100.0
            ),
        ),
        Some(_) => {}
        None => say(
            Severity::Info,
            format!(
                "Demand not known: the {} A incoming switch or main fuse cannot be compared with \
                 the load, because the project states no estimated demand.",
                num(rated)
            ),
        ),
    }
    // The stated current as typed; a transformer and network give the derived maximum.
    // The larger of the two: a typed figure that is a minimum fault current must not hide the
    // maximum derived from transformer and network (RR-4329-2).
    let typed = crate::calc_checks::supply_ik_ka(project);
    let from_transformer = figure(props, crate::calc_checks::SUPPLY_TRANSFORMER_KVA).is_some()
        && figure(props, crate::calc_checks::SUPPLY_UK_PERCENT).is_some();
    let fault = if from_transformer {
        match (typed, crate::calc_checks::supply_max_ka(project)) {
            (Some(a), Some(b)) => Some(a.max(b)),
            (a, b) => a.or(b),
        }
    } else {
        typed.or_else(|| crate::calc_checks::supply_max_ka(project))
    };
    let rating = figure(props, INCOMING_RATING_KA);
    match (fault, rating) {
        (Some(fault), Some(rating)) if fault > rating => {
            let basis = crate::calc_checks::text(props, INCOMING_RATING_BASIS)
                .map(|b| format!(" ({b})"))
                .unwrap_or_default();
            say(
                Severity::Error,
                format!(
                    "The supply can deliver {} kA at the incoming switch or main fuse, above the \
                     {} kA{basis} it is rated for. Choose a device with a higher rating, or put \
                     a current-limiting device ahead of it (planning value).",
                    num(fault),
                    num(rating)
                ),
            );
        }
        (Some(_), Some(_)) => {}
        (None, _) => say(
            Severity::Info,
            "Fault current not known: the project states no supply short-circuit current, so the \
             incoming switch or main fuse is not compared with it."
                .to_owned(),
        ),
        (Some(fault), None) => {
            let why = crate::calc_checks::text(props, INCOMING_RATING_BASIS)
                .map(|b| format!(" ({b})"))
                .unwrap_or_default();
            say(
                Severity::Info,
                format!(
                    "Short-circuit rating not stated: the {} kA supply is not compared with the \
                     incoming switch or main fuse, because no rating is stated for it{why}. Enter \
                     the withstand current (Icw) or the conditional rating with its back-up fuse \
                     or breaker from the data sheet.",
                    num(fault)
                ),
            )
        }
    }
}

/// The device named by `incoming.device`, else the first page, so the problem has a place.
fn marks(project: &Project, props: &Properties) -> Vec<AnyId> {
    if let Some(code) = crate::calc_checks::text(props, INCOMING_DEVICE)
        && let Some(d) = project
            .devices()
            .find(|d| d.tag.product.last().is_some_and(|p| p == code))
    {
        let symbols: Vec<AnyId> = project
            .symbols()
            .filter(|s| s.device() == Some(d.id))
            .map(|s| s.id.into())
            .collect();
        return if symbols.is_empty() {
            vec![AnyId::Device(d.id)]
        } else {
            symbols
        };
    }
    project
        .pages()
        .next()
        .map(|p| vec![AnyId::Page(p.id)])
        .unwrap_or_default()
}
