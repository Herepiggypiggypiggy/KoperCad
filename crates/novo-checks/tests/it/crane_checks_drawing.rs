//! Groups A (exchange file) and B (drawing rules): a clean fixture and one mutation per check.

use std::collections::BTreeSet;

use novo_checks::crane::*;

fn run_all(m: &Model) -> Vec<Finding> {
    run(m, &Settings::default())
}

fn ids(f: &[Finding]) -> Vec<&'static str> {
    f.iter().map(|x| x.check).collect()
}

fn obj(id: u64, kind: ObjectKind, page: u32, at: Pos) -> ExportObject {
    ExportObject {
        id,
        kind,
        page: Some(page),
        at: Some(at),
        symbol: None,
    }
}

fn good_file() -> ExportFile {
    ExportFile {
        file_name: "project.pxf".into(),
        objects: vec![
            ExportObject {
                symbol: Some("coil".into()),
                ..obj(1, ObjectKind::Device, 1, (1000, 2000))
            },
            obj(2, ObjectKind::Junction, 1, (3000, 2000)),
            obj(3, ObjectKind::InterruptionPoint, 1, (5000, 2000)),
            ExportObject {
                id: 4,
                kind: ObjectKind::Core,
                page: None,
                at: None,
                symbol: None,
            },
        ],
        texts: vec![ExportText {
            owner: 1,
            lang: "en".into(),
            text: "Hoist".into(),
        }],
        library_symbols: Some(BTreeSet::from(["coil".to_owned()])),
        pages: vec![
            ExportPage {
                number: 1,
                title: "Supply".into(),
                size: Some((42000, 29700)),
            },
            ExportPage {
                number: 2,
                title: "Hoist".into(),
                size: Some((42000, 29700)),
            },
        ],
        project_fields: vec![
            ProjectField {
                name: "title".into(),
                value: "Crane 5 t".into(),
            },
            ProjectField {
                name: "drawn by".into(),
                value: "A. Example".into(),
            },
        ],
        revision_line: "A first issue".into(),
    }
}

fn with_file(f: ExportFile) -> Model {
    Model {
        export: Some(f),
        ..Model::default()
    }
}

#[test]
fn clean_export_has_no_findings() {
    assert!(run_all(&with_file(good_file())).is_empty());
    // A model without an export file does not run group A.
    assert!(run_all(&Model::default()).is_empty());
}

#[test]
fn each_export_check_fires() {
    type Mutation = Box<dyn Fn(&mut ExportFile)>;
    let cases: Vec<(&str, Mutation)> = vec![
        (
            "A01",
            Box::new(|f| f.objects.push(obj(2, ObjectKind::Core, 1, (9000, 9000)))),
        ),
        (
            "A02",
            Box::new(|f| {
                f.texts.push(ExportText {
                    owner: 1,
                    lang: "de".into(),
                    text: "  ".into(),
                })
            }),
        ),
        (
            "A03",
            Box::new(|f| f.objects[0].symbol = Some("coil_new".into())),
        ),
        ("A04", Box::new(|f| f.texts[0].text = "Hoist; slow".into())),
        ("A05", Box::new(|f| f.pages[1].number = 4)),
        (
            "A06",
            Box::new(|f| f.project_fields[0].value = "<customer>".into()),
        ),
        ("A07", Box::new(|f| f.revision_line.clear())),
        ("A08", Box::new(|f| f.pages[0].title = String::new())),
        ("A09", Box::new(|f| f.objects[1].at = Some((90000, 10)))),
        (
            "A10",
            Box::new(|f| f.objects.push(obj(9, ObjectKind::Symbol, 1, (1000, 2000)))),
        ),
        ("A11", Box::new(|f| f.file_name = "project.".into())),
    ];
    for (id, mutate) in cases {
        let mut f = good_file();
        mutate(&mut f);
        let found = run_all(&with_file(f));
        assert_eq!(ids(&found), [id], "{id}: {found:#?}");
    }
}

#[test]
fn export_edge_cases() {
    // A dash is the accepted way to write an empty text.
    let mut f = good_file();
    f.texts.push(ExportText {
        owner: 1,
        lang: "de".into(),
        text: "-".into(),
    });
    assert!(run_all(&with_file(f)).is_empty());
    // Duplicate page numbers and a gap are two findings; page 1 missing is not a gap rule.
    let mut f = good_file();
    f.pages = vec![
        ExportPage {
            number: 2,
            title: "a".into(),
            size: None,
        },
        ExportPage {
            number: 2,
            title: "b".into(),
            size: None,
        },
        ExportPage {
            number: 5,
            title: "c".into(),
            size: None,
        },
    ];
    assert_eq!(ids(&run_all(&with_file(f))), ["A05", "A05"]);
    // No library available: A03 stays quiet.
    let mut f = good_file();
    f.library_symbols = None;
    f.objects[0].symbol = Some("anything".into());
    assert!(run_all(&with_file(f)).is_empty());
    // An id used three times is one finding; a symbol not on any page is reported.
    let mut f = good_file();
    f.objects.push(obj(1, ObjectKind::Core, 1, (0, 0)));
    f.objects.push(obj(1, ObjectKind::Junction, 1, (1, 1)));
    f.objects.push(ExportObject {
        id: 7,
        kind: ObjectKind::Symbol,
        page: None,
        at: None,
        symbol: None,
    });
    assert_eq!(ids(&run_all(&with_file(f))), ["A01", "A09"]);
    // A placeholder marker from the rules file is matched case-insensitively.
    let mut f = good_file();
    f.project_fields[1].value = "TODO".into();
    assert_eq!(ids(&run_all(&with_file(f))), ["A06"]);
    // An empty field is reported too.
    let mut f = good_file();
    f.project_fields[1].value.clear();
    assert_eq!(ids(&run_all(&with_file(f))), ["A06"]);
}

