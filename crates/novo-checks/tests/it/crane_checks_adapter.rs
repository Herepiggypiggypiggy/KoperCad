//! The adapter: synthetic projects built from the reference cases, read into the check model.

use novo_checks::crane::adapter::from_project;
use novo_checks::crane::{Finding, Group, JunctionShape, Meets, Settings, Severity, run};
use novo_core::*;
use serde_json::Value as Json;

const CASES: &str = include_str!("../data/crane-reference-cases.json");

fn case(id: &str) -> Json {
    let all: Json = serde_json::from_str(CASES).unwrap();
    all["cases"]
        .as_array()
        .unwrap()
        .iter()
        .find(|c| c["id"] == id)
        .unwrap()
        .clone()
}

fn f(v: &Json) -> f64 {
    v.as_f64().unwrap()
}

fn tag(t: &str) -> DeviceTag {
    DeviceTag::parse(t).unwrap()
}

fn set(tx: &mut Tx<'_>, d: DeviceId, key: &str, v: impl Into<novo_core::Value>) {
    tx.set_property(d, key, Some(v.into())).unwrap();
}

/// A project with the electrical facts of one reference case, as the adapter expects them.
fn project_of(id: &str) -> Project {
    let c = case(id);
    let mut p = Project::default();
    p.transact("case", |tx| {
        tx.add_page("1")?;
        let unit = "u";
        let n = c["input"]["motor_count"].as_u64().unwrap();
        let role = c["input"]["role"].as_str().unwrap_or("bridge");
        for i in 1..=n {
            let m = tx.add_device(tag(&format!("-M{i}")), "")?;
            set(tx, m, "crane.kind", "motor");
            set(tx, m, "crane.unit", unit);
            set(tx, m, "crane.role", role);
            let fast = c["input"]
                .get("fast_a")
                .or(c["input"].get("rated_a"))
                .unwrap();
            set(tx, m, "crane.fast_a", f(fast));
            if let Some(s) = c["input"].get("slow_a") {
                set(tx, m, "crane.slow_a", f(s));
            }
            set(tx, m, "crane.rpm", 1400.0);
            set(tx, m, "crane.ed_percent", 40.0);
        }
        let b = &c["output"]
            .get("breaker")
            .or(c["output"].get("feed_breaker"))
            .unwrap();
        let q = tx.add_device(tag("-Q1"), "")?;
        set(tx, q, "crane.kind", "breaker");
        set(tx, q, "crane.rated_a", f(&b["rated_a"]));
        set(tx, q, "crane.range_min_a", f(&b["range_a"][0]));
        set(tx, q, "crane.range_max_a", f(&b["range_a"][1]));
        set(
            tx,
            q,
            "crane.setting_a",
            f(c["output"]
                .get("setting_a")
                .or(c["output"].get("feed_setting_a"))
                .unwrap()),
        );
        set(tx, q, "crane.shows_setting", true);
        set(tx, q, "crane.protects", format!("unit:{unit}"));
        let contactor = |tx: &mut Tx<'_>, name: &str, function: &str, ac3: f64| -> Result<()> {
            let k = tx.add_device(tag(name), "")?;
            set(tx, k, "crane.kind", "contactor");
            set(tx, k, "crane.unit", unit);
            set(tx, k, "crane.function", function);
            set(tx, k, "crane.ac3_a", ac3);
            Ok(())
        };
        match id {
            "T1" => {
                let a = f(&c["output"]["contactor_ac3_a"]);
                for (name, func) in [
                    ("-K1", "direction"),
                    ("-K2", "direction"),
                    ("-K3", "slow"),
                    ("-K4", "fast"),
                ] {
                    contactor(tx, name, func, a)?;
                }
            }
            "H1" => {
                for name in ["-K1", "-K2", "-K3"] {
                    contactor(tx, name, "large", 25.0)?;
                }
                contactor(tx, "-K4", "small", 12.0)?;
            }
            _ => {
                let i = tx.add_device(tag("-T1"), "")?;
                set(tx, i, "crane.kind", "inverter");
                set(tx, i, "crane.unit", unit);
                set(tx, i, "crane.output_a", f(&c["input"]["drive_output_a"]));
                set(tx, i, "crane.input_a", f(&c["input"]["drive_input_a"]));
                contactor(tx, "-K1", "line", f(&c["output"]["line_contactor_ac3_a"]))?;
            }
        }
        Ok(())
    })
    .unwrap();
    p
}

