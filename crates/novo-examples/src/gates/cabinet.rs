//! G-cabinet (lane P3): the example's cabinet fits its parts, nothing overlaps, rails and ducts are sized to
//! their rows, cable entries are valid and the heat stays inside the device limits.
//!
//! The planning rule is stated in [`Rules`] and echoed in the report's metrics. The enclosure choice
//! is not computed here: [`novo_layout::sizing::recommend`] (the right-sizing algorithm, also behind
//! Size enclosure) answers "smallest standard size that fits", and the gate compares the example's
//! plate with that answer.

use std::collections::BTreeSet;

use novo_core::{Project, StructureId};
use novo_layout::rules::RuleSet;
use novo_layout::sizing::{EnclosureCatalog, SizingRequest, recommend};
use novo_layout::sizing_model::sizing_devices;
use novo_thermal::bridge::{BridgeOptions, scenario_from_project};
use novo_thermal::{Options, simulate_steady_with};

use super::{Cell, Level, Report, Status};

/// The planning rule the gate judges against.
#[derive(Debug, Clone)]
pub struct Rules {
    /// Device footprints over the usable plate: lowest and highest accepted share. The fit engine
    /// reserves 20 % for ducts and 20 % free room on top of the device gaps, so a right-sized plate
    /// has its devices at roughly a quarter to a half of it; below the band the enclosure is
    /// oversized, above it there is no room to work.
    pub fill_min: f64,
    pub fill_max: f64,
    /// Share of the usable plate that must stay free after devices and ducts (`1 - occupied` of
    /// `novo_layout::fit::report`; gaps between devices count as free).
    pub spare_min: f64,
    /// How much larger than the smallest fitting standard enclosure the plate may be, as a share of
    /// plate area (a catalogue has steps; a plate one step up is fine).
    pub oversize_tolerance: f64,
    /// The most devices a sparsely filled cabinet may have for the gate to try the smaller boxes
    /// (each try plans and routes the whole cabinet). Above it the plain finding stays.
    pub search_limit: usize,
    /// The enclosure list and the sizing request that answer "smallest that fits".
    pub catalog: EnclosureCatalog,
    pub request: SizingRequest,
}

impl Default for Rules {
    fn default() -> Self {
        let mut catalog = EnclosureCatalog::new();
        catalog.add_starter();
        Rules {
            fill_min: 0.20,
            fill_max: 0.60,
            spare_min: 0.20,
            oversize_tolerance: 0.30,
            search_limit: usize::MAX,
            catalog,
            request: SizingRequest::default(),
        }
    }
}

fn pct(v: f64) -> String {
    format!("{:.0} %", v * 100.0)
}

/// Runs G-cabinet on the cabinet `cab` of `project`.
pub fn run(project: &Project, cab: StructureId, rules: &Rules) -> Report {
    let mut r = Report::new("G-cabinet");
    let Some(layout) = novo_layout::model::load(project, cab) else {
        r.add(
            "no-plate",
            Level::Fail,
            "the cabinet has no mounting plate".into(),
        );
        return r;
    };
    let tag = |id: u64| {
        project
            .devices()
            .find(|d| d.id.raw() == id)
            .map_or_else(|| format!("#{id}"), |d| d.tag.to_string())
    };
    // The figures the right-sizing engine itself reports (the same ones its planner works to).
    let fit = novo_layout::fit::report_of(&layout);
    plate_fit(project, cab, &layout, &fit, rules, &tag, &mut r);
    overlaps(&layout, &tag, &mut r);
    rails_and_ducts(&layout, &fit, &mut r);
    entries(project, cab, &layout.plate, &mut r);
    heat(project, cab, &mut r);
    r
}

