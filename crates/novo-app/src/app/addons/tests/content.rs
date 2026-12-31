//! Templates, wizards and parts files of an add-on, through the whole window: the template is
//! found in Ctrl K, opens its wizard, the wizard feeds a generator the program offers and the
//! new project opens; turning the add-on off takes all of it away.

use eframe::egui;
use novo_addons::{Content, InstallOptions};
use novo_workflow::palette::{Mode, Target};
use serde_json::json;

use crate::app::gate1_tests::Drive;

fn fixture() -> std::path::PathBuf {
    std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../qa/fixtures/addons/kit-demo-0.1.0.kcaddon")
}

fn drive_with_kit() -> (Drive, tempfile::TempDir) {
    let dir = tempfile::tempdir().unwrap();
    let mut d = Drive::new(&dir.path().join("untitled"));
    d.app.init_addons_at(dir.path().join("addons"));
    let store = d.app.wb.addons.store.clone().unwrap();
    store
        .install_file(
            &fixture(),
            InstallOptions {
                accept_unsigned: true,
                enable: true,
            },
        )
        .unwrap();
    d.app.refresh_addons();
    d.frame();
    (d, dir)
}

fn rows(d: &mut Drive, query: &str) -> Vec<novo_workflow::palette::Row> {
    d.app.wb.field.open(Mode::All, None);
    d.app.wb.field.type_text(query);
    let rows = d.app.with_field(|field, sources| field.rows(sources));
    d.app.wb.field.close();
    rows
}

#[test]
fn the_content_is_read_and_a_template_is_found_in_ctrl_k() {
    let (mut d, _dir) = drive_with_kit();
    let c: &Content = &d.app.wb.addons.content;
    assert!(c.problems.is_empty(), "{:?}", c.problems);
    assert_eq!(
        (c.templates.len(), c.wizards.len(), c.parts.len()),
        (2, 1, 1)
    );
    let found = rows(&mut d, "overhead crane kit demo");
    assert!(
        found
            .iter()
            .any(|r| r.target == Target::Addon("addon.kit-demo.template.overhead-crane".into())),
        "Ctrl K finds the template"
    );
}

#[test]
fn a_template_opens_its_wizard_and_the_answers_make_the_project() {
    let (mut d, _dir) = drive_with_kit();
    d.app
        .run_addon_command("addon.kit-demo.template.overhead-crane");
    d.frame();
    d.frame();
    let w = d.app.wb.addons.wizard.as_mut().expect("the wizard is open");
    assert_eq!(w.wizard.title, "New crane project");
    assert_eq!(w.answers["units"], json!(1));
    w.answers.insert("units".into(), json!(2));
    w.answers.insert("hoist".into(), json!("frequency"));
    let params = w
        .wizard
        .params(&w.answers, novo_addons::kit_content::generators::GENERATORS)
        .unwrap();
    assert_eq!(params["hoist_units"], json!(2));
    let name = w.template_name.clone();
    d.app
        .run_generator("generate.crane_project", &params, &name);
    d.frame();
    assert_eq!(
        d.app.project_name().as_deref(),
        Some(crate::app::template::crane::CRANE_TEMPLATE_NAME)
    );
}

#[test]
fn a_template_with_fixed_answers_runs_its_generator_at_once() {
    let (mut d, _dir) = drive_with_kit();
    d.app
        .run_addon_command("addon.kit-demo.template.three-pumps");
    d.frame();
    d.frame();
    assert!(d.app.wb.addons.wizard.is_none(), "no wizard for this one");
    assert_eq!(
        d.app.project_name().as_deref(),
        Some(Plant::PumpStation.project_name())
    );
}

use crate::app::template::plants::Plant;

#[test]
fn the_wizard_window_is_drawn_and_names_a_bad_answer() {
    let (mut d, _dir) = drive_with_kit();
    d.app
        .run_addon_command("addon.kit-demo.template.overhead-crane");
    d.frame();
    d.frame();
    {
        let w = d.app.wb.addons.wizard.as_mut().unwrap();
        w.answers.insert("units".into(), json!(9));
        w.tried = true;
    }
    d.frame();
    assert!(
        d.ctx
            .memory(|m| m.area_rect(egui::Id::new(("modal", "addon_wizard"))))
            .is_some(),
        "the window is on screen"
    );
}

#[test]
fn turning_the_add_on_off_takes_the_content_away() {
    let (mut d, _dir) = drive_with_kit();
    let store = d.app.wb.addons.store.clone().unwrap();
    store.set_enabled("kit-demo", false).unwrap();
    d.app.refresh_addons();
    assert_eq!(d.app.wb.addons.content, Content::default());
    assert!(
        !rows(&mut d, "overhead crane kit demo")
            .iter()
            .any(|r| matches!(&r.target, Target::Addon(_)))
    );
    d.app
        .run_addon_command("addon.kit-demo.template.overhead-crane");
    d.frame();
    assert!(d.app.wb.addons.wizard.is_none());
}

#[test]
fn every_generator_the_program_exposes_has_a_builder() {
    for spec in novo_addons::kit_content::generators::GENERATORS {
        let (mut d, _dir) = drive_with_kit();
        let before = d.app.messages().len();
        // A generator that draws from a table of rows has nothing to draw from an empty one.
        let mut params = std::collections::BTreeMap::new();
        if spec.id == "generate.mcc_lineup" {
            params.insert("feeders".to_owned(), json!([feeder("Fan", 1, 4.0, "dol")]));
        }
        if spec.id == "generate.conveyor_line" {
            params.insert(
                "belts".to_owned(),
                json!([{
                    "name": "Belt", "length_m": 6.0, "width_mm": 500.0, "speed_m_s": 0.5,
                    "load_kg_m": 15.0, "incline_deg": 0.0, "support": "rollers", "drive": "auto",
                    "motor_kw": 0.0, "sensor": true, "cable_m": 12.0
                }]),
            );
        }
        // The import draws from a file: give it a small table.
        if spec.id == "generate.mcc_lineup_import" {
            let file = _dir.path().join("schedule.csv");
            std::fs::write(
                &file,
                "Section;Feeder;Starter;Motor kW;Cable m\n;Fan;Direct on line;4;20\n",
            )
            .unwrap();
            params.insert("file".to_owned(), json!(file.to_string_lossy()));
        }
        if spec.id == "generate.board_from_room_list" {
            params.insert(
                "rooms".to_owned(),
                json!([room("Living room", "sockets", 2300.0, 1)]),
            );
        }
        if spec.id == "generate.plc_station" {
            params.insert(
                "signals".to_owned(),
                json!([{"name": "Limit", "kind": "di_no", "count": 3}]),
            );
        }
        if spec.id == "generate.plc_analog_loops" {
            params.insert("loops".to_owned(), json!([{"name": "Level"}]));
        }
        if spec.id == "generate.plc_instruments" {
            params.insert("instruments".to_owned(), json!([{"tag": "LT101"}]));
        }
        if spec.id == "generate.plc_iolink_ports" {
            params.insert("devices".to_owned(), json!([{"name": "Level"}]));
        }
        d.app.run_generator(spec.id, &params, "test");
        d.frame();
        let said: Vec<_> = d.app.messages()[before..]
            .iter()
            .map(|m| m.text.clone())
            .collect();
        assert!(
            !said.iter().any(|t| t.contains("no builder")),
            "{}: {said:?}",
            spec.id
        );
        // The circuit wizard needs an open board from the board wizard: it says so in words.
        assert!(
            !spec.opens_project
                || spec.id == "generate.board_add_circuit"
                || d.app.project_name().is_some(),
            "{} opened a project",
            spec.id
        );
    }
}

#[test]
fn the_start_centre_lists_the_add_on_templates_at_both_sizes() {
    for size in [egui::vec2(1366.0, 768.0), egui::vec2(1920.0, 1080.0)] {
        let (mut d, _dir) = drive_with_kit();
        d.app.open_centre(novo_workflow::centres::Centre::Start);
        d.frame_sized(size, Vec::new());
        d.frame_sized(size, Vec::new());
        assert!(d.app.wb.shell.centre.is_some(), "the centre is open");
    }
}

#[test]
fn add_on_parts_are_labelled_as_the_add_ons_own_data() {
    let (d, _dir) = drive_with_kit();
    let (rows, problems) = crate::app::addons::content::read_parts(&d.app.wb.addons.content);
    assert!(problems.is_empty(), "{problems:?}");
    assert_eq!(rows.len(), 1);
    let p = rows[0].provenance.as_ref().unwrap();
    assert_eq!(p.file, "Add-on: Kit demo (data/kit.parts.toml)");
}

#[test]
fn the_configured_crane_is_sized_and_the_report_stays_in_the_project() {
    use novo_core::Value as V;
    let (mut d, _dir) = drive_with_kit();
    let mut params = std::collections::BTreeMap::new();
    params.insert("capacity_kg".to_owned(), json!(10_000));
    params.insert("span_m".to_owned(), json!(20.0));
    params.insert("runway_m".to_owned(), json!(60.0));
    params.insert("hoist_units".to_owned(), json!("2"));
    d.app
        .run_generator("generate.crane_configured", &params, "Crane configurator");
    d.frame();
    let props = d
        .app
        .backend
        .document()
        .unwrap()
        .project()
        .info()
        .properties
        .clone();
    assert_eq!(props.get("crane3d.span_m"), Some(&V::Float(20.0)));
    assert_eq!(props.get("crane3d.runway_m"), Some(&V::Float(60.0)));
    let Some(V::Text(report)) = props.get("crane.config.report") else {
        panic!("the report is kept in the project");
    };
    assert!(report.contains("Hoist motor"));
    assert!(report.contains("estimate, table unverified"));
    assert!(d.app.wb.addons.sizing_report.is_some(), "the window is up");
}

