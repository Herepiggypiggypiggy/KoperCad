//! Drawing problems found in the 2026-12-17 learner walk (`FINDINGS.md`: H2, SO-01, SO-02, SO-05,
//! M6): a wire never loops round a potential symbol to reach its pin, every device tag is drawn at
//! the one tag size, and a device tag is found by its short form.

use novo_canvas::model::{ModelStyle, PageScene, item_id};
use novo_core::{AnyId, Document, Pin, Project, SymbolId, SymbolRole};
use novo_editor::art::LibraryArt;
use novo_symbols::Library;

fn build(id: &str) -> Project {
    let spec = novo_examples::registry::registry()
        .into_iter()
        .find(|e| e.id == id)
        .unwrap_or_else(|| panic!("no example {id}"));
    let mut doc = Document::new(Project::new(""));
    (spec.build)(&mut doc).unwrap_or_else(|e| panic!("{id}: {e}"));
    doc.project().clone()
}

/// Every device tag of the pages of the examples the lessons name is drawn at the tag height.
#[test]
fn device_tags_are_drawn_at_one_size() {
    let library = Library::builtin().unwrap();
    let style = ModelStyle::default();
    let art = LibraryArt::new(&library, style.symbol);
    for id in [
        "motor-control-centre",
        "estop-machine",
        "motor-starter",
        "hoist-basic",
    ] {
        let project = build(id);
        for page in project.pages() {
            let scene = PageScene::new(&project, page.id, &art);
            for sym in project.symbols().filter(|s| s.page == page.id) {
                if !matches!(sym.role, SymbolRole::Device { .. }) {
                    continue;
                }
                let Some(item) = scene.scene().get(item_id(AnyId::Symbol(sym.id))) else {
                    continue;
                };
                // The tag is the item's first label.
                if let Some(l) = item.labels.first() {
                    assert!(
                        (l.height - style.tag_height).abs() < 1e-4,
                        "{id}: tag {} is {} mm, not {}",
                        l.text,
                        l.height,
                        style.tag_height
                    );
                }
            }
        }
    }
}

/// The full designation of a field motor (`=MCC+FLD-M2`) is drawn on the same side of every
/// motor, right of it, whether or not it is the first motor on the page (SO-01: the first one
/// jumped to the other side because the left had no room before the sheet edge).
#[test]
fn field_device_tags_sit_on_one_side() {
    let library = Library::builtin().unwrap();
    let style = ModelStyle::default();
    let art = LibraryArt::new(&library, style.symbol);
    let mut seen = 0;
    for id in ["motor-control-centre", "estop-machine", "motor-starter"] {
        let project = build(id);
        for page in project.pages() {
            let scene = PageScene::new(&project, page.id, &art);
            for sym in project.symbols().filter(|s| s.page == page.id) {
                let SymbolRole::Device { device, .. } = sym.role else {
                    continue;
                };
                let tag = project.device(device).unwrap().tag.to_string();
                if !tag.contains("FLD") {
                    continue;
                }
                let Some(item) = scene.scene().get(item_id(AnyId::Symbol(sym.id))) else {
                    continue;
                };
                let l = &item.labels[0];
                assert_eq!(l.text, tag, "{id}: the field tag is printed in full");
                assert!(
                    l.pos.x > sym.placement.origin.x as f32,
                    "{id} page {}: {tag} is left of its motor",
                    page.name
                );
                seen += 1;
            }
        }
    }
    assert!(seen >= 6, "{seen} field devices seen");
}

/// The Inspector and the command field find a field motor by its short tag, as the lessons name
/// it (`-M2` for `=MCC+FLD-M2`), and the lesson checks accept it.
#[test]
fn a_field_motor_is_found_by_its_short_tag() {
    use novo_core::Match;
    let project = build("motor-control-centre");
    let hits = project.search("-M2");
    let top = hits.first().expect("-M2 finds something");
    assert_eq!(top.quality, Match::Exact);
    let AnyId::Device(d) = top.id else {
        panic!("-M2 finds a device first")
    };
    assert_eq!(project.device(d).unwrap().tag.to_string(), "=MCC+FLD-M2");
    assert_eq!(novo_parts::find_device(&project, "-M2"), Some(d));
}