// ------------------------------------------------------------------ B

fn guides() -> Vec<String> {
    Settings::default().b.required_height_guides
}

fn page(n: u32, code: &str) -> Page {
    Page {
        number: n,
        title: format!("Page {n}"),
        kind: PageKind::Schematic,
        function_code: code.into(),
        height_guides: guides(),
        has_column_titles: true,
        has_explanation: false,
        frame: Some(Rect {
            x0: 0,
            y0: 0,
            x1: 42000,
            y1: 29700,
        }),
        texts: vec![PlacedText {
            text: "ok".into(),
            rect: Rect {
                x0: 100,
                y0: 100,
                x1: 900,
                y1: 300,
            },
        }],
    }
}

fn point(n: &str, page: u32) -> InterruptionPoint {
    InterruptionPoint {
        id: u64::from(page) * 100,
        page,
        function: "=F1".into(),
        location: "+L1".into(),
        name: n.into(),
        connected: true,
    }
}

fn point_id(mut p: InterruptionPoint, id: u64) -> InterruptionPoint {
    p.id = id;
    p
}

fn good_drawing() -> Model {
    Model {
        pages: vec![page(1, "=F1"), page(2, "=F1")],
        junctions: vec![
            Junction {
                id: 1,
                page: 1,
                shape: JunctionShape::Corner,
                sides: vec![Meets::Symbol, Meets::Junction],
                line_continues: false,
            },
            Junction {
                id: 2,
                page: 1,
                shape: JunctionShape::Tee,
                sides: vec![Meets::Symbol, Meets::Junction, Meets::InterruptionPoint],
                line_continues: false,
            },
        ],
        interruption_points: vec![point("S1", 1), point("S1", 2)],
        ..Model::default()
    }
}

#[test]
fn clean_drawing_has_no_findings() {
    assert_eq!(run_all(&good_drawing()), vec![]);
}

#[test]
fn junction_rules() {
    let mut m = good_drawing();
    m.junctions[1].sides[1] = Meets::Nothing;
    let f = run_all(&m);
    assert_eq!(ids(&f), ["B01"]);
    assert!(f[0].message.contains("stub"), "{}", f[0].message);
    let mut m = good_drawing();
    m.junctions[0].sides[0] = Meets::Nothing;
    assert_eq!(ids(&run_all(&m)), ["B01"]);
    // A corner on a rail that continues cuts the rail.
    let mut m = good_drawing();
    m.junctions[0].line_continues = true;
    assert!(run_all(&m)[0].message.contains("cuts the line"));
    // A T on a continuing line is fine, and a wrong side count is reported.
    let mut m = good_drawing();
    m.junctions[1].line_continues = true;
    assert!(run_all(&m).is_empty());
    m.junctions[1].sides.pop();
    assert_eq!(ids(&run_all(&m)), ["B01"]);
}

fn fp(id: u64, at: Pos, dir: Dir, wired: bool) -> FacingPoint {
    FacingPoint {
        id,
        label: String::new(),
        page: 1,
        at,
        dir,
        wired,
    }
}

#[test]
fn auto_connect_needs_facing_clear_and_unwired() {
    let mut m = good_drawing();
    m.facing_points = vec![
        fp(1, (1000, 1000), Dir::Right, false),
        fp(2, (5000, 1000), Dir::Left, false),
    ];
    let f = run_all(&m);
    assert_eq!(ids(&f), ["B02"]);
    assert!(f[0].message.contains("40.0 mm"), "{}", f[0].message);
    // Both drawn with a wire: deliberate.
    m.facing_points[0].wired = true;
    m.facing_points[1].wired = true;
    assert!(run_all(&m).is_empty());
    // Not facing each other.
    m.facing_points = vec![
        fp(1, (1000, 1000), Dir::Right, false),
        fp(2, (5000, 1000), Dir::Right, false),
    ];
    assert!(run_all(&m).is_empty());
    // Vertical pair, with a blocker between: no connection. Without: connection.
    m.facing_points = vec![
        fp(1, (1000, 1000), Dir::Down, false),
        fp(2, (1000, 4000), Dir::Up, false),
    ];
    assert_eq!(ids(&run_all(&m)), ["B02"]);
    m.blockers = vec![Blocker {
        page: 1,
        rect: Rect {
            x0: 500,
            y0: 2000,
            x1: 1500,
            y1: 3000,
        },
    }];
    assert!(run_all(&m).is_empty());
    // Another point between them also stops it; points on different pages never connect.
    m.blockers.clear();
    m.facing_points.push(fp(3, (1000, 2000), Dir::Left, true));
    assert!(run_all(&m).is_empty());
    m.facing_points.pop();
    m.facing_points[1].page = 2;
    assert!(run_all(&m).is_empty());
}

