//! A transformer whose secondary does not hold its voltage under the load the
//! drawing puts on it, or while AC contactor coils pull in, or that is loaded
//! beyond its rated power.
//!
//! Runs the simulator with every contact closed (the worst case of the loads
//! the drawing connects) and reads what each transformer with a rated power
//! gives, see `novo_sim::transformer`. Transformers without a rated power are
//! not judged. A rating whose `uk`/`ukr` are not stated is estimated from its
//! size and the finding says so.

use novo_core::Netlist;
use novo_sim::PoleState;
use novo_sim::network::analyse;
use novo_sim::transformer::{COIL_MIN_PCT, RUN_MIN_PCT};

use crate::{Context, Problem, ProblemKind};

pub(crate) fn run(cx: &Context<'_>, netlist: &Netlist, out: &mut Vec<Problem>) {
    let project = cx.project;
    if !project
        .symbols()
        .any(|s| s.symbol.0.contains("/transformers/transformer_") && s.device().is_some())
    {
        return;
    }
    let mut state = PoleState::all_open();
    for s in project.symbols() {
        state.set_all(project, s.id, true);
    }
    let analysis = analyse(project, netlist, &state);
    for flow in &analysis.transformers {
        let Some(device) = project.symbol(flow.symbol).and_then(|s| s.device()) else {
            continue;
        };
        let tag = novo_wiring::sources::tag_of(project, device).unwrap_or_default();
        let basis = if flow.rating.basis.is_estimate() {
            " (estimate: uk and ukr are not stated)"
        } else {
            ""
        };
        let mut problem = |text: String| {
            out.push(Problem::new(
                ProblemKind::TransformerRegulation,
                vec![flow.symbol.into()],
                text,
            ));
        };
        if flow.load_pct > 100.0 + 1e-6 {
            problem(format!(
                "Transformer {tag} carries {:.0} % of its rating ({:.0} VA of {:.0} VA) with every contact closed",
                flow.load_pct,
                flow.rating.s_va * flow.load_pct / 100.0,
                flow.rating.s_va
            ));
        }
        if flow.current > 1e-6 && flow.loaded_pct() < RUN_MIN_PCT {
            problem(format!(
                "Transformer {tag} secondary falls to {:.1} V, {:.1} % of {:.1} V, at {:.0} % load{basis}",
                flow.loaded_v,
                flow.loaded_pct(),
                flow.no_load_v,
                flow.load_pct
            ));
        }
        if let Some(pull) = flow.inrush_pct.filter(|p| *p < COIL_MIN_PCT) {
            problem(format!(
                "Transformer {tag} secondary falls to {pull:.1} % while the contactor coils pull in, below the {COIL_MIN_PCT:.0} % a coil needs to close{basis}"
            ));
        }
    }
}