/// Enclosure and plate: every device placed, inside the plate, deep enough room, fill and spare,
/// and the plate no larger than the smallest standard size that fits.
fn plate_fit(
    project: &Project,
    cab: StructureId,
    layout: &novo_layout::state::CabinetLayout,
    fit: &novo_layout::fit::FitReport,
    rules: &Rules,
    tag: &dyn Fn(u64) -> String,
    r: &mut Report,
) {
    let placed: BTreeSet<u64> = layout.placements.iter().map(|p| p.id).collect();
    let off = novo_layout::model::off_plate_devices(project, cab);
    for d in novo_layout::model::belonging(project, cab) {
        let id = d.id.raw();
        if !placed.contains(&id) && !off.contains(&id) {
            r.add(
                "unplaced",
                Level::Fail,
                format!("{} is not placed on the plate", tag(id)),
            );
        }
    }
    for id in novo_layout::outside(&layout.plate, &layout.on_plate()) {
        r.add(
            "outside-plate",
            Level::Fail,
            format!("{} leaves the usable plate", tag(id)),
        );
    }

    let usable = layout.plate.usable();
    let plate_area = usable.area();
    let devices = sizing_devices(project, cab);
    r.metrics.push((
        "plate usable",
        format!("{:.0} x {:.0} mm", usable.w, usable.h),
    ));
    if plate_area <= 0.0 {
        r.add(
            "no-plate",
            Level::Fail,
            "the usable plate has no area".into(),
        );
        return;
    }
    let fill = fit.device_fill;
    let spare = 1.0 - fit.occupied;
    r.metrics.push(("fill (devices / plate)", pct(fill)));
    r.metrics
        .push(("spare (after devices and ducts)", pct(spare.max(0.0))));
    r.metrics.push((
        "rule",
        format!(
            "fill {}..{}, spare >= {}",
            pct(rules.fill_min),
            pct(rules.fill_max),
            pct(rules.spare_min)
        ),
    ));
    if fill < rules.fill_min {
        fill_low(project, cab, layout, plate_area, fill, rules, tag, r);
    }
    if fill > rules.fill_max {
        r.add(
            "fill-high",
            Level::Fail,
            format!(
                "devices fill {} of the plate, above {}: no room to work",
                pct(fill),
                pct(rules.fill_max)
            ),
        );
    }
    if spare < rules.spare_min {
        r.add(
            "spare-low",
            Level::Fail,
            format!(
                "{} of the plate is free after gaps and ducts, less than the {} kept for additions",
                pct(spare.max(0.0)),
                pct(rules.spare_min)
            ),
        );
    }

    // The plate against the smallest standard size in which the fit engine places every device
    // (the engine's own candidates, not recomputed here).
    let rec = recommend(&devices, &rules.catalog, &rules.request);
    if plate_area < rec.required_plate_area {
        r.add(
            "plate-too-small",
            Level::Fail,
            format!(
                "the plate needs {:.0} mm2 with gaps, ducts and spare, it has {:.0} mm2",
                rec.required_plate_area, plate_area
            ),
        );
    }
    if let Some(template) = novo_layout::model::enclosure_of(project, cab) {
        let smallest = novo_layout::fit::candidates(
            project,
            cab,
            &rules.catalog,
            &rules.request,
            &RuleSet::default(),
            &template,
        )
        // The sizes that need shared rail bands are not the reference: the builder takes one only
        // where nothing gets worse (`gallery::plan_cabinet_with`), so the gate compares with the
        // smallest size the rules' usual layout fills and, like the builder, can route: a box
        // too narrow for a side duct leaves the wires between the rows in free air.
        .into_iter()
        .filter(|c| !c.shared_rows)
        // A smaller box that runs hotter does not stand in for this one either: it is the same
        // heat rule `fill_low` uses to say why a smaller box will not do.
        .find(|c| {
            plate_area <= c.size.plate_area() * (1.0 + rules.oversize_tolerance)
                || (routes_as(project, cab, c, &template)
                    && !(layout.placements.len() <= rules.search_limit
                        && crate::gallery::smaller_box_runs_hotter(project, cab, c, &template)))
        });
        match smallest {
            None => r.add(
                "no-standard-size",
                Level::Warn,
                "no standard enclosure takes every device, so the plate cannot be compared".into(),
            ),
            Some(c) => {
                r.metrics.push((
                    "smallest standard enclosure",
                    format!("{} (plate {:.0} mm2)", c.size.name, c.size.plate_area()),
                ));
                if plate_area > c.size.plate_area() * (1.0 + rules.oversize_tolerance) {
                    r.add(
                        "oversized",
                        Level::Fail,
                        format!(
                            "the plate is {:.0} mm2, the smallest standard size that takes every device ({}) has {:.0} mm2",
                            plate_area,
                            c.size.name,
                            c.size.plate_area()
                        ),
                    );
                }
            }
        }
    }

    // The plate inside the enclosure, the devices inside its depth.
    match novo_layout::model::enclosure_of(project, cab) {
        None => r.add(
            "no-enclosure",
            Level::Fail,
            "the cabinet has no enclosure size".into(),
        ),
        Some(e) => {
            if layout.plate.width > e.width + 0.5 || layout.plate.height > e.height + 0.5 {
                r.add(
                    "plate-exceeds-enclosure",
                    Level::Fail,
                    format!(
                        "the plate {:.0} x {:.0} mm is larger than the enclosure inside {:.0} x {:.0} mm",
                        layout.plate.width, layout.plate.height, e.width, e.height
                    ),
                );
            }
            let room = e.depth - e.plate_setback - rules.request.depth_reserve;
            for (id, depth) in &layout.depths {
                if *depth > room {
                    r.add(
                        "too-deep",
                        Level::Fail,
                        format!(
                            "{} is {depth:.0} mm deep, the enclosure leaves {room:.0} mm",
                            tag(*id)
                        ),
                    );
                }
            }
        }
    }
}