#[test]
fn stacked_terminals_only_error_with_drawn_field_device() {
    let mut m = good_drawing();
    let st = |cores| StackedTerminals {
        strip: "-X1".into(),
        upper: "1".into(),
        lower: "2".into(),
        page: 1,
        nothing_between: true,
        field_device_cores_drawn: cores,
    };
    m.stacked_terminals = vec![st(false)];
    assert!(run_all(&m).is_empty());
    m.stacked_terminals = vec![st(true)];
    assert_eq!(ids(&run_all(&m)), ["B03"]);
    m.stacked_terminals[0].nothing_between = false;
    assert!(run_all(&m).is_empty());
}

#[test]
fn height_index_and_frame_texts() {
    let mut m = good_drawing();
    m.pages[1].height_guides.truncate(3);
    let f = run_all(&m);
    assert_eq!(ids(&f), ["B04"]);
    assert!(f[0].message.contains("cable"), "{}", f[0].message);
    // Only schematic pages need the index.
    m.pages[1].kind = PageKind::Report;
    assert!(run_all(&m).is_empty());
    m.pages[0].texts.push(PlacedText {
        text: "stray".into(),
        rect: Rect {
            x0: 41000,
            y0: 100,
            x1: 43000,
            y1: 300,
        },
    });
    let f = run_all(&m);
    assert_eq!(ids(&f), ["B11"]);
    assert_eq!(f[0].severity, Severity::Info);
}

#[test]
fn displayed_tag_with_foreign_function_code() {
    let mut m = good_drawing();
    let tag = |code: &str, shown: &str| DisplayedTag {
        page: 1,
        device_tag: "-K5".into(),
        device_function: code.into(),
        displayed: shown.into(),
    };
    m.displayed_tags = vec![tag("", "-K5"), tag("=F1", "-K5"), tag("=F2", "=F2-K5")];
    assert!(run_all(&m).is_empty());
    m.displayed_tags = vec![tag("=F2", "-K5")];
    assert_eq!(ids(&run_all(&m)), ["B05"]);
}

#[test]
fn interruption_point_rules() {
    // Unpaired.
    let mut m = good_drawing();
    m.interruption_points.push(point_id(point("S2", 1), 11));
    assert_eq!(ids(&run_all(&m)), ["B06"]);
    // Same name but another location: reported with the near miss named.
    let mut m = good_drawing();
    let mut other = point("S1", 2);
    other.location = "+L2".into();
    m.interruption_points = vec![point("S1", 1), other];
    let f = run_all(&m);
    assert_eq!(ids(&f), ["B06", "B06"]);
    assert!(
        f[0].message.contains("different function or location"),
        "{}",
        f[0].message
    );
    // Not connected on its page.
    let mut m = good_drawing();
    m.interruption_points[0].connected = false;
    assert_eq!(ids(&run_all(&m)), ["B07"]);
    // Implicit function or location.
    let mut m = good_drawing();
    m.interruption_points[0].function.clear();
    m.interruption_points[1].function.clear();
    assert_eq!(ids(&run_all(&m)), ["B08", "B08"]);
    // Pair on one page.
    let mut m = good_drawing();
    m.interruption_points = vec![point_id(point("S1", 1), 1), point_id(point("S1", 1), 2)];
    assert_eq!(ids(&run_all(&m)), ["B09"]);
    // Three points of one name on three pages: a deliberate fan-out, no finding.
    let mut m = good_drawing();
    m.interruption_points.push(point_id(point("S1", 3), 3));
    assert!(run_all(&m).is_empty(), "{:?}", run_all(&m));
    // The third on a page that already has one is a leftover.
    let mut m = good_drawing();
    m.interruption_points.push(point_id(point("S1", 2), 3));
    assert_eq!(ids(&run_all(&m)), ["B06"]);
    // The allowance can be turned off.
    let mut m = good_drawing();
    m.interruption_points.push(point_id(point("S1", 3), 3));
    let mut st = Settings::default();
    st.b.fan_out_min = 0;
    assert_eq!(ids(&run(&m, &st)), ["B06"]);
}

#[test]
fn crossings_are_information_per_page() {
    let mut m = good_drawing();
    let c = |junction| Crossing {
        page: 1,
        a: "w1".into(),
        b: "w2".into(),
        junction,
    };
    m.crossings = vec![c(false), c(false), c(true)];
    let f = run_all(&m);
    assert_eq!(ids(&f), ["B10"]);
    assert!(f[0].message.starts_with("2 crossing"), "{}", f[0].message);
}
