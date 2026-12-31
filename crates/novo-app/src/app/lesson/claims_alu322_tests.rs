//! What the ALU-322 lessons (Elegant design II) say about the site cabinet example, the motor
//! control centre template and the New pages form, checked against the engines: the seven
//! sections, the 20 pages and 36 motors, the page and device names a step clicks, the template's
//! feeder range and default, and the pages the form makes. Find the lessons in the app under
//! Help, Learn, Aluminium.

use novo_core::{Document, Project};

use crate::app::pages::{PageForm, form_command};
use crate::app::template::plants::{Plant, PlantOptions};

fn build(id: &str) -> Document {
    let mut doc = Document::default();
    let spec = novo_examples::registry()
        .into_iter()
        .find(|s| s.id == id)
        .unwrap_or_else(|| panic!("no example {id}"));
    (spec.build)(&mut doc).unwrap_or_else(|e| panic!("{id} builds: {e}"));
    doc
}

fn has_tag(project: &Project, tag: &str) -> bool {
    project.devices().any(|d| d.tag.to_string() == tag)
}

fn titles(project: &Project) -> Vec<(String, String)> {
    project
        .pages_in_order()
        .into_iter()
        .map(|p| (p.title.clone(), p.structure.to_string()))
        .collect()
}

#[test]
fn alu_322_read_the_plant_quotes_the_site_cabinet() {
    let doc = build("site-plant");
    let project = doc.project();
    let pages = titles(project);
    // "seven sections, +CAB1 to +CAB7, with 36 motors on 20 pages"
    assert_eq!(pages.len(), 20, "{pages:?}");
    let mut sections: Vec<&str> = pages.iter().map(|(_, s)| s.as_str()).collect();
    sections.sort();
    sections.dedup();
    assert_eq!(
        sections,
        [
            "=SITE+CAB1",
            "=SITE+CAB2",
            "=SITE+CAB3",
            "=SITE+CAB4",
            "=SITE+CAB5",
            "=SITE+CAB6",
            "=SITE+CAB7"
        ]
    );
    let motors = project
        .devices()
        .filter(|d| d.tag.to_string().contains("-M"))
        .count();
    assert_eq!(motors, 36);
    // The pages a step opens, and the sections the text puts them in.
    let find = |title: &str| {
        pages
            .iter()
            .find(|(t, _)| t == title)
            .map(|(_, s)| s.as_str())
    };
    assert_eq!(find("Raw water pumps 1"), Some("=SITE+CAB2"));
    assert_eq!(find("Raw water pumps 2"), Some("=SITE+CAB2"));
    assert_eq!(find("Conveyors 1"), Some("=SITE+CAB5"));
    assert_eq!(
        find("24 V control link to the feeder sections"),
        Some("=SITE+CAB1")
    );
    assert!(has_tag(project, "=SITE+CAB2-K11"));
}

#[test]
fn alu_322_template_start_quotes_the_motor_control_centre_template() {
    let doc = build("template-motor-control-centre");
    let project = doc.project();
    let pages = titles(project);
    let names: Vec<&str> = pages.iter().map(|(t, _)| t.as_str()).collect();
    // "four feeders, so five circuit pages plus the cover"
    assert_eq!(
        names,
        [
            "Front matter",
            "Control supply",
            "Feeder 1",
            "Feeder 2",
            "Feeder 3",
            "Feeder 4"
        ]
    );
    // Every feeder has the same short tags in its own section.
    for n in 1..=4 {
        for short in ["Q1", "K1", "M1"] {
            assert!(
                has_tag(project, &format!("=MCC+F{n}-{short}")),
                "F{n}-{short}"
            );
        }
    }
    // "one to eight" feeders, four by default.
    assert_eq!(Plant::ControlCentre.max_count(), 8);
    assert_eq!(PlantOptions::new(Plant::ControlCentre).count, 4);
}