fn group_d(p: &Project) -> Vec<Finding> {
    run(&from_project(p), &Settings::default())
        .into_iter()
        .filter(|x| x.group == Group::D)
        .collect()
}

#[test]
fn reference_case_projects_pass_group_d() {
    for id in ["T1", "H1", "D1", "S1"] {
        let p = project_of(id);
        let m = from_project(&p);
        assert!(
            !m.motors.is_empty() && !m.breakers.is_empty() && !m.contactors.is_empty(),
            "{id} was not read"
        );
        assert_eq!(group_d(&p), vec![], "{id}");
    }
}

#[test]
fn a_changed_property_changes_the_finding() {
    let mut p = project_of("T1");
    let q = p.devices().find(|d| d.tag.to_string() == "-Q1").unwrap().id;
    p.transact("raise", |tx| {
        tx.set_property(q, "crane.setting_a", Some(novo_core::Value::Float(6.3)))
    })
    .unwrap();
    let ids: Vec<_> = group_d(&p).iter().map(|x| (x.check, x.severity)).collect();
    assert_eq!(ids, [("D01", Severity::Warning)]);
    // Text numbers with a decimal comma are read too.
    p.transact("comma", |tx| {
        tx.set_property(
            q,
            "crane.setting_a",
            Some(novo_core::Value::Text("5,2".into())),
        )
    })
    .unwrap();
    assert!(group_d(&p).is_empty());
    // A missing number is unknown, not zero: information, never an error.
    p.transact("clear", |tx| tx.set_property(q, "crane.setting_a", None))
        .unwrap();
    assert!(group_d(&p).iter().all(|x| x.severity != Severity::Error));
}

#[test]
fn unknown_motor_current_stays_unknown() {
    let mut p = project_of("D1");
    let m = p.devices().find(|d| d.tag.to_string() == "-M1").unwrap().id;
    p.transact("clear", |tx| tx.set_property(m, "crane.fast_a", None))
        .unwrap();
    let f = group_d(&p);
    assert!(
        !f.is_empty() && f.iter().all(|x| x.severity == Severity::Info),
        "{f:#?}"
    );
}

fn pin(name: &str, y: f64) -> Pin {
    Pin::new(name, 0.0, y)
}

/// Drawing facts: junction shapes, interruption points, open wire ends, unwired pins.
fn drawing() -> Project {
    let mut p = Project::default();
    p.transact("draw", |tx| {
        let p1 = tx.add_page("1")?;
        let p2 = tx.add_page("2")?;
        let at = |x, y| Placement::at(Point::new(x, y));
        let k1 = tx.add_device(tag("-K1"), "")?;
        let role = SymbolRole::Device {
            device: k1,
            main: true,
        };
        let coil = tx.place_symbol(
            p1,
            "iec/coils/relay",
            at(10.0, 10.0),
            vec![pin("A1", 0.0), pin("A2", 16.0)],
            role,
        )?;
        let ip1 = tx.place_symbol(
            p1,
            "iec/connectivity/interruption",
            at(40.0, 10.0),
            vec![pin("1", 0.0)],
            SymbolRole::Interruption {
                name: "=F1+L1-S1".into(),
            },
        )?;
        let ip2 = tx.place_symbol(
            p2,
            "iec/connectivity/interruption",
            at(40.0, 10.0),
            vec![pin("1", 0.0)],
            SymbolRole::Interruption {
                name: "=F1+L1-S1".into(),
            },
        )?;
        let lone = tx.place_symbol(
            p2,
            "iec/connectivity/interruption",
            at(60.0, 10.0),
            vec![pin("1", 0.0)],
            SymbolRole::Interruption { name: "S9".into() },
        )?;
        let _ = lone;
        let j = tx.add_junction(p1, Point::new(25.0, 10.0))?;
        tx.connect(Endpoint::pin(coil, 0), Endpoint::junction(j))?;
        tx.connect(Endpoint::junction(j), Endpoint::pin(ip1, 0))?;
        // The junction's third wire ends in the air: a T that leaves a stub.
        tx.connect(
            Endpoint::junction(j),
            Endpoint::Free {
                at: Point::new(25.0, 30.0),
            },
        )?;
        tx.connect(
            Endpoint::pin(ip2, 0),
            Endpoint::Free {
                at: Point::new(40.0, 30.0),
            },
        )?;
        Ok(())
    })
    .unwrap();
    p
}

