//! Opt-in checks on a real crane configurator export. They run only when
//! `KOPERCAD_CRANE_EPJ` names a project export (`.epj`); otherwise each test
//! returns at once and passes, so CI and anyone without the file stay green.
//! The file is the user's own and never goes into the repository.

use std::io::BufReader;
use std::path::PathBuf;

use novo_interop::eplan::pxf::{PageClass, read_pxf};

fn real_file() -> Option<PathBuf> {
    let p = PathBuf::from(std::env::var_os("KOPERCAD_CRANE_EPJ")?);
    p.is_file().then_some(p)
}

#[test]
fn the_reader_scopes_library_graphics_away_from_pages() {
    let Some(path) = real_file() else { return };
    let f = read_pxf(BufReader::new(std::fs::File::open(path).unwrap())).unwrap();
    let schematic = f
        .pages
        .iter()
        .filter(|p| p.class() == PageClass::Schematic)
        .count();
    eprintln!(
        "pages {} schematic {} devices {} cores {} ips {} nodes {} texts {} structures {} library {} symbols {} functions {}",
        f.pages.len(),
        schematic,
        f.devices.len(),
        f.cores.len(),
        f.interruptions.len(),
        f.nodes.len(),
        f.texts.len(),
        f.structures.len(),
        f.library_objects.values().sum::<usize>(),
        f.library.symbol_count(),
        f.library.function_count()
    );
    eprintln!("project {:?}", f.project);
    for p in f.pages.iter().take(40) {
        eprintln!(
            "{} {:?} sym {} nodes {} cells {}",
            p.label(),
            p.class(),
            p.symbols,
            p.nodes,
            p.report_cells
        );
    }
}

/// The drawn pages of a real project: nets agree with EPLAN's rules.
#[test]
fn the_drawn_pages_keep_the_nets_of_the_real_project() {
    let Some(path) = real_file() else { return };
    let base = novo_core::Project::new("x");
    let (plan, _, _) = novo_interop::eplan::crane::plan_crane(
        &base,
        &path,
        &novo_interop::eplan::pxf::PxfOptions::default(),
    )
    .unwrap();
    let r = plan.report();
    assert!(r.count_of("symbols drawn") > 100, "{}", r.text());
    assert!(r.count_of("wires") > 100, "{}", r.text());
    // Every wire runs along the file's own runs and nodes, and the T and
    // cross nodes are junctions wires end on.
    assert!(
        r.text()
            .contains("wires run along the runs and nodes the file implies"),
        "{}",
        r.text()
    );
    // Only the black boxes (no pin names, no function the library knows) stay
    // boxes: the transformer with PE is fitted by where its points sit.
    let text = r.text();
    assert!(
        !text.contains("Transformer, 5 connection points with PE x"),
        "{text}"
    );
    let mut doc = novo_core::Document::new(base.clone());
    let (_, _, check) = plan.apply_checked(&mut doc).unwrap().unwrap();
    let c = check.expect("pages are drawn");
    assert!(c.compared > 500, "{c:?}");
    assert!(
        c.import_only.is_empty(),
        "a net EPLAN's rules give is split in KoperCAD: {:?}",
        c.import_only
    );
    // Every junction has wires on it: none dangles.
    let proj = doc.project();
    let dangling = proj
        .junctions()
        .filter(|j| {
            proj.wires()
                .filter(|w| {
                    w.ends().iter().any(
                        |e| matches!(e, novo_core::Endpoint::Junction { junction } if *junction == j.id),
                    )
                })
                .count()
                < 3
        })
        .count();
    assert_eq!(
        dangling,
        0,
        "junctions with fewer than three wires: {:?}",
        proj.junctions()
            .map(|j| proj
                .wires()
                .filter(|w| w.ends().iter().any(
                    |e| matches!(e, novo_core::Endpoint::Junction { junction } if *junction == j.id)
                ))
                .count())
            .fold(std::collections::BTreeMap::new(), |mut m, n| {
                *m.entry(n).or_insert(0) += 1;
                m
            })
    );
    // Only same-name terminals, names used more than twice and the rails of
    // busbar frames (the report counts them) may join more than EPLAN's rules.
    let rails: usize = text
        .split("busbar rail pieces")
        .next()
        .and_then(|head| {
            head.rsplit(|ch: char| !ch.is_ascii_digit())
                .find(|t| !t.is_empty())
        })
        .and_then(|n| n.parse().ok())
        .unwrap_or(0);
    assert!(
        c.project_only.len() < 10 + rails,
        "{rails} rail pieces: {:?}",
        c.project_only
    );
}

/// Lines, rectangles, arcs and location boxes of the real project reach the
/// pages as background drawings.
#[test]
fn the_real_project_keeps_its_lines_and_location_boxes() {
    let Some(path) = real_file() else { return };
    let base = novo_core::Project::new("x");
    let (plan, _, _) = novo_interop::eplan::crane::plan_crane(
        &base,
        &path,
        &novo_interop::eplan::pxf::PxfOptions::default(),
    )
    .unwrap();
    let r = plan.report();
    eprintln!("{}", r.text());
    // The generated report pages' cells are named; what is really unknown
    // stays a short list.
    assert!(r.text().contains("report table cells and texts"));
    assert!(r.count_of("other objects") < 100, "{}", r.text());
    let mut doc = novo_core::Document::new(base.clone());
    plan.apply(&mut doc).unwrap();
    let with_bg = doc
        .project()
        .pages()
        .filter(|p| novo_interop::underlay::stored_text(&p.properties).is_some())
        .count();
    assert!(with_bg >= 15, "{with_bg} pages with a background drawing");
}

/// The mounting plate sheets of the full export become cabinets.
#[test]
fn the_real_project_layout_sheets_become_cabinets() {
    let Some(path) = real_file() else { return };
    let base = novo_core::Project::new("x");
    let (plan, _, _) = novo_interop::eplan::crane::plan_crane(
        &base,
        &path,
        &novo_interop::eplan::pxf::PxfOptions::default(),
    )
    .unwrap();
    let r = plan.report();
    let cabinets: Vec<_> = r
        .text()
        .lines()
        .filter(|l| l.contains("Cabinet +"))
        .map(str::to_owned)
        .collect();
    eprintln!("{}", cabinets.join("\n"));
    let mut doc = novo_core::Document::new(base.clone());
    plan.apply(&mut doc).unwrap();
    let placed = doc.project().all::<novo_core::CabinetPlacement>().count();
    eprintln!("placements {placed}");
    if path.to_string_lossy().contains("full") {
        assert!(!cabinets.is_empty(), "no mounting plate sheet found");
        assert!(placed > 10);
    }
}