#[test]
fn an_impossible_crane_is_refused_with_a_message() {
    let (mut d, _dir) = drive_with_kit();
    let before = d.app.messages().len();
    let project_of = |d: &Drive| {
        d.app.backend.document().map(|doc| {
            let info = doc.project().info();
            (info.name.clone(), info.properties.len())
        })
    };
    let project_before = project_of(&d);
    let mut params = std::collections::BTreeMap::new();
    params.insert("capacity_kg".to_owned(), json!(0));
    d.app
        .run_generator("generate.crane_configured", &params, "Crane configurator");
    d.frame();
    // Nothing was created: the open project is the same one and carries no sizing.
    assert_eq!(project_of(&d), project_before, "no project was created");
    assert!(d.app.wb.addons.sizing_report.is_none(), "no sizing window");
    if let Some(doc) = d.app.backend.document() {
        assert!(
            !doc.project()
                .info()
                .properties
                .contains_key("crane.config.report")
        );
    }
    assert!(
        d.app.messages()[before..]
            .iter()
            .any(|m| m.text.contains("could not be sized"))
    );
}

fn crane_kit_fixture() -> std::path::PathBuf {
    std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../qa/fixtures/addons/crane-kit-0.1.0.kcaddon")
}

fn drive_with_crane_kit() -> (Drive, tempfile::TempDir) {
    let dir = tempfile::tempdir().unwrap();
    let mut d = Drive::new(&dir.path().join("untitled"));
    d.app.init_addons_at(dir.path().join("addons"));
    let store = d.app.wb.addons.store.clone().unwrap();
    store
        .install_file(
            &crane_kit_fixture(),
            InstallOptions {
                accept_unsigned: true,
                enable: true,
            },
        )
        .unwrap();
    d.app.refresh_addons();
    d.frame();
    (d, dir)
}

fn info_text(d: &Drive, key: &str) -> Option<String> {
    use novo_core::Value as V;
    match d
        .app
        .backend
        .document()?
        .project()
        .info()
        .properties
        .get(key)
    {
        Some(V::Text(t)) => Some(t.clone()),
        _ => None,
    }
}

#[test]
fn the_duty_check_reads_the_answers_of_the_open_crane_project_and_keeps_its_report() {
    let (mut d, _dir) = drive_with_crane_kit();
    let found = rows(&mut d, "duty class");
    assert!(
        d.app.wb.addons.content.problems.is_empty(),
        "{:?}",
        d.app.wb.addons.content.problems
    );
    assert!(
        found
            .iter()
            .any(|r| r.label.starts_with("Crane check: Duty class")),
        "Ctrl K row says what it does: {:?}",
        found.iter().map(|r| r.label.clone()).collect::<Vec<_>>()
    );
    let mut params = std::collections::BTreeMap::new();
    params.insert("capacity_kg".to_owned(), json!(8_000));
    params.insert("lifts_per_hour".to_owned(), json!(10));
    d.app
        .run_generator("generate.crane_configured", &params, "Crane configurator");
    d.frame();
    d.app.wb.addons.sizing_report = None;
    let none = std::collections::BTreeMap::new();
    d.app
        .run_generator("generate.crane_duty_check", &none, "Duty check");
    d.frame();
    let report = d
        .app
        .wb
        .addons
        .sizing_report
        .clone()
        .expect("the report is up");
    assert!(
        report.contains("Verdict: motor stays under the winding limit"),
        "{report}"
    );
    assert!(report.contains("Hoist motor checked"));
    assert_eq!(d.app.wb.addons.sizing_title, Some("Crane duty check"));
    assert_eq!(
        info_text(&d, "crane.duty.report").as_deref(),
        Some(report.as_str())
    );
}

#[test]
fn the_duty_check_uses_the_typed_answers_when_the_open_project_keeps_none() {
    let (mut d, _dir) = drive_with_crane_kit();
    // A crane project made by the plain generator keeps no answers.
    d.app.run_generator(
        "generate.crane_project",
        &std::collections::BTreeMap::new(),
        "Crane",
    );
    d.frame();
    let before = d.app.messages().len();
    let none = std::collections::BTreeMap::new();
    d.app
        .run_generator("generate.crane_duty_check", &none, "Duty check");
    d.frame();
    // The report is made from the typed answers (PW-B-090), says so, and is not kept in the project.
    assert!(d.app.wb.addons.sizing_report.is_some());
    assert!(
        d.app.messages()[before..]
            .iter()
            .any(|m| m.text.contains("answers typed in this window were used"))
    );
    assert!(info_text(&d, "crane.duty.report").is_none());
}

#[test]
fn the_handover_documents_come_from_the_open_crane_project_and_are_kept() {
    let (mut d, _dir) = drive_with_crane_kit();
    let found = rows(&mut d, "handover");
    assert!(
        found
            .iter()
            .any(|r| r.label.starts_with("Crane handover: Handover documents")),
        "Ctrl K row: {:?}",
        found.iter().map(|r| r.label.clone()).collect::<Vec<_>>()
    );
    let mut params = std::collections::BTreeMap::new();
    params.insert("capacity_kg".to_owned(), json!(8_000));
    d.app
        .run_generator("generate.crane_configured", &params, "Crane configurator");
    d.frame();
    d.app.wb.addons.sizing_report = None;
    let mut ask = std::collections::BTreeMap::new();
    ask.insert("document".to_owned(), json!("checklist"));
    d.app
        .run_generator("generate.crane_handover", &ask, "Handover");
    d.frame();
    let report = d
        .app
        .wb
        .addons
        .sizing_report
        .clone()
        .expect("the checklist is up");
    assert!(
        report.contains("10000 kg"),
        "static test load of 8 t: {report}"
    );
    assert_eq!(d.app.wb.addons.sizing_title, Some("Crane handover"));
    assert_eq!(
        info_text(&d, "crane.handover.report").as_deref(),
        Some(report.as_str())
    );
}

#[test]
fn the_handover_documents_ask_for_a_configured_crane() {
    let (mut d, _dir) = drive_with_crane_kit();
    d.app.run_generator(
        "generate.crane_project",
        &std::collections::BTreeMap::new(),
        "Crane",
    );
    d.frame();
    let before = d.app.messages().len();
    let none = std::collections::BTreeMap::new();
    d.app
        .run_generator("generate.crane_handover", &none, "Handover");
    d.frame();
    assert!(d.app.wb.addons.sizing_report.is_none());
    assert!(
        d.app.messages()[before..]
            .iter()
            .any(|m| m.text.contains("not a configured crane"))
    );
    assert!(info_text(&d, "crane.handover.report").is_none());
}

#[test]
fn typed_answers_run_the_duty_check_without_touching_the_project() {
    let (mut d, _dir) = drive_with_crane_kit();
    let mut params = std::collections::BTreeMap::new();
    params.insert("from_project".to_owned(), json!(false));
    params.insert("spectrum".to_owned(), json!("very_heavy"));
    params.insert("lifts_per_hour".to_owned(), json!(18));
    params.insert("motor_kw".to_owned(), json!(3.0));
    d.app
        .run_generator("generate.crane_duty_check", &params, "Duty check");
    d.frame();
    let report = d
        .app
        .wb
        .addons
        .sizing_report
        .clone()
        .expect("the report is up");
    assert!(report.contains("Verdict: motor runs too hot"), "{report}");
    assert!(
        info_text(&d, "crane.duty.report").is_none(),
        "no project was changed"
    );
    // An impossible cycle is refused with a message and no report.
    d.app.wb.addons.sizing_report = None;
    let before = d.app.messages().len();
    params.insert("lifts_per_hour".to_owned(), json!(120));
    d.app
        .run_generator("generate.crane_duty_check", &params, "Duty check");
    d.frame();
    assert!(d.app.wb.addons.sizing_report.is_none());
    assert!(
        d.app.messages()[before..]
            .iter()
            .any(|m| m.text.contains("could not run"))
    );
}

#[test]
fn a_crane_kit_lesson_starts_from_the_kits_own_example() {
    let (mut d, _dir) = drive_with_crane_kit();
    let learn = &d.app.learn;
    assert!(
        learn.catalog.get("crane-drive-hoist-tour").is_some(),
        "the lesson pack of the kit is read: {:?}",
        learn.notes
    );
    d.app.start_lesson_now("crane-drive-hoist-tour");
    d.frame();
    // The lesson's base is the kit's drive hoist example, not an empty project.
    let tags: Vec<String> = d
        .app
        .backend
        .document()
        .unwrap()
        .project()
        .devices()
        .map(|dev| dev.tag.to_string())
        .collect();
    assert!(
        tags.iter().any(|t| t.ends_with("-U11")),
        "the hoist drive U11 is in the project: {} devices",
        tags.len()
    );
}

#[test]
fn the_crane_safety_lesson_starts_from_the_monorail_example() {
    let (mut d, _dir) = drive_with_crane_kit();
    assert!(
        d.app
            .learn
            .catalog
            .get("crane-safety-set-coverage")
            .is_some(),
        "{:?}",
        d.app.learn.notes
    );
    d.app.start_lesson_now("crane-safety-set-coverage");
    d.frame();
    let has_stop = d
        .app
        .backend
        .document()
        .unwrap()
        .project()
        .devices()
        .any(|dev| dev.tag.to_string().ends_with("-K2"));
    assert!(
        has_stop,
        "the monorail hoist (with its second main contactor K2) is open"
    );
}

fn mcc_kit_fixture() -> std::path::PathBuf {
    std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../qa/fixtures/addons/mcc-kit-0.1.0.kcaddon")
}

fn feeder(name: &str, count: u32, kw: f64, starter: &str) -> serde_json::Value {
    json!({
        "name": name, "count": count, "power_kw": kw, "starter": starter,
        "control": "local", "length_m": 30.0, "heater": false, "spare": false, "section": ""
    })
}

fn drive_with_mcc_kit() -> (Drive, tempfile::TempDir) {
    let dir = tempfile::tempdir().unwrap();
    let mut d = Drive::new(&dir.path().join("untitled"));
    d.app.init_addons_at(dir.path().join("addons"));
    let store = d.app.wb.addons.store.clone().unwrap();
    store
        .install_file(
            &mcc_kit_fixture(),
            InstallOptions {
                accept_unsigned: true,
                enable: true,
            },
        )
        .unwrap();
    d.app.refresh_addons();
    d.frame();
    (d, dir)
}

