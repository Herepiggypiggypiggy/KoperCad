//! Every gallery example opens clean, has a cabinet without overlapping
//! ducts, a heat result inside the device limits, a parts list without
//! gaps and drilling output.

use novo_core::{DeviceTag, Document, PageKind, StructureId};
use novo_layout::model::load;
use novo_thermal::{Options, simulate_steady_with};

use crate::app::example::gallery::{Entry, GALLERY};
use crate::app::gate1_tests::Drive;

/// The example, built once in this process: every check below reads the same builds.
fn built(entry: &Entry) -> Document {
    static BUILT: std::sync::LazyLock<Vec<novo_core::Project>> = std::sync::LazyLock::new(|| {
        std::thread::scope(|scope| {
            let workers: Vec<_> = GALLERY
                .iter()
                .map(|entry| {
                    scope.spawn(move || {
                        let mut doc = Document::default();
                        (entry.build)(&mut doc).unwrap_or_else(|e| panic!("{}: {e}", entry.name));
                        // As the app opens it.
                        novo_examples::calc_inputs::complete(&mut doc).unwrap();
                        doc.project().clone()
                    })
                })
                .collect();
            workers
                .into_iter()
                .map(|w| w.join().expect("the example builds"))
                .collect()
        })
    });
    let at = GALLERY
        .iter()
        .position(|e| e.name == entry.name)
        .expect("a gallery example");
    Document::new(BUILT[at].clone())
}

fn cabinet(doc: &Document, entry: &Entry) -> StructureId {
    let tag = DeviceTag::parse(entry.cabinet).unwrap();
    doc.project()
        .structures()
        .find(|s| s.tag == tag)
        .unwrap_or_else(|| panic!("{}: no cabinet {}", entry.name, entry.cabinet))
        .id
}

fn every_example_opens_without_a_warning_or_an_error() {
    for entry in GALLERY {
        let doc = built(entry);
        assert_eq!(doc.project().info().name, entry.name);
        let bad: Vec<_> = novo_checks::check(doc.project())
            .into_iter()
            .filter(|p| p.severity != novo_checks::Severity::Info)
            .map(|p| format!("{:?}: {}", p.severity, p.message))
            .collect();
        assert!(bad.is_empty(), "{}: {bad:#?}", entry.name);
    }
}

fn every_example_has_pages_cross_references_and_terminals() {
    for entry in GALLERY {
        let doc = built(entry);
        let p = doc.project();
        let drawn = p
            .pages()
            .filter(|p| !matches!(p.kind, PageKind::Generated { .. }))
            .count();
        // The one-sheet live demo is small on purpose: one sheet, its own floors. Every other
        // example keeps the full ones (the small roller door is the smallest complete example).
        let live = entry.name == crate::app::example::live_demo::LIVE_DEMO_EXAMPLE_NAME;
        let estop = entry.name == crate::app::example::estop_machine::ESTOP_MACHINE_EXAMPLE_NAME;
        let (pages, devices, terminals, cables) = if live {
            (1, 8, 3, 0)
        } else if estop {
            (1, 7, 3, 0)
        } else {
            (4, 15, 12, 3)
        };
        assert!(drawn >= pages, "{}: {drawn} pages", entry.name);
        assert!(p.devices().count() >= devices, "{}", entry.name);
        assert!(p.terminals().count() >= terminals, "{}", entry.name);
        assert!(p.cables().count() >= cables, "{}", entry.name);
    }
}

fn every_example_cabinet_is_laid_out_without_overlapping_ducts() {
    for entry in GALLERY {
        let doc = built(entry);
        let cab = cabinet(&doc, entry);
        let layout = load(doc.project(), cab).expect("a plate");
        assert!(!layout.ducts.is_empty(), "{}: no ducts", entry.name);
        assert!(!layout.rails.is_empty(), "{}: no rails", entry.name);
        let overlaps = novo_layout::duct_overlaps(&layout.ducts, &layout.rails, &layout.on_plate());
        assert!(overlaps.is_empty(), "{}: {overlaps:?}", entry.name);
        // Every device of the cabinet has its place on the plate.
        let tag = DeviceTag::parse(entry.cabinet).unwrap();
        let placed: std::collections::BTreeSet<u64> =
            layout.placements.iter().map(|p| p.id).collect();
        // Pilot lights and operators meant for the door have their place on that surface.
        let off_plate = novo_layout::model::off_plate_devices(doc.project(), cab);
        for d in doc.project().devices() {
            if d.tag.location == tag.location && !off_plate.contains(&d.id.raw()) {
                assert!(
                    placed.contains(&d.id.raw()),
                    "{}: {} is not placed",
                    entry.name,
                    d.tag
                );
            }
        }
        // Drilling output exists: the rails alone have mounting holes.
        let drill = novo_layout::drill::drill_table(&layout, &[]);
        assert!(!drill.summary().is_empty(), "{}: no drilling", entry.name);
    }
}