/// A safety relay prints the name of every terminal (channels, reset, outputs) as on a real
/// device (walk M6), and a motor and a contact print theirs beside the lead (SO-13).
#[test]
fn terminal_names_are_on_the_drawing() {
    let library = Library::builtin().unwrap();
    let style = ModelStyle::default();
    let art = LibraryArt::new(&library, style.symbol);
    for key in ["iec/safety/relay", "iec/safety/relay_expander"] {
        let symbol = library.get(key).unwrap();
        let instance = novo_core::SymbolInstance {
            id: SymbolId(1),
            page: novo_core::PageId(1),
            symbol: novo_core::SymbolKey(key.to_string()),
            placement: novo_core::Placement::at(novo_core::Point::new(0.0, 0.0)),
            role: SymbolRole::Unassigned,
            pins: symbol
                .connections
                .iter()
                .map(|c| Pin::new(c.id.clone(), c.at[0], c.at[1]))
                .collect(),
            bridges: Vec::new(),
            pass_through: Vec::new(),
            feeds: Default::default(),
            properties: Default::default(),
        };
        let names = art_labels(&art, &instance);
        for c in &symbol.connections {
            assert!(names.contains(&c.id), "{key}: no name for {}", c.id);
        }
    }
    // A placed motor and a placed contact: the art carries each pin's name.
    let project = build("motor-control-centre");
    let mut motor_names = Vec::new();
    let mut contact_names = 0;
    for sym in project.symbols() {
        let item_labels = art_labels(&art, sym);
        if sym.symbol.0 == "iec/motors/motor_3ph" {
            motor_names.extend(item_labels);
        } else if sym.symbol.0.starts_with("iec/contacts/") {
            contact_names += sym
                .pins
                .iter()
                .filter(|p| item_labels.contains(&p.name))
                .count();
        }
    }
    for name in ["U1", "V1", "W1", "PE"] {
        assert!(
            motor_names.iter().any(|n| n == name),
            "motor shows no {name}"
        );
    }
    assert!(contact_names > 0, "contacts show no pin names");
}

fn art_labels(art: &LibraryArt, sym: &novo_core::SymbolInstance) -> Vec<String> {
    novo_canvas::model::SymbolArt::labels(art, sym)
        .into_iter()
        .map(|l| l.text)
        .collect()
}

/// RW-53 (Corners and Lines): a learner who clicks the corner at the pin's own height draws the
/// wire along S1's pin number "14". The number steps to the other side of the lead (or goes) and
/// never stays under the wire.
#[test]
fn a_pin_number_is_not_under_a_wire_drawn_along_its_pin() {
    let text = std::fs::read_to_string(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../assets/lessons/wiring-modes/finished.json"
    ))
    .unwrap();
    let mut project = Project::from_json(&text).unwrap();
    let wire = project
        .wires()
        .find(|w| w.route.len() == 2 && w.route[0].x == 60.0)
        .map(|w| w.id)
        .expect("the corner wire");
    let mut doc = Document::new(project.clone());
    doc.transact("route", |tx| {
        tx.update::<novo_core::Wire>(wire, |w| {
            w.route = vec![novo_core::Point::new(100.0, 88.0)];
        })
    })
    .unwrap();
    project = doc.project().clone();
    let library = Library::builtin().unwrap();
    let style = ModelStyle {
        pin_numbers: true,
        ..ModelStyle::default()
    };
    let art = LibraryArt::new(&library, style.symbol);
    let page = project.pages().next().unwrap().id;
    let mut scene = PageScene::new(&project, page, &art);
    scene.set_style(style, &project, &art);
    let s1 = project
        .symbols()
        .find(|s| s.pins.iter().any(|p| p.name == "14") && s.placement.origin.x == 60.0)
        .expect("S1")
        .id;
    let item = scene.scene().get(item_id(AnyId::Symbol(s1))).unwrap();
    let mut shown = 0;
    for l in item.labels.iter() {
        if l.text != "14" {
            continue;
        }
        shown += 1;
        let b = l.bounds();
        // The wire runs along y = 88 from x = 60 to the right.
        let under = b.max.x > 60.0 && b.max.y > 87.0 && b.min.y < 89.0;
        assert!(!under, "pin number 14 sits under the wire: {b:?}");
    }
    assert_eq!(shown, 1, "pin 14 must be named once, not twice or never");
    // The step must not hide the other names of the button.
    assert!(
        item.labels.iter().any(|l| l.text == "13"),
        "S1 lost its pin 13 name"
    );
}