#[test]
fn a_feeder_table_draws_the_lineup_and_says_what_it_estimated() {
    let (mut d, _dir) = drive_with_mcc_kit();
    let mut params = std::collections::BTreeMap::new();
    params.insert(
        "feeders".to_owned(),
        json!([
            feeder("Conveyor", 4, 2.2, "dol"),
            feeder("Pump", 2, 2.2, "drive"),
        ]),
    );
    d.app
        .run_generator("generate.mcc_lineup", &params, "MCC lineup configurator");
    d.frame();
    let doc = d.app.backend.document().unwrap();
    let tags: Vec<String> = doc
        .project()
        .devices()
        .map(|dev| dev.tag.to_string())
        .collect();
    // six feeders: contactors K11 to K16 in the one enclosure
    for n in 11..=16 {
        assert!(
            tags.iter().any(|t| t.ends_with(&format!("-K{n}"))),
            "no contactor K{n} in {tags:?}"
        );
    }
    assert!(
        tags.iter().any(|t| t.ends_with("-U15")),
        "the pumps are on drives"
    );
    assert!(
        d.app
            .messages()
            .iter()
            .any(|m| m.text.contains("estimate from the feeder list")),
        "the incomer size is said to be an estimate"
    );
}

#[test]
fn feeder_rows_with_section_names_draw_one_enclosure_each() {
    let (mut d, _dir) = drive_with_mcc_kit();
    let mut pumps = feeder("Pump", 3, 2.2, "drive");
    pumps["section"] = json!("Pumps");
    let mut fans = feeder("Fan", 2, 4.0, "dol");
    fans["section"] = json!("Fans");
    let mut params = std::collections::BTreeMap::new();
    params.insert("feeders".to_owned(), json!([pumps, fans]));
    d.app
        .run_generator("generate.mcc_lineup", &params, "MCC lineup configurator");
    d.frame();
    let doc = d.app.backend.document().unwrap();
    let tags: Vec<String> = doc
        .project()
        .devices()
        .map(|dev| dev.tag.to_string())
        .collect();
    for cab in ["+CAB2", "+CAB3"] {
        assert!(
            tags.iter().any(|t| t.contains(cab)),
            "nothing in {cab}: {tags:?}"
        );
    }
    assert!(
        d.app
            .messages()
            .iter()
            .any(|m| m.text.contains("Section Pumps (+CAB2): 3 feeders")
                && m.text.contains("(estimate)")),
        "each section says its estimated load"
    );
}

#[test]
fn the_lineup_check_reads_what_the_configurator_kept() {
    let (mut d, _dir) = drive_with_mcc_kit();
    // Without a configured lineup there is nothing to read: said in words, no report.
    let none = std::collections::BTreeMap::new();
    d.app
        .run_generator("generate.mcc_lineup_check", &none, "Lineup check");
    d.frame();
    assert!(d.app.wb.addons.sizing_report.is_none());
    let mut pumps = feeder("Pump", 3, 2.2, "drive");
    pumps["section"] = json!("Pumps");
    let mut params = std::collections::BTreeMap::new();
    params.insert("feeders".to_owned(), json!([pumps]));
    d.app
        .run_generator("generate.mcc_lineup", &params, "MCC lineup configurator");
    d.frame();
    d.app
        .run_generator("generate.mcc_lineup_check", &none, "Lineup check");
    d.frame();
    let report = d.app.wb.addons.sizing_report.clone().expect("a report");
    assert!(report.contains("Lineup check (estimate"), "{report}");
    assert!(report.contains("Section Pumps: 3 feeders"), "{report}");
    let doc = d.app.backend.document().unwrap();
    assert!(
        doc.project()
            .info()
            .properties
            .contains_key("mcc.check.report"),
        "the report is kept in the project"
    );
    // The front matter of the reports shows the lineup's 24 V control supply, not a dash.
    assert_eq!(
        doc.project()
            .info()
            .properties
            .get("crane.control")
            .map(|v| v.to_string()),
        Some("24 V DC".to_owned())
    );
}

#[test]
fn a_table_the_catalogue_cannot_draw_is_refused_and_creates_nothing() {
    let (mut d, _dir) = drive_with_mcc_kit();
    let before = d.app.messages().len();
    let name_before = d
        .app
        .backend
        .document()
        .map(|doc| doc.project().info().name.clone());
    let mut params = std::collections::BTreeMap::new();
    params.insert(
        "feeders".to_owned(),
        json!([feeder("Big fan", 1, 5.0, "dol")]),
    );
    d.app
        .run_generator("generate.mcc_lineup", &params, "MCC lineup configurator");
    d.frame();
    assert_eq!(
        d.app
            .backend
            .document()
            .map(|doc| doc.project().info().name.clone()),
        name_before,
        "no project was created"
    );
    assert!(
        d.app.messages()[before..]
            .iter()
            .any(|m| m.text.contains("standard motor size")),
        "the refusal names the standard sizes"
    );
}

#[test]
fn the_crane_project_wizard_opens_as_a_workspace_with_a_live_page_set() {
    let (mut d, _dir) = drive_with_crane_kit();
    d.app
        .run_addon_command("addon.crane-kit.template.crane-project");
    d.frame();
    let w = d.app.wb.addons.wizard.as_mut().expect("the wizard is open");
    assert!(
        w.workspace.is_some(),
        "the Crane project wizard is a workspace"
    );
    let params = w.current_params();
    let ws = w.workspace.as_mut().unwrap();
    ws.refresh(&egui::Context::default(), &params);
    let preview = ws.preview.clone().expect("the kit makes a preview");
    assert!(!preview.pages.is_empty(), "the page set is listed");
    assert!(
        preview.pages.windows(2).all(|p| p[0].number < p[1].number),
        "pages come in filing order"
    );
    // The same answers again do not run the generator again: the preview stays as it is.
    ws.refresh(&egui::Context::default(), &params);
    assert_eq!(ws.preview.clone().unwrap(), preview);
}

fn building_kit_fixture() -> std::path::PathBuf {
    std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../qa/fixtures/addons/building-kit-0.3.0.kcaddon")
}

fn room(name: &str, kind: &str, power_w: f64, count: u32) -> serde_json::Value {
    json!({
        "name": name, "kind": kind, "power_w": power_w, "count": count,
        "length_m": 15.0, "spare": false
    })
}

fn drive_with_building_kit() -> (Drive, tempfile::TempDir) {
    let dir = tempfile::tempdir().unwrap();
    let mut d = Drive::new(&dir.path().join("untitled"));
    d.app.init_addons_at(dir.path().join("addons"));
    let store = d.app.wb.addons.store.clone().unwrap();
    store
        .install_file(
            &building_kit_fixture(),
            InstallOptions {
                accept_unsigned: true,
                enable: true,
            },
        )
        .unwrap();
    d.app.refresh_addons();
    d.frame();
    (d, dir)
}

fn house_params() -> std::collections::BTreeMap<String, serde_json::Value> {
    let mut params = std::collections::BTreeMap::new();
    params.insert(
        "rooms".to_owned(),
        json!([
            room("Lighting", "lighting", 600.0, 2),
            room("Sockets", "sockets", 2300.0, 3),
            room("Oven", "cooking", 3500.0, 1),
        ]),
    );
    params
}

#[test]
fn a_room_list_draws_the_board_and_says_what_it_estimated() {
    let (mut d, _dir) = drive_with_building_kit();
    d.app.run_generator(
        "generate.board_from_room_list",
        &house_params(),
        "Board wizard",
    );
    d.frame();
    let doc = d.app.backend.document().unwrap();
    let tags: Vec<String> = doc
        .project()
        .devices()
        .map(|dev| dev.tag.to_string())
        .collect();
    // six circuits: breakers F1 to F6, a main switch and at least one group device
    for n in 1..=6 {
        assert!(
            tags.iter().any(|t| t.ends_with(&format!("-F{n}"))),
            "no breaker F{n} in {tags:?}"
        );
    }
    assert!(tags.iter().any(|t| t.ends_with("-Q1")), "main switch");
    assert!(tags.iter().any(|t| t.ends_with("-F101")), "group device");
    assert!(
        d.app
            .messages()
            .iter()
            .any(|m| m.text.contains("residual current device group")
                && m.text.contains("(estimate)")),
        "the demand is said to be an estimate"
    );
}

#[test]
fn the_board_check_reads_what_the_wizard_kept() {
    let (mut d, _dir) = drive_with_building_kit();
    let none = std::collections::BTreeMap::new();
    d.app
        .run_generator("generate.board_check", &none, "Board check");
    d.frame();
    assert!(
        d.app.wb.addons.sizing_report.is_none(),
        "no board, no report"
    );
    d.app.run_generator(
        "generate.board_from_room_list",
        &house_params(),
        "Board wizard",
    );
    d.frame();
    d.app
        .run_generator("generate.board_check", &none, "Board check");
    d.frame();
    let report = d.app.wb.addons.sizing_report.clone().expect("a report");
    assert!(report.contains("Board check (6 circuits"), "{report}");
    assert!(report.contains("30 mA protection"), "{report}");
    assert!(report.contains("Drawing check"), "{report}");
    assert!(
        report.contains("Residual current"),
        "the residual current rules are read from the drawing: {report}"
    );
    let doc = d.app.backend.document().unwrap();
    assert!(
        doc.project()
            .info()
            .properties
            .contains_key("board.check.report"),
        "the report is kept in the project"
    );
}

