//! Cabinet checks: devices not placed, wires and ducts (novo-routing).

use std::collections::{BTreeMap, BTreeSet};

use novo_core::{
    AnyId, CabinetPlacement, DeviceId, DeviceKind, PageId, Project, SymbolRole, WireId,
};
use novo_layout::DuctHit;
use novo_layout::model::load;
use novo_routing::Problem as RoutingProblem;
use novo_routing::model::route_connections;

use crate::{Context, Problem, ProblemKind};

fn started(cx: &Context<'_>) -> bool {
    cx.project.all::<CabinetPlacement>().next().is_some()
}

/// Devices drawn in the schematic but not on any plate, once the layout is
/// started. Terminal strips count: they sit on the plate too.
pub(crate) fn unplaced_devices(cx: &Context<'_>, out: &mut Vec<Problem>) {
    if !started(cx) {
        return;
    }
    let placed: BTreeSet<_> = cx
        .project
        .all::<CabinetPlacement>()
        .map(|p| p.device)
        .collect();
    for device in cx.project.devices() {
        // A motor in the field never goes on a plate.
        if novo_layout::site::is_field(cx.project, device) {
            continue;
        }
        let drawn = cx.by_device.contains_key(&device.id)
            || (device.kind == DeviceKind::TerminalStrip
                && cx.project.symbols().any(|s| {
                    matches!(&s.role, SymbolRole::Terminal { terminals }
                    if terminals.iter().any(|t| {
                        cx.project.terminal(*t).is_some_and(|t| t.strip == device.id)
                    }))
                }));
        if drawn && !placed.contains(&device.id) {
            out.push(Problem::new(
                ProblemKind::UnplacedDevice,
                vec![AnyId::Device(device.id)],
                format!("{} is not placed on a mounting plate", device.tag),
            ));
        }
    }
}

