//! Guards for every shipped example, run over one build of each. The checks used to be seven
//! tests in four files, and each built every example again (nextest runs one process per test).
//!
//! - Drawing: no wire on a slant or looping into a potential symbol, no two symbols on one spot,
//!   no two wires over each other. Lessons (docs/learning/PIPELINE.md) draw over these examples,
//!   so a crooked wire here is a crooked wire in the learner's first hour.
//! - Calculations: a supply, circuits, none lacking an input, none failing (walk row AC-12).
//! - Cabinet: the G-cabinet gate fails nothing, and every rail holds its devices plus 10 mm.

use novo_checks::calc::tables::TableSet;
use novo_checks::calc_view::{StarterChoice, calc_sheet};
use novo_core::{DeviceTag, Document};
use novo_examples::gates::Level;
use novo_examples::gates::cabinet::{Rules, run};

struct Built {
    id: &'static str,
    cabinet: Option<&'static str>,
    doc: Document,
}

/// Every shipped example, built once, a few at a time.
fn built() -> Vec<Built> {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let specs = novo_examples::all_examples(&root);
    let next = std::sync::atomic::AtomicUsize::new(0);
    let slots: Vec<std::sync::Mutex<Option<Built>>> =
        specs.iter().map(|_| std::sync::Mutex::new(None)).collect();
    let workers = std::thread::available_parallelism().map_or(2, |n| n.get().min(4));
    std::thread::scope(|scope| {
        for _ in 0..workers {
            scope.spawn(|| {
                loop {
                    let i = next.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
                    let Some(spec) = specs.get(i) else { break };
                    let mut doc = Document::default();
                    (spec.build)(&mut doc).unwrap_or_else(|e| panic!("{}: {e}", spec.id));
                    *slots[i].lock().unwrap() = Some(Built {
                        id: spec.id,
                        cabinet: spec.cabinet,
                        doc,
                    });
                }
            });
        }
    });
    slots
        .into_iter()
        .map(|s| s.into_inner().unwrap().expect("every example was built"))
        .collect()
}

type Check = fn(&[Built]) -> Vec<String>;

#[test]
fn every_shipped_example_passes_its_drawing_calculation_and_cabinet_checks() {
    let checks: [(&str, Check); 9] = [
        (
            "no_shipped_example_has_a_slanted_wire",
            no_shipped_example_has_a_slanted_wire,
        ),
        (
            "no_shipped_example_stacks_two_symbols_on_one_spot",
            no_shipped_example_stacks_two_symbols_on_one_spot,
        ),
        (
            "no_wire_loops_round_a_potential_symbol",
            no_wire_loops_round_a_potential_symbol,
        ),
        (
            "no_two_wires_overlap_in_the_examples",
            no_two_wires_overlap_in_the_examples,
        ),
        (
            "every_shipped_example_has_a_complete_calculations_sheet",
            every_shipped_example_has_a_complete_calculations_sheet,
        ),
        (
            "no_example_rail_is_shorter_than_its_devices_plus_the_end_allowance",
            no_example_rail_is_shorter_than_its_devices_plus_the_end_allowance,
        ),
        (
            "the_gate_runs_on_every_registered_example_and_passes_with_only_warnings",
            the_gate_runs_on_every_registered_example_and_passes_with_only_warnings,
        ),
        (
            "no_example_device_is_rated_outside_its_setting_range",
            no_example_device_is_rated_outside_its_setting_range,
        ),
        (
            "no_example_motor_is_on_a_protector_that_is_too_small_for_it",
            no_example_motor_is_on_a_protector_that_is_too_small_for_it,
        ),
    ];
    let built = built();
    let failed: Vec<String> = checks
        .iter()
        .filter_map(|(name, check)| {
            let bad = check(&built);
            (!bad.is_empty()).then(|| format!("== {name}\n{}", bad.join("\n")))
        })
        .collect();
    assert!(failed.is_empty(), "{}", failed.join("\n"));
}

fn no_shipped_example_has_a_slanted_wire(built: &[Built]) -> Vec<String> {
    let mut bad = Vec::new();
    for Built { id, doc, .. } in built {
        let p = doc.project();
        for w in p.wires() {
            let Some(pts) = novo_wiring::geometry::wire_points(p, w.id) else {
                continue;
            };
            for s in pts.windows(2) {
                if (s[0].x - s[1].x).abs() > 1e-6 && (s[0].y - s[1].y).abs() > 1e-6 {
                    bad.push(format!(
                        "{id}: wire {:?} runs from ({}, {}) to ({}, {})",
                        w.id, s[0].x, s[0].y, s[1].x, s[1].y
                    ));
                }
            }
        }
    }
    bad
}

fn no_shipped_example_stacks_two_symbols_on_one_spot(built: &[Built]) -> Vec<String> {
    let mut bad = Vec::new();
    for Built { id, doc, .. } in built {
        let p = doc.project();
        let syms: Vec<_> = p.symbols().collect();
        for (i, a) in syms.iter().enumerate() {
            for b in &syms[i + 1..] {
                if a.page == b.page
                    && (a.placement.origin.x - b.placement.origin.x).abs() < 1e-6
                    && (a.placement.origin.y - b.placement.origin.y).abs() < 1e-6
                {
                    bad.push(format!("{id}: {:?} and {:?}", a.symbol, b.symbol));
                }
            }
        }
    }
    bad
}