#[test]
fn a_circuit_is_added_in_place_keeping_the_users_edits_and_one_undo_takes_it_back() {
    let (mut d, dir) = drive_with_building_kit();
    let mut added = std::collections::BTreeMap::new();
    added.insert(
        "added".to_owned(),
        json!([room("Garage", "lighting", 300.0, 1)]),
    );
    d.app.run_generator(
        "generate.board_from_room_list",
        &house_params(),
        "Board wizard",
    );
    d.frame();
    let circuits = |d: &Drive| match d
        .app
        .backend
        .document()
        .unwrap()
        .project()
        .info()
        .properties
        .get("board.config.circuits")
    {
        Some(novo_core::Value::Text(t)) => t.clone(),
        _ => String::new(),
    };
    // The user moves a symbol by hand, saves, closes and opens the board again.
    let (id, mut placement) = {
        let p = d.app.backend.document().unwrap().project();
        let s = p.symbols().next().unwrap();
        (s.id, s.placement)
    };
    placement.origin.x += 7.0;
    d.app
        .edit_project("Move by hand", |tx| tx.move_symbol(id, placement));
    let path = dir.path().join("board.kopercad");
    assert!(d.app.save_to(&path));
    let ctx = d.ctx.clone();
    d.app.run(&ctx, crate::actions::Action::CloseProject);
    d.frame();
    d.app.open_path(&path);
    d.frame();
    let devices_before = d
        .app
        .backend
        .document()
        .unwrap()
        .project()
        .devices()
        .count();
    let symbols_before = d
        .app
        .backend
        .document()
        .unwrap()
        .project()
        .symbols()
        .count();
    let name_before = d
        .app
        .backend
        .document()
        .unwrap()
        .project()
        .info()
        .name
        .clone();
    assert_eq!(circuits(&d), "6");
    d.app
        .run_generator("generate.board_add_circuit", &added, "Add circuit");
    d.frame();
    let doc = d.app.backend.document().unwrap();
    assert_eq!(
        circuits(&d),
        "7",
        "the new circuit is counted: {:?}",
        d.app
            .messages()
            .iter()
            .rev()
            .take(3)
            .map(|m| &m.text)
            .collect::<Vec<_>>()
    );
    assert_eq!(
        doc.project().info().name,
        name_before,
        "the project is the same one"
    );
    assert!(
        doc.project().devices().count() >= devices_before + 2,
        "the breaker and the load were added"
    );
    assert!(doc.project().symbols().count() > symbols_before);
    let moved = doc
        .project()
        .symbols()
        .find(|s| s.id == id)
        .unwrap()
        .placement;
    assert_eq!(
        moved, placement,
        "the moved symbol is where the user put it"
    );
    assert_eq!(doc.undo_depth(), 1, "one undo step");
    let rows = match doc.project().info().properties.get("board.rows") {
        Some(novo_core::Value::Text(t)) => t.clone(),
        _ => String::new(),
    };
    assert!(
        rows.contains("Garage"),
        "the room list is kept for the next addition"
    );
    // One Ctrl+Z takes the circuit back, the user's move stays.
    d.app.backend.document_mut().unwrap().undo().unwrap();
    assert_eq!(circuits(&d), "6");
    let doc = d.app.backend.document().unwrap();
    assert_eq!(doc.project().devices().count(), devices_before);
    assert_eq!(doc.project().symbols().count(), symbols_before);
    assert_eq!(
        doc.project()
            .symbols()
            .find(|s| s.id == id)
            .unwrap()
            .placement,
        placement
    );
}

#[test]
fn a_circuit_the_main_fuse_cannot_carry_changes_nothing_and_says_why() {
    let (mut d, _dir) = drive_with_building_kit();
    let mut added = std::collections::BTreeMap::new();
    added.insert(
        "added".to_owned(),
        json!([room("Sauna", "appliance", 30000.0, 1)]),
    );
    d.app.run_generator(
        "generate.board_from_room_list",
        &house_params(),
        "Board wizard",
    );
    d.frame();
    let before = d.app.messages().len();
    d.app
        .run_generator("generate.board_add_circuit", &added, "Add circuit");
    d.frame();
    assert!(!d.app.backend.document().unwrap().can_undo());
    assert!(
        d.app.messages()[before..]
            .iter()
            .any(|m| m.text.contains("main fuse") || m.text.contains("could not be added")),
        "{:?}",
        d.app.messages()[before..]
            .iter()
            .map(|m| &m.text)
            .collect::<Vec<_>>()
    );
}

#[test]
fn the_board_documents_write_a_workbook_of_the_open_board() {
    let (mut d, dir) = drive_with_building_kit();
    let none = std::collections::BTreeMap::new();
    // No board open: said in words, nothing written.
    d.app
        .run_generator("generate.board_documents", &none, "Board documents");
    d.frame();
    assert!(d.app.wb.addons.sizing_report.is_none());
    d.app.run_generator(
        "generate.board_from_room_list",
        &house_params(),
        "Board wizard",
    );
    d.frame();
    let out = dir.path().join("out");
    std::fs::create_dir_all(&out).unwrap();
    d.app.set_output_folder(Some(out.clone()));
    d.app
        .run_generator("generate.board_documents", &none, "Board documents");
    d.frame();
    let report = d.app.wb.addons.sizing_report.clone().expect("a report");
    assert!(report.contains("6 circuits"), "{report}");
    let files: Vec<_> = std::fs::read_dir(&out)
        .unwrap()
        .filter_map(|e| e.ok())
        .map(|e| e.file_name().to_string_lossy().into_owned())
        .collect();
    assert!(
        files.iter().any(|f| f.ends_with("board documents.xlsx")),
        "{files:?}"
    );
}

#[test]
fn charging_points_are_added_in_place_and_share_what_the_main_fuse_leaves() {
    let (mut d, _dir) = drive_with_building_kit();
    let mut params = house_params();
    params.insert("main_a".to_owned(), json!(63));
    d.app
        .run_generator("generate.board_from_room_list", &params, "Board wizard");
    d.frame();
    let devices_before = d
        .app
        .backend
        .document()
        .unwrap()
        .project()
        .devices()
        .count();
    let mut charging = std::collections::BTreeMap::new();
    charging.insert("points".to_owned(), json!(2));
    charging.insert("kw".to_owned(), json!(11));
    charging.insert("length_m".to_owned(), json!(15));
    d.app.run_generator(
        "generate.board_charging_points",
        &charging,
        "Charging points",
    );
    d.frame();
    let doc = d.app.backend.document().unwrap();
    assert_eq!(doc.project().devices().count(), devices_before + 4);
    assert_eq!(doc.undo_depth(), 1, "one undo step");
    let said: Vec<String> = d.app.messages().iter().map(|m| m.text.clone()).collect();
    assert!(
        said.iter()
            .any(|t| t.contains("Static load balancing") && t.contains("limited to")),
        "{said:?}"
    );
    // Too many points for the headroom: nothing changes and it says why.
    charging.insert("points".to_owned(), json!(12));
    let before = d.app.backend.document().unwrap().undo_depth();
    d.app.run_generator(
        "generate.board_charging_points",
        &charging,
        "Charging points",
    );
    d.frame();
    assert_eq!(d.app.backend.document().unwrap().undo_depth(), before);
}

#[test]
fn the_inspection_report_compares_with_the_calculation_and_keeps_the_values() {
    let (mut d, dir) = drive_with_building_kit();
    d.app.run_generator(
        "generate.board_from_room_list",
        &house_params(),
        "Board wizard",
    );
    d.frame();
    let out = dir.path().join("out");
    std::fs::create_dir_all(&out).unwrap();
    d.app.set_output_folder(Some(out.clone()));
    let mut params = std::collections::BTreeMap::new();
    params.insert(
        "measured".to_owned(),
        json!([
            {"way": 1, "insulation_mohm": 200.0, "zs_ohm": 0.4, "rcd_trip_ma": 0.0, "rcd_trip_ms": 0.0}
        ]),
    );
    // A way that is not on the board: said in words, nothing written.
    let mut bad = params.clone();
    bad.insert(
        "measured".to_owned(),
        json!([{"way": 77, "insulation_mohm": 1.0, "zs_ohm": 0.0, "rcd_trip_ma": 0.0, "rcd_trip_ms": 0.0}]),
    );
    d.app
        .run_generator("generate.board_inspection", &bad, "Inspection report");
    d.frame();
    assert!(d.app.wb.addons.sizing_report.is_none());
    d.app
        .run_generator("generate.board_inspection", &params, "Inspection report");
    d.frame();
    let report = d.app.wb.addons.sizing_report.clone().expect("a report");
    assert!(report.contains("1 way(s) measured"), "{report}");
    let files: Vec<_> = std::fs::read_dir(&out)
        .unwrap()
        .filter_map(|e| e.ok())
        .map(|e| e.file_name().to_string_lossy().into_owned())
        .collect();
    assert!(
        files.iter().any(|f| f.ends_with("inspection report.xlsx")),
        "{files:?}"
    );
    let kept = match d
        .app
        .backend
        .document()
        .unwrap()
        .project()
        .info()
        .properties
        .get("board.inspection")
    {
        Some(novo_core::Value::Text(t)) => t.clone(),
        _ => String::new(),
    };
    assert!(kept.starts_with("1;200;0.4"), "{kept}");
}

#[test]
fn a_solar_inverter_row_is_added_in_place_and_says_what_it_does_not_know() {
    let (mut d, _dir) = drive_with_building_kit();
    let mut params = house_params();
    params.insert("main_a".to_owned(), json!(63));
    d.app
        .run_generator("generate.board_from_room_list", &params, "Board wizard");
    d.frame();
    let mut added = std::collections::BTreeMap::new();
    added.insert(
        "added".to_owned(),
        json!([room("Solar inverter", "pv", 3000.0, 1)]),
    );
    d.app
        .run_generator("generate.board_add_circuit", &added, "Add circuit");
    d.frame();
    assert_eq!(d.app.backend.document().unwrap().undo_depth(), 1);
    let said: Vec<String> = d.app.messages().iter().map(|m| m.text.clone()).collect();
    assert!(
        said.iter().any(|t| t.contains("Solar inverter")),
        "{said:?}"
    );
}

#[test]
fn a_list_the_planner_cannot_draw_is_refused_and_creates_nothing() {
    let (mut d, _dir) = drive_with_building_kit();
    let before = d.app.messages().len();
    let name_before = d
        .app
        .backend
        .document()
        .map(|doc| doc.project().info().name.clone());
    let mut params = std::collections::BTreeMap::new();
    params.insert(
        "rooms".to_owned(),
        json!([room("Toaster", "toaster", 800.0, 1)]),
    );
    d.app
        .run_generator("generate.board_from_room_list", &params, "Board wizard");
    d.frame();
    assert_eq!(
        d.app
            .backend
            .document()
            .map(|doc| doc.project().info().name.clone()),
        name_before,
        "no project was created"
    );
    assert!(
        d.app.messages()[before..]
            .iter()
            .any(|m| m.text.contains("unknown kind")),
        "the reason is said in words"
    );
}

