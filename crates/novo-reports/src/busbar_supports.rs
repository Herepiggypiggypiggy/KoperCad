//! Busbar supports: how far apart the supports of every busbar in every cabinet may stand at the
//! supply's short-circuit current, how many that makes and what they have to hold. A model
//! (`novo_checks::calc::mechanical`, three-phase fault; two bars: two conductors), not a type test. The longest spacing is
//! that of a simple beam, which is on the safe side; the forces are those of one straight bar on
//! equally spaced rigid supports, where an inner support takes far more than an end support.

use novo_checks::calc::mechanical::{ALUMINIUM, BusFault, BusbarInput, COPPER, check_busbar};
use novo_core::{AnyId, Project, Rail, RailKind, StructureId, Value};

use crate::report::{Dependencies, Report};
use crate::table::{Cell, Column, ReportOutput, Section};

/// Project property: prospective short-circuit current of the supply, kA.
const SHORT_CIRCUIT_KA: &str = "supply.short_circuit_ka";
/// Busbar property: `copper` (default) or `aluminium`.
const MATERIAL: &str = "busbar.material";
/// Busbar property: number of bars in the set (phases, N), 3 when not given.
const BARS: &str = "busbar.bars";
/// Busbar property: distance between the centre lines of the phases of the set, mm.
const PHASE_SPACING: &str = "busbar.phase_spacing_mm";
/// R/X of the fault path assumed for the peak factor. A small value gives a high peak.
const R_OVER_X: f64 = 0.1;

/// One table per cabinet with busbars. The bar is assumed to bend about its weaker side, which
/// gives the shorter span. A busbar object stands for a set of bars, so their phase spacing is
/// given on the busbar; only a single bar takes the distance to the busbar beside it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct BusbarSupports;

impl BusbarSupports {
    pub const ID: &'static str = "busbar_supports";
}

fn positive(r: &Rail, key: &str) -> Option<f64> {
    match r.properties.get(key) {
        Some(Value::Float(f)) if f.is_finite() && *f > 0.0 => Some(*f),
        Some(Value::Int(i)) if *i > 0 => Some(*i as f64),
        _ => None,
    }
}

/// Distance between the phases at this busbar, mm: the figure given on it, or for a single bar
/// the distance to the busbar beside it.
fn spacing_of(bar: &Rail, all: &[&Rail]) -> Option<f64> {
    positive(bar, PHASE_SPACING).or_else(|| {
        let single = positive(bar, BARS).is_some_and(|n| n.round() <= 1.0);
        single.then(|| phase_spacing(bar, all)).flatten()
    })
}

/// Force on an end support and on the most loaded inner support of one straight bar on `spans`
/// equal spans under an even load, as multiples of load per length times span. From the
/// three-moment equation: m(i-1) + 4 m(i) + m(i+1) = -1/2, with no moment at the two ends.
fn reaction_factors(spans: usize) -> (f64, Option<f64>) {
    if spans < 2 {
        return (0.5, None);
    }
    let unknowns = spans - 1;
    let (mut up, mut rhs) = (Vec::new(), Vec::new());
    let (mut last_up, mut last_rhs) = (0.0, 0.0);
    for _ in 0..unknowns {
        let pivot = 4.0 - last_up;
        last_up = 1.0 / pivot;
        last_rhs = (-0.5 - last_rhs) / pivot;
        up.push(last_up);
        rhs.push(last_rhs);
    }
    let mut moment = vec![0.0; spans + 1];
    for i in (0..unknowns).rev() {
        moment[i + 1] = rhs[i] - up[i] * moment[i + 2];
    }
    let end = 0.5 + moment[1];
    let inner = (1..spans)
        .map(|i| 1.0 + moment[i - 1] - 2.0 * moment[i] + moment[i + 1])
        .max_by(f64::total_cmp);
    (end, inner)
}

