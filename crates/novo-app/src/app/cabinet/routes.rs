//! Wire routes on the Cabinet canvas (WS-16): every routed wire as a line
//! over the plate and every duct tinted by how full it is, with the fill as a
//! percentage so colour is never the only cue. The numbers come from
//! novo-routing; this file only turns them into lines and rectangles.

use eframe::egui;
use novo_theme::kit::DragUi as _;

use crate::app::cabinet::Ask;
use crate::app::live::cabinet::{LiveParts, WireState};
use novo_canvas::Viewport;
use std::collections::BTreeSet;

use novo_core::{Endpoint, Project, Rail, RailKind, StructureId, SymbolRole};
use novo_routing::model::route_project;
use novo_routing::{Kind, WireRules, project_rules};
use novo_theme::tokens;

/// One routed wire, as a polyline in plate millimetres.
#[derive(Debug, Clone, PartialEq)]
pub(in crate::app) struct RouteLine {
    /// The wire's id.
    pub(in crate::app) wire: u64,
    pub(in crate::app) points: Vec<(f32, f32)>,
    /// The same path with the shared stretches moved into the wire's own
    /// lane, for drawing only; engines (EMC, lengths) read `points`.
    pub(in crate::app) lane_points: Vec<(f32, f32)>,
    /// No duct path between the two ends: the wire is not drawn (a straight
    /// line across the plate would be no wiring), its two ends are marked in
    /// red and it is listed in the notes and in Issues. Its length is an
    /// estimate.
    pub(in crate::app) free_air: bool,
    pub(in crate::app) length_mm: f64,
    /// The colour of the potential the wire carries (L1 brown, L2 orange,
    /// L3 grey, N light blue, PE green, DC + red, 0 V black, other wires
    /// signal blue) and the conductor it names.
    pub(in crate::app) conductor: novo_routing::look::Conductor,
    /// Where the conductor was read from (the potential, the pin names or
    /// nothing).
    pub(in crate::app) basis: novo_routing::look::Basis,
    /// The drawn width in plate mm, from the cross-section (the outer
    /// diameter the duct fill uses); `None` while the wire has no size.
    pub(in crate::app) width_mm: Option<f64>,
    pub(in crate::app) number: String,
    pub(in crate::app) section_mm2: Option<f64>,
    /// The section is the one the wire needs for its load, not one it has.
    pub(in crate::app) section_estimated: bool,
}

impl RouteLine {
    /// The one-line hover text: number, conductor and size.
    pub(in crate::app) fn hover(&self) -> String {
        let size = self.section_mm2.map_or("size not set".to_owned(), |s| {
            let tag = if self.section_estimated {
                " (estimate)"
            } else {
                ""
            };
            format!("{s} mm\u{b2}{tag}")
        });
        let basis = if self.basis == novo_routing::look::Basis::Pins {
            " (from pins)"
        } else {
            ""
        };
        format!(
            "{}  {}{}  {}",
            self.number,
            self.conductor.label(),
            basis,
            size
        )
    }
}

/// A duct and how full it is.
#[derive(Debug, Clone, PartialEq)]
pub(in crate::app) struct DuctFill {
    pub(in crate::app) rail: u64,
    /// Top left and size on the plate, in mm.
    pub(in crate::app) rect: (f32, f32, f32, f32),
    /// Used over allowed fill, 0 for a duct nothing runs in; `None` when the
    /// duct has no cross-section yet.
    pub(in crate::app) ratio: Option<f64>,
    pub(in crate::app) wires: usize,
}

/// One row of the route table: a wire, where it goes and how long it is.
#[derive(Debug, Clone, PartialEq)]
pub(in crate::app) struct RouteRow {
    pub(in crate::app) wire: u64,
    /// The wire number, or `#id` while it has none.
    pub(in crate::app) label: String,
    /// `-K1:2 > -K2:1`.
    pub(in crate::app) ends: String,
    /// The cut length, rounded up to a whole millimetre.
    pub(in crate::app) length_mm: f64,
    /// `routed`, `routed, no depth`, `no duct path, estimate`, `door, no gap` or
    /// `to entry, outside not included`, `to entry + stated outside` or `across sections`.
    pub(in crate::app) basis: &'static str,
    pub(in crate::app) ducts: usize,
}

/// What a wire end is called in the route list. An end at a junction, an interruption point or
/// a potential symbol is named by the first device or terminal pin its wires lead to
/// (PW-A-048: such routes read with no end names).
fn end_name(project: &Project, wire: &novo_core::Wire, end: novo_core::Endpoint) -> String {
    use novo_core::{Endpoint, SymbolRole};
    // The pin's own name, when it is a pin of a device or a terminal.
    let named = |e: Endpoint| {
        let pin = e.as_pin()?;
        match project.symbol(pin.symbol)?.role {
            SymbolRole::Device { .. } | SymbolRole::Terminal { .. } => project.pin_designation(pin),
            _ => None,
        }
    };
    let interruption = |e: Endpoint| match &project.symbol(e.as_pin()?.symbol)?.role {
        SymbolRole::Interruption { name } => Some(name.clone()),
        _ => None,
    };
    if let Some(n) = named(end) {
        return n;
    }
    let mut seen = vec![end];
    let mut wires = vec![wire.id];
    let mut at = 0;
    while at < seen.len() {
        let here = seen[at];
        at += 1;
        // A loose end is only a point, with no page: the same point elsewhere is not joined.
        if matches!(here, Endpoint::Free { .. }) {
            continue;
        }
        let jump = interruption(here);
        for other in project.wires() {
            let ends = other.ends();
            let touches = |e: Endpoint| e == here || (jump.is_some() && interruption(e) == jump);
            if wires.contains(&other.id) || !ends.iter().any(|e| touches(*e)) {
                continue;
            }
            wires.push(other.id);
            for e in ends {
                if let Some(n) = named(e) {
                    return n;
                }
                if !seen.contains(&e) {
                    seen.push(e);
                }
            }
        }
    }
    project
        .netlist()
        .net_of(end)
        .and_then(|n| project.netlist().net(n).potential())
        .and_then(|p| project.potential(p))
        .map_or_else(|| "open end".to_owned(), |p| p.name.clone())
}

/// A section's place in its row and what passes its side walls.
#[derive(Debug, Clone, Default, PartialEq)]
pub(in crate::app) struct RowFacts {
    pub(in crate::app) name: String,
    pub(in crate::app) order: i64,
    /// Sections in the row.
    pub(in crate::app) sections: usize,
    /// Stated passage height, and the one used while none is stated, mm.
    pub(in crate::app) link_y: Option<f64>,
    pub(in crate::app) link_used: f64,
    /// Wires of the project that end in this section and in another of the row.
    pub(in crate::app) crossing: usize,
}

fn row_facts(
    project: &Project,
    routed: &novo_routing::model::Routed,
    structure: StructureId,
) -> Option<RowFacts> {
    let place = novo_routing::lineup::place_of(project, structure)?;
    let stated = project
        .get::<novo_core::Structure>(structure)
        .and_then(|s| match s.properties.get(novo_routing::lineup::LINK_Y) {
            Some(novo_core::Value::Float(y)) => Some(*y),
            _ => None,
        });
    Some(RowFacts {
        sections: novo_routing::lineup::row(project, &place.name).len(),
        name: place.name,
        order: place.order,
        link_y: stated,
        link_used: novo_routing::lineup::link_y(project, structure).unwrap_or(0.0),
        crossing: routed
            .transits
            .values()
            .filter(|t| t.ends.contains(&structure))
            .count(),
    })
}

/// One thing to look at in the routes, as a count.
#[derive(Debug, Clone, PartialEq)]
pub(in crate::app) struct Chip {
    pub(in crate::app) count: usize,
    /// Two or three words after the count: `no size`, `no entry`.
    pub(in crate::app) label: &'static str,
    /// The full sentence, shown behind the chip's "?".
    pub(in crate::app) sentence: String,
    /// The one-click fix, if any: its button text and what it asks for.
    pub(in crate::app) fix: Option<(&'static str, FixKind)>,
}

/// What a chip's fix button does. `Entry` is turned into a cabinet ask with
/// the plate's own size when it is clicked.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(in crate::app) enum FixKind {
    /// Open Bench output, where the missing wire sizes are filled in.
    SizeWires,
    /// Set the cabinet entry at the bottom middle of the plate.
    Entry,
    /// Open Parts, where connection points are detected.
    DetectPins,
}

/// Everything drawn over the plate for the routes.
#[derive(Debug, Clone, Default, PartialEq)]
pub(in crate::app) struct Overlay {
    pub(in crate::app) routes: Vec<RouteLine>,
    pub(in crate::app) ducts: Vec<DuctFill>,
    /// The routes as a table, longest first.
    pub(in crate::app) rows: Vec<RouteRow>,
    /// What the designer has to look at: a count each, a one-click fix where
    /// there is one, the full sentence behind a "?".
    pub(in crate::app) chips: Vec<Chip>,
    /// The project's wire production rules the lengths were made with.
    pub(in crate::app) rules: WireRules,
    /// The plate's size and its entry point (where outside wires arrive).
    pub(in crate::app) plate: Option<(f64, f64)>,
    pub(in crate::app) entry: Option<(f64, f64)>,
    /// A point is stored but cannot be used (outside a smaller plate, or
    /// only one number).
    pub(in crate::app) entry_hidden: bool,
    /// The wall the entry leaves through (stated or the nearest edge).
    pub(in crate::app) wall: Option<novo_routing::entry::EntryWall>,
    /// Stated wire length outside the entry for wires without a cable, mm.
    pub(in crate::app) outside_mm: Option<f64>,
    /// The section's row of a cabinet line-up, when it is in one.
    pub(in crate::app) row: Option<RowFacts>,
    /// Wires with a pin at both ends in the whole project: what the reports
    /// count, so the header can say why the routed count is smaller.
    pub(in crate::app) drawn: usize,
    /// Fill of the fullest sized duct, drawn or from the enclosure's
    /// catalogue data, as the workbook's Duct fill sheet counts them.
    pub(in crate::app) fullest: Option<f64>,
}

impl Overlay {
    /// Everything the Routes panel explains, for its "?": what the card
    /// is, the wire rules and the entry, and how to fix an unusable entry
    /// point. The problems on the plan are the chips below it.
    pub(in crate::app) fn help_text(&self) -> String {
        let mut parts = vec![
            "Routes: every wire with both ends on this plate, through the ducts. Lengths are measured along the ducts, loops included.",
            "The header counts wires on this plate; \"more in the project\" are wires whose devices are in the field, on another panel or not placed yet.",
            "Wire rules are kept in the project. They set cut lengths, the wire list and the wire cut file.",
            "Entry point: where wires from outside come in (origin top left). Wires to the outside are routed to it.",
        ];
        if self.entry_hidden {
            parts.push(
                "A stored entry point is incomplete or outside the plate and cannot be used. Set a new one.",
            );
        }
        parts.join("\n\n")
    }