#[test]
fn a_signal_table_draws_the_plc_cabinet_and_says_how_it_cut_the_cards() {
    let dir = tempfile::tempdir().unwrap();
    let mut d = Drive::new(&dir.path().join("untitled"));
    d.frame();
    let mut params = std::collections::BTreeMap::new();
    params.insert(
        "signals".to_owned(),
        json!([
            {"name": "Limit", "kind": "di_no", "count": 10},
            {"name": "Valve", "kind": "dq_valve", "count": 4},
            {"name": "Level", "kind": "ai_transmitter", "count": 2},
        ]),
    );
    let before = d.app.messages().len();
    d.app
        .run_generator("generate.plc_station", &params, "PLC I/O wizard");
    d.frame();
    let doc = d.app.backend.document().unwrap();
    let tags: Vec<String> = doc
        .project()
        .devices()
        .map(|dev| dev.tag.to_string())
        .collect();
    for want in ["-A1", "-A2", "-A3", "-A4", "-G1", "-Q0"] {
        assert!(
            tags.iter().any(|t| t.ends_with(want)),
            "{want} missing in {tags:?}"
        );
    }
    let said: Vec<String> = d.app.messages()[before..]
        .iter()
        .map(|m| m.text.clone())
        .collect();
    assert!(
        said.iter().any(|t| t.contains("24 V load")),
        "the 24 V estimate is reported: {said:?}"
    );
}

#[test]
fn the_lineup_documents_write_a_workbook_of_the_open_lineup() {
    let (mut d, dir) = drive_with_mcc_kit();
    let none = std::collections::BTreeMap::new();
    // No lineup open: said in words, nothing written, no report.
    d.app
        .run_generator("generate.mcc_lineup_documents", &none, "Lineup documents");
    d.frame();
    assert!(d.app.wb.addons.sizing_report.is_none());
    let mut pumps = feeder("Pump", 3, 2.2, "drive");
    pumps["section"] = json!("Pumps");
    let mut params = std::collections::BTreeMap::new();
    params.insert("feeders".to_owned(), json!([pumps]));
    d.app
        .run_generator("generate.mcc_lineup", &params, "MCC lineup configurator");
    d.frame();
    let out = dir.path().join("out");
    std::fs::create_dir_all(&out).unwrap();
    d.app.set_output_folder(Some(out.clone()));
    d.app
        .run_generator("generate.mcc_lineup_documents", &none, "Lineup documents");
    d.frame();
    let report = d.app.wb.addons.sizing_report.clone().expect("a report");
    assert!(report.contains("3 feeders"), "{report}");
    let files: Vec<_> = std::fs::read_dir(&out)
        .unwrap()
        .filter_map(|e| e.ok())
        .map(|e| e.file_name().to_string_lossy().into_owned())
        .collect();
    assert!(
        files.iter().any(|f| f.ends_with("lineup documents.xlsx")),
        "{files:?}"
    );
}

#[test]
fn a_lineup_documents_workbook_comes_back_as_a_new_lineup() {
    let (mut d, dir) = drive_with_mcc_kit();
    let none = std::collections::BTreeMap::new();
    let mut pumps = feeder("Pump", 3, 2.2, "drive");
    pumps["section"] = json!("Pumps");
    let mut params = std::collections::BTreeMap::new();
    params.insert("feeders".to_owned(), json!([pumps]));
    d.app
        .run_generator("generate.mcc_lineup", &params, "MCC lineup configurator");
    d.frame();
    let out = dir.path().join("out");
    std::fs::create_dir_all(&out).unwrap();
    d.app.set_output_folder(Some(out.clone()));
    d.app
        .run_generator("generate.mcc_lineup_documents", &none, "Lineup documents");
    d.frame();
    let file = std::fs::read_dir(&out)
        .unwrap()
        .filter_map(|e| e.ok())
        .find(|e| e.file_name().to_string_lossy().ends_with(".xlsx"))
        .expect("the workbook")
        .path();
    // A file that is no feeder table is refused in words and creates nothing.
    let mut bad = std::collections::BTreeMap::new();
    bad.insert(
        "file".to_owned(),
        json!(dir.path().join("missing.xlsx").to_string_lossy()),
    );
    d.app
        .run_generator("generate.mcc_lineup_import", &bad, "Lineup from schedule");
    d.frame();
    let mut good = std::collections::BTreeMap::new();
    good.insert("file".to_owned(), json!(file.to_string_lossy()));
    d.app
        .run_generator("generate.mcc_lineup_import", &good, "Lineup from schedule");
    d.frame();
    d.app
        .run_generator("generate.mcc_lineup_documents", &none, "Lineup documents");
    d.frame();
    let report = d.app.wb.addons.sizing_report.clone().expect("a report");
    assert!(report.contains("3 feeders"), "{report}");
}

#[test]
fn the_power_check_reports_the_budget_of_a_generated_cabinet() {
    let dir = tempfile::tempdir().unwrap();
    let mut d = Drive::new(&dir.path().join("untitled"));
    d.frame();
    let mut params = std::collections::BTreeMap::new();
    params.insert(
        "signals".to_owned(),
        json!([
            {"name": "Limit", "kind": "di_no", "count": 10},
            {"name": "Valve", "kind": "dq_valve", "count": 4},
        ]),
    );
    d.app
        .run_generator("generate.plc_station", &params, "PLC I/O wizard");
    d.frame();
    d.app.run_generator(
        "generate.plc_power_check",
        &std::collections::BTreeMap::new(),
        "24 V budget",
    );
    d.frame();
    let report = d.app.wb.addons.sizing_report.clone().unwrap_or_default();
    assert!(report.contains("24 V budget"), "{report}");
    assert!(report.contains("power supply carries it"), "{report}");
}

#[test]
fn the_analog_loop_wizard_draws_the_loops_and_reports_their_budget() {
    let dir = tempfile::tempdir().unwrap();
    let mut d = Drive::new(&dir.path().join("untitled"));
    d.frame();
    let mut params = std::collections::BTreeMap::new();
    params.insert(
        "loops".to_owned(),
        json!([
            {"name": "Tank level", "signal": "ma", "wiring": "2", "length_m": 200, "mm2": 0.75,
             "low": 0, "high": 5, "unit": "m"},
            {"name": "Valve position", "signal": "v", "wiring": "3", "isolated": true},
        ]),
    );
    d.app
        .run_generator("generate.plc_analog_loops", &params, "Analog loops");
    d.frame();
    let report = d.app.wb.addons.sizing_report.clone().unwrap_or_default();
    assert!(report.contains("2 loops, 0 not OK"), "{report}");
    assert!(report.contains("Tank level"), "{report}");
    assert_eq!(d.app.wb.addons.sizing_title, Some("Analog loop budget"));
}

fn drive_with_conveyor_kit() -> (Drive, tempfile::TempDir) {
    let dir = tempfile::tempdir().unwrap();
    let mut d = Drive::new(&dir.path().join("untitled"));
    d.app.init_addons_at(dir.path().join("addons"));
    let store = d.app.wb.addons.store.clone().unwrap();
    store
        .install_file(
            &std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
                .join("../../qa/fixtures/addons/conveyor-kit-0.1.0.kcaddon"),
            InstallOptions {
                accept_unsigned: true,
                enable: true,
            },
        )
        .unwrap();
    d.app.refresh_addons();
    d.frame();
    (d, dir)
}

#[test]
fn the_conveyor_line_plan_is_found_in_ctrl_k_and_shows_its_report() {
    let (mut d, _dir) = drive_with_conveyor_kit();
    let found = rows(&mut d, "conveyor line plan");
    assert!(
        found.iter().any(|r| r.label.contains("Conveyor line plan")),
        "Ctrl K row: {:?}",
        found.iter().map(|r| r.label.clone()).collect::<Vec<_>>()
    );
    let mut ask = std::collections::BTreeMap::new();
    ask.insert("incline_deg".to_owned(), json!(12));
    ask.insert("lift_height_m".to_owned(), json!(1.5));
    d.app
        .run_generator("generate.conveyor_plan", &ask, "Conveyor line plan");
    d.frame();
    let report = d
        .app
        .wb
        .addons
        .sizing_report
        .clone()
        .expect("the plan is up");
    assert!(report.contains("1. Belt sizing"), "{report}");
    assert!(report.contains("climbs 12 degrees"), "{report}");
    assert!(report.contains("6. Lift"), "{report}");
    assert!(report.contains("estimate"));
    assert_eq!(d.app.wb.addons.sizing_title, Some("Conveyor line plan"));
}

#[test]
fn the_conveyor_safety_zones_come_from_the_belt_table() {
    let (mut d, _dir) = drive_with_conveyor_kit();
    let found = rows(&mut d, "conveyor safety zones");
    assert!(
        found
            .iter()
            .any(|r| r.label.contains("Conveyor safety zones")),
        "Ctrl K row: {:?}",
        found.iter().map(|r| r.label.clone()).collect::<Vec<_>>()
    );
    let mut ask = std::collections::BTreeMap::new();
    ask.insert(
        "belts".to_owned(),
        json!([
            {"name": "Infeed", "length_m": 6, "speed_m_s": 0.5, "accessible": true},
            {"name": "Fast", "length_m": 8, "speed_m_s": 1.5, "accessible": true},
        ]),
    );
    d.app
        .run_generator("generate.conveyor_zones", &ask, "Conveyor safety zones");
    d.frame();
    let report = d
        .app
        .wb
        .addons
        .sizing_report
        .clone()
        .expect("the plan is up");
    assert!(report.contains("Zone 1: Infeed, Fast"), "{report}");
    assert!(report.contains("Fast runs on"), "{report}");
    assert_eq!(d.app.wb.addons.sizing_title, Some("Conveyor safety zones"));
}

