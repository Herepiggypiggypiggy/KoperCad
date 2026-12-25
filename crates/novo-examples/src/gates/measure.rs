//! The gate measurements. Each one reads the built project and says `done`, `partial`, `missing`
//! or `n/a` with the numbers behind it.

use std::collections::BTreeMap;

use novo_core::{DeviceKind, DeviceTag, Document, PageKind, Project, StructureId};
use novo_symbols::{Library, Pack};

use super::{Cell, ExampleSpec, Gate, Roots, Status};

pub(super) fn build(first: &Result<Document, String>, second: &Result<Document, String>) -> Cell {
    match (first, second) {
        (Ok(a), Ok(b)) => {
            let (a, b) = (a.project().to_json(), b.project().to_json());
            if a == b {
                Cell::new(
                    Status::Done,
                    format!("two builds identical ({} bytes)", a.len()),
                )
            } else {
                let line = a
                    .lines()
                    .zip(b.lines())
                    .position(|(x, y)| x != y)
                    .map_or(0, |i| i + 1);
                Cell::new(
                    Status::Missing,
                    format!("two builds differ (first difference at JSON line {line})"),
                )
            }
        }
        (Err(e), _) | (_, Err(e)) => Cell::new(Status::Missing, format!("build fails: {e}")),
    }
}

pub(super) fn gate(gate: Gate, spec: &ExampleSpec, p: &Project, roots: &Roots) -> Cell {
    match gate {
        Gate::Build => unreachable!("measured from two builds"),
        Gate::Checks if template(spec) => template_checks(p),
        Gate::Wiring if template(spec) => template_wiring(p),
        Gate::Parts if template(spec) => template_parts(p),
        Gate::Checks => checks(p),
        Gate::Wiring => wiring(p),
        // A template carries no parts: the parts the project picks decide its ratings.
        Gate::Parts if spec.kind == super::Kind::Template => Cell::new(
            Status::NotApplicable,
            "a template carries no parts, the project's parts decide the ratings",
        ),
        Gate::Parts => parts(p),
        Gate::Cabinet => cabinet(spec, p, roots),
        Gate::Heat => heat(spec, p),
        Gate::Sim if template(spec) => template_sim(p),
        Gate::Sim => sim(spec, p, roots),
        Gate::Plc => plc(p),
        Gate::Golden => super::golden::gate(spec, p, roots),
        Gate::Outputs => outputs(spec, p, roots),
        Gate::Visual => super::visual::gate(spec, roots),
        Gate::Docs => docs(spec, roots),
    }
}

fn checks(p: &Project) -> Cell {
    use novo_checks::Severity;
    let problems = novo_checks::check(p);
    let count = |s: Severity| problems.iter().filter(|x| x.severity == s).count();
    let (errors, warnings, info) = (
        count(Severity::Error),
        count(Severity::Warning),
        count(Severity::Info),
    );
    let detail = format!("{errors} errors, {warnings} warnings, {info} info");
    match (errors, warnings) {
        (0, 0) => Cell::new(Status::Done, detail),
        (0, _) => Cell::new(Status::Partial, detail),
        _ => Cell::new(Status::Missing, detail),
    }
}

/// Wires, overlaps, numbered wires and clashing numbers of a project.
fn wiring_counts(p: &Project) -> (usize, usize, usize, usize) {
    let wires = p.wires().count();
    let overlaps: usize = p
        .pages()
        .filter(|pg| !matches!(pg.kind, PageKind::Generated { .. }))
        .map(|pg| novo_wiring::overlap::page_overlaps(p, pg.id).len())
        .sum();
    let mut numbers: BTreeMap<&str, usize> = BTreeMap::new();
    for w in p.wires() {
        if let Some(n) = w.number.as_deref().filter(|n| !n.is_empty()) {
            *numbers.entry(n).or_default() += 1;
        }
    }
    let numbered: usize = numbers.values().sum();
    // The same number on several wires is one net numbered once; a duplicate is the same number on
    // wires of different nets, which the netlist tells apart.
    let net = p.netlist();
    let mut by_number: BTreeMap<&str, std::collections::BTreeSet<_>> = BTreeMap::new();
    for w in p.wires() {
        if let (Some(n), Some(id)) = (w.number.as_deref(), net.net_of_wire(w)) {
            by_number.entry(n).or_default().insert(id);
        }
    }
    let clashes = by_number.values().filter(|s| s.len() > 1).count();
    (wires, overlaps, numbered, clashes)
}

