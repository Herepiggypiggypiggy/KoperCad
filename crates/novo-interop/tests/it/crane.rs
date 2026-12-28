//! Crane configurator import on a synthetic output folder
//! (`tests/fixtures/crane`), and, when `KOPERCAD_CRANE_EPJ` points at a real
//! project export, on that.

use std::path::{Path, PathBuf};

use novo_core::{Document, Project};
use novo_interop::eplan::crane::{locate, plan_crane};
use novo_interop::eplan::pxf::PxfOptions;

fn fixture() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/crane/output")
}

#[test]
fn the_newest_version_is_read_and_the_plan_says_what_it_took() {
    let (plan, src, summary) =
        plan_crane(&Project::new("x"), &fixture(), &PxfOptions::default()).unwrap();
    assert_eq!(src.version, Some(2));
    assert_eq!(src.other_versions, [1]);
    assert_eq!(summary.verdict, "GOED MET OPMERKINGEN");
    let r = plan.report();
    assert_eq!(r.count_of("pages"), 2, "{}", r.text());
    assert_eq!(
        r.lossy
            .iter()
            .find(|l| l.what == "generated report pages")
            .map(|l| l.count),
        Some(1),
        "the parts list page is left to KoperCAD's own report: {}",
        r.text()
    );
    // A cable drawn without a cable text still gets its core, by reference.
    assert_eq!(r.count_of("cables"), 2, "{}", r.text());
    // Two terminals, a coil, a contact and two interruption points are drawn,
    // joined by four wires; the terminal and the interruption point meet.
    assert_eq!(r.count_of("symbols drawn"), 6, "{}", r.text());
    assert_eq!(r.count_of("wires"), 4, "{}", r.text());
    assert_eq!(r.count_of("cable cores"), 2, "{}", r.text());
    assert!(
        !r.lossy
            .iter()
            .any(|l| l.what == "cable cores without a cable"),
        "{}",
        r.text()
    );
    let text = r.text();
    for want in [
        "version 2",
        "Order data from the configurator: project DEMO-1, customer Demo Customer",
        "3 devices checked, 1 renamed",
        "Exact (as the file writes it)",
        "Inferred",
        "Net check: KoperCAD's own nets of the drawn pages equal the nets EPLAN's rules give",
    ] {
        assert!(text.contains(want), "missing {want:?} in\n{text}");
    }
}

#[test]
fn applying_names_the_project_and_is_one_undo_step() {
    let base = Project::new("x");
    let (plan, _, _) = plan_crane(&base, &fixture(), &PxfOptions::default()).unwrap();
    let mut doc = Document::new(base.clone());
    plan.apply(&mut doc).unwrap();
    let p = doc.project();
    assert_eq!(p.info().name, "DEMO-1 Demo slewing crane");
    assert_eq!(p.pages().count(), 2);
    assert_eq!(p.cables().count(), 2);
    assert_eq!(p.symbols().count(), 6);
    assert_eq!(p.wires().count(), 4);
    // The free text of the page is placed, flipped to KoperCAD's y down.
    let texts: Vec<_> = p.texts().collect();
    assert_eq!(texts.len(), 1);
    assert_eq!(
        texts[0].content,
        novo_core::TextContent::Literal {
            text: "Slewing drive".into()
        }
    );
    assert_eq!(texts[0].placement.offset, novo_core::Point::new(80.0, 37.0));
    // The drawn terminals are the strip's terminals, the coil is a device.
    use novo_core::SymbolRole;
    let roles = |f: fn(&SymbolRole) -> bool| p.symbols().filter(|s| f(&s.role)).count();
    assert_eq!(roles(|r| matches!(r, SymbolRole::Terminal { .. })), 2);
    assert_eq!(
        roles(|r| matches!(r, SymbolRole::Device { main: true, .. })),
        1
    );
    assert_eq!(roles(|r| matches!(r, SymbolRole::Interruption { .. })), 2);
    // KoperCAD's own nets equal EPLAN's rules.
    let mut again = Document::new(base.clone());
    let (_, _, check) = plan.apply_checked(&mut again).unwrap().unwrap();
    assert!(check.unwrap().agrees());
    assert!(doc.undo().unwrap().is_some(), "one undo step");
    assert_eq!(doc.project().pages().count(), 0);
    assert_eq!(doc.project().symbols().count(), 0);
}