/// A pin name that falls back to the other side of its lead is drawn in the symbol colour like
/// the first choice (a dark "U1" beside a motor's cable sheath, F19-2 review). The default label
/// colour is the dark ink; no pin name of any example may keep it.
#[test]
fn pin_names_on_either_side_of_the_lead_share_the_symbol_colour() {
    let library = Library::builtin().unwrap();
    let style = ModelStyle::default();
    let art = LibraryArt::new(&library, style.symbol);
    let ink = novo_canvas::Label::new(novo_canvas::Vec2::new(0.0, 0.0), String::new(), 1.0).color;
    let mut names = 0;
    // Building the examples is the slow part, so they are built side by side.
    let specs = novo_examples::registry::registry();
    let built: Vec<_> = std::thread::scope(|scope| {
        let running: Vec<_> = specs
            .iter()
            .map(|spec| scope.spawn(move || (spec.id, build(spec.id))))
            .collect();
        running
            .into_iter()
            .map(|t| t.join().unwrap_or_else(|p| std::panic::resume_unwind(p)))
            .collect()
    });
    for (id, project) in &built {
        for page in project.pages() {
            let scene = PageScene::new(project, page.id, &art);
            for sym in project.symbols().filter(|s| s.page == page.id) {
                let Some(item) = scene.scene().get(item_id(AnyId::Symbol(sym.id))) else {
                    continue;
                };
                for l in item.labels.iter().filter(|l| l.alt.is_some()) {
                    names += 1;
                    assert_ne!(l.color, ink, "{id}: pin name {} is dark", l.text);
                }
            }
        }
    }
    assert!(names > 0, "no pin names found");
}

/// C3-4 (cross-references lesson, motor starter): a contact that carries a cross-reference note
/// (-K1 2.1) was drawn again when the note arrived and lost its pin numbers 13, 14 / 1..6.
#[test]
fn a_contact_with_a_cross_reference_note_keeps_its_pin_numbers() {
    use novo_canvas::model::{NoteDensity, NoteGlyph, NoteRow, SymbolNote};
    let mut doc = Document::new(Project::new("t"));
    novo_examples::gallery::build_example(&mut doc).unwrap();
    let project = doc.project();
    let library = Library::builtin().unwrap();
    let style = ModelStyle {
        pin_numbers: true,
        ..ModelStyle::default()
    };
    let art = LibraryArt::new(&library, style.symbol);
    let index = novo_xref::XrefIndex::build(project, &novo_xref::FromKey);
    for s in project.symbols().filter(|s| s.symbol.0.contains("contact")) {
        let mut scene = PageScene::new(project, s.page, &art);
        scene.set_style(style, project, &art);
        let notes: Vec<SymbolNote> = index
            .labels_on_page(s.page)
            .into_iter()
            .map(|l| SymbolNote {
                symbol: l.symbol,
                lines: l.lines.clone(),
                warning: l.warning,
                anchor: novo_canvas::model::NoteAnchor::Below,
                rows: l
                    .rows
                    .iter()
                    .map(|r| NoteRow::new(NoteGlyph::Power, &r.pins, &r.location))
                    .collect(),
                density: NoteDensity::default(),
                fade: Default::default(),
            })
            .collect();
        scene.set_notes(project, notes, &art);
        let key = item_id(AnyId::Symbol(s.id));
        let item = scene.scene().get(key).unwrap();
        // A pin number is not part of the note: clicking it must not count as the reference.
        for (index, label) in item.labels.iter().enumerate() {
            let hit = novo_canvas::Hit {
                id: key,
                distance: 0.0,
                label: Some(index),
            };
            let kind = scene.label_hit(project, &hit).map(|h| h.kind);
            assert_eq!(
                kind == Some(novo_canvas::model::LabelKind::Note),
                label.text.starts_with(|c: char| c.is_ascii_digit()) && label.alt.is_none(),
                "{} is taken for {kind:?}",
                label.text
            );
        }
        let want: &[&str] = match s.symbol.0.as_str() {
            "iec/contactors/main_3p" => &["3", "4", "5", "6"],
            "iec/contacts/no" => &["13", "14"],
            _ => &["95", "96"],
        };
        for pin in want {
            assert!(
                item.labels.iter().any(|l| l.text == *pin),
                "{} lost its pin number {pin}",
                s.symbol.0
            );
        }
    }
}

/// B5-06 (guard door lesson): the safety relay names its pins S11, S12, S21, S22 (and the rest)
/// inside its body. A box the symbol draws blocks along its outline only, so none are dropped.
#[test]
fn the_safety_relay_prints_its_pin_names() {
    let text = std::fs::read_to_string(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../assets/lessons/alu-302-guard-door/finished.json"
    ))
    .unwrap();
    let project = Project::from_json(&text).unwrap();
    let library = Library::builtin().unwrap();
    let style = ModelStyle::default();
    let art = LibraryArt::new(&library, style.symbol);
    let relay = project
        .symbols()
        .find(|s| s.symbol.0 == "iec/safety/relay")
        .expect("the lesson's safety relay");
    let scene = PageScene::new(&project, relay.page, &art);
    let item = scene.scene().get(item_id(AnyId::Symbol(relay.id))).unwrap();
    for pin in ["S11", "S12", "S21", "S22", "A1", "A2", "13", "14"] {
        assert!(
            item.labels.iter().any(|l| l.text == pin),
            "the safety relay prints no {pin}"
        );
    }
}