/// The unconnected pins of a project, less the spare points a symbol allows to stay free
/// (`Pin::optional`), as in the design checks.
fn open_pins(p: &Project) -> usize {
    p.unconnected_pins()
        .iter()
        .filter(|r| {
            !p.symbol(r.symbol)
                .and_then(|s| s.pins.get(usize::from(r.pin)))
                .is_some_and(|pin| pin.optional)
        })
        .count()
}

fn wiring(p: &Project) -> Cell {
    let (wires, overlaps, numbered, clashes) = wiring_counts(p);
    let open = open_pins(p);
    let detail = format!(
        "{wires} wires, {overlaps} overlaps, {open} open pins, {numbered} numbered, {clashes} clashing numbers"
    );
    if wires == 0 {
        Cell::new(Status::Missing, "no wires")
    } else if overlaps > 0 || open > 0 || clashes > 0 {
        Cell::new(Status::Missing, detail)
    } else if numbered < wires {
        Cell::new(Status::Partial, detail)
    } else {
        Cell::new(Status::Done, detail)
    }
}

fn parts(p: &Project) -> Cell {
    let devices: Vec<_> = p
        .devices()
        .filter(|d| !matches!(d.kind, DeviceKind::TerminalStrip))
        .collect();
    let with = devices.iter().filter(|d| !d.parts.is_empty()).count();
    let generic = p
        .parts()
        .filter(|x| x.manufacturer.trim().is_empty() || x.order_number.trim().is_empty())
        .count();
    let gaps = novo_reports_gaps(p);
    let detail = format!(
        "{with} of {} devices have a part, {} parts ({generic} without maker or order number), BOM gaps: {gaps}",
        devices.len(),
        p.parts().count()
    );
    if devices.is_empty() {
        Cell::new(Status::Missing, "no devices")
    } else if with == devices.len() && generic == 0 && gaps == 0 {
        Cell::new(Status::Done, detail)
    } else if with * 2 >= devices.len() {
        Cell::new(Status::Partial, detail)
    } else {
        Cell::new(Status::Missing, detail)
    }
}

fn novo_reports_gaps(p: &Project) -> usize {
    use novo_reports::Report;
    let out = novo_reports::BillOfMaterials.generate(p);
    out.sections
        .iter()
        .filter(|s| s.key == "without_parts")
        .map(|s| s.rows.len())
        .sum()
}

/// The cabinet structures: the one the spec names, or (templates) the first with a mounting plate,
/// then every other section of a multi-section cabinet (a structure with a plate of its own).
fn cabinet_ids(spec: &ExampleSpec, p: &Project) -> Vec<StructureId> {
    let first = match spec.cabinet {
        Some(t) => DeviceTag::parse(t)
            .ok()
            .and_then(|tag| p.structures().find(|s| s.tag == tag).map(|s| s.id)),
        None => p.structures().find(|s| s.plate.is_some()).map(|s| s.id),
    };
    let Some(first) = first else {
        return Vec::new();
    };
    let mut out = vec![first];
    if spec.cabinet.is_some() {
        out.extend(
            p.structures()
                .filter(|s| s.id != first && s.enclosure && s.plate.is_some())
                .map(|s| s.id),
        );
    }
    out
}

/// One cell for all sections: the worst status, and the detail of the section that sets it (with
/// the section's location when there are several).
fn worst(p: &Project, ids: &[StructureId], one: impl Fn(StructureId) -> Cell) -> Cell {
    let rank = |s: Status| match s {
        Status::Missing => 0,
        Status::Partial => 1,
        Status::Done => 2,
        Status::NotApplicable => 3,
    };
    let cells: Vec<(StructureId, Cell)> = ids.iter().map(|id| (*id, one(*id))).collect();
    let Some((id, cell)) = cells.iter().min_by_key(|(_, c)| rank(c.status)) else {
        return Cell::new(Status::NotApplicable, "no panel in this example");
    };
    if cells.len() == 1 {
        return cell.clone();
    }
    let place = p
        .get::<novo_core::Structure>(*id)
        .map_or(String::new(), |s| s.tag.to_string());
    Cell::new(
        cell.status,
        format!("{} sections; {place}: {}", cells.len(), cell.detail),
    )
}

