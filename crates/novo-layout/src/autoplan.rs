//! The plan for what is not placed yet, the same for the Cabinet window's Place all and for
//! Ask Claude's build_cabinet: the surface rules sort the devices (plate, door, other
//! surfaces), the plate is planned around what is already there, and empty rails are reused.
//! Pure: reads the project and the layout, changes nothing.

use crate::plan::Plan;
use crate::rules::{Explanation, RuleSet, Spec, place_all_around};
use crate::state::CabinetLayout;
use novo_core::{Project, StructureId};

/// The devices not yet placed, sorted by the structure's surface rules
/// (`surface_rules` property): `plate` stays here, `others` belong on the
/// door or another surface. Without an enclosure there is no other surface,
/// so everything stays on the plate and the problems say so.
pub fn surface_split(
    project: &Project,
    structure: StructureId,
    layout: &CabinetLayout,
) -> crate::surface_rules::Split {
    use crate::surface_rules::{Split, split};
    let specs: Vec<Spec> = crate::rules::model::specs(project, structure)
        .into_iter()
        .filter(|s| !layout.placements.iter().any(|p| p.id == s.id))
        .collect();
    let (rules, mut problems) = crate::rules::model::surface_rules(project, structure);
    let Some(enclosure) = layout.enclosure.as_ref() else {
        if !rules.standard && !rules.rules.is_empty() {
            problems.push(
                "Surface rules need the inside size of the enclosure; every device stays on the plate"
                    .to_owned(),
            );
        } else if rules.standard {
            let wanting = specs
                .iter()
                .filter(|s| {
                    s.surface
                        .as_deref()
                        .or_else(|| rules.surface_for(&s.kind))
                        .is_some_and(|name| name != crate::surfaces::MAIN_PLATE)
                })
                .count();
            if wanting > 0 {
                problems.push(format!(
                    "{wanting} pilot {} (push buttons, lamps, meters) belong on the door; \
                     {} stay on the plate until the enclosure has an inside size and a door (Cabinet, Door)",
                    if wanting == 1 { "device" } else { "devices" },
                    if wanting == 1 { "it" } else { "they" },
                ));
            }
        }
        return Split {
            plate: specs,
            others: Vec::new(),
            problems,
        };
    };
    let (surfaces, _) = crate::surfaces::Surfaces::from_enclosure(
        enclosure,
        &layout.plate,
        &crate::model::extra_surfaces(project, structure),
    );
    let mut out = split(&specs, &rules, &surfaces);
    problems.append(&mut out.problems);
    out.problems = problems;
    out
}

/// Plans for the devices the surface rules send to other surfaces, one per
/// surface, in the order of `split.others`. A surface the enclosure does
/// not have gets no plan.
pub fn surface_plans(
    project: &Project,
    structure: StructureId,
    layout: &CabinetLayout,
    split: &crate::surface_rules::Split,
) -> Vec<(String, Plan)> {
    let Some(enclosure) = layout.enclosure.as_ref() else {
        return Vec::new();
    };
    let (surfaces, _) = crate::surfaces::Surfaces::from_enclosure(
        enclosure,
        &layout.plate,
        &crate::model::extra_surfaces(project, structure),
    );
    split
        .others
        .iter()
        .filter_map(|(name, specs)| {
            crate::surface_rules::plan_surface(&surfaces, name, specs)
                .map(|plan| (name.clone(), plan))
        })
        .collect()
}

/// The plan for the devices not yet placed, by the rules, below what is
/// already on the plate; with the reason for every decision.
pub fn plan(
    project: &Project,
    structure: StructureId,
    layout: &CabinetLayout,
    rules: &RuleSet,
) -> (Plan, Explanation) {
    let specs = surface_split(project, structure, layout).plate;
    // Ducts and devices already on the plate are kept clear, not planned over:
    // what is left of the plate, wherever it is, takes the new devices.
    let blocked: Vec<_> = layout
        .ducts
        .iter()
        .map(|d| d.planning_block(&layout.plate))
        .chain(
            layout
                .busbars
                .iter()
                .map(|b| b.planning_block(&layout.plate)),
        )
        .chain(layout.placements.iter().map(|p| p.footprint()))
        .collect();
    let (mut plan, mut why) = place_all_around(
        &layout.plate,
        &specs,
        rules,
        layout.rails.iter().map(|r| r.id + 1).max().unwrap_or(1),
        0.0,
        &blocked,
    );
    // Rails the person added by hand and left empty take the rows planned
    // beside them instead of staying empty (CAB-210).
    let ducts: Vec<_> = layout.ducts.iter().map(|d| d.footprint()).collect();
    crate::reuse::reuse_empty_rails(
        &mut plan,
        &mut why,
        &layout.rails,
        &layout.placements,
        &ducts,
        layout.plate.usable(),
        &specs,
    );
    (plan, why)
}