/// Routes the wires between placed devices and reports wires in free air and
/// ducts above their fill limit.
pub(crate) fn routing(cx: &Context<'_>, out: &mut Vec<Problem>) {
    if !started(cx) {
        return;
    }
    let project = cx.project;
    let connections = novo_routing::model::wire_connections(project);
    let routed = route_connections(
        project,
        &connections,
        &novo_routing::WireRules::of(project).routing,
    );
    cable_entries(cx, &routed, out);
    let wires: std::collections::HashMap<u64, WireId> =
        project.wires().map(|w| (w.id.raw(), w.id)).collect();
    let wire = |job: u64| wires.get(&job).copied();
    let mut guessed: Vec<AnyId> = Vec::new();
    let mut beside: Vec<AnyId> = Vec::new();
    let mut free_air: BTreeMap<PageId, Vec<WireId>> = BTreeMap::new();
    for (structure, plan) in &routed.plans {
        for problem in &plan.problems {
            match problem {
                RoutingProblem::FreeAir { job } => {
                    let Some(w) = wire(*job) else { continue };
                    if let Some(page) = project.wire(w).map(|w| w.page) {
                        free_air.entry(page).or_default().push(w);
                    }
                }
                RoutingProblem::StubThroughDevice { job, devices } => {
                    let Some(w) = wire(*job) else { continue };
                    out.push(Problem::new(
                        ProblemKind::WireThroughDevice,
                        vec![AnyId::Wire(w)],
                        blocked_wire_text(project, devices),
                    ));
                }
                RoutingProblem::OverfullDuct { ratio, jobs, .. } => {
                    let wires: Vec<WireId> = jobs.iter().filter_map(|j| wire(*j)).collect();
                    let mut at: Vec<AnyId> = wires.into_iter().map(AnyId::Wire).collect();
                    if at.is_empty() {
                        continue;
                    }
                    at.sort();
                    // The plate it lies on, so the Cabinet can draw it there.
                    at.push(AnyId::Structure(*structure));
                    out.push(Problem::new(
                        ProblemKind::OverfullDuct,
                        at,
                        format!(
                            "A duct carries {}% of its fill limit",
                            (ratio * 100.0).round()
                        ),
                    ));
                }
                RoutingProblem::UnsizedDuct { jobs, .. } => {
                    let mut at: Vec<AnyId> = jobs
                        .iter()
                        .filter_map(|j| wire(*j))
                        .map(AnyId::Wire)
                        .collect();
                    if at.is_empty() {
                        continue;
                    }
                    at.sort();
                    let plate = project
                        .structures()
                        .find(|s| s.id == *structure)
                        .map_or_else(|| "a plate".to_owned(), |s| s.tag.to_string());
                    out.push(Problem::new(
                        ProblemKind::UnsizedDuct,
                        at,
                        format!(
                            "A duct on {plate} has no size, so its fill cannot be checked: set its width and height"
                        ),
                    ));
                }
                RoutingProblem::GuessedWire { job } => {
                    guessed.extend(wire(*job).map(AnyId::Wire));
                }
                RoutingProblem::BesideDucts { job } => {
                    beside.extend(wire(*job).map(AnyId::Wire));
                }
                // The wire was routed as if it had not asked for the clearance
                // (`route.keep_clear`), so the EMC finding it was meant to clear
                // is still there: that is where the designer sees it.
                RoutingProblem::ClearanceUnmet { .. } => {}
            }
        }
    }
    // Wires from one section of a cabinet line-up to another, through the side walls.
    let dia: std::collections::HashMap<u64, Option<f64>> =
        connections.iter().map(|c| (c.id, c.diameter_mm)).collect();
    let rules = novo_routing::WireRules::of(project);
    for fill in novo_routing::lineup::passage_fills(
        project,
        &routed.transits,
        &|id| dia.get(&id).copied().flatten(),
        rules.routing.fill_limit,
    ) {
        if fill.ratio <= 1.0 {
            continue;
        }
        let mut at: Vec<AnyId> = fill
            .wires
            .iter()
            .filter_map(|j| wire(*j))
            .map(AnyId::Wire)
            .collect();
        at.sort();
        let tag = |s: novo_core::StructureId| {
            project
                .get::<novo_core::Structure>(s)
                .map_or_else(|| "a section".to_owned(), |s| s.tag.to_string())
        };
        at.extend(fill.sections.iter().map(|s| AnyId::Structure(*s)));
        out.push(Problem::new(
            ProblemKind::OverfullDuct,
            at,
            format!(
                "The wall between {} and {} carries {}% of the fill limit of its {} mm2 opening ({} wires): widen the opening (lineup.passage_mm2) or move wires to a busbar",
                tag(fill.sections[0]),
                tag(fill.sections[1]),
                (fill.ratio * 100.0).round(),
                fill.area_mm2.round(),
                fill.wires.len()
            ),
        ));
    }
    for (page, mut wires) in free_air {
        wires.sort();
        wires.dedup();
        out.push(free_air_problem(cx, page, &wires));
    }
    if !beside.is_empty() {
        beside.sort();
        let n = beside.len();
        out.push(Problem::new(
            ProblemKind::BesideDucts,
            beside,
            format!(
                "{n} wire{} too thick for a wiring duct: planned beside the ducts, so {} not counted in the duct fill",
                if n == 1 { " is" } else { "s are" },
                if n == 1 { "it is" } else { "they are" }
            ),
        ));
    }
    if !guessed.is_empty() {
        guessed.sort();
        let n = guessed.len();
        out.push(Problem::new(
            ProblemKind::GuessedWire,
            guessed,
            format!(
                "{n} wire{} between placed devices {} no cross-section: routed with a default size, so duct fill is approximate",
                if n == 1 { "" } else { "s" },
                if n == 1 { "has" } else { "have" }
            ),
        ));
    }
}

/// The busbar of a cabinet row: a section it passes through that has none, and neighbouring
/// sections with different stated currents (`novo_routing::lineup`).
pub(crate) fn section_busbars(cx: &Context<'_>, out: &mut Vec<Problem>) {
    use novo_routing::lineup::{BusbarFinding, busbar_findings};
    let project = cx.project;
    let tag = |s: novo_core::StructureId| {
        project
            .get::<novo_core::Structure>(s)
            .map_or_else(|| "a section".to_owned(), |s| s.tag.to_string())
    };
    for f in busbar_findings(project) {
        let (at, text) = match f {
            BusbarFinding::Gap { row, section } => (
                vec![AnyId::Structure(section)],
                format!(
                    "Row {row}: the busbar stops at {} and starts again beyond it, so the bar is not continuous: add a busbar there",
                    tag(section)
                ),
            ),
            BusbarFinding::Mismatch {
                row,
                sections,
                amps,
            } => (
                sections.iter().map(|s| AnyId::Structure(*s)).collect(),
                format!(
                    "Row {row}: {} states {:.0} A and {} states {:.0} A: the bar run is limited to {:.0} A",
                    tag(sections[0]),
                    amps[0],
                    tag(sections[1]),
                    amps[1],
                    amps[0].min(amps[1])
                ),
            ),
        };
        out.push(Problem::new(ProblemKind::SectionBusbar, at, text));
    }
}

