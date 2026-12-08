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
        Gate::Checks => checks(p),
        Gate::Wiring => wiring(p),
        Gate::Parts => parts(p),
        Gate::Cabinet => cabinet(spec, p),
        Gate::Heat => heat(spec, p),
        Gate::Sim => sim(spec, p, roots),
        Gate::Plc => plc(p),
        Gate::Golden => super::golden::gate(spec, p, roots),
        Gate::Outputs => outputs(spec, p, roots),
        Gate::Visual => visual(spec, roots),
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

fn wiring(p: &Project) -> Cell {
    let wires = p.wires().count();
    let overlaps: usize = p
        .pages()
        .filter(|pg| !matches!(pg.kind, PageKind::Generated { .. }))
        .map(|pg| novo_wiring::overlap::page_overlaps(p, pg.id).len())
        .sum();
    let open = p.unconnected_pins().len();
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

/// The cabinet structure: the one the spec names, or (templates) the first with a mounting plate.
fn cabinet_id(spec: &ExampleSpec, p: &Project) -> Option<StructureId> {
    match spec.cabinet {
        Some(t) => {
            let tag = DeviceTag::parse(t).ok()?;
            p.structures().find(|s| s.tag == tag).map(|s| s.id)
        }
        None => p.structures().find(|s| s.plate.is_some()).map(|s| s.id),
    }
}

fn cabinet(spec: &ExampleSpec, p: &Project) -> Cell {
    let Some(id) = cabinet_id(spec, p) else {
        return match spec.cabinet {
            Some(tag) => Cell::new(Status::Missing, format!("no structure {tag}")),
            None => Cell::new(Status::NotApplicable, "no mounting plate in this example"),
        };
    };
    let structure = p.structures().find(|s| s.id == id).expect("found above");
    let tag = structure.tag.to_string();
    let tag = tag.as_str();
    let Some(layout) = novo_layout::model::load(p, id) else {
        return Cell::new(Status::Missing, format!("{tag} has no mounting plate"));
    };
    let collisions = novo_layout::collisions(&layout.placements).len();
    let outside = novo_layout::outside(&layout.plate, &layout.placements).len();
    let clearance = novo_layout::clearance_violations(&layout.placements).len();
    let duct = novo_layout::duct_overlaps(&layout.ducts, &layout.rails, &layout.placements).len();
    let loc = Some(structure.tag.location.clone());
    let placed: std::collections::BTreeSet<u64> = layout.placements.iter().map(|x| x.id).collect();
    let unplaced = p
        .devices()
        .filter(|d| Some(&d.tag.location) == loc.as_ref())
        .filter(|d| !matches!(d.kind, DeviceKind::TerminalStrip))
        .filter(|d| !placed.contains(&d.id.raw()))
        .count();
    let (used, _) = novo_layout::fits(&layout.plate, &layout.placements);
    let usable = layout.plate.usable().area();
    let fill = if usable > 0.0 {
        100.0 * used / usable
    } else {
        0.0
    };
    let cables = p.cables().count();
    let openings = layout.openings.len();
    let detail = format!(
        "{} placed, {unplaced} unplaced, {collisions} collisions, {outside} outside, {clearance} clearance, {duct} duct overlaps, fill {fill:.0} % (target 35-60), {openings} cable entries for {cables} cables",
        layout.placements.len()
    );
    if collisions + outside + duct > 0 {
        Cell::new(Status::Missing, detail)
    } else if clearance > 0 || unplaced > 0 || !(35.0..=60.0).contains(&fill) || openings == 0 {
        Cell::new(Status::Partial, detail)
    } else {
        Cell::new(Status::Done, detail)
    }
}

fn heat(spec: &ExampleSpec, p: &Project) -> Cell {
    use novo_thermal::bridge::{BridgeOptions, scenario_from_project};
    use novo_thermal::{Options, simulate_steady_with};
    let Some(id) = cabinet_id(spec, p) else {
        return Cell::new(Status::NotApplicable, "no panel in this example");
    };
    let bridge = match scenario_from_project(p, id, &BridgeOptions::default()) {
        Ok(b) => b,
        Err(e) => return Cell::new(Status::Missing, format!("no heat scenario: {e:?}")),
    };
    let result = match simulate_steady_with(
        &bridge.scenario,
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
            format!("{total} devices, none has a temperature limit"),
        )
    } else if tightest < 0.0 {
        Cell::new(
            Status::Missing,
            format!(
                "tightest margin {tightest:.1} K over the limit ({} with limits)",
                margins.len()
            ),
        )
    } else if margins.len() < total {
        Cell::new(
            Status::Partial,
            format!(
                "tightest margin {tightest:.1} K; {} of {total} devices have a limit",
                margins.len()
            ),
        )
    } else {
        Cell::new(
            Status::Done,
            format!("tightest margin {tightest:.1} K over {total} devices"),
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
    let dir = roots
        .repo
        .join("examples")
        .join(spec.id)
        .join("walkthroughs");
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

fn visual(spec: &ExampleSpec, roots: &Roots) -> Cell {
    let dir = roots.repo.join("qa").join("scenarios");
    let key = spec.keyword.to_lowercase();
    let mut with_key = 0;
    let mut with_layout = 0;
    if let Ok(entries) = std::fs::read_dir(&dir) {
        for e in entries.filter_map(Result::ok) {
            if e.path().extension().is_none_or(|x| x != "qa") {
                continue;
            }
            let Ok(text) = std::fs::read_to_string(e.path()) else {
                continue;
            };
            if text.to_lowercase().contains(&key) {
                with_key += 1;
                if text.contains("check_layout") {
                    with_layout += 1;
                }
            }
        }
    }
    // Screenshot evidence lives on the project mount per PR; a static scan can show only that a
    // scenario exists, never that it passed, so this gate is at best partial here.
    if with_key == 0 {
        Cell::new(
            Status::Missing,
            format!("no QA scenario mentions \"{}\"", spec.keyword),
        )
    } else {
        Cell::new(
            Status::Partial,
            format!(
                "{with_key} scenarios mention it, {with_layout} with check_layout; evidence not measured here"
            ),
        )
    }
}

fn docs(spec: &ExampleSpec, roots: &Roots) -> Cell {
    let readme = roots
        .repo
        .join("examples")
        .join(spec.id)
        .join("README.md")
        .exists();
    let entry = spec.command.is_some();
    let detail = format!(
        "README {}, Start centre entry {}",
        if readme { "yes" } else { "no" },
        spec.command
            .map_or("no".to_owned(), |c| format!("yes ({c})"))
    );
    match (readme, entry) {
        (true, true) => Cell::new(Status::Done, detail),
        (false, false) => Cell::new(Status::Missing, detail),
        _ => Cell::new(Status::Partial, detail),
    }
}