/// A sparsely filled plate is a finding only when a smaller stock box would really do: each smaller
/// size is tried with the planner, the router, the heat estimate and the separation score. When none
/// does, the report says so and why the next size down does not.
#[allow(clippy::too_many_arguments)]
fn fill_low(
    project: &Project,
    cab: StructureId,
    layout: &novo_layout::state::CabinetLayout,
    plate_area: f64,
    fill: f64,
    rules: &Rules,
    tag: &dyn Fn(u64) -> String,
    r: &mut Report,
) {
    let plain = |r: &mut Report| {
        r.add(
            "fill-low",
            Level::Warn,
            format!(
                "devices fill {} of the plate, below {}: the nearest stock size is much larger than the devices",
                pct(fill),
                pct(rules.fill_min)
            ),
        );
    };
    let Some(template) = novo_layout::model::enclosure_of(project, cab) else {
        return plain(r);
    };
    if layout.placements.len() > rules.search_limit {
        return plain(r);
    }
    let (req, set) = (&rules.request, RuleSet::default());
    let mut smaller: Vec<_> = rules
        .catalog
        .items
        .iter()
        .filter(|e| e.plate_area() < plate_area - 0.5)
        .collect();
    // The nearest size first: it is the likeliest to do, and its reason is the one worth telling.
    smaller.sort_by(|a, b| b.plate_area().total_cmp(&a.plate_area()));
    let candidates =
        novo_layout::fit::candidates(project, cab, &rules.catalog, req, &set, &template);
    let mut nearest: Option<String> = None;
    for size in smaller {
        let why = match candidates.iter().find(|c| c.size.name == size.name) {
            Some(c) => match crate::gallery::smaller_box_problem(project, cab, c, &template) {
                None => {
                    return r.add(
                        "fill-low",
                        Level::Warn,
                        format!(
                            "devices fill {} of the plate, below {}: {} takes them too",
                            pct(fill),
                            pct(rules.fill_min),
                            size.name
                        ),
                    );
                }
                Some(why) => why.to_string(),
            },
            None => {
                use novo_layout::fit::Refusal;
                match novo_layout::fit::refusal(
                    project,
                    cab,
                    size,
                    &rules.catalog,
                    req,
                    &set,
                    &template,
                ) {
                    Some(Refusal::TooBig(id)) => format!("is too small for {}", tag(id)),
                    Some(Refusal::TooDeep(id)) => format!("is not deep enough for {}", tag(id)),
                    Some(Refusal::Unplaced(n)) if n > 0 => {
                        format!("leaves {n} device(s) without a place")
                    }
                    _ => "has no room for the devices with their spare and duct space".into(),
                }
            }
        };
        nearest.get_or_insert_with(|| format!("{} {why}", size.name));
    }
    let message = match nearest {
        Some(n) => format!(
            "{} full. This is the smallest stock box that does: {n}",
            pct(fill)
        ),
        None => format!("{} full. There is no smaller stock box", pct(fill)),
    };
    r.metrics.push(("smallest box", message.clone()));
    r.add("fill-low-smallest", Level::Info, message);
}

/// No device, duct or rail overlaps, and the gaps the parts ask for are kept.
fn overlaps(
    layout: &novo_layout::state::CabinetLayout,
    tag: &dyn Fn(u64) -> String,
    r: &mut Report,
) {
    for (a, b) in novo_layout::collisions(&layout.on_plate()) {
        r.add(
            "device-overlap",
            Level::Fail,
            format!("{} overlaps {}", tag(a), tag(b)),
        );
    }
    for (a, b, gap) in novo_layout::clearance_violations(&layout.on_plate()) {
        r.add(
            "clearance",
            Level::Fail,
            format!(
                "{} and {} are {gap:.1} mm apart, closer than their parts ask",
                tag(a),
                tag(b)
            ),
        );
    }
    for o in novo_layout::duct_overlaps(&layout.ducts, &layout.rails, &layout.on_plate()) {
        r.add(
            "duct-overlap",
            Level::Fail,
            format!("duct #{} overlaps: {:?}", o.duct, o.hit),
        );
    }
    let usable = layout.plate.usable();
    for d in &layout.ducts {
        if !usable.contains(&d.footprint()) {
            r.add(
                "duct-outside",
                Level::Fail,
                format!("duct #{} leaves the usable plate", d.id),
            );
        }
    }
}