#[test]
fn drawing_facts_are_read_and_checked() {
    let p = drawing();
    let m = from_project(&p);
    assert_eq!(m.pages.len(), 2);
    assert_eq!(m.junctions.len(), 1);
    assert_eq!(m.junctions[0].shape, JunctionShape::Tee);
    assert!(m.junctions[0].sides.contains(&Meets::Nothing));
    assert_eq!(m.interruption_points.len(), 3);
    assert!(
        m.interruption_points
            .iter()
            .any(|i| i.function == "=F1" && i.location == "+L1" && i.name == "S1")
    );
    assert_eq!(m.wire_ends.len(), 2);
    let found = run(&m, &Settings::default());
    let has = |id: &str| found.iter().any(|f| f.check == id);
    assert!(has("B01"), "T stub");
    assert!(has("B06"), "S9 has no partner");
    assert!(has("B08"), "S9 is not an explicit name");
    assert!(has("C03"), "wire ends in the air");
    assert!(has("C01"), "coil pin A2 has no wire");
    assert!(has("C04"), "coil without contacts");
    assert!(
        !found.iter().any(|f| f.check == "B09"),
        "the pair spans two pages"
    );
    // The coil pin that has a wire is not reported.
    assert!(
        !found
            .iter()
            .any(|f| f.check == "C01" && f.subject.contains("A1"))
    );
}

#[test]
fn relays_plugs_terminals_and_cables_are_read() {
    let mut p = Project::default();
    p.transact("build", |tx| {
        let page = tx.add_page("1")?;
        let at = |x, y| Placement::at(Point::new(x, y));
        let k = tx.add_device(tag("-K1"), "")?;
        let role = |main| SymbolRole::Device { device: k, main };
        tx.place_symbol(
            page,
            "iec/coils/relay",
            at(0.0, 0.0),
            vec![pin("A1", 0.0), pin("A2", 16.0)],
            role(true),
        )?;
        tx.place_symbol(
            page,
            "iec/contacts/no",
            at(20.0, 0.0),
            vec![pin("13", 0.0), pin("14", 16.0)],
            role(false),
        )?;
        // Drawn as NC but numbered as NO.
        tx.place_symbol(
            page,
            "iec/contacts/nc",
            at(40.0, 0.0),
            vec![pin("23", 0.0), pin("24", 16.0)],
            role(false),
        )?;
        let x = tx.add_device_of_kind(tag("-X1"), "", DeviceKind::TerminalStrip)?;
        let t1 = tx.add_terminal(x, "1")?;
        tx.place_symbol(
            page,
            "iec/terminals/terminal",
            at(60.0, 0.0),
            vec![pin("1", 0.0), pin("2", 8.0)],
            SymbolRole::Terminal {
                terminals: vec![t1],
            },
        )?;
        let plug = tx.add_device_of_kind(tag("-X5"), "", DeviceKind::Connector)?;
        tx.place_symbol(
            page,
            "iec/connectors/plug",
            at(80.0, 0.0),
            vec![pin("1", 0.0)],
            SymbolRole::Device {
                device: plug,
                main: true,
            },
        )?;
        tx.add_cable(tag("-W1"), vec![CableCore::new("1"), CableCore::new("2")])?;
        Ok(())
    })
    .unwrap();
    let m = from_project(&p);
    assert_eq!(m.relays.len(), 1);
    assert!(m.relays[0].coil_drawn);
    assert_eq!(
        m.relays[0]
            .contacts
            .iter()
            .map(|c| c.number.as_str())
            .collect::<Vec<_>>(),
        ["13-14", "23-24"]
    );
    assert_eq!(m.terminals.len(), 1);
    assert_eq!(m.plug_pins.len(), 1);
    assert_eq!(m.cable_cores[0].declared_cores, 2);
    let found = run(&m, &Settings::default());
    let hit = |id: &str| found.iter().filter(|f| f.check == id).count();
    assert_eq!(hit("C05"), 1, "{found:#?}");
    assert_eq!(hit("C02"), 1, "unwired terminal");
    assert_eq!(hit("C13"), 0);
}