/// How many wires of a free-air problem are named in its message.
const NAMED_WIRES: usize = 5;

/// One problem for the wires of a page that no duct serves, naming them:
/// `-F5:2 to -F6:1`, or the wire number when it has one.
/// What a wire that has to cross a device says: which devices shut the way, and what to change.
fn blocked_wire_text(project: &Project, devices: &[u64]) -> String {
    let names: Vec<String> = project
        .devices()
        .filter(|d| devices.contains(&d.id.raw()))
        .map(|d| d.tag.to_string())
        .collect();
    let way = if names.is_empty() {
        "No free way from a terminal of this wire to its duct".to_owned()
    } else {
        format!(
            "No free way from a terminal of this wire to its duct past {}",
            names.join(", ")
        )
    };
    format!(
        "{way}: leave a gap beside the device in the way, put a duct on that side of it, or take a larger enclosure"
    )
}

fn free_air_problem(cx: &Context<'_>, page: PageId, wires: &[WireId]) -> Problem {
    let project = cx.project;
    let name = project.page(page).map_or("?", |p| p.name.as_str());
    let labels: Vec<String> = wires
        .iter()
        .filter_map(|&w| project.wire(w))
        .map(|w| {
            let ends = format!(
                "{} to {}",
                cx.endpoint_label(w.from),
                cx.endpoint_label(w.to)
            );
            match w.number.as_deref().filter(|n| !n.is_empty()) {
                Some(number) => format!("{number} ({ends})"),
                None => ends,
            }
        })
        .collect();
    let shown = labels
        .iter()
        .take(NAMED_WIRES)
        .cloned()
        .collect::<Vec<_>>()
        .join("; ");
    let more = labels.len().saturating_sub(NAMED_WIRES);
    let n = wires.len();
    Problem::new(
        ProblemKind::WireWithoutDuct,
        wires.iter().map(|&w| AnyId::Wire(w)).collect(),
        format!(
            "No duct serves {} on page {name}, so {} would run in free air: {shown}{}",
            if n == 1 {
                "this wire".to_owned()
            } else {
                format!("these {n} wires")
            },
            if n == 1 { "it" } else { "they" },
            if more > 0 {
                format!(" and {more} more")
            } else {
                String::new()
            }
        ),
    )
}