/// Distance between centre lines to the nearest busbar running the same way and alongside, mm.
fn phase_spacing(bar: &Rail, all: &[&Rail]) -> Option<f64> {
    let ends = |r: &Rail| {
        let from = if r.vertical { r.y } else { r.x };
        (from, from + r.length)
    };
    let across = |r: &Rail| if r.vertical { r.x } else { r.y };
    let (a0, a1) = ends(bar);
    all.iter()
        .filter(|o| o.id != bar.id && o.vertical == bar.vertical)
        .filter(|o| {
            let (b0, b1) = ends(o);
            b0 < a1 && a0 < b1
        })
        .map(|o| (across(o) - across(bar)).abs())
        .filter(|d| *d > 0.0)
        .min_by(f64::total_cmp)
}

/// Supports for one bar: how many, how far apart, and the forces on them.
#[derive(Debug, Clone, PartialEq)]
pub struct SupportPlan {
    pub count: u32,
    pub span_mm: f64,
    pub peak_ka: f64,
    pub end_force_n: f64,
    /// On the most loaded inner support; `None` when there are only the two end supports.
    pub inner_force_n: Option<f64>,
    pub resonance_risk: bool,
}

/// Plans the supports of `bar` at a short-circuit current of `ik_ka` with the phases
/// `spacing_mm` apart. The first and last support stand at the ends.
pub fn support_plan(bar: &Rail, ik_ka: f64, spacing_mm: f64) -> Option<SupportPlan> {
    let aluminium = matches!(bar.properties.get(MATERIAL),
        Some(Value::Text(t)) if t.trim().to_lowercase().starts_with("alu"));
    let mut input = BusbarInput {
        ik_a: ik_ka * 1000.0,
        r_over_x: R_OVER_X,
        spacing_mm,
        span_mm: bar.length,
        depth_mm: bar.width.min(bar.height),
        breadth_mm: bar.width.max(bar.height),
        material: if aluminium { ALUMINIUM } else { COPPER },
        ..BusbarInput::typical()
    };
    // A set of two bars is single phase or DC: the whole force, not the three-phase share.
    if positive(bar, BARS).is_some_and(|n| n.round() == 2.0) {
        input.fault = BusFault::TwoConductor;
    }
    let longest = check_busbar(&input).ok()?.max_span_mm;
    // Spans between supports; the same figure the table prints, so no rounding up hides.
    let spans = (bar.length / longest).ceil().max(1.0);
    input.span_mm = bar.length / spans;
    let found = check_busbar(&input).ok()?;
    // For a simple span (`typical`) it gives the force on one support: half the load on a span.
    let load = 2.0 * found.support_force_n;
    let (end, inner) = reaction_factors(spans as usize);
    Some(SupportPlan {
        count: spans as u32 + 1,
        span_mm: input.span_mm,
        peak_ka: found.peak_a / 1000.0,
        end_force_n: end * load,
        inner_force_n: inner.map(|k| k * load),
        resonance_risk: found.resonance_risk,
    })
}

impl Report for BusbarSupports {
    fn id(&self) -> &str {
        Self::ID
    }

    fn title(&self) -> String {
        "Busbar supports".to_owned()
    }

    fn dependencies(&self) -> Dependencies {
        Dependencies::wire_list_inputs()
    }

    fn proposed_by_default(&self) -> bool {
        false
    }