#[test]
fn the_conveyor_safety_lesson_starts_from_the_three_belt_example() {
    let (mut d, _dir) = drive_with_conveyor_kit();
    assert!(
        d.app
            .learn
            .catalog
            .get("conveyor-safety-set-coverage")
            .is_some(),
        "{:?}",
        d.app.learn.notes
    );
    d.app.start_lesson_now("conveyor-safety-set-coverage");
    d.frame();
    let has_line_relay = d
        .app
        .backend
        .document()
        .unwrap()
        .project()
        .devices()
        .any(|dev| dev.tag.to_string().ends_with("-K10"));
    assert!(
        has_line_relay,
        "the three-belt line (line relay K10) is open"
    );
}

#[test]
fn the_packaging_cell_plan_comes_from_the_machine_table() {
    let (mut d, _dir) = drive_with_conveyor_kit();
    let found = rows(&mut d, "packaging cell plan");
    assert!(
        found
            .iter()
            .any(|r| r.label.contains("Packaging cell plan")),
        "Ctrl K row: {:?}",
        found.iter().map(|r| r.label.clone()).collect::<Vec<_>>()
    );
    let mut ask = std::collections::BTreeMap::new();
    ask.insert(
        "machines".to_owned(),
        json!([
            {"name": "Filler", "rate_per_min": 120, "availability_pct": 95, "mttr_min": 3},
            {"name": "Labeller", "rate_per_min": 130, "availability_pct": 96, "mttr_min": 4},
        ]),
    );
    d.app
        .run_generator("generate.packaging_cell", &ask, "Packaging cell plan");
    d.frame();
    let report = d
        .app
        .wb
        .addons
        .sizing_report
        .clone()
        .expect("the plan is up");
    assert!(report.contains("limited by Filler"), "{report}");
    assert_eq!(d.app.wb.addons.sizing_title, Some("Packaging cell plan"));
}

#[test]
fn a_lineup_project_adds_the_lineup_documents_to_the_handover_package() {
    let (mut d, dir) = drive_with_mcc_kit();
    let mut pumps = feeder("Pump", 3, 2.2, "drive");
    pumps["section"] = json!("Pumps");
    let mut params = std::collections::BTreeMap::new();
    let mut fans = feeder("Fan", 2, 4.0, "dol");
    fans["section"] = json!("Fans");
    params.insert("feeders".to_owned(), json!([pumps, fans]));
    d.app
        .run_generator("generate.mcc_lineup", &params, "MCC lineup configurator");
    d.frame();
    let file = dir.path().join("Plant.novo");
    assert!(d.app.save_to(&file));
    d.frame();
    let folder = dir.path().join("Plant handover");
    assert!(d.app.export_handover_to(&folder).is_some());
    let sheet = folder.join("13 Lineup documents.pdf");
    assert!(sheet.exists(), "the lineup documents are in the package");
    assert!(std::fs::read(&sheet).unwrap().starts_with(b"%PDF"));
    // Two sections: the front elevation is in the package too.
    let front = folder.join("14 Lineup front view.pdf");
    assert!(front.exists(), "the front elevation is in the package");
}

#[test]
fn rebalancing_proposes_a_balance_and_leaves_the_project_alone() {
    let (mut d, dir) = drive_with_mcc_kit();
    let none = std::collections::BTreeMap::new();
    let mut mills = feeder("Mill", 4, 7.5, "drive");
    mills["section"] = json!("A");
    let mut pumps = feeder("Pump", 4, 2.2, "drive");
    pumps["section"] = json!("B");
    let mut params = std::collections::BTreeMap::new();
    params.insert("feeders".to_owned(), json!([mills, pumps]));
    d.app
        .run_generator("generate.mcc_lineup", &params, "MCC lineup configurator");
    d.frame();
    let out = dir.path().join("out");
    std::fs::create_dir_all(&out).unwrap();
    d.app.set_output_folder(Some(out.clone()));
    d.app
        .run_generator("generate.mcc_lineup_rebalance", &none, "Rebalance");
    d.frame();
    let report = d.app.wb.addons.sizing_report.clone().expect("a report");
    assert!(report.contains("A: 4 feeders 30.0 kW"), "{report}");
    let files: Vec<_> = std::fs::read_dir(&out)
        .unwrap()
        .filter_map(|e| e.ok())
        .map(|e| e.file_name().to_string_lossy().into_owned())
        .collect();
    assert!(
        files.iter().any(|f| f.ends_with("rebalanced feeders.xlsx")),
        "{files:?}"
    );
}

#[test]
fn the_cable_check_shows_its_report_without_a_project() {
    let (mut d, _dir) = drive_with_crane_kit();
    let mut params = std::collections::BTreeMap::new();
    params.insert("carrier".to_owned(), json!("reel"));
    params.insert("travel_m".to_owned(), json!(100));
    params.insert("current_a".to_owned(), json!(20));
    d.app
        .run_generator("generate.crane_cable_run", &params, "Cable check");
    d.frame();
    let report = d
        .app
        .wb
        .addons
        .sizing_report
        .clone()
        .expect("the report is up");
    assert!(report.contains("Carrier: cable reel"), "{report}");
    assert!(
        report.contains("Verdict: the drop stays within the limits"),
        "{report}"
    );
    assert_eq!(
        d.app.wb.addons.sizing_title,
        Some("Cable reel and festoon check")
    );
}

#[test]
fn the_brake_check_shows_its_report_without_a_project() {
    let (mut d, _dir) = drive_with_crane_kit();
    let mut params = std::collections::BTreeMap::new();
    params.insert("load_kg".to_owned(), json!(5000));
    params.insert("speed_m_s".to_owned(), json!(0.13));
    params.insert("stops_per_hour".to_owned(), json!(60));
    params.insert("rating_w".to_owned(), json!(500));
    d.app
        .run_generator("generate.crane_brake_cycle", &params, "Brake check");
    d.frame();
    let report = d
        .app
        .wb
        .addons
        .sizing_report
        .clone()
        .expect("the report is up");
    assert!(report.contains("Energy per stop"), "{report}");
    assert!(report.contains("within the rating"), "{report}");
    assert_eq!(d.app.wb.addons.sizing_title, Some("Brake heat check"));
}

#[test]
fn the_inspection_book_lists_what_is_overdue_first() {
    let (mut d, _dir) = drive_with_crane_kit();
    let mut params = std::collections::BTreeMap::new();
    params.insert(
        "rows".to_owned(),
        json!([
            {"part": "Rope", "interval": 365, "since": 100, "note": ""},
            {"part": "Brake", "interval": 90, "since": 120, "note": "lining"},
        ]),
    );
    d.app
        .run_generator("generate.crane_inspection_book", &params, "Inspection book");
    d.frame();
    let report = d
        .app
        .wb
        .addons
        .sizing_report
        .clone()
        .expect("the report is up");
    let brake = report
        .find("Brake: OVERDUE by 30 days (lining)")
        .expect(&report);
    assert!(brake < report.find("Rope: ok").expect(&report));
    assert_eq!(d.app.wb.addons.sizing_title, Some("Inspection book"));
}

#[test]
fn the_load_spectrum_sheet_gives_the_mean_cube_and_names_no_class() {
    let (mut d, _dir) = drive_with_crane_kit();
    let mut params = std::collections::BTreeMap::new();
    params.insert("rated_kg".to_owned(), json!(1000));
    params.insert(
        "rows".to_owned(),
        json!([{"load": 1000, "count": 10}, {"load": 500, "count": 10}]),
    );
    d.app
        .run_generator("generate.crane_load_spectrum", &params, "Load spectrum");
    d.frame();
    let report = d
        .app
        .wb
        .addons
        .sizing_report
        .clone()
        .expect("the report is up");
    assert!(report.contains("Mean-cube factor: 0.56"), "{report}");
    assert!(report.contains("Class: not judged"), "{report}");
}

#[test]
fn a_load_spectrum_without_lifts_says_to_add_one() {
    let (mut d, _dir) = drive_with_crane_kit();
    let mut params = std::collections::BTreeMap::new();
    params.insert("rated_kg".to_owned(), json!(1000));
    params.insert("rows".to_owned(), json!([]));
    let before = d.app.messages().len();
    d.app
        .run_generator("generate.crane_load_spectrum", &params, "Load spectrum");
    d.frame();
    assert!(
        d.app.messages()[before..]
            .iter()
            .any(|m| m.text.contains("Add at least one lift"))
    );
    assert!(
        !d.app.messages()[before..]
            .iter()
            .any(|m| m.text.contains("nameplate is not consistent"))
    );
}

#[test]
fn the_runway_check_shows_its_report_without_a_project() {
    let (mut d, _dir) = drive_with_crane_kit();
    let none = std::collections::BTreeMap::new();
    d.app
        .run_generator("generate.crane_runway_clearance", &none, "Runway check");
    d.frame();
    let report = d
        .app
        .wb
        .addons
        .sizing_report
        .clone()
        .expect("the report is up");
    assert!(
        report.contains("stops in front of the end stop"),
        "{report}"
    );
    assert_eq!(d.app.wb.addons.sizing_title, Some("Runway end clearance"));
}

#[test]
fn the_anti_collision_check_shows_its_report_without_a_project() {
    let (mut d, _dir) = drive_with_crane_kit();
    let none = std::collections::BTreeMap::new();
    d.app.run_generator(
        "generate.crane_anti_collision",
        &none,
        "Anti-collision check",
    );
    d.frame();
    let report = d
        .app
        .wb
        .addons
        .sizing_report
        .clone()
        .expect("the report is up");
    assert!(
        report.contains("both cranes stop before they touch"),
        "{report}"
    );
    assert_eq!(
        d.app.wb.addons.sizing_title,
        Some("Anti-collision distance")
    );
}