#[test]
fn alu_322_duplicate_a_starter_starts_from_one_starter_in_section_f4() {
    let doc = build("template-motor-control-centre");
    let project = doc.project();
    // "Section +F4 has one starter: -Q1, -K1, -M1, with -S1, -S2 and -K3"; the copy takes -K2.
    let f4: Vec<String> = project
        .devices()
        .map(|d| d.tag.to_string())
        .filter(|t| t.starts_with("=MCC+F4-"))
        .collect();
    assert_eq!(f4.len(), 6, "{f4:?}");
    for short in ["S1", "S2", "K3"] {
        assert!(has_tag(project, &format!("=MCC+F4-{short}")), "{short}");
    }
    // "the duplicate step ticks at 32 devices": the template alone stays below it.
    assert_eq!(project.devices().count(), 29);
    assert!(!has_tag(project, "=MCC+F4-K2"));
    assert_eq!(project.pages().count(), 6);
}

#[test]
fn alu_322_several_pages_makes_three_cabinets_of_two_pages() {
    let mut doc = Document::default();
    let before = doc.project().pages().count();
    let mut form = PageForm::new("PLANT", "A1, A2, A3");
    form.count = 2;
    let command = form_command(doc.project(), &form).unwrap();
    doc.execute(command).unwrap();
    let project = doc.project();
    assert_eq!(project.pages().count(), before + 6);
    let panels = project.panels();
    let names: Vec<String> = panels.iter().map(|p| p.location.to_string()).collect();
    assert_eq!(names, ["+A1", "+A2", "+A3"]);
    for panel in &panels {
        assert_eq!(panel.pages.len(), 2, "{}", panel.location);
        assert_eq!(panel.groups.len(), 1);
        assert_eq!(panel.groups[0].to_string(), "=PLANT");
    }
}

#[test]
fn alu_322_feeder_macro_saves_the_connected_feeder_without_its_supply() {
    let dir = tempfile::tempdir().unwrap();
    let mut d = crate::app::gate1_tests::Drive::new(&dir.path().join("untitled"));
    d.app.learn.reload();
    d.app.learn.use_progress_file(dir.path().join("learn.json"));
    d.app.learn.advance_after = std::time::Duration::ZERO;
    // The replay saves the feeder with the lesson's own steps ("Select all of it", Save) and stops
    // at "drop": that step is a click on the sheet.
    d.replay_lesson("alu-322-feeder-macro");
    d.app.solve_page("Feeder 4").unwrap();
    d.frame();
    let on_page = |d: &crate::app::gate1_tests::Drive| {
        let p = d.doc().project();
        let page = p.pages().find(|g| g.title == "Feeder 4").unwrap().id;
        p.symbols().filter(|s| s.page == page).count()
    };
    let before = on_page(&d);
    // The macro in the library: the feeder with its wires; its feeds and arrows stayed behind.
    let library = d.app.wb.macro_windows.place.library.clone().unwrap();
    let saved = library.load("feeder-dol.kcmacro").unwrap();
    assert_eq!(saved.revision, 1, "saved once");
    let members = &saved.definition.members;
    let symbols: Vec<_> = members
        .iter()
        .filter_map(|m| match m {
            novo_core::Record::Symbol(s) => Some(s),
            _ => None,
        })
        .collect();
    assert!(!symbols.is_empty());
    for s in symbols {
        assert!(
            !matches!(
                s.role,
                novo_core::SymbolRole::PotentialFeed { .. }
                    | novo_core::SymbolRole::Interruption { .. }
            ),
            "{} went along",
            s.symbol.0
        );
    }
    assert!(
        members
            .iter()
            .any(|m| matches!(m, novo_core::Record::Wire(_)))
    );
    d.app.open_macro_place(Some("feeder-dol"));
    d.frame();
    d.frame();
    d.app.place_picked_macro();
    d.frame();
    // "the drop step ticks at 22 symbols": the page alone stays below it.
    assert!(before < 22 && on_page(&d) >= 22, "{before} {}", on_page(&d));
    // "The inspector shows =MCC+F4-Q2."
    assert!(has_tag(d.doc().project(), "=MCC+F4-Q2"));
    // `WRITE_FINISHED=1` rewrites what "Open finished version" shows.
    if std::env::var_os("WRITE_FINISHED").is_some() {
        let path = concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../assets/lessons/alu-322-feeder-macro/finished.json"
        );
        std::fs::write(path, d.doc().project().to_json()).unwrap();
    }
}