    /// One line for the header strip: routed wires, those no duct path
    /// reaches, the fullest duct.
    pub(in crate::app) fn summary(&self) -> String {
        let free = self.routes.iter().filter(|r| r.free_air).count();
        let routed = self.routes.len() - free;
        let mut text = format!(
            "{} {} routed",
            routed,
            if routed == 1 { "wire" } else { "wires" }
        );
        if free > 0 {
            text.push_str(&format!(", {free} without a duct path"));
        }
        if self.drawn > self.routes.len() {
            text.push_str(&format!(
                ", {} more in the project",
                self.drawn - self.routes.len()
            ));
        }
        let drawn_fullest = self
            .ducts
            .iter()
            .filter_map(|d| d.ratio)
            .fold(None, |m: Option<f64>, r| Some(m.map_or(r, |m| m.max(r))));
        let fullest = match (drawn_fullest, self.fullest) {
            (Some(a), Some(b)) => Some(a.max(b)),
            (a, b) => a.or(b),
        };
        if let Some(r) = fullest {
            text.push_str(&format!(", fullest duct {:.0}%", r * 100.0));
        }
        text
    }
}

/// Routes the wires of `structure`'s devices and reads the result as an
/// overlay. Empty when no wire has both ends placed on this plate.
pub(in crate::app) fn overlay(project: &Project, structure: StructureId) -> Overlay {
    let routed = route_project(project);
    let drawn = novo_routing::model::wire_connections(project).len();
    let rules = WireRules::of(project);
    let plate = project
        .get::<novo_core::Structure>(structure)
        .and_then(|s| s.plate)
        .map(|p| (p.width, p.height));
    let entry = novo_routing::entry::entry_point(project, structure).map(|p| (p.x, p.y));
    let outside_mm = novo_routing::entry::outside_mm(project, structure);
    let wall = novo_routing::entry::entry_wall(project, structure);
    let entry_hidden = entry.is_none() && novo_routing::entry::has_stored_point(project, structure);
    let Some((_, plan)) = routed.plans.iter().find(|(s, _)| *s == structure) else {
        return Overlay {
            rules,
            plate,
            entry,
            entry_hidden,
            outside_mm,
            wall,
            drawn,
            row: row_facts(project, &routed, structure),
            ..Overlay::default()
        };
    };
    let rows = rows(project, &routed, plan);
    let chips = chips(project, structure, plan, &routed, &rows);
    let routes = route_lines(project, structure, plan, &routed);
    let ducts = duct_fills(project, structure, plan);
    let fullest = plan
        .fill
        .iter()
        .filter(|f| f.capacity_mm2 > 0.0)
        .map(|f| f.ratio)
        .fold(None, |m: Option<f64>, r| Some(m.map_or(r, |m| m.max(r))));
    Overlay {
        fullest,
        routes,
        ducts,
        rows,
        chips,
        rules,
        plate,
        entry,
        entry_hidden,
        outside_mm,
        wall,
        drawn,
        row: row_facts(project, &routed, structure),
    }
}

/// The plan's routes as lines: each wire in its own lane where it shares a path, coloured
/// by its potential and as wide as its cross-section.
fn route_lines(
    project: &Project,
    structure: StructureId,
    plan: &novo_routing::Plan,
    routed: &novo_routing::model::Routed,
) -> Vec<RouteLine> {
    let netlist = project.netlist();
    let by_id: std::collections::HashMap<u64, &novo_core::Wire> =
        project.wires().map(|w| (w.id.raw(), w)).collect();
    // A wire with no section is drawn at the section its load and protective
    // device need (an estimate, as in the wire list and the 3D view); a stated
    // section always wins. Worked out once, and only when a wire needs it.
    let sized: std::cell::OnceCell<novo_checks::wire_size::WireSizes> = std::cell::OnceCell::new();
    let section = |job: u64| {
        let w = by_id.get(&job)?;
        novo_routing::model::wire_section_mm2(project, w).or_else(|| {
            let sizes = sized.get_or_init(|| {
                let tables = novo_checks::calc::tables::TableSet::builtin();
                let diagram = novo_checks::single_line::single_line(
                    project,
                    &netlist,
                    &tables,
                    &std::collections::BTreeMap::new(),
                );
                let grouping =
                    novo_checks::wire_size::grouping_from_ducts(project, &diagram, routed);
                novo_checks::wire_size::size_from(project, &diagram, &tables, &grouping)
            });
            sizes.get(w.id)?.drawn_mm2().map(|(mm2, _)| mm2)
        })
    };
    let width =
        |job: u64| novo_routing::model::wire_diameter_mm(section(job)).unwrap_or(DEFAULT_WIDTH_MM);
    let ducted: Vec<(u64, Vec<(f64, f64)>)> = plan
        .routes
        .iter()
        .filter(|r| r.kind != Kind::FreeAir)
        .map(|r| (r.job, r.points.iter().map(|p| (p.x, p.y)).collect()))
        .collect();
    let shifts = novo_routing::look::lane_shifts_in(
        &ducted,
        &width,
        &novo_routing::model::duct_bands(project, structure),
    );
    plan.routes
        .iter()
        .map(|r| {
            let pts: Vec<(f64, f64)> = r.points.iter().map(|p| (p.x, p.y)).collect();
            let pts = if r.kind == Kind::FreeAir {
                pts
            } else {
                novo_routing::look::shifted(&pts, r.job, &shifts)
            };
            let wire = by_id.get(&r.job);
            let look = wire.map(|w| novo_checks::potential_look::wire_look(project, &netlist, w));
            RouteLine {
                wire: r.job,
                points: r.points.iter().map(|p| (p.x as f32, p.y as f32)).collect(),
                lane_points: pts.iter().map(|p| (p.0 as f32, p.1 as f32)).collect(),
                free_air: r.kind == Kind::FreeAir,
                length_mm: r.length_mm,
                conductor: look.map_or(novo_routing::look::Conductor::Signal, |l| l.conductor),
                basis: look.map_or(novo_routing::look::Basis::None, |l| l.basis),
                width_mm: novo_routing::model::wire_diameter_mm(section(r.job)),
                number: wire
                    .and_then(|w| w.number.clone())
                    .unwrap_or_else(|| format!("#{}", r.job)),
                section_mm2: section(r.job),
                section_estimated: by_id
                    .get(&r.job)
                    .is_some_and(|w| novo_routing::model::wire_section_mm2(project, w).is_none())
                    && section(r.job).is_some(),
            }
        })
        .collect()
}

/// Width of a wire without a size, for lane spacing and drawing.
const DEFAULT_WIDTH_MM: f64 = 3.0;

/// How many different wire numbers `jobs` carry: a number counts once per
/// duct, as the workbook's Duct fill sheet counts it.
fn distinct_numbers(project: &Project, jobs: &[u64]) -> usize {
    let by_id: std::collections::HashMap<u64, &novo_core::Wire> =
        project.wires().map(|w| (w.id.raw(), w)).collect();
    let mut seen: Vec<String> = jobs
        .iter()
        .map(|j| {
            by_id
                .get(j)
                .and_then(|w| w.number.clone())
                .unwrap_or_else(|| format!("#{j}"))
        })
        .collect();
    seen.sort();
    seen.dedup();
    seen.len()
}

/// Every duct of `structure` with how full the plan leaves it.
pub(in crate::app) fn duct_fills(
    project: &Project,
    structure: StructureId,
    plan: &novo_routing::Plan,
) -> Vec<DuctFill> {
    project
        .all::<Rail>()
        .filter(|r| r.structure == structure && r.kind == RailKind::Duct)
        .map(|r| {
            let fill = plan.fill.iter().find(|f| f.duct == r.id.raw());
            let sized = r.width > 0.0 && r.height > 0.0;
            let (w, h) = if r.vertical {
                (r.width, r.length)
            } else {
                (r.length, r.width)
            };
            // The duct's line runs down its middle.
            let (x, y) = if r.vertical {
                (r.x - r.width / 2.0, r.y)
            } else {
                (r.x, r.y - r.width / 2.0)
            };
            DuctFill {
                rail: r.id.raw(),
                rect: (x as f32, y as f32, w as f32, h as f32),
                ratio: sized.then(|| fill.map_or(0.0, |f| f.ratio)),
                wires: fill.map_or(0, |f| distinct_numbers(project, &f.jobs)),
            }
        })
        .collect()
}

/// The route table: longest wire first, then by wire id.
fn rows(
    project: &Project,
    routed: &novo_routing::model::Routed,
    plan: &novo_routing::Plan,
) -> Vec<RouteRow> {
    let by_id: std::collections::HashMap<u64, &novo_core::Wire> =
        project.wires().map(|w| (w.id.raw(), w)).collect();
    let stated_outside = |job: u64| -> Option<f64> {
        let plate = routed.entry_legs.get(&job)?;
        let w = by_id.get(&job)?;
        let on_cable = project
            .core_of_wire(w.id)
            .and_then(|(cable, _)| project.cable(cable)?.length_m)
            .is_some_and(|m| m.is_finite() && m > 0.0);
        if on_cable {
            return None;
        }
        novo_routing::entry::outside_mm(project, *plate)
    };
    // The pins each routed link joins: at a junction not those of the wire it is numbered by.
    let links: std::collections::HashMap<u64, _> = novo_routing::model::wire_connections(project)
        .into_iter()
        .map(|c| (c.id, (c.from, c.to)))
        .collect();
    let mut rows: Vec<RouteRow> = plan
        .routes
        .iter()
        .map(|r| {
            let wire = by_id.get(&r.job);
            let label = wire
                .and_then(|w| w.number.clone())
                .unwrap_or_else(|| format!("#{}", r.job));
            let ends = wire
                .map(|w| {
                    let (from, to) = links
                        .get(&r.job)
                        .map_or((w.from, w.to), |&(a, b)| (a.into(), b.into()));
                    format!(
                        "{} > {}",
                        end_name(project, w, from),
                        end_name(project, w, to)
                    )
                })
                .unwrap_or_default();
            let door_leg = routed
                .surface_legs
                .get(&r.job)
                .filter(|leg| leg.opening.is_some());
            let transit = routed.transits.get(&r.job);
            let basis = match r.kind {
                _ if transit.is_some_and(|t| t.estimate) => "~ across sections (width assumed)",
                _ if transit.is_some() => "across sections",
                _ if routed.spec_estimate.contains(&r.job) && door_leg.is_none() => {
                    "~ routed (catalogue)"
                }
                _ if door_leg.is_some_and(|l| l.spec_gap.is_some()) => "~ door, spec has no depth",
                _ if door_leg.is_some_and(|l| l.depth_mm > 0.0 && l.estimate) => {
                    "~ door + depth (catalogue)"
                }
                _ if door_leg.is_some_and(|l| l.depth_mm > 0.0) => "door + depth (spec)",
                _ if door_leg.is_some() => "door, no gap",
                _ if routed.entry_legs.contains_key(&r.job) && stated_outside(r.job).is_some() => {
                    "to entry + stated outside"
                }
                _ if routed.entry_legs.contains_key(&r.job) => "to entry, outside not included",
                Kind::FreeAir => "no duct path, estimate",
                Kind::Ducted if routed.unknown_height.contains(&r.job) => "routed, no depth",
                Kind::Ducted => "routed",
            };
            // A stated wire outside the entry adds to the lead's length, as the
            // wire cut file does (a wire on a cable keeps the cable's own length).
            let outside = stated_outside(r.job).unwrap_or(0.0);
            RouteRow {
                wire: r.job,
                label,
                ends,
                // A wire between sections shows its whole length, the same on both plates.
                length_mm: routed
                    .whole_length(r.job)
                    .unwrap_or(r.length_mm + outside)
                    .ceil()
                    .max(1.0),
                basis,
                ducts: r.ducts.len(),
            }
        })
        .collect();
    rows.sort_by(|a, b| {
        b.length_mm
            .total_cmp(&a.length_mm)
            .then(a.wire.cmp(&b.wire))
    });
    rows
}