/// Wires that reach a potential symbol (24 V, 0 V, L1 ...) by turning back on themselves: right,
/// down, left, up into the pin. Found in the Motor control centre example (learner walk H2): the
/// 0V arrow was drawn pin-down, so every wire looped round it. A potential that is a sink hangs from
/// its pin (`down = true`), so the wire drops straight in.
fn no_wire_loops_round_a_potential_symbol(built: &[Built]) -> Vec<String> {
    let mut bad = Vec::new();
    for Built { id, doc, .. } in built {
        let p = doc.project();
        for w in p.wires() {
            let at_feed = [w.from, w.to].iter().any(|end| match end {
                novo_core::Endpoint::Pin { symbol, .. } => p
                    .symbol(*symbol)
                    .is_some_and(|s| matches!(s.role, novo_core::SymbolRole::PotentialFeed { .. })),
                _ => false,
            });
            if !at_feed {
                continue;
            }
            let Some(pts) = novo_wiring::geometry::wire_points(p, w.id) else {
                continue;
            };
            let seg: Vec<_> = pts.windows(2).map(|s| s[1] - s[0]).collect();
            let u_turn = seg.windows(3).any(|t| {
                let (a, c) = (t[0], t[2]);
                let (la, lc) = (a.x.hypot(a.y), c.x.hypot(c.y));
                la > 1e-6 && lc > 1e-6 && (a.x * c.x + a.y * c.y) < -1e-6 * la * lc
            });
            if u_turn {
                bad.push(format!(
                    "{id}: wire {:?} on page {:?} {:?} {:?}",
                    w.id, w.page, w.from, pts
                ));
            }
        }
    }
    bad
}

/// Two wires must not run over each other (the `wire.overlap` check draws a warning triangle there).
/// Every shipped example is free of them.
fn no_two_wires_overlap_in_the_examples(built: &[Built]) -> Vec<String> {
    let mut bad = Vec::new();
    for Built { id, doc, .. } in built {
        let p = doc.project();
        for page in p.pages() {
            for (a, o) in novo_wiring::overlap::page_overlaps(p, page.id) {
                bad.push(format!(
                    "{id}: wires {:?} and {:?} on page {:?}",
                    a, o.wire, page.id
                ));
            }
        }
    }
    bad
}

/// Every shipped example and template opens with a complete Calculations sheet.
fn every_shipped_example_has_a_complete_calculations_sheet(built: &[Built]) -> Vec<String> {
    let mut bad = Vec::new();
    let only = std::env::var("CALC_ONLY").ok();
    for Built { id, doc, .. } in built {
        if only.as_deref().is_some_and(|o| o != *id) {
            continue;
        }
        // The building kit boards are not completed: see `calc_inputs::BOARD_KIT`.
        if novo_examples::calc_inputs::BOARD_KIT.contains(&doc.project().info().name.as_str()) {
            continue;
        }
        let p = doc.project();
        let s = calc_sheet(
            p,
            &p.netlist(),
            StarterChoice::default(),
            &TableSet::builtin(),
        );
        let still: Vec<String> = s
            .circuits
            .iter()
            .filter(|c| c.report.is_none() || c.report.as_ref().is_some_and(|r| r.has_failure()))
            .map(|c| {
                let rows: Vec<String> = c
                    .report
                    .iter()
                    .flat_map(|r| r.failures())
                    .map(|r| format!("{:?}", r))
                    .collect();
                format!("{} missing {:?} failing {:?}", c.tag, c.missing, rows)
            })
            .collect();
        if s.supply.is_none() || s.circuits.is_empty() || !still.is_empty() {
            bad.push(format!("{}: supply={} {still:?}", id, s.supply.is_some()));
        }
    }
    bad
}

/// A row filled to the plate edge used to leave the rail shorter (found by the crane kit).
fn no_example_rail_is_shorter_than_its_devices_plus_the_end_allowance(
    built: &[Built],
) -> Vec<String> {
    let mut bad = Vec::new();
    for Built { id, cabinet, doc } in built {
        let Some(cab) = cabinet else { continue };
        let tag = DeviceTag::parse(cab).unwrap();
        for s in doc.project().structures().filter(|s| s.enclosure) {
            let layout = novo_layout::model::load(doc.project(), s.id).unwrap();
            let tight = novo_layout::stock::tight_rails(&layout.rails, &layout.placements);
            if !tight.is_empty() {
                bad.push(format!(
                    "{id} {}: rails {tight:?} are shorter than their devices plus 10 mm (cabinet {tag:?})",
                    s.tag
                ));
            }
        }
    }
    bad
}