    fn generate(&self, project: &Project) -> ReportOutput {
        let ik = match project.info().properties.get(SHORT_CIRCUIT_KA) {
            Some(Value::Float(f)) if f.is_finite() && *f > 0.0 => Some(*f),
            Some(Value::Int(i)) if *i > 0 => Some(*i as f64),
            _ => None,
        };
        let mut cabinets: Vec<(String, StructureId)> = project
            .structures()
            .filter(|s| s.plate.is_some())
            .map(|s| (s.tag.to_string(), s.id))
            .collect();
        cabinets.sort_by(|a, b| novo_core::natural_cmp(&a.0, &b.0).then(a.1.cmp(&b.1)));
        let mut sections = Vec::new();
        for (tag, id) in cabinets {
            let mut bars: Vec<&Rail> = project
                .all::<Rail>()
                .filter(|r| r.structure == id && r.kind == RailKind::Busbar)
                .collect();
            // The same order, and so the same names, as in the cabinet's heat check.
            bars.sort_by_key(|r| r.id.raw());
            let mut section = Section::new(
                &format!("busbars-{}", id.raw()),
                &format!("{tag} busbar supports (model, not a type test)"),
                vec![
                    Column::new("bar", "Bar", 5.0),
                    Column::new("count", "Supports", 8.0).right(),
                    Column::new("span", "Support spacing mm", 13.0).right(),
                    Column::new("end_force", "End support force N", 13.0).right(),
                    Column::new("inner_force", "Inner support force N", 13.0).right(),
                    Column::new("note", "Note", 30.0),
                    Column::new("size", "Size mm", 8.0),
                    Column::new("length", "Length mm", 9.0).right(),
                    Column::new("spacing", "Phase spacing mm", 12.0).right(),
                    Column::new("peak", "Peak current kA", 11.0).right(),
                ],
            );
            for (n, bar) in bars.iter().enumerate() {
                let spacing = spacing_of(bar, &bars);
                // Centre lines closer than the bar is thick would put one bar inside the next.
                let touching = spacing.is_some_and(|s| s <= bar.width.min(bar.height));
                let plan = ik
                    .zip(spacing.filter(|_| !touching))
                    .and_then(|(ik, spacing)| support_plan(bar, ik, spacing));
                let note = match (ik, spacing, &plan) {
                    (None, ..) => "no short-circuit current given for the supply",
                    (_, None, _) => "give the phase spacing on the busbar card",
                    _ if touching => "the phase spacing is not larger than the bar is thick",
                    (.., None) => "the bar size is not set",
                    (.., Some(p)) if p.resonance_risk => "resonance risk at this spacing",
                    _ => "",
                };
                let unknown = || "unknown".to_owned();
                let of = |f: fn(&SupportPlan) -> String| plan.as_ref().map_or_else(unknown, f);
                section.push(
                    vec![
                        Cell::text(format!("B{}", n + 1)),
                        Cell::number_or_text(of(|p| p.count.to_string())),
                        Cell::number_or_text(of(|p| format!("{:.0}", p.span_mm))),
                        Cell::number_or_text(of(|p| format!("{:.0}", p.end_force_n))),
                        Cell::number_or_text(of(|p| {
                            p.inner_force_n
                                .map_or_else(|| "-".to_owned(), |f| format!("{f:.0}"))
                        })),
                        Cell::text(note),
                        Cell::text(format!("{:.0} x {:.0}", bar.width, bar.height)),
                        Cell::number_or_text(format!("{:.0}", bar.length)),
                        Cell::number_or_text(spacing.map_or_else(unknown, |s| format!("{s:.0}"))),
                        Cell::number_or_text(of(|p| format!("{:.1}", p.peak_ka))),
                    ],
                    vec![AnyId::Rail(bar.id)],
                );
            }
            if !section.rows.is_empty() {
                sections.push(section);
            }
        }
        ReportOutput {
            report: Self::ID.to_owned(),
            title: self.title(),
            revision: project.revision(),
            sections,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::reaction_factors;

    /// Reactions of a continuous beam on equal spans under an even load, as multiples of w l.
    #[test]
    fn the_reactions_are_those_of_a_continuous_beam() {
        let close = |a: f64, b: f64| assert!((a - b).abs() < 1e-12, "{a} is not {b}");
        assert_eq!(reaction_factors(1), (0.5, None));
        for (spans, end, inner) in [
            (2, 3.0 / 8.0, 5.0 / 4.0),
            (3, 2.0 / 5.0, 11.0 / 10.0),
            (4, 11.0 / 28.0, 8.0 / 7.0),
        ] {
            let found = reaction_factors(spans);
            close(found.0, end);
            close(found.1.unwrap(), inner);
        }
    }
}
