//! Groups F (naming), G (parts), H (documentation), I (checklist) and J (export lessons).

use novo_checks::crane::*;

fn rule() -> LetterPageColumn {
    LetterPageColumn {
        letters: vec!["K".into(), "Q".into(), "M".into()],
        columns: 12,
        separator: ".".into(),
        duplicate_start: 1,
        cable_prefix: "-W".into(),
        strip_prefixes: vec!["-X".into(), "-T".into()],
    }
}

fn run_ctx(m: &Model) -> Vec<Finding> {
    let r = rule();
    run_with(m, &Settings::default(), &Context { rule: Some(&r) })
}

fn ids(f: &[Finding]) -> Vec<&'static str> {
    f.iter().map(|x| x.check).collect()
}

fn dev(tag: &str, letters: &str, page: u32, column: u32) -> Tagged {
    Tagged {
        tag: tag.into(),
        class: DeviceClass::Device,
        letters: letters.into(),
        page,
        column,
        function_code: "=F1".into(),
        displayed_tag: Some(tag.trim_start_matches('-').into()),
        type_text: "RELAY-4".into(),
        article: Some("A-100".into()),
        in_cabinet: true,
        part_type: Some("RELAY-4".into()),
        part_preferred: Some(true),
        part_coil_voltage: Some(48.0),
        control_voltage: Some(48.0),
    }
}

fn good() -> Model {
    Model {
        tagged: vec![
            dev("-K03b", "K", 3, 2),
            dev("-K03b.1", "K", 3, 2),
            dev("-Q05a", "Q", 5, 1),
        ],
        plug_numbers: vec![PlugNumbers {
            connection: "crab".into(),
            plug: "-X7".into(),
            socket: "-X7".into(),
        }],
        cable_names: vec!["-WM01".into()],
        strip_names: vec!["-X1".into(), "-T2".into()],
        structure: Some(StructureUse {
            standard: vec!["=SUP".into(), "=CTL".into()],
            table: vec!["=SUP".into(), "=CTL".into()],
            used: vec!["=SUP".into()],
        }),
        documentation: Some(Documentation {
            open_points_page: true,
            generated_stamp_left: false,
            report_pages: [
                "Contents",
                "Terminal diagram",
                "Cable overview",
                "Parts list",
                "Device list",
                "Plug overview",
            ]
            .map(String::from)
            .to_vec(),
            design_report_present: true,
            lists_present: true,
        }),
        pages: vec![Page {
            number: 1,
            has_column_titles: true,
            height_guides: Settings::default().b.required_height_guides,
            ..Page::default()
        }],
        ..Model::default()
    }
}

#[test]
fn clean_model_has_no_findings() {
    assert_eq!(run_ctx(&good()), vec![]);
    // Without the profile's rule, F01 and H02 are silent but nothing else changes.
    assert_eq!(run(&good(), &Settings::default()), vec![]);
}

#[test]
fn each_check_fires() {
    type Mutation = Box<dyn Fn(&mut Model)>;
    let cases: Vec<(&str, Severity, Mutation)> = vec![
        (
            "F01",
            Severity::Warning,
            Box::new(|m| {
                m.tagged[2].tag = "-Q05b".into();
                m.tagged[2].displayed_tag = Some("Q05b".into());
            }),
        ),
        (
            "F02",
            Severity::Warning,
            Box::new(|m| {
                let mut x = dev("-K03b", "", 9, 2);
                x.class = DeviceClass::Cable;
                x.type_text = "RELAY-2".into();
                x.part_type = Some("RELAY-2".into());
                m.tagged.push(x);
            }),
        ),
        (
            "F03",
            Severity::Info,
            Box::new(|m| {
                let mut x = dev("=F2-Q05a", "Q", 5, 1);
                x.function_code = "=F2".into();
                x.displayed_tag = Some("Q05a".into());
                m.tagged.push(x);
            }),
        ),
        (
            "F04",
            Severity::Warning,
            Box::new(|m| m.tagged[2].displayed_tag = Some("Q05b".into())),
        ),
        (
            "F05",
            Severity::Warning,
            Box::new(|m| m.plug_numbers[0].socket = "-X8".into()),
        ),
        (
            "G01",
            Severity::Warning,
            Box::new(|m| m.tagged[2].part_type = None),
        ),
        (
            "G02",
            Severity::Warning,
            Box::new(|m| m.tagged[2].type_text = "RELAY-9".into()),
        ),
        (
            "G03",
            Severity::Warning,
            Box::new(|m| m.tagged[2].part_coil_voltage = Some(24.0)),
        ),
        (
            "G04",
            Severity::Info,
            Box::new(|m| m.tagged[2].part_preferred = Some(false)),
        ),
        (
            "H01",
            Severity::Warning,
            Box::new(|m| {
                let s = m.structure.as_mut().unwrap();
                s.standard.push("=XYZ".into());
                s.used.push("=XYZ".into());
            }),
        ),
        (
            "H02",
            Severity::Warning,
            Box::new(|m| m.cable_names.push("-W".into())),
        ),
        (
            "H03",
            Severity::Warning,
            Box::new(|m| m.pages[0].has_column_titles = false),
        ),
        (
            "H04",
            Severity::Warning,
            Box::new(|m| m.documentation.as_mut().unwrap().open_points_page = false),
        ),
        (
            "H05",
            Severity::Warning,
            Box::new(|m| m.documentation.as_mut().unwrap().generated_stamp_left = true),
        ),
        (
            "H06",
            Severity::Warning,
            Box::new(|m| {
                m.documentation
                    .as_mut()
                    .unwrap()
                    .report_pages
                    .pop()
                    .map(drop)
                    .unwrap_or(())
            }),
        ),
        (
            "H07",
            Severity::Warning,
            Box::new(|m| m.documentation.as_mut().unwrap().design_report_present = false),
        ),
    ];
    for (id, sev, mutate) in cases {
        let mut m = good();
        mutate(&mut m);
        let f = run_ctx(&m);
        let hits: Vec<&Finding> = f.iter().filter(|x| x.check == id).collect();
        assert_eq!(hits.len(), 1, "{id}: {f:#?}");
        assert_eq!(hits[0].severity, sev, "{id}");
        // A second device with the same short tag in the same column also breaks the naming rule.
        let allowed = if id == "F03" { 2 } else { 1 };
        assert_eq!(f.len(), allowed, "{id} also caused {f:#?}");
    }
}