/// The plan's problems and the unknown depths, as counted chips.
fn chips(
    project: &Project,
    structure: StructureId,
    plan: &novo_routing::Plan,
    routed: &novo_routing::model::Routed,
    rows: &[RouteRow],
) -> Vec<Chip> {
    use novo_routing::Problem;
    let plural =
        |n: usize, one: &str, many: &str| format!("{n} {}", if n == 1 { one } else { many });
    let count = |f: &dyn Fn(&Problem) -> bool| plan.problems.iter().filter(|p| f(p)).count();
    let mut chips = Vec::new();
    let mut add = |count: usize,
                   label: &'static str,
                   sentence: String,
                   fix: Option<(&'static str, FixKind)>| {
        if count > 0 {
            chips.push(Chip {
                count,
                label,
                sentence,
                fix,
            });
        }
    };
    let free = count(&|p| matches!(p, Problem::FreeAir { .. }));
    add(
        free,
        "no duct path",
        format!(
            "{} no duct path: not drawn (ends marked in red), length is an estimate. Add a duct that joins them",
            plural(free, "wire has", "wires have")
        ),
        None,
    );
    let through = count(&|p| matches!(p, Problem::StubThroughDevice { .. }));
    let in_the_way: std::collections::BTreeSet<u64> = plan
        .problems
        .iter()
        .filter_map(|p| match p {
            Problem::StubThroughDevice { devices, .. } => Some(devices),
            _ => None,
        })
        .flatten()
        .copied()
        .collect();
    let mut names: Vec<String> = project
        .devices()
        .filter(|d| in_the_way.contains(&d.id.raw()))
        .map(|d| d.tag.to_string())
        .collect();
    if names.len() > 4 {
        let more = names.len() - 4;
        names.truncate(4);
        names.push(format!("{more} more"));
    }
    let past = if names.is_empty() {
        String::new()
    } else {
        format!(" (in the way: {})", names.join(", "))
    };
    add(
        through,
        "cross a device",
        format!(
            "{} cross a device on the way to a duct: no free way round it{past}. Leave a gap beside the device in the way, put a duct on that side of it, or take a larger enclosure",
            plural(through, "wire has to", "wires have to")
        ),
        None,
    );
    let along = plan.routes.iter().filter(|r| !r.rails.is_empty()).count();
    add(
        along,
        "along a rail",
        format!(
            "{} run along a DIN rail beside the devices on it",
            plural(along, "wire", "wires")
        ),
        None,
    );
    // Sized ducts over their limit, drawn or from the enclosure's catalogue
    // data: the same ducts the workbook calls "overfull".
    let overfull = count(&|p| matches!(p, Problem::OverfullDuct { .. })).max(
        plan.fill
            .iter()
            .filter(|f| f.capacity_mm2 > 0.0 && f.ratio > 1.0)
            .count(),
    );
    add(
        overfull,
        "ducts over limit",
        format!(
            "{} over the fill limit",
            plural(overfull, "duct is", "ducts are")
        ),
        None,
    );
    let no_size = count(&|p| matches!(p, Problem::UnsizedDuct { .. }));
    add(
        no_size,
        "ducts no size",
        format!(
            "{} no size, so its fill is not checked",
            plural(no_size, "duct has", "ducts have")
        ),
        None,
    );
    let guessed = count(&|p| matches!(p, Problem::GuessedWire { .. }));
    add(
        guessed,
        "wires no size",
        format!(
            "{} no size: duct fill assumes 3 mm",
            plural(guessed, "wire has", "wires have")
        ),
        Some(("Size them", FixKind::SizeWires)),
    );
    let leaving = wires_leaving_without_entry(project, structure, routed);
    add(
        leaving,
        "no entry",
        format!(
            "{} the cabinet but it has no entry point: set the cabinet entry to route {} to it",
            plural(leaving, "wire leaves", "wires leave"),
            if leaving == 1 { "it" } else { "them" }
        ),
        Some(("Set entry", FixKind::Entry)),
    );
    let estimated = rows
        .iter()
        .filter(|r| routed.estimated.contains(&r.wire))
        .count();
    add(
        estimated,
        "estimated terminals",
        format!(
            "{} end{} at an estimated terminal position: the part has no terminal data (Parts > Detect connection points)",
            plural(estimated, "wire", "wires"),
            if estimated == 1 { "s" } else { "" }
        ),
        Some(("Detect pins", FixKind::DetectPins)),
    );
    let from_spec = rows
        .iter()
        .filter(|r| routed.spec_estimate.contains(&r.wire))
        .count();
    add(
        from_spec,
        "~ catalogue ducts",
        format!(
            "{} through ducts or to an entry from the enclosure's catalogue data: an estimate, not a measurement of your cabinet",
            plural(from_spec, "wire runs", "wires run")
        ),
        None,
    );
    let gap = routed.spec_gaps.iter().find(|(s, _)| *s == structure);
    add(
        usize::from(gap.is_some()),
        match gap.map(|(_, f)| *f) {
            Some("outside width") => "no outside width",
            Some("outside height") => "no outside height",
            Some("outside depth") => "no outside depth",
            Some("wall thickness") => "no wall thickness",
            _ => "no plate setback",
        },
        format!(
            "Enclosure {} has no {}: door wires are cut without the plate-to-door distance (~)",
            project
                .get::<novo_core::Structure>(structure)
                .map(|s| s.tag.to_string())
                .unwrap_or_default(),
            gap.map_or("", |(_, field)| *field)
        ),
        None,
    );
    let flat = rows
        .iter()
        .filter(|r| routed.unknown_height.contains(&r.wire))
        .count();
    add(
        flat,
        "no depth",
        format!(
            "{} measured from the plate: a part has no depth",
            plural(flat, "wire is", "wires are")
        ),
        None,
    );
    chips
}

/// Wires with one end on this plate and the other outside it (a supply, a
/// field device) that are not routed because the plate has no entry point.
fn wires_leaving_without_entry(
    project: &Project,
    structure: StructureId,
    routed: &novo_routing::model::Routed,
) -> usize {
    if novo_routing::entry::entry_point(project, structure).is_some() {
        return 0;
    }
    let here: std::collections::HashSet<novo_core::DeviceId> = project
        .all::<novo_core::CabinetPlacement>()
        .filter(|p| p.structure == structure)
        .map(|p| p.device)
        .collect();
    let on_plate = |pin: novo_core::PinRef| {
        novo_routing::model::device_of_pin(project, pin).is_some_and(|d| here.contains(&d))
    };
    project
        .wires()
        .filter(|w| routed.unrouted.contains(&w.id.raw()))
        .filter(|w| match (w.from.as_pin(), w.to.as_pin()) {
            (Some(a), Some(b)) => on_plate(a) != on_plate(b),
            (Some(p), None) | (None, Some(p)) => on_plate(p),
            _ => false,
        })
        .count()
}

/// How a duct reads on the plate. The colour is never the only cue: each
/// tone has its own label ([`duct_label`]) and the over-full one says so in
/// words.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(in crate::app) enum Tone {
    /// Nothing runs in it: drawn faintly, no label.
    Idle,
    /// Up to 80% of the allowed fill.
    Ok,
    /// Above 80%, up to the limit.
    Busy,
    /// Above the allowed fill.
    Over,
    /// Wires run in it but it has no cross-section yet.
    NoSize,
}

pub(in crate::app) fn tone(d: &DuctFill) -> Tone {
    match d.ratio {
        _ if d.wires == 0 => Tone::Idle,
        None => Tone::NoSize,
        Some(r) if r > 1.0 => Tone::Over,
        Some(r) if r > 0.8 => Tone::Busy,
        Some(_) => Tone::Ok,
    }
}

fn colour(tone: Tone) -> egui::Color32 {
    match tone {
        Tone::Idle | Tone::NoSize => crate::theme::ui_palette().text_secondary,
        Tone::Ok => crate::theme::ui_palette().success,
        Tone::Busy => crate::theme::ui_palette().warning,
        Tone::Over => crate::theme::ui_palette().error,
    }
}

fn wires(n: usize) -> String {
    format!("{n} wire{}", if n == 1 { "" } else { "s" })
}

/// The text on a duct, longest form first so the caller can take the first
/// that fits: the fill and the wires in it (`62% · 4 wires`), then the fill alone
/// (`62%`); `over 112% · 9 wires` past the limit, `no size · 3 wires` without a
/// cross-section. Empty for a duct nothing runs in.
pub(in crate::app) fn duct_labels(d: &DuctFill) -> Vec<String> {
    let percent = |r: f64| (r * 100.0).round();
    match (tone(d), d.ratio) {
        (Tone::Idle, _) => Vec::new(),
        (Tone::NoSize, _) | (_, None) => {
            vec![format!("no size · {}", wires(d.wires)), "no size".into()]
        }
        (Tone::Over, Some(r)) => vec![
            format!("over {:.0}% · {}", percent(r), wires(d.wires)),
            format!("over {:.0}%", percent(r)),
            format!("{:.0}%", percent(r)),
        ],
        (_, Some(r)) => vec![
            format!("{:.0}% · {}", percent(r), wires(d.wires)),
            format!("{:.0}%", percent(r)),
        ],
    }
}

