//! Macros land on the connection grid (4 mm): every symbol, pin, junction and
//! wire corner of every shipped macro, however and wherever it is placed, so
//! pins meet pins, auto-connect finds facing pins and wires between placed
//! devices run straight with no dog leg.

use novo_core::{
    BlockDefinition, BlockDefinitionId, Document, Endpoint, Placement, Point, Project, Record,
    Rotation,
};
use novo_parts::{MacroFile, circuit_library, starter_macros};
use novo_symbols::{GRID, Library, Pack};
use novo_workflow::macro_place::{PlaceOptions, place_macro};

fn off(v: f64) -> bool {
    ((v / GRID).round() * GRID - v).abs() > 1e-6
}

fn off_point(p: Point) -> bool {
    off(p.x) || off(p.y)
}

fn shipped() -> Vec<(String, MacroFile)> {
    let mut all = starter_macros();
    all.extend(circuit_library().expect("the circuit library builds"));
    all
}

/// Everything a definition draws that is off the grid, as text.
fn definition_off_grid(def: &BlockDefinition) -> Vec<String> {
    let mut out = Vec::new();
    for member in &def.members {
        match member {
            Record::Symbol(s) => {
                if off_point(s.placement.origin) {
                    out.push(format!(
                        "symbol {} origin {:?}",
                        s.symbol.0, s.placement.origin
                    ));
                }
                for (i, pin) in s.pins.iter().enumerate() {
                    let at = s.placement.apply(pin.offset);
                    if off_point(at) {
                        out.push(format!("symbol {} pin {i} at {at:?}", s.symbol.0));
                    }
                }
            }
            Record::Junction(j) if off_point(j.position) => {
                out.push(format!("junction {:?}", j.position));
            }
            Record::Wire(w) => {
                for p in w.route.iter().filter(|p| off_point(**p)) {
                    out.push(format!("wire corner {p:?}"));
                }
            }
            _ => {}
        }
    }
    out
}

fn place(file: &MacroFile, origin: Point, options: &PlaceOptions) -> Document {
    let mut doc = Document::new(Project::new(""));
    doc.transact("place", |tx| {
        let page = tx.add_page("1")?;
        place_macro(tx, file.definition.clone(), page, origin, options)?;
        Ok(())
    })
    .unwrap_or_else(|e| panic!("{}: {e}", file.name));
    doc
}

/// Symbols, pins and junctions of the page that are off `grid`.
fn page_off_grid(doc: &Document, grid: f64) -> Vec<String> {
    let off = |v: f64| ((v / grid).round() * grid - v).abs() > 1e-6;
    let mut out = Vec::new();
    for s in doc.project().symbols() {
        for i in 0..s.pins.len() {
            let p = s.pin_position(i as u16).expect("pin");
            if off(p.x) || off(p.y) {
                out.push(format!("{} pin {i} at {p:?}", s.symbol.0));
            }
        }
        let o = s.placement.origin;
        if off(o.x) || off(o.y) {
            out.push(format!("{} origin {o:?}", s.symbol.0));
        }
    }
    for j in doc.project().junctions() {
        if off(j.position.x) || off(j.position.y) {
            out.push(format!("junction {:?}", j.position));
        }
    }
    for w in doc.project().wires() {
        for p in &w.route {
            if off(p.x) || off(p.y) {
                out.push(format!("wire corner {p:?}"));
            }
        }
    }
    out
}

/// Wire segments that are neither horizontal nor vertical.
fn slanted(doc: &Document) -> Vec<String> {
    let project = doc.project();
    let mut out = Vec::new();
    for w in project.wires() {
        let (Some(a), Some(b)) = (
            project.endpoint_position(w.from),
            project.endpoint_position(w.to),
        ) else {
            continue;
        };
        let mut pts = vec![a];
        pts.extend(w.route.iter().copied());
        pts.push(b);
        for pair in pts.windows(2) {
            if (pair[0].x - pair[1].x).abs() > 1e-6 && (pair[0].y - pair[1].y).abs() > 1e-6 {
                out.push(format!("wire {:?}: {:?} to {:?}", w.id, pair[0], pair[1]));
            }
        }
    }
    out
}

#[test]
fn every_shipped_macro_is_drawn_on_the_grid() {
    let mut bad = Vec::new();
    for (chapter, file) in shipped() {
        let off = definition_off_grid(&file.definition);
        if !off.is_empty() {
            bad.push(format!("{chapter} / {}: {}", file.name, off.join("; ")));
        }
    }
    assert!(
        bad.is_empty(),
        "macros drawn off the grid:\n{}",
        bad.join("\n")
    );
}

#[test]
fn every_shipped_macro_lands_on_the_grid_wherever_it_is_placed() {
    // Origins on the grid, off it, and the 2.5 mm that a hand-set page grid gives.
    let origins = [
        Point::new(20.0, 20.0),
        Point::new(22.5, 17.5),
        Point::new(23.1, 41.9),
        Point::new(130.0, 62.0),
    ];
    let mut bad = Vec::new();
    for (chapter, file) in shipped() {
        for origin in origins {
            let doc = place(&file, origin, &PlaceOptions::default());
            let off = page_off_grid(&doc, GRID);
            if !off.is_empty() {
                bad.push(format!(
                    "{chapter} / {} at {origin:?}: {}",
                    file.name,
                    off.join("; ")
                ));
            }
            let slants = slanted(&doc);
            assert!(
                slants.is_empty(),
                "{} at {origin:?} has slanted wires: {slants:?}",
                file.name
            );
        }
    }
    assert!(bad.is_empty(), "placed off the grid:\n{}", bad.join("\n"));
}

