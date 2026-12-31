//! The plan for what is not placed yet, the same for the Cabinet window's Place all and for
//! Ask Claude's build_cabinet: the surface rules sort the devices (plate, door, other
//! surfaces), the plate is planned around what is already there, and empty rails are reused.
//! Pure: reads the project and the layout, changes nothing.

use crate::plan::Plan;
use crate::rules::{Explanation, RuleSet, Spec, place_all_around};
use crate::state::CabinetLayout;
use crate::{Placement, Rect};
use novo_core::{Project, StructureId};

/// The devices not yet placed, sorted by the structure's surface rules
/// (`surface_rules` property): `plate` stays here, `others` belong on the
/// door or another surface. Without an enclosure there is no door, so those
/// devices are in neither list: they stay unplaced and the problems say why.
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
        // No inside size means no door: what belongs elsewhere is not put on the plate instead.
        let (elsewhere, plate): (Vec<Spec>, Vec<Spec>) = specs.into_iter().partition(|s| {
            s.surface
                .as_deref()
                .or_else(|| rules.surface_for(&s.kind))
                .is_some_and(|name| name != crate::surfaces::MAIN_PLATE)
        });
        let n = elsewhere.len();
        if n > 0 && rules.standard {
            problems.push(format!(
                "{n} pilot {} (push buttons, lamps, meters) {} on the door and {} unplaced: \
                 the enclosure has no inside size and door yet (Cabinet, Door). \
                 Set Mounted to In the cabinet to put one on the plate anyway",
                if n == 1 { "device" } else { "devices" },
                if n == 1 { "belongs" } else { "belong" },
                if n == 1 { "stays" } else { "stay" },
            ));
        } else if n > 0 {
            problems.push(format!(
                "Surface rules need the inside size of the enclosure: {n} {} they send off the \
                 plate {} unplaced",
                if n == 1 { "device" } else { "devices" },
                if n == 1 { "stays" } else { "stay" },
            ));
        }
        return Split {
            plate,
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

/// Share of a duct's cross-section the router lets wires take (the routing rules' default).
const FILL_LIMIT: f64 = 0.5;
/// Spare room kept in the trunk beyond the estimate, so the router's fill penalty (from 80 percent)
/// does not push wires out of it.
const HEADROOM: f64 = 1.2;
/// The spare room in a trunk that is already wide: with hundreds of wires the estimate falls short
/// by more, and a 0.5 % overfull trunk is a warning on the finished cabinet.
const WIDE_HEADROOM: f64 = 1.3;
/// The trunk width from which [`WIDE_HEADROOM`] applies, mm.
const WIDE_TRUNK_MM: f64 = 80.0;
/// The share of a wire's room that a wire to a potential feed takes in the trunk.
const FEED_LINK_SHARE: f64 = 0.35;
/// Diameter of a wire without a size, mm (the router's default).
const GUESSED_WIRE_MM: f64 = 3.0;
/// Standard duct widths and the deepest standard duct, mm.
const DUCT_WIDTHS_MM: [f64; 6] = [25.0, 40.0, 60.0, 80.0, 100.0, 120.0];
const DUCT_DEEPEST_MM: f64 = 100.0;

/// The cross-section (mm squared) the wires between the devices `ids` need at the duct fill
/// limit: every wire with a pin on two of those devices, sized by its cross-section. Nearly every
/// wire of a cabinet runs between rows, because the rows are sorted by kind, so all of them have
/// to pass the trunk that joins the rows: this is the trunk's demand, an upper estimate.
fn wire_demand_mm2(project: &Project, ids: &std::collections::BTreeSet<u64>) -> f64 {
    let device_of = |e: &novo_core::Endpoint| {
        let pin = e.as_pin()?;
        let symbol = project.symbol(pin.symbol)?;
        match &symbol.role {
            novo_core::SymbolRole::Device { device, .. } => Some(device.raw()),
            novo_core::SymbolRole::Terminal { .. } => Some(
                project
                    .terminal(symbol.terminal_of_pin(pin.pin)?)?
                    .strip
                    .raw(),
            ),
            _ => None,
        }
    };
    let mut area = 0.0;
    for w in project.wires() {
        // A wire to a potential feed is joined to the other pins of its potential on the plate
        // (the router's `wire_connections`). Those links run mostly inside a row and only a few
        // pass the trunk, so such a wire counts for a quarter of a wire.
        let feed = |e: &novo_core::Endpoint| {
            e.as_pin()
                .and_then(|p| project.symbol(p.symbol))
                .is_some_and(|s| matches!(s.role, novo_core::SymbolRole::PotentialFeed { .. }))
        };
        let weight = match (device_of(&w.from), device_of(&w.to)) {
            (Some(a), Some(b)) if a != b && ids.contains(&a) && ids.contains(&b) => 1.0,
            (Some(a), None) if feed(&w.to) && ids.contains(&a) => FEED_LINK_SHARE,
            (None, Some(b)) if feed(&w.from) && ids.contains(&b) => FEED_LINK_SHARE,
            _ => continue,
        };
        let section = w.cross_section_mm2.or_else(|| {
            let (cable, core) = project.core_of_wire(w.id)?;
            project.cable(cable)?.cores.get(core)?.cross_section_mm2
        });
        let d = section
            .filter(|s| s.is_finite() && *s > 0.0)
            .map_or(GUESSED_WIRE_MM, |s| {
                2.0 * (s / std::f64::consts::PI).sqrt() + 1.6
            });
        area += weight * std::f64::consts::FRAC_PI_4 * d * d;
    }
    area / FILL_LIMIT * HEADROOM
}

/// The smallest standard cross-section (width, height) of at least `need` mm squared, as narrow
/// as possible (depth costs no plate area), no deeper than [`DUCT_DEEPEST_MM`] and never smaller
/// than `least`. The widest standard duct when nothing holds `need`.
pub(crate) fn trunk_section(need: f64, least: (f64, f64)) -> (f64, f64) {
    for width in DUCT_WIDTHS_MM {
        if width < least.0 {
            continue;
        }
        let height = ((need / width / 20.0).ceil() * 20.0).max(least.1);
        if height <= DUCT_DEEPEST_MM {
            return (width, height);
        }
    }
    (DUCT_WIDTHS_MM[DUCT_WIDTHS_MM.len() - 1], DUCT_DEEPEST_MM)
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
    // The trunk is sized for the wires of the cabinet, not only for its devices: a hall of
    // motor feeders puts hundreds of wires through it.
    let ids: std::collections::BTreeSet<u64> = specs
        .iter()
        .map(|s| s.id)
        .chain(layout.placements.iter().map(|p| p.id))
        .collect();
    let need = wire_demand_mm2(project, &ids);
    let own = rules.duct_width * rules.duct_height;
    let sized;
    let rules = if need > own {
        let mut r = rules.clone();
        let least = (rules.duct_width, rules.duct_height);
        let mut trunk = trunk_section(need, least);
        if trunk.0 >= WIDE_TRUNK_MM {
            trunk = trunk_section(need * WIDE_HEADROOM / HEADROOM, least);
        }
        r.trunk = Some(trunk);
        // The row ducts take the wires of the rows and of the entries: they get the depth of the
        // trunk (deeper costs no plate area, wider would).
        r.duct_height = r.duct_height.max(trunk.1);
        sized = r;
        &sized
    } else {
        rules
    };
    // A device on the door has its coordinates on the door: it takes no room on the plate.
    let on_plate = layout.on_plate();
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
        .chain(on_plate.iter().map(|p| p.footprint()))
        .collect();
    let around = |blocked: &[Rect]| {
        let (mut plan, mut why) = place_all_around(
            &layout.plate,
            &specs,
            rules,
            layout.rails.iter().map(|r| r.id + 1).max().unwrap_or(1),
            0.0,
            blocked,
        );
        // Rails the person added by hand and left empty take the rows planned
        // beside them instead of staying empty (CAB-210).
        let ducts: Vec<_> = layout.ducts.iter().map(|d| d.footprint()).collect();
        crate::reuse::reuse_empty_rails(
            &mut plan,
            &mut why,
            &layout.rails,
            &on_plate,
            &ducts,
            layout.plate.usable(),
            &specs,
        );
        // A device taken off a rail goes back into its slot when the plate has no room for a new row.
        crate::reuse::fill_rail_gaps(
            &mut plan,
            &layout.rails,
            &on_plate,
            &ducts,
            layout.plate.usable(),
            &specs,
            rules.gap,
        );
        (plan, why)
    };
    let (mut plan, mut why) = around(&blocked);
    // Openings cut the plate into pieces, which costs ducts, so they are kept clear only when the
    // plan without them would put a device over one.
    let openings: Vec<Rect> = layout
        .openings
        .iter()
        .filter(|o| o.surface == crate::surfaces::MAIN_PLATE)
        .map(crate::openings::Opening::keep_out)
        .collect();
    let covered = plan.placements.iter().any(|p| {
        specs.iter().any(|s| {
            s.id == p.id
                && openings.iter().any(|o| {
                    o.overlaps(&Rect {
                        x: p.x,
                        y: p.y,
                        w: s.size.width,
                        h: s.size.height,
                    })
                })
        })
    });
    if covered {
        (plan, why) = around(&[blocked.clone(), openings].concat());
    }
    why.unplaced.retain(|(id, _)| plan.unplaced.contains(id));
    (plan, why)
}

#[cfg(test)]
mod tests {
    use super::trunk_section;

    #[test]
    fn the_trunk_grows_deeper_first_then_wider_and_stops_at_the_largest_standard_duct() {
        assert_eq!(trunk_section(1000.0, (25.0, 60.0)), (25.0, 60.0));
        assert_eq!(trunk_section(2300.0, (25.0, 60.0)), (25.0, 100.0));
        assert_eq!(trunk_section(3000.0, (25.0, 60.0)), (40.0, 80.0));
        assert_eq!(trunk_section(9000.0, (25.0, 60.0)), (100.0, 100.0));
        assert_eq!(trunk_section(1.0e9, (25.0, 60.0)), (120.0, 100.0));
        // A rule set with a wider duct is never narrowed.
        assert_eq!(trunk_section(10.0, (40.0, 60.0)), (40.0, 60.0));
    }
}