#[test]
fn page_facts_come_from_pages_and_marker_texts() {
    let mut p = Project::default();
    p.transact("pages", |tx| {
        let a = tx.add_page("1")?;
        tx.add_page("A")?;
        tx.update::<Page>(a, |pg| pg.title = "Supply".into())?;
        let t = tx.add_text(
            a,
            TextContent::Literal {
                text: "cable".into(),
            },
            TextPlacement::default(),
            None,
        )?;
        tx.set_property(
            t,
            "crane.guide",
            Some(novo_core::Value::Text("cable".into())),
        )?;
        let u = tx.add_text(
            a,
            TextContent::Literal {
                text: "A B C".into(),
            },
            TextPlacement::default(),
            None,
        )?;
        tx.set_property(u, "crane.column_titles", Some(novo_core::Value::Bool(true)))?;
        Ok(())
    })
    .unwrap();
    let m = from_project(&p);
    assert_eq!(m.pages[0].number, 1);
    assert_eq!(m.pages[0].title, "Supply");
    assert_eq!(m.pages[0].height_guides, ["cable"]);
    assert!(m.pages[0].has_column_titles);
    // A page name that is not a number falls back to its position.
    assert_eq!(m.pages[1].number, 2);
    assert!(!m.pages[1].has_column_titles);
}

#[test]
fn the_adapter_is_deterministic_and_documents_what_it_leaves_empty() {
    let p = drawing();
    assert_eq!(from_project(&p), from_project(&p));
    let m = from_project(&p);
    assert!(m.export.is_none() && m.safety_relays.is_empty() && m.documentation.is_none());
    assert!(novo_checks::crane::adapter::UNFILLED.is_empty());
    assert!(
        novo_checks::crane::adapter::KEYS
            .iter()
            .any(|(k, _)| k.starts_with("crane.kind"))
    );
}

#[test]
fn the_exchange_file_comes_from_the_exporter_and_feeds_group_a() {
    use novo_checks::crane::adapter::{Extras, from_project_with};
    use novo_checks::crane::{ExportFile, ExportObject, ObjectKind, Settings, run};
    let p = drawing();
    assert!(from_project(&p).export.is_none());
    let obj = |id| ExportObject {
        id,
        kind: ObjectKind::Device,
        page: None,
        at: None,
        symbol: None,
    };
    let extras = Extras {
        export: Some(ExportFile {
            file_name: "crane.xml".into(),
            objects: vec![obj(7), obj(7)],
            ..ExportFile::default()
        }),
        ..Extras::default()
    };
    let m = from_project_with(&p, &extras);
    assert!(m.export.is_some());
    let f = run(&m, &Settings::default());
    assert_eq!(f.iter().filter(|x| x.check == "A01").count(), 1);
}

#[test]
fn a_breaker_with_auxiliary_contacts_and_a_brake_coil_are_not_relays() {
    let p = drawing_with_non_relays();
    let m = from_project(&p);
    assert!(m.relays.is_empty(), "{:?}", m.relays);
    let f = novo_checks::crane::run(&m, &novo_checks::crane::Settings::default());
    assert!(f.iter().all(|x| x.check != "C04"));
}

fn drawing_with_non_relays() -> Project {
    let mut p = Project::default();
    p.transact("build", |tx| {
        let page = tx.add_page("1")?;
        let pin = |n: &str, y: f64| Pin::new(n, 0.0, y);
        let q = tx.add_device_of_kind(tag("-Q1"), "", DeviceKind::General)?;
        let role = |d| SymbolRole::Device {
            device: d,
            main: false,
        };
        tx.place_symbol(
            page,
            "iec/protection/motor_protection_breaker",
            Placement::at(Point::new(10.0, 10.0)),
            vec![pin("1", 0.0), pin("2", 8.0)],
            role(q),
        )?;
        tx.place_symbol(
            page,
            "iec/contacts/no",
            Placement::at(Point::new(40.0, 10.0)),
            vec![pin("13", 0.0), pin("14", 8.0)],
            role(q),
        )?;
        // A hand-operated main switch has poles and no coil.
        let sw = tx.add_device_of_kind(tag("-Q9"), "", DeviceKind::General)?;
        tx.place_symbol(
            page,
            "iec/switches/main_switch_3p",
            Placement::at(Point::new(100.0, 10.0)),
            vec![pin("1", 0.0), pin("2", 8.0)],
            role(sw),
        )?;
        let y = tx.add_device_of_kind(tag("-Y1"), "", DeviceKind::General)?;
        tx.place_symbol(
            page,
            "iec/coils/brake",
            Placement::at(Point::new(70.0, 10.0)),
            vec![pin("A1", 0.0), pin("A2", 8.0)],
            role(y),
        )?;
        Ok(())
    })
    .unwrap();
    p
}