/// The overlay of the panel shown, rebuilt only when the project changed or
/// another panel is shown: routing walks every wire, which is too much work
/// for every frame.
#[derive(Default)]
pub(in crate::app) struct OverlayCache {
    key: Option<(u64, StructureId)>,
    overlay: Overlay,
}

impl OverlayCache {
    pub(in crate::app) fn get(&mut self, project: &Project, structure: StructureId) -> &Overlay {
        let key = (project.revision(), structure);
        if self.key != Some(key) {
            self.overlay = overlay(project, structure);
            self.key = Some(key);
        }
        &self.overlay
    }
}

/// Room (points) a label of `chars` characters needs on screen: about 6
/// points a character and a line of text high; too small and the tint and
/// outline alone show the duct. A narrow vertical duct has no room for text
/// at all (nothing is rotated).
fn fits(area: egui::Rect, label: &str) -> bool {
    area.width() >= 6.0 * label.chars().count() as f32 + 6.0 && area.height() >= 14.0
}

/// The text drawn for a duct: the longest form that fits inside it. A duct too narrow for any
/// (a vertical one at fit zoom) still says its fill, on a plate that hangs over its sides, as long
/// as it is long enough to say which duct that is (PC2-295).
fn duct_label(area: egui::Rect, d: &DuctFill) -> Option<String> {
    let mut labels = duct_labels(d);
    if let Some(i) = labels.iter().position(|l| fits(area, l)) {
        return Some(labels.swap_remove(i));
    }
    let short = labels.pop()?;
    (area.width().max(area.height()) >= 6.0 * short.chars().count() as f32 + 6.0).then_some(short)
}

/// Where the label of a duct goes: in the middle, or further along the duct where it covers fewer
/// wires (`lines`) and no label already placed (`taken`).
fn label_place(
    area: egui::Rect,
    size: egui::Vec2,
    lines: &[[egui::Pos2; 2]],
    taken: &[egui::Rect],
) -> egui::Rect {
    const STEPS: i32 = 4;
    let room = ((area.size() - size) / 2.0).max(egui::Vec2::ZERO);
    let along = if area.width() >= area.height() {
        egui::vec2(room.x, 0.0)
    } else {
        egui::vec2(0.0, room.y)
    };
    let at = |step: i32| {
        let shift = along * (step as f32 / STEPS as f32);
        egui::Rect::from_center_size(area.center() + shift, size)
    };
    let cost = |r: &egui::Rect| {
        let labels = taken.iter().filter(|t| t.intersects(*r)).count();
        let wires = lines
            .iter()
            .filter(|[a, b]| r.intersects(egui::Rect::from_two_pos(*a, *b)))
            .count();
        1000 * labels + wires
    };
    // The middle first, then ever further out, so it moves only when that helps.
    let mut best = at(0);
    for step in (1..=STEPS).flat_map(|s| [s, -s]) {
        let place = at(step);
        if cost(&place) < cost(&best) {
            best = place;
        }
    }
    best
}

/// The Routes tab of the Cabinet's right panel: the summary, what to look at,
/// the export buttons and every wire with its length. Returns what was clicked.
pub(in crate::app) fn tab_body(
    ui: &mut egui::Ui,
    overlay: &Overlay,
    plate: StructureId,
) -> Option<Ask> {
    let mut ask = None;
    let mut body = |ui: &mut egui::Ui| {
        ui.horizontal(|ui| crate::app::window_help::mark(ui, &overlay.help_text()));
        if let Some(a) = rules_section(ui, &overlay.rules) {
            ask = Some(a);
        }
        if let Some(a) = entry_section(ui, overlay, plate) {
            ask = Some(a);
        }
        if let Some(a) = row_section(ui, overlay, plate) {
            ask = Some(a);
        }
        if overlay.rows.is_empty() {
            ui.weak("No wire has both ends placed on this plate");
            return;
        }
        ui.weak(overlay.summary());
        if let Some(a) = chips_row(ui, overlay, plate) {
            ask = Some(a);
        }
        ui.add_space(4.0);
        ui.horizontal_wrapped(|ui| {
            if ui
                .button("Export wire cut")
                .on_hover_text("Cut list for a wire machine: CSV next to the project (Documents\\KoperCAD until the project is saved)")
                .clicked()
            {
                ask = Some(Ask::ExportWireCut);
            }
            if ui
                .button("Workbook")
                .on_hover_text("Cut list, wire stock, ferrules and duct fill as .xlsx")
                .clicked()
            {
                ask = Some(Ask::ExportWireProduction);
            }
            if ui
                .button("Bench output")
                .on_hover_text("Bench cut list, ferrule table and label sheets to print")
                .clicked()
            {
                ask = Some(Ask::OpenBench);
            }
            if ui
                .button("DXF plan")
                .on_hover_text("The plate with ducts, fill and routes as a DXF drawing")
                .clicked()
            {
                ask = Some(Ask::ExportWiringDxf(plate));
            }
        });
        ui.add_space(4.0);
        let row_height = ui.text_style_height(&egui::TextStyle::Body) * 2.0 + 8.0;
        egui::ScrollArea::vertical().auto_shrink(false).show_rows(
            ui,
            row_height,
            overlay.rows.len(),
            |ui, range| {
                for row in &overlay.rows[range] {
                    ui.horizontal(|ui| {
                        ui.label(&row.label);
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            ui.label(format!("{:.0} mm", row.length_mm));
                        });
                    });
                    ui.weak(format!(
                        "{} · {}{}",
                        row.ends,
                        row.basis,
                        if row.ducts > 0 {
                            format!(" · {} duct(s)", row.ducts)
                        } else {
                            String::new()
                        }
                    ));
                    ui.add_space(2.0);
                }
            },
        );
    };
    body(ui);
    ask
}

/// The things to look at as count chips, one chip per line so a chip is never
/// split across lines ("10" on one line and "no entry ?" on the next). Each
/// chip has a "?" with the full sentence and, where there is one, a fix
/// button. Neutral colours: how problems are shown is decided by the problem
/// triangles.
fn chips_row(ui: &mut egui::Ui, overlay: &Overlay, plate: StructureId) -> Option<Ask> {
    let mut ask = None;
    // Plain widgets, each chip in its own row that wraps only inside itself; a
    // framed chip in a sub-layout does not wrap and pushes the pane wider than
    // the window.
    for chip in &overlay.chips {
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing.x = 4.0;
            ui.label(egui::RichText::new(format!("{} {}", chip.count, chip.label)).strong())
                .on_hover_text(&chip.sentence);
            ui.weak("?").on_hover_text(&chip.sentence);
            if let Some((button, kind)) = chip.fix
                && ui.small_button(button).clicked()
            {
                ask = Some(match kind {
                    FixKind::SizeWires => Ask::SizeWires,
                    FixKind::DetectPins => Ask::DetectPins,
                    FixKind::Entry => {
                        let (w, h) = overlay.plate.unwrap_or((0.0, 0.0));
                        Ask::SetEntryPoint(plate, Some((w / 2.0, h)))
                    }
                });
            }
        });
    }
    ask
}

/// The cabinet entry: the point on the plate where wires from outside (a
/// supply feed, a cable to the field) will come in. It is kept in the
/// project, but no length uses it yet. Unset shows "not set" and a button, so
/// no default looks like a choice; both numbers are kept together.
fn entry_section(ui: &mut egui::Ui, overlay: &Overlay, plate: StructureId) -> Option<Ask> {
    let (width, height) = overlay.plate?;
    let mut ask = None;
    ui.horizontal(|ui| {
        ui.label("Cabinet entry");
        let Some(set) = overlay.entry else {
            ui.weak("not set");
            if ui
                .small_button("Set")
                .on_hover_text("Start at the bottom middle of the plate")
                .clicked()
            {
                ask = Some(Ask::SetEntryPoint(plate, Some((width / 2.0, height))));
            }
            return;
        };
        let id = egui::Id::new(("cabinet_entry", plate));
        let (mut x, mut y) = ui.data(|d| d.get_temp::<(f64, f64)>(id)).unwrap_or(set);
        let rx = ui.add_drag(
            egui::DragValue::new(&mut x)
                .range(0.0..=width)
                .prefix("x ")
                .suffix(" mm"),
        );
        let ry = ui.add_drag(
            egui::DragValue::new(&mut y)
                .range(0.0..=height)
                .prefix("y ")
                .suffix(" mm"),
        );
        if rx.changed() || ry.changed() {
            ui.data_mut(|d| d.insert_temp(id, (x, y)));
        }
        let done = rx.drag_stopped() || rx.lost_focus() || ry.drag_stopped() || ry.lost_focus();
        if done && ui.data(|d| d.get_temp::<(f64, f64)>(id)).is_some() {
            ui.data_mut(|d| d.remove_temp::<(f64, f64)>(id));
            if (x, y) != set {
                ask = Some(Ask::SetEntryPoint(plate, Some((x, y))));
            }
        }
        if ui
            .small_button("\u{21ba}")
            .on_hover_text("Remove the entry point")
            .clicked()
        {
            ask = Some(Ask::SetEntryPoint(plate, None));
        }
    });
    if overlay.entry.is_some() {
        ui.horizontal(|ui| {
            ui.label("Gland in the");
            let current = overlay.wall;
            let text = match current {
                Some(w) if w.stated => w.wall.label().to_owned(),
                Some(w) => format!("{} (nearest edge)", w.wall.label()),
                None => "nearest edge".to_owned(),
            };
            egui::ComboBox::from_id_salt(("cabinet_entry_wall", plate))
                .selected_text(text)
                .show_ui(ui, |ui| {
                    if ui
                        .selectable_label(current.is_none_or(|w| !w.stated), "Nearest edge")
                        .clicked()
                    {
                        ask = Some(Ask::SetEntryWall(plate, None));
                    }
                    for w in novo_routing::entry::Wall::ALL {
                        let on = current.is_some_and(|c| c.stated && c.wall == w);
                        if ui.selectable_label(on, w.label()).clicked() {
                            ask = Some(Ask::SetEntryWall(plate, Some(w)));
                        }
                    }
                });
            ui.weak("wall");
        })
        .response
        .on_hover_text(
            "Which side of the plate the gland is on, as seen from the front of the plate. Not stated: the plate edge nearest to the entry point is drawn, as a guess. It only decides where the 3D view draws the way out; no length uses it.",
        );
        ui.horizontal(|ui| {
            ui.label("Wire outside the entry");
            let id = egui::Id::new(("cabinet_entry_outside", plate));
            let set = overlay.outside_mm;
            let mut value = ui
                .data(|d| d.get_temp::<f64>(id))
                .unwrap_or(set.unwrap_or(0.0));
            let r = ui.add_drag(egui::DragValue::new(&mut value)
                    .range(0.0..=100_000.0)
                    .speed(10.0)
                    .custom_parser(parse_mm)
                    .custom_formatter(|v, _| {
                        if set.is_none() && v == 0.0 {
                            "—".to_owned()
                        } else {
                            format!("{v:.0} mm")
                        }
                    }),
            );
            if r.changed() {
                ui.data_mut(|d| d.insert_temp(id, value));
            }
            if (r.drag_stopped() || r.lost_focus()) && ui.data(|d| d.get_temp::<f64>(id)).is_some()
            {
                ui.data_mut(|d| d.remove_temp::<f64>(id));
                let new = (value > 0.0).then_some(value);
                if new != set {
                    ask = Some(Ask::SetEntryOutside(plate, new));
                }
            }
            if set.is_none() {
                ui.weak("not stated");
            }
        })
        .response
        .on_hover_text(
            "How much wire lies outside the entry, loops included, for wires without a cable (a supply lead). This one figure applies to every such lead of this enclosure. Stated: those lengths use your figure and are no longer estimates. Not stated: they stay estimates. Wires on a cable use the cable's length.",
        );
    }
    if overlay.entry_hidden {
        ui.colored_label(
            crate::theme::ui_palette().warning,
            "Entry point unusable (see the ? beside Routes)",
        );
    }
    ask
}