fn every_example_has_a_heat_result_inside_the_device_limits() {
    for entry in GALLERY {
        let doc = built(entry);
        let cab = cabinet(&doc, entry);
        // The cabinet as stored, with the vents and fans it carries.
        let scenario = crate::app::example::heat_scenario(doc.project(), cab)
            .unwrap_or_else(|| panic!("{}: no heat scenario", entry.name));
        let result = simulate_steady_with(
            &scenario,
            Options {
                bands: false,
                advice: false,
            },
        )
        .unwrap();
        let margins: Vec<f64> = result.devices.iter().filter_map(|d| d.margin_k).collect();
        assert!(!margins.is_empty(), "{}: no device has a limit", entry.name);
        let tightest = margins.iter().copied().fold(f64::INFINITY, f64::min);
        assert!(
            tightest >= 0.0,
            "{}: tightest margin {tightest:.1} K",
            entry.name
        );
    }
}

fn every_example_has_a_parts_list_without_gaps() {
    use novo_reports::Report;
    for entry in GALLERY {
        let doc = built(entry);
        let out = novo_reports::BillOfMaterials.generate(doc.project());
        let sections: Vec<_> = out
            .sections
            .iter()
            .map(|s| (s.key.clone(), s.rows.len()))
            .collect();
        let parts = sections
            .iter()
            .find(|(id, _)| id == "parts")
            .map_or(0, |s| s.1);
        // The one-sheet live demo is small on purpose; it still must have no gaps.
        let floor = if entry.name == crate::app::example::live_demo::LIVE_DEMO_EXAMPLE_NAME
            || entry.name == crate::app::example::estop_machine::ESTOP_MACHINE_EXAMPLE_NAME
        {
            6
        } else {
            10
        };
        assert!(parts >= floor, "{}: {sections:?}", entry.name);
        assert!(
            sections.iter().all(|(id, _)| id != "without_parts"),
            "{}: {sections:?}",
            entry.name
        );
    }
}

/// The checks over every built example. One test, so that they share one build of each: as
/// separate tests every one built all the examples again (nextest runs one process per test).
#[test]
fn every_built_example_is_complete_and_quiet() {
    let checks: [(&str, fn()); 5] = [
        (
            "every_example_opens_without_a_warning_or_an_error",
            every_example_opens_without_a_warning_or_an_error,
        ),
        (
            "every_example_has_pages_cross_references_and_terminals",
            every_example_has_pages_cross_references_and_terminals,
        ),
        (
            "every_example_cabinet_is_laid_out_without_overlapping_ducts",
            every_example_cabinet_is_laid_out_without_overlapping_ducts,
        ),
        (
            "every_example_has_a_heat_result_inside_the_device_limits",
            every_example_has_a_heat_result_inside_the_device_limits,
        ),
        (
            "every_example_has_a_parts_list_without_gaps",
            every_example_has_a_parts_list_without_gaps,
        ),
    ];
    let failed: Vec<&str> = checks
        .iter()
        .filter(|(_, check)| std::panic::catch_unwind(check).is_err())
        .map(|(name, _)| *name)
        .collect();
    assert!(failed.is_empty(), "failed (messages above): {failed:?}");
}

#[test]
fn every_example_opens_from_its_command_with_generated_pages() {
    for entry in GALLERY {
        let dir = tempfile::tempdir().unwrap();
        let mut d = Drive::new(&dir.path().join("untitled"));
        let ctx = d.ctx.clone();
        assert!(d.app.is_enabled(entry.action), "{}", entry.name);
        d.app.run(&ctx, entry.action);
        d.frame();
        let project = d.doc().project();
        assert_eq!(project.info().name, entry.name);
        assert!(
            project
                .pages()
                .any(|p| matches!(p.kind, PageKind::Generated { .. })),
            "{}: no generated pages",
            entry.name
        );
        assert!(d.app.current_page().is_some());
        let bad: Vec<_> = novo_checks::check(project)
            .into_iter()
            .filter(|p| p.severity != novo_checks::Severity::Info)
            .map(|p| p.message)
            .collect();
        assert!(bad.is_empty(), "{}: {bad:#?}", entry.name);
        // Starting from the palette finds it too.
        assert_eq!(
            crate::actions::Action::from_id(entry.action.id()),
            Some(entry.action)
        );
    }
}

/// `EXAMPLE_PDF_DIR=/some/dir cargo test -p novo-app --lib example_gallery_pdf`
/// writes every example's drawn pages as a PDF, for looking at them.
#[test]
fn example_gallery_pdf() {
    let Some(dir) = std::env::var_os("EXAMPLE_PDF_DIR") else {
        return;
    };
    for (i, entry) in GALLERY.iter().enumerate() {
        let doc = built(entry);
        let pdf = novo_pdf::export_pdf(doc.project(), &novo_pdf::PdfOptions::default()).unwrap();
        std::fs::write(
            std::path::Path::new(&dir).join(format!("example-{i}.pdf")),
            pdf,
        )
        .unwrap();
    }
}

/// The command palette opens an example by the text of its command. Its label and the action's
/// label name the same example, so the QA scenarios that type "Open example: pump station" find
/// it (the action label said "pump station" while the command said "pump system", and the pump's
/// scenario typed the first and saw "No match" while the starter stayed open).
#[test]
fn every_example_is_found_in_the_palette_by_its_name() {
    let stem = |s: &str| s.split(" (").next().unwrap_or(s).to_lowercase();
    for entry in GALLERY {
        let id = entry.action.id();
        let command = novo_workflow::commands::COMMANDS
            .iter()
            .find(|c| c.id == id)
            .unwrap_or_else(|| panic!("{id}: no palette command"));
        assert_eq!(
            stem(command.label),
            stem(entry.action.label()),
            "{id}: the palette label and the action label name different examples"
        );
    }
}