/// Rails hold their devices and are not much longer than their row; ducts exist where wires run.
fn rails_and_ducts(
    layout: &novo_layout::state::CabinetLayout,
    fit: &novo_layout::fit::FitReport,
    r: &mut Report,
) {
    if layout.rails.is_empty() {
        r.add("no-rails", Level::Fail, "the plate has no rails".into());
    }
    if layout.ducts.is_empty() {
        r.add("no-ducts", Level::Fail, "the plate has no ducts".into());
    }
    for (id, over) in novo_layout::rail_overflows(&layout.rails, &layout.on_plate()) {
        r.add(
            "rail-short",
            Level::Fail,
            format!("rail #{id} is {over:.0} mm too short for its row"),
        );
    }
    // The fit engine's rule: a rail is cut to its row (first to last device) plus a rail end and a
    // device gap at each end and one cutting step.
    let slack = 2.0 * novo_layout::stock::RAIL_END_MM
        + 2.0 * novo_layout::DEFAULT_CLEARANCE_MM
        + novo_layout::stock::CUT_STEP_MM;
    for rail in &fit.rails {
        if rail.devices == 0 {
            r.add(
                "rail-empty",
                Level::Warn,
                format!("rail #{} carries no device", rail.id),
            );
        } else if rail.length > rail.span + slack {
            r.add(
                "rail-long",
                Level::Fail,
                format!(
                    "rail #{} is {:.0} mm long for a row of {:.0} mm",
                    rail.id, rail.length, rail.span
                ),
            );
        }
    }
    r.metrics.push((
        "rails / ducts",
        format!("{} / {}", layout.rails.len(), layout.ducts.len()),
    ));
    r.metrics
        .push(("layout defects (fit engine)", fit.defects().to_string()));
}

/// Cable entries: every cable that leaves the enclosure has an entry that fits it, and the
/// entries lie on the plate edge.
fn entries(project: &Project, cab: StructureId, plate: &novo_layout::Plate, r: &mut Report) {
    let (entries, bad) = novo_routing::entry::entries(project, cab);
    for text in bad {
        r.add(
            "entry-unreadable",
            Level::Fail,
            format!("an entry cannot be read: {text}"),
        );
    }
    let routed = novo_routing::model::route_project(project);
    let leaving: BTreeSet<String> = routed
        .entry_legs
        .iter()
        .filter(|(_, plate_id)| **plate_id == cab)
        .filter_map(|(conn, _)| {
            let wire = project.wires().find(|w| w.id.raw() == *conn)?;
            let cable = project.cable_of_wire(wire.id)?;
            Some(project.cable(cable)?.tag.to_string())
        })
        .collect();
    r.metrics.push((
        "entries / cables leaving",
        format!("{} / {}", entries.len(), leaving.len()),
    ));
    if entries.is_empty() {
        // Named entries (E1..E4) are what the pipeline asks of every example; the engines read
        // nothing without them, so this is reported, and blocks once the examples have them.
        r.add(
            "no-entries",
            Level::Warn,
            "the cabinet has no named cable entries (entry.<name>)".into(),
        );
        return;
    }
    for e in &entries {
        if e.x < -0.5 || e.y < -0.5 || e.x > plate.width + 0.5 || e.y > plate.height + 0.5 {
            r.add(
                "entry-off-plate",
                Level::Fail,
                format!(
                    "entry {} at ({:.0}, {:.0}) lies off the plate",
                    e.name, e.x, e.y
                ),
            );
        }
    }
    if let Some(a) = routed.entry_assignments.get(&cab) {
        for p in &a.problems {
            r.add(
                "entry-problem",
                Level::Fail,
                format!("cable {}: {}", p.cable, p.text),
            );
        }
        for tag in &leaving {
            if a.entry_of(tag).is_none() && !a.problems.iter().any(|p| &p.cable == tag) {
                r.add(
                    "cable-no-entry",
                    Level::Fail,
                    format!("cable {tag} leaves the cabinet with no entry"),
                );
            }
        }
    } else if !leaving.is_empty() {
        for tag in &leaving {
            r.add(
                "cable-no-entry",
                Level::Fail,
                format!("cable {tag} leaves the cabinet with no entry"),
            );
        }
    }
}