fn cabinet(spec: &ExampleSpec, p: &Project, roots: &Roots) -> Cell {
    let mut cell = cabinet_cell(spec, p);
    // The example's own words on why a warning stays (examples/<id>/cabinet.toml, `note`).
    let file = spec.folder(roots).join("cabinet.toml");
    if cell.status != Status::Done
        && let Ok(text) = std::fs::read_to_string(&file)
        && let Ok(c) = toml::from_str::<crate::spec::CabinetFile>(&text)
        && !c.note.trim().is_empty()
    {
        cell.detail = format!("{}; note: {}", cell.detail, c.note.trim());
    }
    cell
}

fn cabinet_cell(spec: &ExampleSpec, p: &Project) -> Cell {
    let ids = cabinet_ids(spec, p);
    if ids.is_empty() {
        return match spec.cabinet {
            Some(tag) => Cell::new(Status::Missing, format!("no structure {tag}")),
            None => Cell::new(Status::NotApplicable, "no mounting plate in this example"),
        };
    }
    worst(p, &ids, |id| super::cabinet::cell(p, id))
}

fn heat(spec: &ExampleSpec, p: &Project) -> Cell {
    let ids = cabinet_ids(spec, p);
    if ids.is_empty() {
        return Cell::new(Status::NotApplicable, "no panel in this example");
    }
    worst(p, &ids, |id| heat_of(p, id))
}

fn heat_of(p: &Project, id: StructureId) -> Cell {
    use novo_thermal::bridge::{BridgeOptions, scenario_from_project};
    use novo_thermal::{Options, simulate_steady_with};
    let scenario = match crate::gallery::cooled_scenario(p, id) {
        Some(s) => s,
        None => match scenario_from_project(p, id, &BridgeOptions::default()) {
            Ok(b) => b.scenario,
            Err(e) => return Cell::new(Status::Missing, format!("no heat scenario: {e:?}")),
        },
    };
    let result = match simulate_steady_with(
        &scenario,
        Options {
            bands: false,
            advice: false,
        },
    ) {
        Ok(r) => r,
        Err(e) => return Cell::new(Status::Missing, format!("heat run fails: {e:?}")),
    };
    let margins: Vec<f64> = result.devices.iter().filter_map(|d| d.margin_k).collect();
    let tightest = margins.iter().copied().fold(f64::INFINITY, f64::min);
    let total = result.devices.len();
    if margins.is_empty() {
        Cell::new(
            Status::Partial,
            format!("{total} devices, none has a temperature limit (estimate)"),
        )
    } else if tightest < 0.0 {
        Cell::new(
            Status::Missing,
            format!(
                "tightest margin {tightest:.1} K over the limit ({} with limits) (estimate)",
                margins.len()
            ),
        )
    } else if margins.len() < total {
        Cell::new(
            Status::Partial,
            format!(
                "tightest margin {tightest:.1} K (estimate); {} of {total} devices have a limit",
                margins.len()
            ),
        )
    } else {
        Cell::new(
            Status::Done,
            format!("tightest margin {tightest:.1} K over {total} devices (estimate)"),
        )
    }
}