/// B5-65: picking the other symbol pack in Project settings (before Switch) gives the editor that
/// pack's library. The symbols already placed keep their own drawing, on screen, in PDF and in print
/// (all three draw through this art), and do not turn into boxes.
#[test]
fn a_placed_symbol_keeps_its_drawing_when_the_other_pack_is_picked() {
    let mut doc = Document::new(Project::new("t"));
    novo_examples::gallery::build_example(&mut doc).unwrap();
    let project = doc.project();
    let style = ModelStyle::default();
    let iec = Library::builtin().unwrap();
    let nfpa = Library::builtin_pack(novo_symbols::Pack::Nfpa).unwrap();
    let page = project.pages().next().expect("main page").id;
    let drawn = |lib: &Library| {
        let art = LibraryArt::new(lib, style.symbol);
        let scene = PageScene::new(project, page, &art);
        project
            .symbols()
            .filter(|s| s.page == page)
            .map(|s| {
                let item = scene.scene().get(item_id(AnyId::Symbol(s.id))).unwrap();
                (s.symbol.0.clone(), format!("{:?}", item.primitives))
            })
            .collect::<Vec<_>>()
    };
    for ((id, want), (_, got)) in drawn(&iec).into_iter().zip(drawn(&nfpa)) {
        assert_eq!(got, want, "{id} changed its drawing under the NFPA catalog");
    }
}

/// L4-03: the cable tag (=A1-W0) of the motor starter's main circuit stood in the band of the
/// parallel wires' numbers (1, 5, 9) and read as one of them. No wire label touches another.
#[test]
fn a_cable_tag_keeps_clear_of_the_wire_numbers_beside_it() {
    let mut doc = Document::new(Project::new("t"));
    novo_examples::gallery::build_example(&mut doc).unwrap();
    let project = doc.project();
    let library = Library::builtin().unwrap();
    let style = ModelStyle::default();
    let art = LibraryArt::new(&library, style.symbol);
    let page = project.pages().next().expect("main page").id;
    let scene = PageScene::new(project, page, &art);
    let mut labels = Vec::new();
    for w in project.wires().filter(|w| w.page == page) {
        if let Some(item) = scene.scene().get(item_id(AnyId::Wire(w.id))) {
            labels.extend(item.labels.iter().map(|l| (l.text.clone(), l.bounds())));
        }
    }
    assert!(
        labels.iter().any(|(t, _)| t.starts_with("=A1-W")),
        "no cable tag"
    );
    // The tag does not stand level with a neighbouring number (a band of parallel wires).
    for (a, ab) in labels.iter().filter(|(t, _)| t.starts_with("=A1-W")) {
        for (b, bb) in labels.iter().filter(|(t, _)| !t.starts_with("=A1-W")) {
            let near = ab.min.x < bb.max.x + 12.0 && bb.min.x < ab.max.x + 12.0;
            let level = ab.min.y < bb.max.y + 0.5 && bb.min.y < ab.max.y + 0.5;
            assert!(
                !(near && level),
                "cable tag {a} {ab:?} stands level with wire number {b} {bb:?}"
            );
        }
    }
}

/// PW-C-003: the cable tag ran into the terminal name at the end of its wire.
#[test]
fn a_cable_tag_stops_short_of_the_terminal_name_at_the_wire_end() {
    let mut doc = Document::new(Project::new("t"));
    novo_examples::gallery::build_example(&mut doc).unwrap();
    let project = doc.project();
    let library = Library::builtin().unwrap();
    let style = ModelStyle::default();
    let art = LibraryArt::new(&library, style.symbol);
    let page = project.pages().next().expect("main page").id;
    let scene = PageScene::new(project, page, &art);
    let labels: Vec<_> = scene
        .scene()
        .iter()
        .flat_map(|(_, item)| item.labels.iter().map(|l| (l.text.clone(), l.bounds())))
        .collect();
    let (_, tag) = labels
        .iter()
        .find(|(t, _)| t == "=A1-W0")
        .expect("cable tag");
    for (name, b) in labels.iter().filter(|(t, _)| t == "L1") {
        let level = tag.min.x < b.max.x && b.min.x < tag.max.x;
        let gap = (b.min.y - tag.max.y).max(tag.min.y - b.max.y);
        assert!(
            !level || gap > 1.5,
            "{name} {b:?} is {gap} mm from the tag {tag:?}"
        );
    }
}