/// Steady heat: every device with a limit stays inside it; the tightest margin is reported.
fn heat(project: &Project, cab: StructureId, r: &mut Report) {
    let bridge = match scenario_from_project(project, cab, &BridgeOptions::default()) {
        Ok(b) => b,
        Err(e) => {
            r.add(
                "heat-unavailable",
                Level::Fail,
                format!("no heat scenario: {e:?}"),
            );
            return;
        }
    };
    // The box as it ships: with the cooling pair the fit stored for it, when it needed one.
    let scenario = crate::gallery::cooled_scenario(project, cab).unwrap_or(bridge.scenario);
    let result = simulate_steady_with(
        &scenario,
        Options {
            bands: false,
            advice: false,
        },
    );
    let Ok(result) = result else {
        r.add(
            "heat-unavailable",
            Level::Fail,
            "the steady heat simulation failed".into(),
        );
        return;
    };
    let margins: Vec<(u64, f64)> = result
        .devices
        .iter()
        .filter_map(|d| d.margin_k.map(|m| (d.id, m)))
        .collect();
    if margins.is_empty() {
        r.add(
            "heat-no-limits",
            Level::Fail,
            "no device has a temperature limit to judge".into(),
        );
        return;
    }
    let (tight_id, tight) = margins
        .iter()
        .copied()
        .fold((0, f64::INFINITY), |a, b| if b.1 < a.1 { b } else { a });
    r.metrics.push((
        "heat margin (tightest)",
        format!("{tight:.1} K (device #{tight_id}) (estimate)"),
    ));
    // The temperature rise: the hottest device's air above the outside air, K.
    let rise = result
        .devices
        .iter()
        .map(|d| d.air_c - scenario.ambient_c)
        .fold(f64::NEG_INFINITY, f64::max);
    if rise.is_finite() {
        r.metrics.push((
            "heat rise (hottest device air above ambient)",
            format!(
                "{rise:.1} K at {:.0} C ambient (estimate)",
                scenario.ambient_c
            ),
        ));
    }
    for (id, m) in margins.iter().filter(|(_, m)| *m < 0.0) {
        r.add(
            "heat-over",
            Level::Fail,
            format!("device #{id} is {:.1} K over its limit (estimate)", -m),
        );
    }
    if (0.0..3.0).contains(&tight) {
        r.add(
            "heat-tight",
            Level::Warn,
            format!("the tightest device has {tight:.1} K of margin (estimate)"),
        );
    }
}

/// Findings that make the cell `missing`: the layout is physically wrong. Everything else the
/// gate reports (sizes, fill, entries, heat, rails) makes it `partial`, so the scorecard ratchet
/// only blocks a change that creates overlaps, unplaced or outside devices.
const HARD: [&str; 8] = [
    "no-plate",
    "device-overlap",
    "duct-overlap",
    "duct-outside",
    "outside-plate",
    "plate-exceeds-enclosure",
    "too-deep",
    "rail-short",
];

/// The scorecard cell for the cabinet gate of `cab` in `project`, with the default rules.
pub fn cell(project: &Project, cab: StructureId) -> Cell {
    cell_with(project, cab, &Rules::default())
}

/// [`cell`] judged by `rules`.
pub fn cell_with(project: &Project, cab: StructureId, rules: &Rules) -> Cell {
    let report = run(project, cab, rules);
    let hard = report
        .findings
        .iter()
        .any(|f| f.level == Level::Fail && HARD.contains(&f.code));
    let status = if hard {
        Status::Missing
    } else if report.findings.iter().any(|f| f.level >= Level::Warn) {
        Status::Partial
    } else {
        Status::Done
    };
    Cell::new(status, report.to_cell().detail)
}

/// Whether `cab` routes without a wire in free air at the size of `candidate`.
fn routes_as(
    project: &Project,
    cab: StructureId,
    candidate: &novo_layout::fit::Candidate,
    template: &novo_layout::enclosure::Enclosure,
) -> bool {
    let mut doc = novo_core::Document::new(project.clone());
    let applied = doc.transact("Fit", |t| {
        crate::build::clear_plan(t, cab)?;
        novo_layout::fit::apply(t, cab, candidate, template)
    });
    applied.is_ok()
        && crate::gallery::routes_clean_for(
            &crate::gallery::with_door_passage(doc.project(), cab),
            cab,
        )
}
