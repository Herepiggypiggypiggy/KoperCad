//! A transformer supplied on the wrong primary tap: the voltage its primary
//! gets differs from the one the tap is rated for by more than the usual
//! tolerance, so every secondary voltage is off by the same ratio (the
//! simulator follows it, see `novo-sim`), or the supply is wired to more than
//! one tap at once.
//!
//! Reads the potentials on the nets of `1.1` and of each primary tap and the
//! voltages the user stated for the taps in the tap editor (`taps.primary`).
//! A tap with no stated voltage, or a primary whose supply voltage is not
//! known, is not judged: nothing is assumed.

use novo_core::Netlist;
use novo_wiring::{sources, taps};

use crate::{Context, Problem, ProblemKind};

/// How far the supply may be from the rated tap voltage before it is reported
/// (IEC 60076-1 and the usual supply tolerance of plus and minus 5 %).
pub const TOLERANCE: f64 = 0.05;

pub(crate) fn run(cx: &Context<'_>, netlist: &Netlist, out: &mut Vec<Problem>) {
    let project = cx.project;
    for inst in project.symbols() {
        if !inst.symbol.0.contains("/transformers/transformer_1ph") {
            continue;
        }
        let Some(device) = inst.device() else {
            continue;
        };
        let Some(tag) = sources::tag_of(project, device) else {
            continue;
        };
        let fed = taps::fed_taps(project, netlist, inst);
        if fed.len() > 1 {
            let names: Vec<&str> = fed.iter().map(|f| f.tap.as_str()).collect();
            out.push(Problem::new(
                ProblemKind::TransformerTap,
                vec![inst.id.into()],
                format!(
                    "Transformer {tag} is supplied on more than one primary tap ({})",
                    names.join(", ")
                ),
            ));
            continue;
        }
        let [one] = fed.as_slice() else {
            continue;
        };
        let Some(rated) = one.rated.filter(|r| *r > 0.0) else {
            continue;
        };
        let off = one.applied / rated - 1.0;
        if off.abs() <= TOLERANCE {
            continue;
        }
        let better = taps::Taps::of_placed(project, device).and_then(|t| {
            t.primary
                .iter()
                .filter(|p| p.name != one.tap)
                .filter_map(|p| {
                    p.voltage
                        .filter(|v| *v > 0.0)
                        .map(|v| (p, one.applied / v - 1.0))
                })
                .filter(|(_, o)| o.abs() <= TOLERANCE)
                .min_by(|a, b| a.1.abs().total_cmp(&b.1.abs()))
                .map(|(p, _)| format!("; tap {} ({:.0} V) fits", p.name, p.voltage.unwrap_or(0.0)))
        });
        out.push(Problem::new(
            ProblemKind::TransformerTap,
            vec![inst.id.into()],
            format!(
                "Transformer {tag}: {:.0} V on tap {} ({rated:.0} V) is {:+.1} % from its rating, the secondary follows{}",
                one.applied,
                one.tap,
                off * 100.0,
                better.unwrap_or_default()
            ),
        ));
    }
}