/// The section's row of a cabinet line-up: the row's name, the place in it and the height of the
/// side-wall passage. Wires between sections of one row run through the walls and get a whole
/// length (`novo_routing::lineup`).
fn row_section(ui: &mut egui::Ui, overlay: &Overlay, plate: StructureId) -> Option<Ask> {
    let mut ask = None;
    let (mut name, order) = overlay
        .row
        .as_ref()
        .map_or((String::new(), 0), |r| (r.name.clone(), r.order));
    let link = overlay.row.as_ref().and_then(|r| r.link_y);
    ui.horizontal(|ui| {
        ui.label("Row");
        let id = egui::Id::new(("cabinet_row_name", plate));
        let mut text = ui.data(|d| d.get_temp::<String>(id)).unwrap_or(name.clone());
        let r = ui.add(egui::TextEdit::singleline(&mut text).desired_width(90.0));
        if r.changed() {
            ui.data_mut(|d| d.insert_temp(id, text.clone()));
        }
        if r.lost_focus() && ui.data(|d| d.get_temp::<String>(id)).is_some() {
            ui.data_mut(|d| d.remove_temp::<String>(id));
            if text.trim() != name {
                let new = text.trim();
                ask = Some(Ask::SetRow(
                    plate,
                    (!new.is_empty()).then(|| (new.to_owned(), order)),
                    link,
                ));
            }
        }
        if !name.is_empty() {
            ui.label("place");
            let mut place = order as f64;
            let r = ui.add(
                novo_theme::kit::NumberField::new(&mut place)
                    .range(-999.0..=999.0)
                    .decimals(0)
                    .width(48.0),
            );
            if r.lost_focus() && place as i64 != order {
                ask = Some(Ask::SetRow(
                    plate,
                    Some((std::mem::take(&mut name), place as i64)),
                    link,
                ));
            }
        }
    })
    .response
    .on_hover_text(
        "Sections of one cabinet row share a name; the place orders them left to right. A wire between two sections leaves through the side wall and is measured plate to plate, through the sections between. Empty: the section is a cabinet of its own.",
    );
    if let Some(row) = &overlay.row {
        ui.horizontal(|ui| {
            ui.label("Wall passage at");
            let mut y = link.unwrap_or(row.link_used);
            let r = ui.add(
                novo_theme::kit::NumberField::new(&mut y)
                    .range(0.0..=5000.0)
                    .unit("mm"),
            );
            if r.lost_focus() && Some(y) != link {
                ask = Some(Ask::SetRow(
                    plate,
                    Some((row.name.clone(), row.order)),
                    Some(y),
                ));
            }
            ui.weak(format!(
                "{} sections, {} wires cross",
                row.sections, row.crossing
            ));
        });
    }
    ask
}

/// The wire production rules, kept in the project: service loop, duct
/// reach and fill limit, end allowances, estimate constants. Collapsed by
/// default; a changed value is kept when the drag ends or the entry loses
/// focus, so one edit is one undo step. A reset arrow puts a rule back to
/// its default.
fn rules_section(ui: &mut egui::Ui, rules: &WireRules) -> Option<Ask> {
    let mut ask = None;
    let custom = project_rules::RULES
        .iter()
        .filter(|r| rules.value(r.key).is_some_and(|v| v != r.default))
        .count();
    let title = if custom == 0 {
        "Wire rules".to_owned()
    } else {
        format!("Wire rules ({custom} changed)")
    };
    let section = egui::CollapsingHeader::new(title)
        .id_salt("cabinet_wire_rules")
        .default_open(false)
        .show(ui, |ui| {
            for r in &project_rules::RULES {
                let Some(current) = rules.value(r.key) else {
                    continue;
                };
                let id = egui::Id::new(("wire_rule", r.key));
                ui.horizontal(|ui| {
                    ui.label(r.label);
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if current != r.default
                            && ui
                                .small_button("\u{21ba}")
                                .on_hover_text(format!("Back to {} {}", r.default, r.unit))
                                .clicked()
                        {
                            ask = Some(Ask::SetWireRule(r.key, None));
                        }
                        let mut value = ui.data(|d| d.get_temp::<f64>(id)).unwrap_or(current);
                        let speed = ((r.max - r.min) / 400.0).clamp(0.01, 5.0);
                        let response = ui.add_drag(
                            egui::DragValue::new(&mut value)
                                .range(r.min..=r.max)
                                .speed(speed)
                                .suffix(format!(" {}", r.unit)),
                        );
                        if response.changed() {
                            ui.data_mut(|d| d.insert_temp(id, value));
                        }
                        if (response.drag_stopped() || response.lost_focus())
                            && ui.data(|d| d.get_temp::<f64>(id)).is_some()
                        {
                            ui.data_mut(|d| d.remove_temp::<f64>(id));
                            if value != current {
                                ask = Some(Ask::SetWireRule(r.key, Some(value)));
                            }
                        }
                    });
                });
            }
            if !rules.ignored.is_empty() {
                ui.colored_label(
                    crate::theme::ui_palette().warning,
                    format!(
                        "{} in the file could not be read and use the default",
                        rules.ignored.join(", ")
                    ),
                );
            }
        });
    let rect = section
        .body_response
        .as_ref()
        .map_or(section.header_response.rect, |b| {
            section.header_response.rect.union(b.rect)
        });
    crate::app::cabinet::bar::note_rect_in(ui, "cabinet.wire_rules", "Wire rules", rect, false);
    ask
}

/// The wires of `picked`'s connection: joined to it at a junction, or on the
/// same potential feed.
fn connection(project: &Project, picked: u64) -> BTreeSet<u64> {
    let ends = |w: &novo_core::Wire| {
        [w.from, w.to].into_iter().filter_map(|end| match end {
            Endpoint::Junction { junction } => Some((Some(junction), None)),
            _ => match &project.symbol(end.as_pin()?.symbol)?.role {
                SymbolRole::PotentialFeed { potential } => Some((None, Some(*potential))),
                _ => None,
            },
        })
    };
    let mut wires = BTreeSet::from([picked]);
    let mut joints: BTreeSet<_> = project
        .wires()
        .filter(|w| w.id.raw() == picked)
        .flat_map(ends)
        .collect();
    loop {
        let before = wires.len();
        for wire in project.wires() {
            if !wires.contains(&wire.id.raw()) && ends(wire).any(|e| joints.contains(&e)) {
                wires.insert(wire.id.raw());
                joints.extend(ends(wire));
            }
        }
        if wires.len() == before {
            return wires;
        }
    }
}

/// What to light for a followed wire: the wires whose runs stand for it, and
/// what to say when that is not simply its own run.
pub(in crate::app) fn lit(
    project: &Project,
    overlay: &Overlay,
    picked: Option<u64>,
) -> (Vec<u64>, Option<String>) {
    let Some(id) = picked else {
        return (Vec::new(), None);
    };
    if let Some(r) = overlay.routes.iter().find(|r| r.wire == id) {
        let note = r.free_air.then(|| {
            format!(
                "No duct reaches both ends of the picked wire: {:.0} mm through free air",
                r.length_mm
            )
        });
        return (vec![id], note);
    }
    let joined = connection(project, id);
    let runs: Vec<u64> = overlay
        .routes
        .iter()
        .map(|r| r.wire)
        .filter(|w| joined.contains(w))
        .collect();
    let note = if runs.is_empty() {
        "The picked wire has no run on this plate"
    } else {
        "The picked wire has no run of its own on this plate: the runs of its connection here are lit"
    };
    (runs, Some(note.to_owned()))
}

/// A line over the top of the plate, wrapped inside it: with three views side
/// by side the plate is narrower than a sentence.
fn say(ui: &mut egui::Ui, rect: egui::Rect, note: String) {
    let at = rect.shrink2(egui::vec2(8.0, 6.0));
    let layout = egui::Layout::top_down(egui::Align::Center);
    let mut top = ui.new_child(egui::UiBuilder::new().max_rect(at).layout(layout));
    top.set_clip_rect(rect.intersect(ui.clip_rect()));
    let text = egui::RichText::new(note)
        .size(tokens::FONT_SMALL)
        .color(crate::theme::ui_palette().accent);
    top.add(egui::Label::new(text).wrap().selectable(false));
}

/// The wire followed from another view of a split, lit in the accent colour over everything
/// else. A run with no duct path is marked at its two ends only.
pub(in crate::app) fn light(
    ui: &mut egui::Ui,
    rect: egui::Rect,
    view: &Viewport,
    project: &Project,
    overlay: &Overlay,
    picked: Option<u64>,
) {
    let accent = crate::theme::ui_palette().accent;
    let (wires, note) = lit(project, overlay, picked);
    if let Some(note) = note {
        say(ui, rect, note);
    }
    let painter = ui.painter_at(rect);
    for r in overlay.routes.iter().filter(|r| wires.contains(&r.wire)) {
        let points: Vec<egui::Pos2> = r
            .lane_points
            .iter()
            .map(|&(x, y)| {
                let s = view.world_to_screen(novo_canvas::vec2(x, y));
                egui::pos2(rect.min.x + s.x, rect.min.y + s.y)
            })
            .collect();
        for end in [points.first(), points.last()].into_iter().flatten() {
            painter.circle_filled(*end, 5.0, accent);
        }
        if r.free_air {
            continue;
        }
        painter.add(egui::Shape::line(
            points.clone(),
            egui::Stroke::new(11.0, accent.gamma_multiply(0.45)),
        ));
        painter.add(egui::Shape::line(points, egui::Stroke::new(4.0, accent)));
    }
}