/// Collisions, devices off the plate, tight spacing and full rails on each
/// enclosure's mounting plate, from novo-layout's report.
pub(crate) fn layout(cx: &Context<'_>, out: &mut Vec<Problem>) {
    let project = cx.project;
    let tag = |id: u64| {
        project
            .device(DeviceId::from(id))
            .map_or_else(|| "A device".to_owned(), |d| d.tag.to_string())
    };
    let pair = |a: u64, b: u64| {
        let mut at = vec![
            AnyId::Device(DeviceId::from(a)),
            AnyId::Device(DeviceId::from(b)),
        ];
        at.sort();
        at
    };
    for structure in project.structures().filter(|s| s.plate.is_some()) {
        let Some(layout) = load(project, structure.id) else {
            continue;
        };
        let report = layout.report();
        for (a, b) in report.collisions {
            out.push(Problem::new(
                ProblemKind::DeviceCollision,
                pair(a, b),
                format!(
                    "{} and {} overlap on the plate of {}",
                    tag(a),
                    tag(b),
                    structure.tag
                ),
            ));
        }
        for id in report.outside {
            out.push(Problem::new(
                ProblemKind::DeviceOutsidePlate,
                vec![AnyId::Device(DeviceId::from(id))],
                format!(
                    "{} leaves the usable area of the plate of {}",
                    tag(id),
                    structure.tag
                ),
            ));
        }
        for (bar, id) in report.busbar_hits {
            let _ = bar;
            out.push(Problem::new(
                ProblemKind::DeviceCollision,
                vec![AnyId::Device(DeviceId::from(id))],
                format!(
                    "{} lies over a busbar or inside its keep-out on the plate of {}",
                    tag(id),
                    structure.tag
                ),
            ));
        }
        machining(project, &layout, out);
        for (a, b, gap) in report.too_close {
            out.push(Problem::new(
                ProblemKind::DevicesTooClose,
                pair(a, b),
                format!(
                    "{} and {} are {} mm apart, closer than their clearance",
                    tag(a),
                    tag(b),
                    gap.round()
                ),
            ));
        }
        let pieces = novo_layout::marks::structure_names(project, structure.id);
        let piece = |id: u64| {
            pieces
                .get(&id)
                .cloned()
                .unwrap_or_else(|| "A duct".to_owned())
        };
        for o in report.duct_overlaps {
            let (at, what) = match o.hit {
                DuctHit::Device { id, across, along } => (
                    vec![AnyId::Device(DeviceId::from(id))],
                    format!(
                        "{} lies under a duct ({} x {} mm) on the plate of {}",
                        tag(id),
                        across.round(),
                        along.round(),
                        structure.tag
                    ),
                ),
                DuctHit::Duct { id: other, w, h } => (
                    // Ducts have no tag: the plate's enclosure stands for them.
                    vec![AnyId::Structure(structure.id)],
                    format!(
                        "{} crosses {} on the plate of {} ({} x {} mm): ducts cannot \
                         pass through each other, so move one or end one against the side of the other",
                        piece(o.duct),
                        piece(other),
                        structure.tag,
                        w.round(),
                        h.round()
                    ),
                ),
                DuctHit::Rail { id: rail, by } => {
                    // A rail has no tag: the devices on it stand for it, a
                    // bare rail is found by its plate.
                    let ids: Vec<u64> = layout
                        .placements
                        .iter()
                        .filter(|p| p.rail == Some(rail))
                        .map(|p| p.id)
                        .collect();
                    let on: Vec<AnyId> = ids
                        .iter()
                        .map(|&id| AnyId::Device(DeviceId::from(id)))
                        .collect();
                    // Two rails under ducts must not read as one problem
                    // listed twice: say which rail, by what sits on it.
                    let which = if on.is_empty() {
                        let place = layout.rails.iter().find(|r| r.id == rail).map_or_else(
                            String::new,
                            |r| {
                                format!(
                                    " at {} mm from the left and {} mm from the top",
                                    r.x.round(),
                                    r.y.round()
                                )
                            },
                        );
                        format!("An empty DIN rail{place}")
                    } else {
                        let tags: Vec<String> = ids.iter().take(4).map(|&id| tag(id)).collect();
                        format!("The DIN rail with {}", tags.join(", "))
                    };
                    (
                        if on.is_empty() {
                            vec![AnyId::Structure(structure.id)]
                        } else {
                            on
                        },
                        format!(
                            "{which} on the plate of {} runs under a duct for {} mm",
                            structure.tag,
                            by.round()
                        ),
                    )
                }
            };
            out.push(Problem::new(ProblemKind::DuctOverlap, at, what));
        }
        for p in &layout.placements {
            let Some(device) = project.device(DeviceId::from(p.id)) else {
                continue;
            };
            let (site, source) = novo_layout::site::site_of(project, device);
            if site != novo_layout::site::Site::Field {
                continue;
            }
            let why = match source {
                novo_layout::site::SiteSource::Stated => "its mounting site is the field",
                novo_layout::site::SiteSource::Symbol => {
                    "its symbol (sensor, battery, generator) makes it a field device"
                }
                _ => "its letter code makes it a field device",
            };
            out.push(Problem::new(
                ProblemKind::FieldDeviceInCabinet,
                vec![AnyId::Device(device.id)],
                format!(
                    "{} sits on the plate of {} but is mounted outside the cabinet ({why}): \
                     take it off the plate, or set its mounting site to plate if it really is inside",
                    device.tag, structure.tag
                ),
            ));
        }
        for (device, _rail, off) in report.off_centre {
            out.push(Problem::new(
                ProblemKind::DeviceOffRail,
                vec![AnyId::Device(DeviceId::from(device))],
                format!(
                    "{} sits {} mm off the middle of its DIN rail on the plate of {}: \
                     drag it onto the rail, or use Centre rails on devices in Rails and ducts",
                    tag(device),
                    off.abs().round(),
                    structure.tag
                ),
            ));
        }
        for (rail, over) in report.rail_overflows {
            let devices: Vec<AnyId> = layout
                .placements
                .iter()
                .filter(|p| p.rail == Some(rail))
                .map(|p| AnyId::Device(DeviceId::from(p.id)))
                .collect();
            if devices.is_empty() {
                continue;
            }
            out.push(Problem::new(
                ProblemKind::RailOverflow,
                devices,
                format!(
                    "The devices on a rail of {} need {} mm more than it has",
                    structure.tag,
                    over.round()
                ),
            ));
        }
    }
}

