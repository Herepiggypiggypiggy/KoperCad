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
    for spec in novo_examples::registry::registry() {
        let project = build(spec.id);
        for page in project.pages() {
            let scene = PageScene::new(&project, page.id, &art);
            for sym in project.symbols().filter(|s| s.page == page.id) {
                let Some(item) = scene.scene().get(item_id(AnyId::Symbol(sym.id))) else {
                    continue;
                };
                for l in item.labels.iter().filter(|l| l.alt.is_some()) {
                    names += 1;
                    assert_ne!(l.color, ink, "{}: pin name {} is dark", spec.id, l.text);
                }
            }
        }
    }
    assert!(names > 0, "no pin names found");
}