/// Paints the overlay. `rect` is the canvas widget's screen rectangle.
///
/// `picked` is the wire the user clicked: its whole run is drawn full strength and wide, the
/// others dimmed, and its card stays at the pointer. Returns the wire under the pointer.
#[allow(clippy::too_many_arguments)]
pub(in crate::app) fn draw(
    painter: &egui::Painter,
    rect: egui::Rect,
    view: &Viewport,
    overlay: &Overlay,
    picked: Option<u64>,
    live: Option<&LiveParts>,
    ducts: bool,
    // Where the pointer is on the plate, `None` while a menu, window or toast covers it: the
    // hover card stayed up over them after an export (R2B33-6).
    pointer: Option<egui::Pos2>,
) -> Option<u64> {
    let to_screen = |x: f32, y: f32| {
        let s = view.world_to_screen(novo_canvas::vec2(x, y));
        egui::pos2(rect.min.x + s.x, rect.min.y + s.y)
    };
    let mut labels: Vec<(egui::Rect, String, egui::Color32)> = Vec::new();
    for d in overlay.ducts.iter().filter(|_| ducts) {
        let (x, y, w, h) = d.rect;
        let area = egui::Rect::from_two_pos(to_screen(x, y), to_screen(x + w, y + h));
        let tone = tone(d);
        let c = colour(tone);
        let wash = if tone == Tone::Idle { 0.1 } else { 0.25 };
        painter.rect_filled(area, 0.0, c.gamma_multiply(wash));
        if tone != Tone::Idle {
            painter.rect_stroke(
                area,
                0.0,
                egui::Stroke::new(1.0, c.gamma_multiply(0.7)),
                egui::StrokeKind::Inside,
            );
        }
        if let Some(label) = duct_label(area, d) {
            labels.push((area, label, c));
        }
    }
    let under = hit(pointer, rect, view, overlay);
    let hovered = picked.or(under);
    // A wire drawn as wide as its size, never thinner than a readable line.
    let px = |r: &RouteLine| {
        let mm = r.width_mm.unwrap_or(DEFAULT_WIDTH_MM) as f32;
        (mm * view.zoom).clamp(1.5, 7.0)
    };
    // Dark wires (0 V) get a pale halo so they show on the dark plate, and the hovered wire a
    // wider one; the others dim a little while one is hovered.
    for r in overlay.routes.iter().filter(|r| !r.free_air) {
        let points: Vec<egui::Pos2> = r
            .lane_points
            .iter()
            .map(|&(x, y)| to_screen(x, y))
            .collect();
        let [cr, cg, cb] = r.conductor.rgb();
        let on = hovered == Some(r.wire);
        let state = live.map(|l| l.wire(r.wire));
        // Live: a lit wire stands out, a dead one steps back.
        let width = match state {
            Some(WireState::Dead) => px(r).min(2.0),
            Some(_) => px(r).max(3.0),
            None => px(r),
        } + if on { 1.5 } else { 0.0 };
        let halo = match state {
            Some(WireState::Dead) if !on => egui::Color32::TRANSPARENT,
            _ => egui::Color32::from_white_alpha(if on { 230 } else { 70 }),
        };
        painter.add(egui::Shape::line(
            points.clone(),
            egui::Stroke::new(width + 2.0, halo),
        ));
        let mut c = live.map_or(egui::Color32::from_rgb(cr, cg, cb), |l| {
            l.wire_colour(r.wire)
        });
        if hovered.is_some() && !on {
            c = c.gamma_multiply(0.55);
        }
        painter.add(egui::Shape::line(points, egui::Stroke::new(width, c)));
    }
    for r in overlay.routes.iter().filter(|r| r.free_air) {
        // No duct path: no line, only the two terminals that cannot be joined.
        let stroke = egui::Stroke::new(1.5, crate::theme::ui_palette().error);
        for &(x, y) in [r.points.first(), r.points.last()].into_iter().flatten() {
            painter.circle_stroke(to_screen(x, y), 5.0, stroke);
        }
    }
    // The labels go over the wires, each on a dark plate of its own: drawn before them, the wires
    // in a full trunk ran through its label (R2B30-3).
    let lines: Vec<[egui::Pos2; 2]> = overlay
        .routes
        .iter()
        .filter(|r| !r.free_air && !labels.is_empty())
        .flat_map(|r| r.lane_points.windows(2))
        .map(|w| [to_screen(w[0].0, w[0].1), to_screen(w[1].0, w[1].1)])
        .collect();
    let mut taken: Vec<egui::Rect> = Vec::new();
    for (area, label, c) in labels {
        let font = egui::FontId::proportional(tokens::FONT_SMALL);
        let galley = painter.layout_no_wrap(label, font, c);
        let plate = label_place(area, galley.size() + egui::vec2(6.0, 0.0), &lines, &taken);
        let dark = crate::theme::ui_palette().sunken.gamma_multiply(0.85);
        painter.rect_filled(plate, 3.0, dark);
        painter.galley(plate.center() - galley.size() / 2.0, galley, c);
        taken.push(plate);
    }
    if let Some(r) = hovered.and_then(|id| overlay.routes.iter().find(|r| r.wire == id))
        && let Some(at) = pointer
    {
        let [cr, cg, cb] = r.conductor.rgb();
        let text = match live {
            Some(l) => format!("{}  {}", r.hover(), l.wire_words(r.wire)),
            None => r.hover(),
        };
        let font = egui::FontId::proportional(tokens::FONT_SMALL);
        let galley = painter.layout_no_wrap(text, font, egui::Color32::WHITE);
        let size = galley.size() + egui::vec2(16.0, 8.0);
        let top = egui::pos2(at.x + 12.0, at.y + 12.0);
        let card = egui::Rect::from_min_size(top, size);
        painter.rect_filled(card, 3.0, egui::Color32::from_black_alpha(220));
        painter.rect_filled(
            egui::Rect::from_min_size(card.min, egui::vec2(4.0, size.y)),
            2.0,
            egui::Color32::from_rgb(cr, cg, cb),
        );
        painter.galley(
            card.min + egui::vec2(10.0, 4.0),
            galley,
            egui::Color32::WHITE,
        );
    }
    under
}

/// The id of the wire under the pointer, nearest line within a few pixels.
pub(in crate::app) fn hit(
    pointer: Option<egui::Pos2>,
    rect: egui::Rect,
    view: &Viewport,
    overlay: &Overlay,
) -> Option<u64> {
    let at = pointer.filter(|p| rect.contains(*p))?;
    let to_screen = |x: f32, y: f32| {
        let s = view.world_to_screen(novo_canvas::vec2(x, y));
        egui::pos2(rect.min.x + s.x, rect.min.y + s.y)
    };
    overlay
        .routes
        .iter()
        .filter(|r| !r.free_air)
        .filter_map(|r| {
            let d = r
                .lane_points
                .windows(2)
                .map(|w| dist_to_segment(at, to_screen(w[0].0, w[0].1), to_screen(w[1].0, w[1].1)))
                .fold(f32::MAX, f32::min);
            (d <= HIT_PX).then_some((d, r.wire))
        })
        .min_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)))
        .map(|(_, id)| id)
}

/// How close, in pixels, the pointer must be to a wire to hover it.
const HIT_PX: f32 = 4.0;

fn dist_to_segment(p: egui::Pos2, a: egui::Pos2, b: egui::Pos2) -> f32 {
    let ab = b - a;
    let len2 = ab.length_sq();
    let t = if len2 <= f32::EPSILON {
        0.0
    } else {
        (((p - a).x * ab.x + (p - a).y * ab.y) / len2).clamp(0.0, 1.0)
    };
    (p - (a + ab * t)).length()
}

#[cfg(test)]
mod tests {
    use super::*;
    use novo_core::{
        DeviceTag, Direction, MountingPlate, Pin, PinRef, Placement, Point, SymbolRole, Value,
    };

    /// PC2-295: a vertical duct narrower than its label still says its fill.
    #[test]
    fn a_narrow_duct_still_says_its_fill() {
        let d = DuctFill {
            rail: 1,
            wires: 4,
            ratio: Some(0.11),
            rect: (0.0, 0.0, 25.0, 300.0),
        };
        let narrow = egui::Rect::from_min_size(egui::pos2(0.0, 0.0), egui::vec2(12.0, 300.0));
        assert_eq!(duct_label(narrow, &d).as_deref(), Some("11%"));
        let wide = egui::Rect::from_min_size(egui::pos2(0.0, 0.0), egui::vec2(300.0, 20.0));
        assert_eq!(duct_label(wide, &d).as_deref(), Some("11% · 4 wires"));
        let speck = egui::Rect::from_min_size(egui::pos2(0.0, 0.0), egui::vec2(10.0, 12.0));
        assert_eq!(duct_label(speck, &d), None);
    }

    /// R2B30-3: a trunk's label moves along the duct, off the wires that cross it and off the
    /// label of the duct beside it, and stays in the duct.
    #[test]
    fn a_duct_label_finds_the_quiet_part_of_its_duct() {
        let area = egui::Rect::from_min_size(egui::pos2(100.0, 0.0), egui::vec2(60.0, 400.0));
        let size = egui::vec2(50.0, 14.0);
        let middle = label_place(area, size, &[], &[]);
        assert_eq!(middle.center(), area.center());
        let wire = [egui::pos2(0.0, 200.0), egui::pos2(300.0, 200.0)];
        let aside = label_place(area, size, &[wire], &[]);
        assert!(!aside.y_range().contains(200.0) && area.contains_rect(aside));
        let second = label_place(area, size, &[wire], &[aside]);
        assert!(!second.intersects(aside) && !second.y_range().contains(200.0));
    }

    /// Two devices on a plate joined by a wire, with a vertical duct of the
    /// given size between them (none when `duct` is `None`).
    fn cabinet(duct: Option<(f64, f64)>) -> (Project, StructureId) {
        let mut p = Project::new("t");
        let (cab, _) = p
            .transact("setup", |tx| {
                let cab = tx.add_structure(DeviceTag::parse("+CAB1")?, "", true)?;
                tx.set_plate(
                    cab,
                    Some(MountingPlate {
                        width: 400.0,
                        height: 400.0,
                        margin: 10.0,
                    }),
                )?;
                if let Some((w, h)) = duct {
                    let d = tx.add_rail(cab, 150.0, 100.0, 200.0, RailKind::Duct)?;
                    tx.update::<Rail>(d, |r| r.vertical = true)?;
                    tx.set_rail_size(d, 200.0, w, h)?;
                }
                let part = tx.add_part("ACME", "C1")?;
                tx.set_property(part, "width_mm", Some(Value::Float(45.0)))?;
                tx.set_property(part, "height_mm", Some(Value::Float(90.0)))?;
                let page = tx.add_page("1")?;
                let mut pins = Vec::new();
                for (tag, y, dir) in [
                    ("=A1+CAB1-K1", 50.0, Direction::Down),
                    ("=A1+CAB1-K2", 250.0, Direction::Up),
                ] {
                    let d = tx.add_device(DeviceTag::parse(tag)?, "")?;
                    tx.assign_part(d, part)?;
                    tx.place_device(d, cab, Point::new(50.0, y), false, None)?;
                    let symbol = tx.place_symbol(
                        page,
                        "iec/contacts/no",
                        Placement::at(Point::new(0.0, 0.0)),
                        vec![Pin::new("1", 0.0, 0.0).with_direction(dir)],
                        SymbolRole::Device {
                            device: d,
                            main: true,
                        },
                    )?;
                    pins.push(PinRef::new(symbol, 0));
                }
                tx.connect(pins[0], pins[1])?;
                Ok(cab)
            })
            .unwrap();
        (p, cab)
    }