#[test]
fn the_instrument_list_wizard_draws_data_sheets_and_loops() {
    let dir = tempfile::tempdir().unwrap();
    let mut d = Drive::new(&dir.path().join("untitled"));
    d.frame();
    let mut params = std::collections::BTreeMap::new();
    params.insert(
        "instruments".to_owned(),
        json!([
            {"tag": "LT101", "service": "Tank level", "measured": "level", "signal": "ma",
             "wiring": "2", "length_m": 200, "low": 0, "high": 5, "unit": "m"},
            {"tag": "TT102", "service": "Outlet", "measured": "temperature", "signal": "pt100",
             "wiring": "3", "low": 0, "high": 100, "unit": "C"},
        ]),
    );
    d.app
        .run_generator("generate.plc_instruments", &params, "Instruments");
    d.frame();
    let report = d.app.wb.addons.sizing_report.clone().unwrap_or_default();
    assert!(report.contains("2 instruments, 0 loops not OK"), "{report}");
    assert!(report.contains("tag,service,measured"), "{report}");
    assert_eq!(d.app.wb.addons.sizing_title, Some("Instrument list"));
}

#[test]
fn the_calibration_wizard_judges_readings_without_a_project() {
    let dir = tempfile::tempdir().unwrap();
    let mut d = Drive::new(&dir.path().join("untitled"));
    d.frame();
    let mut params = std::collections::BTreeMap::new();
    params.insert("tag".to_owned(), json!("PT101"));
    params.insert(
        "readings".to_owned(),
        json!([{"percent": "0", "up": "4.3", "down": ""}]),
    );
    d.app
        .run_generator("generate.plc_calibration", &params, "Calibration");
    d.frame();
    let report = d.app.wb.addons.sizing_report.clone().unwrap_or_default();
    assert!(report.contains("expect 12.000 mA"), "{report}");
    assert!(report.contains("Result: FAIL"), "{report}");
}

#[test]
fn the_iolink_port_check_reports_without_a_project() {
    let dir = tempfile::tempdir().unwrap();
    let mut d = Drive::new(&dir.path().join("untitled"));
    d.frame();
    let mut params = std::collections::BTreeMap::new();
    params.insert(
        "devices".to_owned(),
        json!([{"name": "Level", "cable_m": 25, "mm2": 0.34, "current_ma": 100}]),
    );
    d.app
        .run_generator("generate.plc_iolink_ports", &params, "IO-Link");
    d.frame();
    let report = d.app.wb.addons.sizing_report.clone().unwrap_or_default();
    assert!(report.contains("1 devices, 1 not OK"), "{report}");
}

#[test]
fn the_barrier_check_reports_and_says_what_is_not_checked() {
    let dir = tempfile::tempdir().unwrap();
    let mut d = Drive::new(&dir.path().join("untitled"));
    d.frame();
    d.app.run_generator(
        "generate.plc_barrier_loop",
        &std::collections::BTreeMap::new(),
        "Barrier",
    );
    d.frame();
    let report = d.app.wb.addons.sizing_report.clone().unwrap_or_default();
    assert!(report.contains("Not checked: the zone"), "{report}");
    assert!(report.contains("was not entered"), "{report}");
}

#[test]
fn the_loop_injector_opens_and_reads_the_middle_of_the_range() {
    let dir = tempfile::tempdir().unwrap();
    let mut d = Drive::new(&dir.path().join("untitled"));
    d.frame();
    let mut params = std::collections::BTreeMap::new();
    params.insert("tag".to_owned(), json!("PT101"));
    params.insert("high".to_owned(), json!(10.0));
    d.app
        .run_generator("generate.plc_injector", &params, "Injector");
    d.frame();
    let injector = d.app.wb.addons.injector.as_ref().unwrap();
    assert_eq!(injector.tag, "PT101");
    assert_eq!(injector.signal, 12.0);
    assert_eq!(injector.loop_.inject(injector.signal).value, Some(5.0));
}

#[test]
fn the_setpoint_list_adds_pages_once_and_reports() {
    let dir = tempfile::tempdir().unwrap();
    let mut d = Drive::new(&dir.path().join("untitled"));
    d.frame();
    let mut params = std::collections::BTreeMap::new();
    params.insert("instruments".to_owned(), json!([{"tag": "PT101"}]));
    d.app
        .run_generator("generate.plc_instruments", &params, "Instruments");
    d.frame();
    assert!(d.app.backend.document().is_some(), "a project is open");
    params.clear();
    params.insert(
        "ranges".to_owned(),
        json!([{"tag": "PT101", "low": 0, "high": 10, "unit": "bar"}]),
    );
    params.insert(
        "setpoints".to_owned(),
        json!([{"tag": "PT101", "limit": "h", "value": 8, "hysteresis": 0.2, "trip": true}]),
    );
    let run = |d: &mut Drive| {
        d.app
            .run_generator("generate.plc_setpoints", &params, "Setpoints");
        d.frame();
    };
    let count_before = d.app.backend.document().unwrap().project().pages().count();
    run(&mut d);
    let pages = d.app.backend.document().unwrap().project().pages().count();
    assert_eq!(pages, count_before + 1);
    let report = d.app.wb.addons.sizing_report.clone().unwrap_or_default();
    assert!(report.contains("1 setpoints: 0 wrong"), "{report}");
    let count = |d: &Drive| {
        d.app
            .backend
            .document()
            .map(|doc| (doc.project().pages().count(), doc.project().texts().count()))
    };
    let first = count(&d);
    run(&mut d);
    assert_eq!(count(&d), first, "a second run replaces the list");
    let doc = d.app.backend.document().unwrap();
    assert!(
        doc.project()
            .pages()
            .any(|p| p.title == "Alarm and trip list: Setpoint list 1")
    );
}

#[test]
fn the_valve_output_check_reports_a_wrong_fail_position() {
    let dir = tempfile::tempdir().unwrap();
    let mut d = Drive::new(&dir.path().join("untitled"));
    d.frame();
    let mut params = std::collections::BTreeMap::new();
    params.insert(
        "valves".to_owned(),
        json!([{"tag": "FV101", "fail": "open", "wanted": "close"}]),
    );
    d.app
        .run_generator("generate.plc_valve_outputs", &params, "Valves");
    d.frame();
    let report = d.app.wb.addons.sizing_report.clone().unwrap_or_default();
    assert!(report.contains("1 outputs: 1 wrong"), "{report}");
    assert!(
        report.contains("goes open, the process wants it closed"),
        "{report}"
    );
}

#[test]
fn the_junction_schedule_reports_pairs_and_terminals() {
    let dir = tempfile::tempdir().unwrap();
    let mut d = Drive::new(&dir.path().join("untitled"));
    d.frame();
    let mut params = std::collections::BTreeMap::new();
    params.insert("boxes".to_owned(), json!([{"name": "JB1"}]));
    params.insert("devices".to_owned(), json!([{"tag": "PT1", "box": "JB1"}]));
    d.app
        .run_generator("generate.plc_junction_boxes", &params, "Junction");
    d.frame();
    let report = d.app.wb.addons.sizing_report.clone().unwrap_or_default();
    assert!(
        report.contains("1 devices on 1 multipair cables, 7 spare pairs"),
        "{report}"
    );
}

#[test]
fn the_loop_check_sheets_list_the_setpoint_test() {
    let dir = tempfile::tempdir().unwrap();
    let mut d = Drive::new(&dir.path().join("untitled"));
    d.frame();
    let mut params = std::collections::BTreeMap::new();
    params.insert(
        "ranges".to_owned(),
        json!([{"tag": "PT1", "low": 0, "high": 10, "unit": "bar"}]),
    );
    params.insert(
        "setpoints".to_owned(),
        json!([{"tag": "PT1", "limit": "HH", "value": 9, "trip": true}]),
    );
    d.app
        .run_generator("generate.plc_loop_checks", &params, "Checks");
    d.frame();
    let report = d.app.wb.addons.sizing_report.clone().unwrap_or_default();
    assert!(report.contains("HH trips at 9 bar"), "{report}");
}

#[test]
fn an_empty_instrument_table_takes_the_projects_instrument_list() {
    let dir = tempfile::tempdir().unwrap();
    let mut d = Drive::new(&dir.path().join("untitled"));
    d.frame();
    let mut params = std::collections::BTreeMap::new();
    params.insert("instruments".to_owned(), json!([{"tag": "PT101"}]));
    d.app
        .run_generator("generate.plc_instruments", &params, "Instruments");
    d.frame();
    d.app.run_generator(
        "generate.plc_loop_checks",
        &std::collections::BTreeMap::new(),
        "Checks",
    );
    d.frame();
    let report = d.app.wb.addons.sizing_report.clone().unwrap_or_default();
    assert!(report.contains("PT101 ("), "{report}");
}

#[test]
fn the_instrument_list_fills_the_loops_workspace() {
    let dir = tempfile::tempdir().unwrap();
    let mut d = Drive::new(&dir.path().join("untitled"));
    d.frame();
    let mut params = std::collections::BTreeMap::new();
    params.insert(
        "instruments".to_owned(),
        json!([{"tag": "PT101", "low": 0, "high": 10, "unit": "bar"}]),
    );
    d.app
        .run_generator("generate.plc_instruments", &params, "Instruments");
    d.frame();
    let first = d.app.instrument_index().entries[0].clone();
    assert_eq!((first.tag.as_str(), first.high), ("PT101", 10.0));
    d.app
        .run_generator("generate.plc_loops", &Default::default(), "Loops");
    assert_eq!(first.service, "");
    let mut loops = d.app.wb.addons.loops.take().unwrap();
    d.app.select_loop(&mut loops, "PT101");
    loops.draft.as_mut().unwrap().service = "Changed here".into();
    d.app.wb.addons.loops = Some(loops);
    d.frame();
    d.frame();
    let kept = d.app.instrument_index();
    assert_eq!(kept.entry("PT101").unwrap().service, "Changed here");
}

