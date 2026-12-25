//! Several complete plate layouts for one cabinet, side by side: each places every device again
//! with its own rule set on a copy of the project and is then measured with the same routing and
//! heat models the cabinet uses. Nothing is changed until one is applied.

use novo_core::{Command, ModelError, Project, RailId, Result, StructureId, Tx};
use novo_layout::model::{apply_plan, load, place_other_surfaces, unplace_device};
use novo_layout::rules::RuleSet;

/// One way to lay out the plate, with what it costs and gives.
#[derive(Debug, Clone, PartialEq)]
pub struct LayoutOption {
    pub key: &'static str,
    pub name: &'static str,
    /// What the rule set does differently.
    pub what: &'static str,
    /// Devices on the plate or the door.
    pub placed: usize,
    /// Devices this layout found no place for.
    pub unplaced: usize,
    /// Power and signal ducts had to come closer than the rule asks.
    pub separation_relaxed: bool,
    /// Height of the plate left under the lowest device or level duct, mm.
    pub free_below_mm: f64,
    /// Wire in this cabinet, mm, from the routing (an estimate).
    pub wire_mm: f64,
    /// Wires with no duct path or drawn across a device.
    pub wire_problems: usize,
    /// Smallest temperature margin of any device, K (heat model estimate); `None` when no
    /// device has a loss or a limit to judge.
    pub tightest_margin_k: Option<f64>,
    /// Devices over their temperature limit (heat model estimate).
    pub over_limit: usize,
}

type Variant = (&'static str, &'static str, &'static str, fn(&mut RuleSet));

const VARIANTS: [Variant; 4] = [
    (
        "standard",
        "Standard",
        "The standard rules, as Place all uses them.",
        |_| {},
    ),
    (
        "cool",
        "Cool",
        "Twice the gap beside hot devices and more room between rails.",
        |r| {
            r.hot_gap *= 2.0;
            r.row_gap *= 1.25;
        },
    ),
    (
        "tidy",
        "One row per group",
        "Every group of devices keeps its own rail; rows are not shared.",
        |r| r.share_rows = false,
    ),
    (
        "open",
        "Room to work",
        "Wider gaps between neighbours on a rail.",
        |r| r.gap *= 2.0,
    ),
];

fn rules_of(key: &str) -> Option<RuleSet> {
    let (.., change) = VARIANTS.iter().find(|v| v.0 == key)?;
    let mut rules = RuleSet::standard();
    change(&mut rules);
    Some(rules)
}

/// Takes the cabinet's rails, ducts and placements off and places everything again by `rules`.
/// Returns how many devices found no place and whether the separation was relaxed.
fn rebuild(tx: &mut Tx<'_>, cab: StructureId, rules: &RuleSet) -> Result<(usize, bool)> {
    let layout = load(tx.project(), cab)
        .ok_or_else(|| ModelError::Format("that enclosure has no mounting plate".into()))?;
    for p in &layout.placements {
        unplace_device(tx, p.id)?;
    }
    let rails = layout
        .rails
        .iter()
        .map(|r| r.id)
        .chain(layout.ducts.iter().map(|d| d.id));
    for id in rails {
        let rail = RailId::from(id);
        // Ducts fitted at delivery are not records of the project and stay.
        if tx.project().get::<novo_core::Rail>(rail).is_some() {
            tx.execute(Command::DeleteRail { rail })?;
        }
    }
    let layout = load(tx.project(), cab).expect("the plate is still there");
    let (plan, why) = novo_layout::autoplan::plan(tx.project(), cab, &layout, rules);
    apply_plan(tx, cab, &plan)?;
    place_other_surfaces(tx, cab)?;
    Ok((plan.unplaced.len(), why.separation_relaxed))
}

/// Applies the layout called `key` to the project, as one edit inside `tx`.
pub fn apply_layout_option(tx: &mut Tx<'_>, cab: StructureId, key: &str) -> Result<()> {
    let rules =
        rules_of(key).ok_or_else(|| ModelError::Format(format!("no layout called {key}")))?;
    rebuild(tx, cab, &rules).map(|_| ())
}

/// Every layout of the cabinet, standard first. Empty when the enclosure has no plate.
pub fn layout_options(project: &Project, cab: StructureId) -> Vec<LayoutOption> {
    VARIANTS
        .iter()
        .filter_map(|&(key, name, what, _)| {
            let rules = rules_of(key)?;
            let mut copy = project.clone();
            let ((unplaced, separation_relaxed), _) = copy
                .transact("Compare layouts", |tx| rebuild(tx, cab, &rules))
                .ok()?;
            Some(measure(
                &copy,
                cab,
                LayoutOption {
                    key,
                    name,
                    what,
                    placed: 0,
                    unplaced,
                    separation_relaxed,
                    free_below_mm: 0.0,
                    wire_mm: 0.0,
                    wire_problems: 0,
                    tightest_margin_k: None,
                    over_limit: 0,
                },
            ))
        })
        .collect()
}

fn measure(project: &Project, cab: StructureId, mut out: LayoutOption) -> LayoutOption {
    if let Some(layout) = load(project, cab) {
        out.placed = layout.placements.len();
        let lowest = layout
            .on_plate()
            .iter()
            .map(|p| p.footprint().y + p.footprint().h)
            .chain(
                layout
                    .ducts
                    .iter()
                    .filter(|d| !d.vertical)
                    .map(|d| d.planning_block(&layout.plate))
                    .map(|r| r.y + r.h),
            )
            .fold(layout.plate.margin, f64::max);
        out.free_below_mm = (layout.plate.height - layout.plate.margin - lowest).max(0.0);
    }
    let routed = novo_routing::model::route_project(project);
    for (_, plan) in routed.plans.iter().filter(|(id, _)| *id == cab) {
        out.wire_mm = plan.routes.iter().map(|r| r.length_mm).sum();
        out.wire_problems = plan
            .problems
            .iter()
            .filter(|p| {
                matches!(
                    p,
                    novo_routing::Problem::FreeAir { .. }
                        | novo_routing::Problem::StubThroughDevice { .. }
                )
            })
            .count();
    }
    heat(project, cab, &mut out);
    out
}

fn heat(project: &Project, cab: StructureId, out: &mut LayoutOption) {
    let options = novo_thermal::bridge::BridgeOptions::default();
    let Ok(bridge) = novo_thermal::bridge::scenario_from_project(project, cab, &options) else {
        return;
    };
    if bridge.report.placed == 0 {
        return;
    }
    let quick = novo_thermal::Options {
        bands: false,
        advice: false,
    };
    let Ok(result) = novo_thermal::simulate_steady_with(&bridge.scenario, quick) else {
        return;
    };
    let margins = result.devices.iter().filter_map(|d| d.margin_k);
    out.over_limit = margins.clone().filter(|m| *m < 0.0).count();
    out.tightest_margin_k = margins.min_by(f64::total_cmp);
}