/// A macro somebody drew by hand at odd coordinates (the 2.3 mm shift is what
/// pushes it off the grid), saved, and placed: it lands on the grid with its
/// wires still straight and every wire still on its pins.
#[test]
fn a_macro_drawn_off_grid_is_put_on_it_when_placed() {
    let (_, source) = shipped()
        .into_iter()
        .find(|(_, f)| f.name == "Motor starter DOL")
        .expect("the DOL starter ships");
    let mut file = source.clone();
    for member in &mut file.definition.members {
        let shift = Point::new(2.3, -1.7);
        match member {
            Record::Symbol(s) => s.placement.origin = s.placement.origin + shift,
            Record::Junction(j) => j.position = j.position + shift,
            Record::Wire(w) => {
                for p in &mut w.route {
                    *p = *p + shift;
                }
            }
            _ => {}
        }
    }
    assert!(!definition_off_grid(&file.definition).is_empty());
    let doc = place(&file, Point::new(40.0, 40.0), &PlaceOptions::default());
    assert_eq!(page_off_grid(&doc, GRID), Vec::<String>::new());
    assert_eq!(slanted(&doc), Vec::<String>::new());
    let reference = place(&source, Point::new(40.0, 40.0), &PlaceOptions::default());
    assert_eq!(
        doc.project().wires().count(),
        reference.project().wires().count()
    );
    // Same connections.
    let ends = |d: &Document| {
        let mut e: Vec<(String, String)> = d
            .project()
            .wires()
            .map(|w| {
                let name = |e: Endpoint| match e {
                    Endpoint::Pin { symbol, pin } => format!(
                        "{}:{pin}",
                        d.project()
                            .symbol(symbol)
                            .map_or(String::new(), |s| s.symbol.0.clone())
                    ),
                    Endpoint::Junction { .. } => "junction".into(),
                    Endpoint::Free { .. } => "free".into(),
                };
                (name(w.from), name(w.to))
            })
            .collect();
        e.sort();
        e
    };
    assert_eq!(ends(&doc), ends(&reference));
}

/// A macro placed at the grid origin and one placed a whole number of grid
/// steps away differ by exactly that shift: placing is the same everywhere.
#[test]
fn placing_a_macro_a_grid_step_over_moves_everything_by_the_step() {
    for (_, file) in shipped() {
        let a = place(&file, Point::new(20.0, 20.0), &PlaceOptions::default());
        let b = place(
            &file,
            Point::new(20.0 + 3.0 * GRID, 20.0 - GRID),
            &PlaceOptions::default(),
        );
        let origins = |d: &Document| {
            let mut v: Vec<(String, i64, i64)> = d
                .project()
                .symbols()
                .map(|s| {
                    (
                        s.symbol.0.clone(),
                        (s.placement.origin.x * 100.0).round() as i64,
                        (s.placement.origin.y * 100.0).round() as i64,
                    )
                })
                .collect();
            v.sort();
            v
        };
        let (va, vb) = (origins(&a), origins(&b));
        assert_eq!(va.len(), vb.len(), "{}", file.name);
        for (x, y) in va.iter().zip(&vb) {
            assert_eq!(x.0, y.0);
            assert_eq!(x.1 + (3.0 * GRID * 100.0) as i64, y.1, "{}", file.name);
            assert_eq!(x.2 - (GRID * 100.0) as i64, y.2, "{}", file.name);
        }
    }
}

/// The library keeps its promise: every connection of every symbol is on the
/// grid in each of the eight orientations a placement can give it.
#[test]
fn every_library_pin_is_on_the_grid_in_every_orientation() {
    let mut bad = Vec::new();
    for pack in [Pack::Iec, Pack::Nfpa] {
        let lib = Library::shared(pack);
        for sym in lib.iter() {
            for rotation in [Rotation::R0, Rotation::R90, Rotation::R180, Rotation::R270] {
                for mirrored in [false, true] {
                    let placement = Placement {
                        origin: Point::new(4.0 * 7.0, 4.0 * 3.0),
                        rotation,
                        mirrored,
                    };
                    for c in &sym.connections {
                        let at = placement.apply(Point::new(c.at[0], c.at[1]));
                        if off_point(at) {
                            bad.push(format!(
                                "{} {} {rotation:?} {mirrored}: {at:?}",
                                sym.id, c.id
                            ));
                        }
                    }
                }
            }
        }
    }
    assert!(bad.is_empty(), "pins off the grid:\n{}", bad.join("\n"));
}

#[test]
fn a_macro_placed_with_no_snapping_is_left_as_drawn() {
    let (_, file) = shipped().into_iter().next().expect("a macro ships");
    let options = PlaceOptions {
        grid: Some(0.0),
        ..PlaceOptions::default()
    };
    let doc = place(&file, Point::new(22.3, 17.7), &options);
    assert!(!page_off_grid(&doc, GRID).is_empty());
}

#[allow(dead_code)]
fn unused(_: BlockDefinitionId) {}

#[test]
fn the_shipped_example_project_is_on_the_grid() {
    let mut doc = Document::new(Project::new(""));
    novo_examples::motor_starter(&mut doc).expect("the example builds");
    assert_eq!(page_off_grid(&doc, GRID), Vec::<String>::new());
}