#[test]
fn empty_setpoint_and_junction_tables_take_the_loop_list() {
    let dir = tempfile::tempdir().unwrap();
    let mut d = Drive::new(&dir.path().join("untitled"));
    d.frame();
    let mut params = std::collections::BTreeMap::new();
    params.insert(
        "instruments".to_owned(),
        json!([{"tag": "PT101", "low": 0, "high": 10, "unit": "bar"}]),
    );
    d.app
        .run_generator("generate.plc_instruments", &params, "Instruments");
    d.frame();
    params.clear();
    params.insert(
        "setpoints".to_owned(),
        json!([{"tag": "PT101", "limit": "h", "value": 8, "hysteresis": 0.2}]),
    );
    d.app
        .run_generator("generate.plc_setpoints", &params, "Setpoints");
    d.frame();
    let mut index = d.app.instrument_index();
    assert_eq!(index.entry("PT101").unwrap().setpoints.len(), 1);
    index.entries[0].junction = "JB1".into();
    d.app.keep_instrument_index("test", &index);
    let none = std::collections::BTreeMap::new();
    d.app
        .run_generator("generate.plc_setpoints", &none, "Setpoints");
    d.frame();
    let report = d.app.wb.addons.sizing_report.take().unwrap_or_default();
    assert!(report.contains("1 setpoint:"), "{report}");
    d.app
        .run_generator("generate.plc_junction_boxes", &none, "Junction");
    d.frame();
    let report = d.app.wb.addons.sizing_report.take().unwrap_or_default();
    assert!(report.contains("1 devices"), "{report}");
    d.app
        .run_generator("generate.plc_loop_checks", &none, "Checks");
    d.frame();
    let report = d.app.wb.addons.sizing_report.take().unwrap_or_default();
    assert!(report.contains("PT101"), "{report}");
}

#[test]
fn a_refused_wizard_stays_open_and_names_the_bad_rows() {
    use super::super::content::row_is_named;
    let dir = tempfile::tempdir().unwrap();
    let mut d = Drive::new(&dir.path().join("untitled"));
    d.frame();
    let source = include_str!(
        "../../../../../../addons/plc-kit/pack/data/wizards/configure-analog-loops.wizard.toml"
    );
    let wizard = novo_addons::kit_content::wizard::Wizard::parse(
        source,
        novo_addons::kit_content::generators::GENERATORS,
    )
    .unwrap();
    let window = super::super::wizard_window::WizardWindow::new(
        "PLC kit".into(),
        "Loops".into(),
        wizard,
        Vec::new(),
        Vec::new(),
        &Default::default(),
    );
    let mut params = std::collections::BTreeMap::new();
    let rows = json!([{"name": "PT1"}, {"name": "PT1"}, {"name": "PT10"}]);
    params.insert("loops".to_owned(), rows.clone());
    d.app.submit_wizard(window, &params);
    d.frame();
    let window = d.app.wb.addons.wizard.as_ref().expect("still open");
    let why = window.refused.clone().expect("a reason");
    assert!(why.contains("PT1"), "{why}");
    let columns = &window
        .wizard
        .fields
        .iter()
        .find(|f| f.id == "loops")
        .expect("the loop table")
        .columns;
    assert!(row_is_named(&why, columns, 0, &rows[0]));
    assert!(!row_is_named(&why, columns, 2, &rows[2]), "PT10 is not PT1");
}

/// A 60-circuit board shown whole has rows of 18 mm breakers, whose enlarged tags move to the
/// side. None may end up under the grip that moves a rail.
#[test]
fn on_a_large_board_no_tag_is_painted_under_a_rail_grip() {
    use novo_core::Rail;
    let (mut d, _dir) = drive_with_building_kit();
    let mut params = house_params();
    params.insert(
        "rooms".to_owned(),
        json!([
            room("Lighting", "lighting", 600.0, 30),
            room("Sockets", "sockets", 2300.0, 30),
        ]),
    );
    d.app
        .run_generator("generate.board_from_room_list", &params, "Board wizard");
    d.app
        .run(&d.ctx.clone(), crate::actions::Action::ShowCabinet);
    for _ in 0..8 {
        d.frame();
    }
    let fitted = d.app.cabinet.view.viewport.zoom;
    let mut hidden = Vec::new();
    let mut tags = 0;
    for zoom in [fitted, fitted * 1.3, fitted * 1.8] {
        d.app.cabinet.view.viewport.zoom = zoom;
        for _ in 0..3 {
            d.frame();
        }
        let view = &d.app.cabinet.view;
        let zoom = f64::from(view.viewport.zoom);
        let doc = d.app.backend.document().unwrap();
        for r in doc.project().all::<Rail>() {
            let (l, t, rt, b) = crate::app::cabinet::rails::grip_of(r, (14.0 / zoom).max(8.0));
            let at = |x: f64, y: f64| {
                view.viewport
                    .world_to_screen(novo_canvas::vec2(x as f32, y as f32))
            };
            let (min, max) = (at(l, t), at(rt, b));
            for label in view.labels_drawn() {
                tags += 1;
                let across = label.bounds.max.x.min(max.x) - label.bounds.min.x.max(min.x);
                let down = label.bounds.max.y.min(max.y) - label.bounds.min.y.max(min.y);
                // A tag may graze the edge of a grip.
                if across > 2.0 && down > 2.0 {
                    hidden.push((zoom, r.y, label.bounds));
                }
            }
        }
    }
    assert!(tags > 0, "no tags were drawn");
    assert!(
        hidden.is_empty(),
        "fitted {fitted}: tags under a grip: {hidden:?}"
    );
}

/// PW-B-266: the project information pages of a configured crane print the answers, not dashes.
#[test]
fn a_configured_crane_fills_the_crane_fields_of_the_project_information() {
    let (mut d, _dir) = drive_with_crane_kit();
    let mut params = std::collections::BTreeMap::new();
    params.insert("capacity_kg".to_owned(), json!(8_000));
    params.insert("span_m".to_owned(), json!(15));
    params.insert("hoist_height_m".to_owned(), json!(10.5));
    d.app
        .run_generator("generate.crane_configured", &params, "Crane configurator");
    d.frame();
    assert_eq!(info_text(&d, "crane.swl_t").as_deref(), Some("8"));
    assert_eq!(info_text(&d, "crane.span_m").as_deref(), Some("15"));
    assert_eq!(info_text(&d, "crane.lift_m").as_deref(), Some("10.5"));
    let duty = info_text(&d, "crane.duty_class").unwrap_or_default();
    assert!(
        duty.starts_with('A') && duty.ends_with("(estimate)"),
        "{duty}"
    );
}

/// Undo and a wizard change the loop while it is selected: the window takes them over.
#[test]
fn the_selected_loop_follows_undo_and_the_wizard() {
    let dir = tempfile::tempdir().unwrap();
    let mut d = Drive::new(&dir.path().join("untitled"));
    d.frame();
    let mut params = std::collections::BTreeMap::new();
    params.insert(
        "instruments".to_owned(),
        json!([{"tag": "PT101", "low": 0, "high": 10, "unit": "bar"}]),
    );
    d.app
        .run_generator("generate.plc_instruments", &params, "Instruments");
    d.frame();
    d.app
        .run_generator("generate.plc_loops", &Default::default(), "Loops");
    d.app.wb.addons.loops.as_mut().unwrap().selected = Some("PT101".into());
    d.frame();
    let mut draft = d.app.instrument_index().entries[0].clone();
    draft.service = "Changed here".into();
    d.app.wb.addons.loops.as_mut().unwrap().draft = Some(draft);
    d.frame();
    d.app.backend.document_mut().unwrap().undo().unwrap();
    d.frame();
    d.frame();
    let service = |d: &Drive| d.app.instrument_index().entries[0].service.clone();
    assert_eq!(service(&d), "");
    params.clear();
    params.insert(
        "setpoints".to_owned(),
        json!([{"tag": "PT101", "limit": "h", "value": "8,5"}]),
    );
    d.app
        .run_generator("generate.plc_setpoints", &params, "Setpoints");
    d.frame();
    d.frame();
    assert_eq!(d.app.instrument_index().entries[0].setpoints[0].value, 8.5);
}

/// A figure with a comma is read, text that is no number is refused, and a refused list leaves
/// the open project's loop list alone.
#[test]
fn typed_figures_are_read_or_refused() {
    let dir = tempfile::tempdir().unwrap();
    let mut d = Drive::new(&dir.path().join("untitled"));
    d.frame();
    let mut params = std::collections::BTreeMap::new();
    params.insert("instruments".to_owned(), json!([{"tag": "PT101"}]));
    d.app
        .run_generator("generate.plc_instruments", &params, "Instruments");
    d.frame();
    params.insert(
        "instruments".to_owned(),
        json!([{"tag": "PT2"}, {"tag": "PT2"}]),
    );
    d.app
        .run_generator("generate.plc_instruments", &params, "Instruments");
    d.frame();
    assert!(d.app.instrument_index().entry("PT2").is_none());
    params.insert("instruments".to_owned(), json!([{"tag": "PT3"}]));
    params.insert(
        "scaling".to_owned(),
        json!([{"tag": "PT3", "alarm_high": "seven"}]),
    );
    d.app
        .run_generator("generate.plc_instruments", &params, "Instruments");
    d.frame();
    assert!(d.app.instrument_index().entry("PT3").is_none());
}

#[test]
fn what_was_typed_is_kept_when_another_loop_is_opened() {
    let dir = tempfile::tempdir().unwrap();
    let mut d = Drive::new(&dir.path().join("untitled"));
    d.frame();
    let params = std::collections::BTreeMap::from([(
        "instruments".to_owned(),
        json!([
            {"tag": "PT101", "low": 0, "high": 10, "unit": "bar"},
            {"tag": "TT102", "low": 0, "high": 100, "unit": "C"}
        ]),
    )]);
    d.app
        .run_generator("generate.plc_instruments", &params, "Instruments");
    d.app
        .run_generator("generate.plc_loops", &Default::default(), "Loops");
    let mut loops = d.app.wb.addons.loops.take().unwrap();
    d.app.select_loop(&mut loops, "PT101");
    loops.draft.as_mut().unwrap().service = "typed".into();
    d.app.select_loop(&mut loops, "TT102");
    let index = d.app.instrument_index();
    assert_eq!(index.entry("PT101").unwrap().service, "typed");
    assert_eq!(index.entry("TT102").unwrap().service, "");
    // a taken tag is not kept, the rest of what was typed is
    let draft = loops.draft.as_mut().unwrap();
    draft.tag = "PT101".into();
    draft.service = "level".into();
    d.app.select_loop(&mut loops, "PT101");
    let index = d.app.instrument_index();
    assert_eq!(index.entry("TT102").unwrap().service, "level");
}