    /// PW-A-048: an end at an interruption point is named by the pin past it.
    #[test]
    fn a_route_end_at_an_interruption_point_names_the_pin_past_it() {
        let (mut p, _) = cabinet(None);
        let first = p.wires().next().unwrap().clone();
        let (a, b) = (first.from, first.to);
        let (stub, _) = p
            .transact("break the wire", |tx| {
                tx.remove(first.id)?;
                let page = first.page;
                let mut points = Vec::new();
                for _ in 0..2 {
                    let symbol = tx.place_symbol(
                        page,
                        "iec/connectors/interruption",
                        Placement::at(Point::new(0.0, 0.0)),
                        vec![Pin::new("1", 0.0, 0.0)],
                        SymbolRole::Interruption { name: "X".into() },
                    )?;
                    points.push(PinRef::new(symbol, 0));
                }
                let stub = tx.connect(a.as_pin().unwrap(), points[0])?;
                tx.connect(points[1], b.as_pin().unwrap())?;
                Ok(stub)
            })
            .unwrap();
        let w = p.wires().find(|w| w.id == stub).unwrap().clone();
        let names = |e| end_name(&p, &w, e);
        assert_eq!(
            names(w.from),
            p.pin_designation(a.as_pin().unwrap()).unwrap()
        );
        assert_eq!(names(w.to), p.pin_designation(b.as_pin().unwrap()).unwrap());
    }

    /// Three pins at one junction are joined pin to pin: a row names the two pins its link
    /// runs between, not the first pin the drawn wires lead to.
    #[test]
    fn a_row_at_a_junction_names_the_pins_of_its_link() {
        let (mut p, cab) = cabinet(None);
        let first = p.wires().next().unwrap().clone();
        let (a, b) = (first.from, first.to);
        p.transact("junction", |tx| {
            tx.remove(first.id)?;
            let d = tx.add_device(DeviceTag::parse("=A1+CAB1-K3")?, "")?;
            let part = tx.add_part("ACME", "C3")?;
            tx.set_property(part, "width_mm", Some(Value::Float(45.0)))?;
            tx.set_property(part, "height_mm", Some(Value::Float(90.0)))?;
            tx.assign_part(d, part)?;
            tx.place_device(d, cab, Point::new(50.0, 370.0), false, None)?;
            let symbol = tx.place_symbol(
                first.page,
                "iec/contacts/no",
                Placement::at(Point::new(60.0, 0.0)),
                vec![Pin::new("1", 0.0, 0.0).with_direction(Direction::Up)],
                SymbolRole::Device {
                    device: d,
                    main: true,
                },
            )?;
            let junction = tx.add_junction(first.page, Point::new(30.0, 20.0))?;
            for pin in [a, b, PinRef::new(symbol, 0).into()] {
                tx.connect(pin, junction)?;
            }
            Ok(())
        })
        .unwrap();
        let name = |pin| p.pin_designation(pin).unwrap();
        let links = novo_routing::model::wire_connections(&p);
        assert_eq!(links.len(), 2);
        let rows = overlay(&p, cab).rows;
        assert_eq!(rows.len(), 2);
        for row in rows {
            let link = links.iter().find(|c| c.id == row.wire).expect("its link");
            assert_eq!(row.ends, format!("{} > {}", name(link.from), name(link.to)));
        }
    }

    /// Loose ends hold a point and no page: the walk must not step from one to another.
    #[test]
    fn a_route_end_is_not_named_through_a_loose_end() {
        let (mut p, _) = cabinet(None);
        let first = p.wires().next().unwrap().clone();
        let (a, b) = (first.from, first.to);
        let loose = novo_core::Endpoint::Free {
            at: Point::new(5.0, 5.0),
        };
        let (stub, _) = p
            .transact("two loose ends", |tx| {
                tx.remove(first.id)?;
                let mut points = Vec::new();
                for _ in 0..2 {
                    let symbol = tx.place_symbol(
                        first.page,
                        "iec/connectors/interruption",
                        Placement::at(Point::new(0.0, 0.0)),
                        vec![Pin::new("1", 0.0, 0.0)],
                        SymbolRole::Interruption { name: "X".into() },
                    )?;
                    points.push(PinRef::new(symbol, 0));
                }
                let stub = tx.connect(a.as_pin().unwrap(), points[0])?;
                tx.connect(points[1], loose)?;
                tx.connect(loose, b)?;
                Ok(stub)
            })
            .unwrap();
        let w = p.wires().find(|w| w.id == stub).unwrap().clone();
        assert_eq!(end_name(&p, &w, w.to), "open end");
    }