#[test]
fn naming_rule_edge_cases() {
    // Unknown letters and columns cannot be named.
    let mut m = good();
    m.tagged.push(dev("-Z01a", "Z", 1, 1));
    m.tagged.push(dev("-K01z", "K", 1, 13));
    m.tagged.push(dev("-K01a", "K", 1, 0));
    let f = run_ctx(&m);
    assert_eq!(ids(&f), ["F01", "F01", "F01"]);
    // Terminal strips, cables and interruption points are exempt from F01 and from F03.
    let mut m = good();
    for class in [
        DeviceClass::TerminalStrip,
        DeviceClass::Cable,
        DeviceClass::InterruptionPoint,
    ] {
        let mut x = dev("-X1", "", 1, 1);
        x.class = class;
        m.tagged.push(x);
    }
    assert!(run_ctx(&m).is_empty());
    // Second and third devices in one column count up.
    let mut m = good();
    m.tagged.push(dev("-K03b.2", "K", 3, 2));
    assert!(run_ctx(&m).is_empty());
    m.tagged[3].tag = "-K03b.3".into();
    m.tagged[3].displayed_tag = Some("K03b.3".into());
    assert_eq!(ids(&run_ctx(&m)), ["F01"]);
}

#[test]
fn parts_edge_cases() {
    // A device outside the cabinet needs no part; a missing coil voltage is not a mismatch.
    let mut m = good();
    m.tagged[2].in_cabinet = false;
    m.tagged[2].part_type = None;
    m.tagged[1].part_coil_voltage = None;
    assert!(run_ctx(&m).is_empty());
    // Type text comparison ignores case and padding.
    m.tagged[0].type_text = " relay-4 ".into();
    assert!(run_ctx(&m).is_empty());
}

#[test]
fn structure_codes_are_checked_both_ways() {
    let mut m = good();
    let s = m.structure.as_mut().unwrap();
    s.table.clear();
    s.used = vec!["=SUP".into(), "=NEW".into()];
    let f = run_ctx(&m);
    // =SUP: missing from the table. =NEW: not standard and missing from the table.
    assert_eq!(ids(&f), ["H01", "H01", "H01"]);
}

#[test]
fn documentation_lists_each_missing_report() {
    let mut m = good();
    m.documentation.as_mut().unwrap().report_pages = vec!["CONTENTS".into()];
    assert_eq!(run_ctx(&m).iter().filter(|f| f.check == "H06").count(), 5);
    // Report pages are matched without regard to case; only schematic pages need column titles.
    m.pages[0].kind = PageKind::Report;
    m.pages[0].has_column_titles = false;
    assert!(run_ctx(&m).iter().all(|f| f.check != "H03"));
}

#[test]
fn checklist_and_lessons() {
    assert_eq!(CHECKLIST.len(), 19);
    let ids: std::collections::BTreeSet<_> = CHECKLIST.iter().map(|i| i.id).collect();
    assert_eq!(ids.len(), 19);
    assert_eq!(checklist(true).len(), 19);
    let single = checklist(false);
    assert_eq!(single.len(), 18);
    assert!(single.iter().all(|i| !i.two_cranes_only));
    let md = checklist_markdown(false);
    assert!(md.starts_with("## Commissioning checklist"));
    assert!(md.contains("- [ ] I11 E-stop walked through on paper"));
    assert!(!md.contains("facing"));

    assert_eq!(LESSONS.len(), 11);
    for (i, l) in LESSONS.iter().enumerate() {
        assert_eq!(usize::from(l.number), i + 1);
        for id in l.detected_by {
            assert!(
                def(id).is_some(),
                "lesson {} names unknown check {id}",
                l.number
            );
        }
    }
}

#[test]
fn every_catalogue_group_has_checks_and_ids_match() {
    for g in [
        Group::A,
        Group::B,
        Group::C,
        Group::D,
        Group::E,
        Group::F,
        Group::G,
        Group::H,
    ] {
        let n = CATALOGUE.iter().filter(|d| d.group == g).count();
        assert!(n >= 4, "group {} has {n} checks", g.letter());
    }
    assert_eq!(CATALOGUE.len(), 11 + 11 + 18 + 12 + 7 + 5 + 4 + 7);
}
