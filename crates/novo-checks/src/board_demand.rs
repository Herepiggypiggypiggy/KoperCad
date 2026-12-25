//! A board whose estimated demand is above its main fuse.

use novo_core::{AnyId, Properties, Value};

use crate::{Context, Problem, ProblemKind};

/// Estimated demand of the busiest phase, after diversity, written by the
/// board builder (A).
const DEMAND_A: &str = "board.demand_a";
/// Rating of the board's main fuse (A).
const MAIN_A: &str = "board.main_a";
/// The main switch of a drawn board.
const MAIN_SWITCH: &str = "-Q1";

fn amps(properties: &Properties, key: &str) -> Option<f64> {
    match properties.get(key)? {
        Value::Float(f) => Some(*f),
        Value::Int(i) => Some(*i as f64),
        _ => None,
    }
    .filter(|a| a.is_finite() && *a > 0.0)
}

pub(crate) fn run(cx: &Context<'_>, out: &mut Vec<Problem>) {
    let info = &cx.project.info().properties;
    let (Some(demand), Some(main)) = (amps(info, DEMAND_A), amps(info, MAIN_A)) else {
        return;
    };
    if demand <= main {
        return;
    }
    let at: Vec<AnyId> = cx
        .project
        .devices()
        .filter(|d| d.tag.to_string().ends_with(MAIN_SWITCH))
        .take(1)
        .map(|d| AnyId::Device(d.id))
        .collect();
    out.push(Problem::new(
        ProblemKind::BoardDemand,
        at,
        format!(
            "Estimated demand {demand:.1} A on the busiest phase is above the {main:.0} A main fuse"
        ),
    ));
}