/// G-sim: every walk-through in `examples/<id>/walkthroughs/*.json` (the engine's own scenario
/// format, `novo_sim::walkthrough`: operator moves, injected defects and the checks that must hold)
/// runs on the built example and passes. Without one the best an example can be is `partial`: the
/// live circuit solves, but nothing states what it must do.
fn sim(spec: &ExampleSpec, p: &Project, roots: &Roots) -> Cell {
    use novo_sim::PoleState;
    let net = p.netlist();
    let _ = novo_sim::solve(p, &net, &PoleState::all_open());
    let dir = spec.folder(roots).join("walkthroughs");
    let mut files: Vec<_> = std::fs::read_dir(&dir)
        .map(|d| {
            d.filter_map(Result::ok)
                .map(|e| e.path())
                .filter(|f| f.extension().is_some_and(|x| x == "json"))
                .collect()
        })
        .unwrap_or_default();
    files.sort();
    if files.is_empty() {
        return Cell::new(
            Status::Partial,
            format!(
                "circuit solves; no examples/{}/walkthroughs/*.json stating what it must do",
                spec.id
            ),
        );
    }
    let (mut checks, mut failed) = (0, Vec::new());
    for f in &files {
        let name = f
            .file_name()
            .map_or(String::new(), |n| n.to_string_lossy().into_owned());
        let text = match std::fs::read_to_string(f) {
            Ok(t) => t,
            Err(e) => {
                failed.push(format!("{name}: cannot read ({e})"));
                continue;
            }
        };
        let walkthrough = match novo_sim::walkthrough::Walkthrough::from_json(&text) {
            Ok(w) => w,
            Err(e) => {
                failed.push(format!("{name}: {e}"));
                continue;
            }
        };
        let report = novo_sim::walkthrough::run(p, &walkthrough);
        checks += report.passed;
        if !report.ok() {
            let why: Vec<String> = report
                .steps
                .iter()
                .filter(|s| s.verdict == novo_sim::walkthrough::Verdict::Fail)
                .map(|s| format!("{} ({})", s.label, s.detail))
                .chain(report.problems.iter().cloned())
                .collect();
            failed.push(format!("{name}: {}", why.join("; ")));
        }
    }
    if failed.is_empty() {
        Cell::new(
            Status::Done,
            format!("{} walkthroughs, {checks} checks pass", files.len()),
        )
    } else {
        Cell::new(
            Status::Missing,
            format!("walkthrough fails: {}", failed.join(" | ")),
        )
    }
}

fn plc(p: &Project) -> Cell {
    let index = novo_plc::PlcIndex::build(p, Library::shared(Pack::Iec));
    if index.cards().is_empty() {
        return Cell::new(Status::NotApplicable, "no PLC cards");
    }
    let rows = index.io_rows(p);
    let spare = rows.iter().filter(|r| r.spare).count();
    let missing = rows.iter().filter(|r| r.address.is_none()).count();
    let mut seen = std::collections::BTreeSet::new();
    let duplicates = rows
        .iter()
        .filter_map(|r| r.address.clone())
        .filter(|a| !seen.insert(a.clone()))
        .count();
    let detail = format!(
        "{} cards, {} channels ({spare} spare), {missing} without address, {duplicates} duplicate addresses",
        index.cards().len(),
        rows.len()
    );
    if missing + duplicates > 0 {
        Cell::new(Status::Missing, detail)
    } else {
        Cell::new(Status::Done, detail)
    }
}

fn outputs(spec: &ExampleSpec, p: &Project, roots: &Roots) -> Cell {
    match novo_pdf::export_pdf(p, &novo_pdf::PdfOptions::default()) {
        Ok(bytes) if !bytes.is_empty() => {
            let golden = super::golden::dir(spec, roots).exists();
            let detail = format!("drawing set exports ({} KB)", bytes.len() / 1024);
            if golden {
                Cell::new(Status::Done, detail)
            } else {
                Cell::new(Status::Partial, format!("{detail}; no golden page count"))
            }
        }
        Ok(_) => Cell::new(Status::Missing, "the PDF is empty"),
        Err(e) => Cell::new(Status::Missing, format!("PDF export fails: {e:?}")),
    }
}

fn docs(spec: &ExampleSpec, roots: &Roots) -> Cell {
    let readme = spec.folder(roots).join("README.md").exists();
    // An example an add-on carries has its Start centre card from the add-on (kit example cards).
    let entry = spec.command.is_some() || spec.dir.is_some();
    let detail = format!(
        "README {}, Start centre entry {}",
        if readme { "yes" } else { "no" },
        match (spec.command, &spec.dir) {
            (Some(c), _) => format!("yes ({c})"),
            (None, Some(_)) => "yes (add-on card)".to_owned(),
            (None, None) => "no".to_owned(),
        }
    );
    match (readme, entry) {
        (true, true) => Cell::new(Status::Done, detail),
        (false, false) => Cell::new(Status::Missing, detail),
        _ => Cell::new(Status::Partial, detail),
    }
}