    /// Draws `light` for one picked wire in a narrow plate, with the pointer at `at`.
    fn lit_frame(
        p: &Project,
        o: &Overlay,
        wire: u64,
        rect: egui::Rect,
        at: egui::Pos2,
    ) -> (Vec<egui::Shape>, egui::CursorIcon) {
        fn walk(shape: egui::Shape, out: &mut Vec<egui::Shape>) {
            match shape {
                egui::Shape::Vec(all) => all.into_iter().for_each(|s| walk(s, out)),
                one => out.push(one),
            }
        }
        let ctx = egui::Context::default();
        let view = Viewport::default();
        let frame = |events| {
            let input = egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(
                    egui::Pos2::ZERO,
                    egui::vec2(800.0, 800.0),
                )),
                events,
                ..Default::default()
            };
            let mut out = ctx.run_ui(input, |ui| light(ui, rect, &view, p, o, Some(wire)));
            out.textures_delta.clear();
            out
        };
        frame(vec![egui::Event::PointerMoved(at)]);
        frame(Vec::new());
        let out = frame(Vec::new());
        let mut shapes = Vec::new();
        out.shapes
            .into_iter()
            .for_each(|s| walk(s.shape, &mut shapes));
        (shapes, out.platform_output.cursor_icon)
    }

    /// The lit run is drawn wide in the accent colour with round ends; a run with no
    /// duct path has its ends only, and the note stands at the top of the plate, inside it.
    #[test]
    fn the_lit_run_and_its_note_are_drawn_as_they_should() {
        let (p, cab) = cabinet(Some((40.0, 60.0)));
        let mut o = overlay(&p, cab);
        let own = o.routes[0].wire;
        o.routes[0].free_air = false;
        let accent = crate::theme::ui_palette().accent;
        let rect = egui::Rect::from_min_size(egui::pos2(100.0, 50.0), egui::vec2(220.0, 500.0));
        let radii = |shapes: &[egui::Shape]| -> Vec<f32> {
            shapes
                .iter()
                .filter_map(|s| match s {
                    egui::Shape::Circle(c) if c.fill == accent => Some(c.radius),
                    _ => None,
                })
                .collect()
        };
        let lines = |shapes: &[egui::Shape]| -> Vec<(f32, egui::epaint::ColorMode)> {
            shapes
                .iter()
                .filter_map(|s| match s {
                    egui::Shape::Path(path) => Some((path.stroke.width, path.stroke.color.clone())),
                    _ => None,
                })
                .collect()
        };
        let (shapes, _) = lit_frame(&p, &o, own, rect, egui::Pos2::ZERO);
        assert_eq!(radii(&shapes), [5.0, 5.0]);
        assert_eq!(
            lines(&shapes),
            [
                (
                    11.0,
                    egui::epaint::ColorMode::Solid(accent.gamma_multiply(0.45))
                ),
                (4.0, egui::epaint::ColorMode::Solid(accent)),
            ]
        );

        o.routes[0].free_air = true;
        let (shapes, _) = lit_frame(&p, &o, own, rect, egui::Pos2::ZERO);
        assert_eq!(radii(&shapes), [5.0, 5.0]);
        assert!(lines(&shapes).is_empty());
        let note = shapes
            .iter()
            .find_map(|s| match s {
                egui::Shape::Text(t) if t.galley.text().contains("free air") => {
                    Some(t.galley.rect.translate(t.pos.to_vec2()))
                }
                _ => None,
            })
            .expect("the note");
        assert!((note.top() - (rect.top() + 6.0)).abs() < 1.0, "{note:?}");
        assert!(note.left() >= rect.left() + 8.0 - 1.0, "{note:?}");
        assert!(note.right() <= rect.right() - 8.0 + 1.0, "{note:?}");
        assert!(note.width() > 140.0, "it wraps over the plate: {note:?}");
        // It is a note, not text to select.
        let (_, cursor) = lit_frame(&p, &o, own, rect, note.center());
        assert_eq!(cursor, egui::CursorIcon::Default);
    }

    /// What a followed wire lights: its own run, else the runs of the wires joined to it
    /// at a junction, else nothing; with a true word for each.
    #[test]
    fn a_followed_wire_lights_its_own_run_or_its_connections() {
        let (mut p, cab) = cabinet(Some((40.0, 60.0)));
        let mut o = overlay(&p, cab);
        let own = o.routes[0].wire;
        assert_eq!(lit(&p, &o, None), (vec![], None));
        assert_eq!(lit(&p, &o, Some(own)), (vec![own], None));

        let page = p.wires().next().unwrap().page;
        let pin = p.wires().next().unwrap().from.as_pin().unwrap();
        let ((first, middle, far, apart), _) = p
            .transact("junctions", |tx| {
                let a = tx.add_junction(page, Point::new(10.0, 10.0))?;
                let b = tx.add_junction(page, Point::new(20.0, 10.0))?;
                let c = tx.add_junction(page, Point::new(30.0, 10.0))?;
                let d = tx.add_junction(page, Point::new(40.0, 10.0))?;
                let e = tx.add_junction(page, Point::new(50.0, 10.0))?;
                let first = tx.connect_on(page, pin, Endpoint::junction(a))?;
                let middle = tx.connect_on(page, Endpoint::junction(a), Endpoint::junction(b))?;
                let far = tx.connect_on(page, Endpoint::junction(b), Endpoint::junction(c))?;
                let apart = tx.connect_on(page, Endpoint::junction(d), Endpoint::junction(e))?;
                Ok((first.raw(), middle.raw(), far.raw(), apart.raw()))
            })
            .unwrap();
        assert_eq!(connection(&p, middle), BTreeSet::from([first, middle, far]));
        assert_eq!(connection(&p, apart), BTreeSet::from([apart]));
        let (runs, note) = lit(&p, &o, Some(middle));
        assert_eq!(runs, Vec::<u64>::new());
        assert_eq!(note.unwrap(), "The picked wire has no run on this plate");

        // The run is that of a wire two junctions away.
        o.routes[0].wire = far;
        let (runs, note) = lit(&p, &o, Some(first));
        assert_eq!(runs, [far]);
        assert!(note.unwrap().contains("no run of its own on this plate"));

        o.routes[0].free_air = true;
        o.routes[0].length_mm = 170.0;
        let (runs, note) = lit(&p, &o, Some(far));
        assert_eq!(runs, [far]);
        assert!(note.unwrap().contains("170 mm through free air"));
    }

    #[test]
    fn a_wire_through_a_duct_is_a_route_and_a_fill() {
        let (p, cab) = cabinet(Some((40.0, 60.0)));
        let o = overlay(&p, cab);
        assert_eq!(o.routes.len(), 1);
        assert!(!o.routes[0].free_air);
        assert!(o.routes[0].points.len() >= 2);
        assert_eq!(o.ducts.len(), 1);
        let ratio = o.ducts[0].ratio.unwrap();
        assert!(ratio > 0.0 && ratio < 0.1, "{ratio}");
        assert_eq!(o.ducts[0].wires, 1);
        // The duct line is x=150, 40 mm wide: its rectangle spans 130..170.
        assert_eq!(o.ducts[0].rect, (130.0, 100.0, 40.0, 200.0));
        assert!(o.summary().starts_with("1 wire routed, fullest duct"));
    }

    #[test]
    fn a_duct_counts_a_wire_number_once() {
        let (p, cab) = cabinet(Some((40.0, 60.0)));
        let o = overlay(&p, cab);
        let job = o.routes[0].wire;
        // The same wire listed twice is one number; an unknown job is its own.
        assert_eq!(distinct_numbers(&p, &[job, job]), 1);
        assert_eq!(distinct_numbers(&p, &[job, u64::MAX]), 2);
        assert_eq!(o.ducts[0].wires, 1);
    }

    #[test]
    fn a_duct_over_its_limit_shows_the_chip_and_the_fullest_figure() {
        let (p, cab) = cabinet(Some((3.0, 3.0)));
        let o = overlay(&p, cab);
        assert!(o.fullest.is_some_and(|r| r > 1.0), "{:?}", o.fullest);
        assert!(
            o.chips
                .iter()
                .any(|c| c.sentence.contains("over the fill limit")),
            "{:?}",
            o.chips
        );
        assert!(o.summary().contains("fullest duct"), "{}", o.summary());
    }

    #[test]
    fn without_a_duct_the_wire_is_listed_not_drawn_as_a_line() {
        let (p, cab) = cabinet(None);
        let o = overlay(&p, cab);
        assert_eq!(o.routes.len(), 1);
        assert!(o.routes[0].free_air);
        assert!(o.ducts.is_empty());
        assert_eq!(o.summary(), "0 wires routed, 1 without a duct path");
        assert!(
            o.chips.iter().any(|c| c.sentence.contains("no duct path")),
            "{:?}",
            o.chips
        );
        assert_eq!(o.rows[0].basis, "no duct path, estimate");
    }

    #[test]
    fn a_duct_without_a_size_has_no_ratio() {
        let (p, cab) = cabinet(Some((0.0, 0.0)));
        let o = overlay(&p, cab);
        assert_eq!(o.ducts[0].ratio, None);
        assert_eq!(o.ducts[0].wires, 1);
    }

    #[test]
    fn a_plate_nothing_is_routed_on_has_an_empty_overlay() {
        let (p, _) = cabinet(None);
        let drawn = novo_routing::model::wire_connections(&p).len();
        let o = overlay(&p, StructureId::from(9999));
        assert_eq!(
            o,
            Overlay {
                drawn,
                ..Overlay::default()
            }
        );
        // The header says where the other wires of the project are.
        assert!(drawn == 0 || o.summary().contains("more in the project"));
    }

    #[test]
    fn the_cache_rebuilds_only_when_the_project_or_panel_changes() {
        let (mut p, cab) = cabinet(Some((40.0, 60.0)));
        let mut cache = OverlayCache::default();
        assert_eq!(cache.get(&p, cab).routes.len(), 1);
        // Poison the stored copy: an unchanged project must not rebuild it.
        cache.overlay.routes.clear();
        assert!(cache.get(&p, cab).routes.is_empty());
        // Any edit bumps the revision and the overlay is built again.
        p.transact("edit", |tx| tx.add_page("2")).unwrap();
        assert_eq!(cache.get(&p, cab).routes.len(), 1);
        // Another panel is another key.
        assert!(cache.get(&p, StructureId::from(9999)).routes.is_empty());
    }

    #[test]
    fn each_chip_stays_on_one_line_with_its_question_mark_and_button() {
        let chip = |count, label, fix| Chip {
            count,
            label,
            sentence: "sentence".into(),
            fix,
        };
        let height = |chips: Vec<Chip>| {
            let ctx = egui::Context::default();
            let input = egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(
                    egui::Pos2::ZERO,
                    egui::vec2(1340.0, 700.0),
                )),
                ..Default::default()
            };
            let overlay = Overlay {
                chips,
                ..Overlay::default()
            };
            let mut h = 0.0;
            for _ in 0..2 {
                let mut output = ctx.run_ui(input.clone(), |ui| {
                    ui.set_max_width(120.0);
                    let top = ui.cursor().top();
                    chips_row(ui, &overlay, StructureId(1));
                    h = ui.cursor().top() - top;
                });
                output.textures_delta.clear();
            }
            h
        };
        let one = height(vec![chip(
            10,
            "no entry",
            Some(("Detect pins", FixKind::DetectPins)),
        )]);
        let three = height(vec![
            chip(10, "no entry", Some(("Detect pins", FixKind::DetectPins))),
            chip(2, "no size", None),
            chip(1, "no depth", None),
        ]);
        // Even in a narrow pane a chip is as high as it is alone, and three
        // chips are three of those, not a row broken in the middle of a chip.
        assert!(three < one * 3.5, "{three} vs {one}");
        assert!(three >= one * 2.0, "{three} vs {one}");
    }

    #[test]
    fn the_panel_fits_its_width_and_leaves_the_rest_to_the_plate() {
        let ctx = egui::Context::default();
        let screen = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1340.0, 700.0));
        let input = egui::RawInput {
            screen_rect: Some(screen),
            ..Default::default()
        };
        let overlay = Overlay {
            rows: vec![RouteRow {
                wire: 1,
                label: "#1".into(),
                ends: "=A1+CAB-F2:2 > =A1+CAB-X1:1".into(),
                length_mm: 120.0,
                basis: "routed, no depth",
                ducts: 2,
            }],
            ..Overlay::default()
        };
        let mut left = 0.0;
        for _ in 0..3 {
            let mut output = ctx.run_ui(input.clone(), |ui| {
                egui::Panel::right("cabinet_side")
                    .default_size(340.0)
                    .size_range(260.0..=ui.available_width() * 0.6)
                    .resizable(true)
                    .show(ui, |ui| {
                        tab_body(ui, &overlay, StructureId(1));
                    });
                left = ui.available_rect_before_wrap().right();
            });
            output.textures_delta.clear();
        }
        // The panel is its 340 points wide, inside the window, and the
        // buttons wrap instead of widening it.
        assert_eq!(left, 1000.0);
    }
}

/// A length typed into the entry's outside field: "500", "500 mm" or "1,5"
/// (a decimal comma with one or two digits). Nothing, "—" (the field's
/// not-stated display) or a comma followed by three digits ("1,500" is
/// ambiguous between 1.5 and 1500) is not a number.
fn parse_mm(text: &str) -> Option<f64> {
    let t = text.trim().to_lowercase();
    let t = t.trim_end_matches("mm").trim();
    if let Some((_, after)) = t.split_once(',')
        && after.chars().filter(char::is_ascii_digit).count() >= 3
    {
        return None;
    }
    t.replace(',', ".").parse::<f64>().ok()
}

#[cfg(test)]
mod parse_mm_tests {
    use super::parse_mm;

    #[test]
    fn typed_lengths_are_read_and_ambiguous_ones_refused() {
        assert_eq!(parse_mm("500"), Some(500.0));
        assert_eq!(parse_mm("500 mm"), Some(500.0));
        assert_eq!(parse_mm("500 MM"), Some(500.0));
        assert_eq!(parse_mm(" 1,5 "), Some(1.5));
        assert_eq!(parse_mm("1,50"), Some(1.5));
        assert_eq!(parse_mm("1,500"), None);
        assert_eq!(parse_mm(""), None);
        assert_eq!(parse_mm("—"), None);
    }
}

/// How many wires the plate draws between its two ducts, and how many of those are drawn with a
/// stretch outside every duct (their lanes fan out of the duct). Wires along a DIN rail channel
/// and wires with no duct path are not counted. For the scene dump and QA.
pub(in crate::app) fn drawn_in_ducts(project: &Project, structure: StructureId) -> (usize, usize) {
    let bands = novo_routing::model::duct_bands(project, structure);
    if bands.is_empty() {
        return (0, 0);
    }
    let routed = route_project(project);
    let Some((_, plan)) = routed.plans.iter().find(|(s, _)| *s == structure) else {
        return (0, 0);
    };
    let inside = |p: (f32, f32)| {
        bands.iter().any(|b| {
            f64::from(p.0) >= b.x0 - 0.5
                && f64::from(p.0) <= b.x1 + 0.5
                && f64::from(p.1) >= b.y0 - 0.5
                && f64::from(p.1) <= b.y1 + 0.5
        })
    };
    let (mut drawn, mut strays) = (0, 0);
    let by_job: std::collections::HashMap<u64, &novo_routing::Route> =
        plan.routes.iter().map(|r| (r.job, r)).collect();
    for line in route_lines(project, structure, plan, &routed) {
        let Some(route) = by_job.get(&line.wire) else {
            continue;
        };
        if line.free_air || !route.rails.is_empty() {
            continue;
        }
        let ins: Vec<bool> = line.lane_points.iter().map(|p| inside(*p)).collect();
        let (Some(first), Some(last)) = (ins.iter().position(|b| *b), ins.iter().rposition(|b| *b))
        else {
            continue;
        };
        drawn += 1;
        if (first..=last).any(|i| !ins[i]) {
            strays += 1;
        }
    }
    (drawn, strays)
}
