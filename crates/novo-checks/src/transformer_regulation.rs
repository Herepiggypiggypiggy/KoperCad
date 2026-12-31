//! A transformer whose secondary does not hold its voltage under the load the
//! drawing puts on it, or while AC contactor coils pull in, or that is loaded
//! beyond its rated power.
//!
//! Runs the simulator with every contact closed (the worst case of the loads
//! the drawing connects) and reads what each transformer with a rated power
//! gives, see `novo_sim::transformer`. Transformers without a rated power are
//! not judged. A rating whose `uk`/`ukr` are not stated is estimated from its
//! size and the finding says so.
//!
//! One more finding reads the same analysis (two transformers on one
//! secondary cannot be drawn: the editor refuses to join two sources, so a
//! clock-number mismatch in parallel is not a case the drawing can reach):
//!
//! * Magnetising inrush: a transformer switched on draws a decaying peak of
//!   `inrush_ratio` times its rated primary current (typical for its size
//!   unless the device states `inrush_ratio` and `inrush_tau_s`). The protective
//!   device ahead of it (`Study::protecting`) is judged on the time-current
//!   band: at every moment the RMS-equivalent envelope is compared with the
//!   time the band takes to trip (fast edge: may trip, slow edge: will trip).

use novo_core::Netlist;
use novo_sim::PoleState;
use novo_sim::network::analyse;
use novo_sim::transformer::{COIL_MIN_PCT, RUN_MIN_PCT};

use crate::protection::TripCurve;
use crate::protection::model::Study;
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
            let mut together = String::new();
            let mut notes = String::new();
            if let Some(p) = flow.pull_in {
                together = format!(
                    " with {} {} pulling in together (the most one command switches) and the others holding",
                    p.together,
                    if p.together == 1 { "coil" } else { "coils" }
                );
                if p.untraced > 0 {
                    notes.push_str(&format!(
                        "; {} of the coils could be traced to no command and are counted one at a time",
                        p.untraced
                    ));
                }
                if p.coil_estimated {
                    notes.push_str("; coil power is an estimate");
                }
            }
            problem(format!(
                "Transformer {tag} secondary falls to {pull:.1} %{together}, below the {COIL_MIN_PCT:.0} % a coil needs to close{notes}{basis}"
            ));
        }
    }

    let flows = &analysis.transformers;
    if flows.is_empty() {
        return;
    }
    let study = Study::read(project, netlist);
    for flow in flows {
        let (Some(u1), Some(symbol)) = (flow.primary_v, project.symbol(flow.symbol)) else {
            continue;
        };
        let tag = symbol
            .device()
            .and_then(|d| novo_wiring::sources::tag_of(project, d))
            .unwrap_or_default();
        let i1n = match flow.rating.phases {
            3 => flow.rating.s_va / (3f64.sqrt() * u1),
            _ => flow.rating.s_va / u1,
        };
        let m = flow.magnetising;
        for &d in &study.protecting(project, netlist, symbol) {
            let dev = &study.devices[d];
            let (verdict, at) = inrush_verdict(&dev.device.curve, |t| m.rms_at(i1n, t));
            if verdict == Verdict::Ok {
                continue;
            }
            let basis = if m.stated {
                ""
            } else {
                " (estimate: typical inrush for its size)"
            };
            out.push(Problem::new(
                ProblemKind::TransformerRegulation,
                vec![flow.symbol.into()],
                format!(
                    "Transformer {tag}: magnetising inrush of about {:.0} A peak ({:.1} x rated, decaying in {:.2} s) {} {} ({:.0} A){basis}; at {at:.2} s it is {:.0} A",
                    m.peak_a(i1n),
                    m.ratio,
                    m.tau_s,
                    if verdict == Verdict::Trips {
                        "will trip"
                    } else {
                        "may trip"
                    },
                    dev.tag,
                    dev.device.curve.rated_a,
                    m.rms_at(i1n, at),
                ),
            ));
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Verdict {
    Ok,
    /// The fast edge of the band is reached.
    Maybe,
    /// The slow edge is reached: certain to trip.
    Trips,
}

/// Judges a decaying current `i_rms(t)` against a device's band: at time `t`
/// after switching on, the device has tripped when the time its band takes at
/// the then-current is no longer than `t`. Returns the verdict and the time
/// at which the worst case is met.
fn inrush_verdict(curve: &TripCurve, i_rms: impl Fn(f64) -> f64) -> (Verdict, f64) {
    let mut worst = (Verdict::Ok, 0.0);
    // Log-spaced from a quarter cycle to ten seconds.
    for k in 0..=80 {
        let t = 0.005 * (10.0f64 / 0.005).powf(f64::from(k) / 80.0);
        let Some((lo, hi)) = curve.trip_time_range(i_rms(t)) else {
            continue;
        };
        let v = if hi <= t {
            Verdict::Trips
        } else if lo <= t {
            Verdict::Maybe
        } else {
            Verdict::Ok
        };
        if v == Verdict::Trips {
            return (v, t);
        }
        if v == Verdict::Maybe && worst.0 == Verdict::Ok {
            worst = (v, t);
        }
    }
    worst
}
