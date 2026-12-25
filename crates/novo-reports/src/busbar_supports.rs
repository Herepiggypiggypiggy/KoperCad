//! Busbar supports: how far apart the supports of every busbar in every cabinet may stand at the
//! supply's short-circuit current, how many that makes and what each one has to hold. A model
//! (`novo_checks::calc::mechanical`, simple beam, three-phase fault), not a type test.

use novo_checks::calc::mechanical::{ALUMINIUM, BusbarInput, COPPER, check_busbar};
use novo_core::{AnyId, Project, Rail, RailKind, StructureId, Value};

use crate::report::{Dependencies, Report};
use crate::table::{Cell, Column, ReportOutput, Section};

/// Project property: prospective short-circuit current of the supply, kA.
const SHORT_CIRCUIT_KA: &str = "supply.short_circuit_ka";
/// Busbar property: `copper` (default) or `aluminium`.
const MATERIAL: &str = "busbar.material";
/// R/X of the fault path assumed for the peak factor. A small value gives a high peak.
const R_OVER_X: f64 = 0.1;

/// One table per cabinet with busbars. The bar is assumed to bend about its weaker side, which
/// gives the shorter span; the phase spacing is the distance to the nearest busbar beside it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct BusbarSupports;

impl BusbarSupports {
    pub const ID: &'static str = "busbar_supports";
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

/// Supports for one bar: how many, how far apart, and the force on the most loaded one.
#[derive(Debug, Clone, PartialEq)]
pub struct SupportPlan {
    pub count: u32,
    pub span_mm: f64,
    pub peak_ka: f64,
    pub force_n: f64,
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
        depth_mm: bar.height,
        breadth_mm: bar.width,
        material: if aluminium { ALUMINIUM } else { COPPER },
        ..BusbarInput::typical()
    };
    let longest = check_busbar(&input).ok()?.max_span_mm;
    if !(longest.is_finite() && longest > 0.0) {
        return None;
    }
    // Spans between supports; the same figure the table prints, so no rounding up hides.
    let spans = (bar.length / longest).ceil().max(1.0);
    input.span_mm = bar.length / spans;
    let found = check_busbar(&input).ok()?;
    Some(SupportPlan {
        count: spans as u32 + 1,
        span_mm: input.span_mm,
        peak_ka: found.peak_a / 1000.0,
        force_n: found.support_force_n,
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
            bars.sort_by(|a, b| a.y.total_cmp(&b.y).then(a.x.total_cmp(&b.x)));
            let mut section = Section::new(
                &format!("busbars-{}", id.raw()),
                &format!("{tag} busbar supports (model, not a type test)"),
                vec![
                    Column::new("bar", "Bar", 8.0),
                    Column::new("size", "Size mm", 10.0),
                    Column::new("length", "Length mm", 10.0).right(),
                    Column::new("spacing", "Phase spacing mm", 14.0).right(),
                    Column::new("peak", "Peak current kA", 12.0).right(),
                    Column::new("count", "Supports", 9.0).right(),
                    Column::new("span", "Support spacing mm", 14.0).right(),
                    Column::new("force", "Force per support N", 14.0).right(),
                    Column::new("note", "Note", 30.0),
                ],
            );
            for (n, bar) in bars.iter().enumerate() {
                let spacing = phase_spacing(bar, &bars);
                let plan = ik
                    .zip(spacing)
                    .and_then(|(ik, spacing)| support_plan(bar, ik, spacing));
                let note = match (ik, spacing, &plan) {
                    (None, ..) => "no short-circuit current given for the supply",
                    (_, None, _) => "no busbar runs beside it",
                    (.., None) => "the bar size is not set",
                    (.., Some(p)) if p.resonance_risk => "resonance risk at this spacing",
                    _ => "",
                };
                let unknown = || "unknown".to_owned();
                let of = |f: fn(&SupportPlan) -> String| plan.as_ref().map_or_else(unknown, f);
                section.push(
                    vec![
                        Cell::text(format!("B{}", n + 1)),
                        Cell::text(format!("{:.0} x {:.0}", bar.width, bar.height)),
                        Cell::number_or_text(format!("{:.0}", bar.length)),
                        Cell::number_or_text(spacing.map_or_else(unknown, |s| format!("{s:.0}"))),
                        Cell::number_or_text(of(|p| format!("{:.1}", p.peak_ka))),
                        Cell::number_or_text(of(|p| p.count.to_string())),
                        Cell::number_or_text(of(|p| format!("{:.0}", p.span_mm))),
                        Cell::number_or_text(of(|p| format!("{:.0}", p.force_n))),
                        Cell::text(note),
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