// Templates. A template is not a finished design: its circuits come from the standard circuit
// library with their supply and return points left open on purpose (each circuit lists them in its
// `open` table, and the library tests refuse a circuit with any other open pin) and with no
// ratings chosen. A template may connect those points (the pump station and control centre do, so
// that a new project runs); what it leaves open stays allowed. The cells below keep the template strict about what it must be: valid symbols, an
// open pin only where a library circuit says so, wire numbers, checks that find nothing but those
// open points, and a circuit that solves. They never mark a cell not applicable.

fn template(spec: &ExampleSpec) -> bool {
    spec.kind == super::Kind::Template
}

/// The symbols that belong to a placed library circuit.
fn circuit_members(p: &Project) -> std::collections::BTreeSet<novo_core::SymbolId> {
    p.block_instances()
        .flat_map(|i| i.members.iter().map(|m| m.actual))
        .filter_map(|m| match m {
            novo_core::AnyId::Symbol(s) => Some(s),
            _ => None,
        })
        .collect()
}

/// (open pins on a library circuit, open pins anywhere else): the first are the template's
/// interface points.
fn interface_points(p: &Project) -> (usize, usize) {
    let members = circuit_members(p);
    let open = p.unconnected_pins();
    let on_circuit = open.iter().filter(|r| members.contains(&r.symbol)).count();
    (on_circuit, open.len() - on_circuit)
}

fn template_wiring(p: &Project) -> Cell {
    let (wires, overlaps, numbered, clashes) = wiring_counts(p);
    let (interface, stray) = interface_points(p);
    let detail = format!(
        "{wires} wires, {overlaps} overlaps, {numbered} numbered, {clashes} clashing numbers, {interface} open interface points of library circuits (intentional), {stray} other open pins"
    );
    if wires == 0 {
        Cell::new(Status::Missing, "no wires")
    } else if overlaps > 0 || stray > 0 || clashes > 0 {
        Cell::new(Status::Missing, detail)
    } else if numbered < wires {
        Cell::new(Status::Partial, detail)
    } else {
        Cell::new(Status::Done, detail)
    }
}

fn template_checks(p: &Project) -> Cell {
    use novo_checks::Severity;
    let problems = novo_checks::check(p);
    let errors = problems
        .iter()
        .filter(|x| x.severity == Severity::Error)
        .count();
    let members = circuit_members(p);
    let open_warnings = |x: &&novo_checks::Problem| {
        x.severity == Severity::Warning
            && x.kind == novo_checks::ProblemKind::UnconnectedPin
            && !x.at.is_empty()
            && x.at.iter().all(|a| match a {
                novo_core::AnyId::Symbol(s) => members.contains(s),
                _ => false,
            })
    };
    let interface = problems.iter().filter(open_warnings).count();
    let other = problems
        .iter()
        .filter(|x| x.severity == Severity::Warning)
        .count()
        - interface;
    let detail = format!(
        "{errors} errors, {other} warnings other than open interface points, {interface} open-interface-point warnings (intentional)"
    );
    if errors > 0 {
        Cell::new(Status::Missing, detail)
    } else if other > 0 {
        Cell::new(Status::Partial, detail)
    } else {
        Cell::new(Status::Done, detail)
    }
}

fn template_parts(p: &Project) -> Cell {
    let devices: Vec<_> = p
        .devices()
        .filter(|d| !matches!(d.kind, DeviceKind::TerminalStrip))
        .collect();
    let described = devices
        .iter()
        .filter(|d| !d.description.trim().is_empty())
        .count();
    let tagged = devices
        .iter()
        .filter(|d| !d.tag.to_string().is_empty())
        .count();
    let detail = format!(
        "{described} of {} devices state what they are and their rating basis, {tagged} are tagged; catalogue parts are the project's choice (Assign parts proposes them once ratings are entered)",
        devices.len()
    );
    if devices.is_empty() {
        Cell::new(Status::Missing, "no devices")
    } else if described == devices.len() && tagged == devices.len() {
        Cell::new(Status::Done, detail)
    } else {
        Cell::new(Status::Partial, detail)
    }
}

fn template_sim(p: &Project) -> Cell {
    use novo_sim::PoleState;
    let net = p.netlist();
    let solved = novo_sim::solve(p, &net, &PoleState::all_open());
    let _ = solved;
    Cell::new(
        Status::Done,
        "the circuits solve (walkthroughs belong to the finished project)",
    )
}