#[test]
fn an_older_version_can_be_chosen_by_folder() {
    let src = locate(&fixture().join("custom/demo/v1")).unwrap();
    assert_eq!(src.version, Some(1));
}

#[test]
fn a_real_project_imports_with_its_cables_and_terminals() {
    let Some(path) = std::env::var_os("KOPERCAD_CRANE_EPJ").map(PathBuf::from) else {
        return;
    };
    let base = Project::new("x");
    let (plan, _, _) = plan_crane(&base, &path, &PxfOptions::default()).unwrap();
    let r = plan.report();
    assert!(r.count_of("devices") > 0, "{}", r.text());
    assert!(r.count_of("terminals") > 0, "{}", r.text());
    assert!(r.count_of("cables") > 0, "{}", r.text());
}

#[test]
fn non_finite_numbers_in_a_file_never_reach_the_model() {
    use novo_interop::eplan::pxf::{plan_pxf, read_pxf_str};
    let text = std::fs::read_to_string(fixture().join("custom/demo/v2/DEMO-1.epj")).unwrap();
    // A position, a port offset, a text height and a text angle go bad.
    let bad = text
        .replace(r#"A762="50/240""#, r#"A762="NaN/240""#)
        .replace(r#"A862="0/-8""#, r#"A862="0/inf""#)
        .replace(r#"A762="80/260""#, r#"A762="1e999/260""#)
        .replace(r#"A762="50/150""#, r#"A762="1e308/150""#);
    assert_ne!(bad, text);
    let file = read_pxf_str(&bad).unwrap();
    let base = Project::new("x");
    let plan = plan_pxf(&base, &file, &PxfOptions::default());
    let mut doc = Document::new(base.clone());
    plan.apply(&mut doc).unwrap();
    let finite = |p: novo_core::Point| p.x.is_finite() && p.y.is_finite();
    for s in doc.project().symbols() {
        assert!(finite(s.placement.origin), "{s:?}");
        assert!(s.pins.iter().all(|p| finite(p.offset)), "{s:?}");
    }
    for w in doc.project().wires() {
        assert!(w.route.iter().all(|p| finite(*p)));
    }
    for t in doc.project().texts() {
        assert!(finite(t.placement.offset));
    }
    // The text with the overflowing position is not placed at all.
    assert!(!doc.project().texts().any(|t| matches!(
        &t.content,
        novo_core::TextContent::Literal { text } if text == "Slewing drive"
    )));
}

#[test]
fn a_symbol_is_drawn_with_the_artwork_and_pins_the_file_gives_it() {
    use novo_core::{Point, SymbolRole, Value};
    use novo_symbols::{Graphic, drawn};
    let base = Project::new("x");
    let (plan, _, _) = plan_crane(&base, &fixture(), &PxfOptions::default()).unwrap();
    let mut doc = Document::new(base.clone());
    plan.apply(&mut doc).unwrap();
    let p = doc.project();
    let coil = p
        .symbols()
        .find(|s| matches!(s.role, SymbolRole::Device { .. }))
        .unwrap();
    // The file's pin points (0/0 and 0/-8, y up) are the symbol's pins, y down.
    let at = |i: usize| coil.pins[i].offset;
    assert_eq!(at(0), Point::new(0.0, 0.0));
    assert_eq!(at(1), Point::new(0.0, 8.0));
    // The symbol sits at the insertion point of the placement (50/200, y up).
    assert_eq!(coil.placement.origin, Point::new(50.0, 297.0 - 200.0));
    let Some(Value::Text(art)) = coil.properties.get(drawn::ART_PROPERTY) else {
        panic!("the symbol carries its drawing")
    };
    let art = drawn::decode(art).unwrap();
    assert_eq!(
        art.len(),
        4,
        "rectangle, line, circle and fixed text: {art:?}"
    );
    assert!(
        art.iter()
            .any(|g| matches!(g, Graphic::Circle { r, .. } if (*r - 1.5).abs() < 1e-9))
    );
    assert!(
        art.iter()
            .any(|g| matches!(g, Graphic::Text { text, .. } if text == "K"))
    );
    // The terminals' pins are the file's too, whatever KoperCAD's terminal has.
    for t in p
        .symbols()
        .filter(|s| matches!(s.role, SymbolRole::Terminal { .. }))
    {
        assert_eq!(t.pins[0].offset, Point::new(0.0, -0.0));
        assert_eq!(t.pins[1].offset, Point::new(0.0, 8.0));
    }
}