/// Holes and cut-outs read from the parts of the devices on a plate that the
/// drilling plan leaves out because they cannot be right: pattern text that
/// cannot be read, a size no part has, or a position off the surface. The
/// drilling plan says so on its own page; here each one is an Issues row.
fn machining(
    project: &novo_core::Project,
    layout: &novo_layout::state::CabinetLayout,
    out: &mut Vec<Problem>,
) {
    let features: Vec<_> = layout
        .placements
        .iter()
        .filter_map(|p| project.get::<novo_core::Device>(DeviceId::from(p.id)))
        .map(|d| novo_layout::model::features(project, d))
        .collect();
    let table = novo_layout::drill::drill_table(layout, &features);
    // One row per device or rail: a rail longer than its plate would
    // otherwise give a row for every hole along it.
    // (An unreadable pattern and a position off the plate are two rows.)
    let mut groups: Vec<(String, bool, Vec<&String>)> = Vec::new();
    for text in &table.problems {
        let label = text.split(':').next().unwrap_or("").to_owned();
        let off = text.contains(" off the ");
        match groups.iter_mut().find(|(l, o, _)| *l == label && *o == off) {
            Some((_, _, list)) => list.push(text),
            None => groups.push((label, off, vec![text])),
        }
    }
    for (label, off, list) in groups {
        let at = features
            .iter()
            .find(|f| f.label == label)
            .map(|f| AnyId::Device(DeviceId::from(f.id)))
            .into_iter()
            .collect();
        let message = match list.as_slice() {
            [one] => format!("{one}; it is left out of the drilling plan"),
            many => format!(
                "{} holes or cut-outs of {label} are left out of the drilling plan, for example: {}",
                many.len(),
                many[0]
                    .split_once(": ")
                    .map_or(many[0].as_str(), |(_, r)| r)
            ),
        };
        let mut problem = Problem::new(ProblemKind::MachiningData, at, message);
        if off {
            problem.severity = crate::Severity::Error;
        }
        out.push(problem);
    }
}

/// The cable entries of every enclosure (`docs/design/cable-entries.md`): an entry that cannot
/// be read or lies off the plate, a cable that does not fit the entry it is in or fits no free
/// entry, a shielded cable in a plain gland. Nothing is said for an enclosure with no named
/// entries.
fn cable_entries(cx: &Context<'_>, routed: &novo_routing::model::Routed, out: &mut Vec<Problem>) {
    let project = cx.project;
    for s in project.structures().filter(|s| s.enclosure) {
        let (entries, unreadable) = novo_routing::entry::entries(project, s.id);
        for text in unreadable {
            out.push(Problem::new(
                ProblemKind::CableEntry,
                vec![AnyId::Structure(s.id)],
                format!("{}: {text}", s.tag),
            ));
        }
        if let Some(plate) = s.plate {
            for e in &entries {
                if !(0.0..=plate.width).contains(&e.x) || !(0.0..=plate.height).contains(&e.y) {
                    out.push(Problem::new(
                        ProblemKind::CableEntry,
                        vec![AnyId::Structure(s.id)],
                        format!(
                            "Entry {} of {} is at {:.0}, {:.0} mm, outside the {:.0} x {:.0} mm plate",
                            e.name, s.tag, e.x, e.y, plate.width, plate.height
                        ),
                    ));
                }
            }
        }
        let Some(assignment) = routed.entry_assignments.get(&s.id) else {
            continue;
        };
        for p in &assignment.problems {
            let mut at: Vec<AnyId> = project
                .cables()
                .filter(|c| c.tag.to_string() == p.cable)
                .map(|c| AnyId::Cable(c.id))
                .collect();
            at.push(AnyId::Structure(s.id));
            out.push(Problem::new(ProblemKind::CableEntry, at, p.text.clone()));
        }
    }
}