/// G-cabinet over every example with a cabinet.
fn the_gate_runs_on_every_registered_example_and_passes_with_only_warnings(
    built: &[Built],
) -> Vec<String> {
    let mut bad = Vec::new();
    for Built {
        id: example,
        cabinet,
        doc,
    } in built
    {
        let Some(cab) = cabinet else { continue };
        let tag = DeviceTag::parse(cab).unwrap();
        let id = doc
            .project()
            .structures()
            .find(|s| s.tag == tag)
            .unwrap()
            .id;
        let r = run(doc.project(), id, &Rules::default());
        let failed: Vec<_> = r
            .findings
            .iter()
            .filter(|f| f.level == Level::Fail)
            .collect();
        if !failed.is_empty() {
            bad.push(format!("{example}: {failed:#?}"));
        }
        let fit = novo_layout::fit::report(doc.project(), id).unwrap();
        if fit.defects() != 0 {
            bad.push(format!("{example}: {fit:?}"));
        }
    }
    bad
}

/// A motor protector or overload relay cannot be set above the top of its own setting range, so
/// no shipped example may carry a rating (stated or estimated) above `setting_max_a`. An estimate
/// that lands outside the range of the part is the quiet kind of error: the checks skip it.
fn no_example_device_is_rated_outside_its_setting_range(built: &[Built]) -> Vec<String> {
    let number = |props: &std::collections::BTreeMap<String, novo_core::Value>, key: &str| {
        props.get(key).and_then(|v| match v {
            novo_core::Value::Float(f) => Some(*f),
            novo_core::Value::Int(i) => Some(*i as f64),
            _ => None,
        })
    };
    let mut bad = Vec::new();
    for Built { id, doc, .. } in built {
        let p = doc.project();
        for d in p.devices() {
            let from = |key: &str| {
                number(&d.properties, key).or_else(|| {
                    d.parts
                        .iter()
                        .filter_map(|x| p.part(*x))
                        .find_map(|x| number(&x.properties, key))
                })
            };
            let (Some(rated), Some(top)) = (from("rated_current_a"), from("setting_max_a")) else {
                continue;
            };
            if rated > top + 1e-9 {
                bad.push(format!(
                    "{id}: {} is rated {rated} A but its part sets up to {top} A only",
                    d.tag
                ));
            }
        }
    }
    bad
}

/// No shipped example may drive a motor with a protector that cannot be set to the motor's
/// current, nor rate a protector above its own setting range: the project check says both in the
/// motor-starter findings, so a shipped example has none of those findings.
fn no_example_motor_is_on_a_protector_that_is_too_small_for_it(built: &[Built]) -> Vec<String> {
    let mut bad = Vec::new();
    for Built { id, doc, .. } in built {
        for problem in novo_checks::check(doc.project()) {
            if problem.kind == novo_checks::ProblemKind::MotorStarter
                && (problem.message.contains("cannot be set to the motor")
                    || problem.message.contains("setting range ends"))
            {
                bad.push(format!("{id}: {}", problem.message));
            }
        }
    }
    bad
}

/// Faults the check `DeadSafetyOutput` found when it was added; each is a real drawing fault with
/// an owner (the crane pages thread, the lesson writer, the starter macro thread). Remove an entry
/// when its drawing is fixed; a new hit outside this list fails the test.
const KNOWN_DEAD_SAFETY_OUTPUTS: &[&str] = &[
    "crane-cabinet-vfd-hoist",
    "gantry-crane",
    "two-crane-runway",
    "lesson conveyor-line",
];

/// A contactor or relay that a safety relay drives must have a contact connected somewhere: with none,
/// the emergency stop switches nothing through it.
#[test]
fn no_shipped_drawing_has_a_safety_output_that_switches_nothing() {
    let mut found: std::collections::BTreeSet<String> = std::collections::BTreeSet::new();
    for (id, doc) in built() {
        // Only a drawing with a safety relay can have one (the full check of every example is slow).
        if !doc
            .project()
            .symbols()
            .any(|s| s.symbol.0.contains("/safety/relay"))
        {
            continue;
        }
        if novo_checks::check(doc.project())
            .iter()
            .any(|p| p.kind == novo_checks::ProblemKind::DeadSafetyOutput)
        {
            found.insert(id);
        }
    }
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets/lessons");
    for dir in std::fs::read_dir(&root).unwrap().flatten() {
        for file in ["finished.json", "project.json"] {
            let Ok(text) = std::fs::read_to_string(dir.path().join(file)) else {
                continue;
            };
            let Ok(project) = novo_core::Project::from_json(&text) else {
                continue;
            };
            if novo_checks::check(&project)
                .iter()
                .any(|p| p.kind == novo_checks::ProblemKind::DeadSafetyOutput)
            {
                found.insert(format!("lesson {}", dir.file_name().to_string_lossy()));
            }
        }
    }
    let new: Vec<&String> = found
        .iter()
        .filter(|f| !KNOWN_DEAD_SAFETY_OUTPUTS.contains(&f.as_str()))
        .collect();
    assert!(
        new.is_empty(),
        "safety output that switches nothing: {new:?}"
    );
    let fixed: Vec<&&str> = KNOWN_DEAD_SAFETY_OUTPUTS
        .iter()
        .filter(|k| !found.contains(**k))
        .collect();
    assert!(
        fixed.is_empty(),
        "fixed, remove from KNOWN_DEAD_SAFETY_OUTPUTS: {fixed:?}"
    );
}
