//! The distribution board generator: hand-calculated circuits, the RCD rules, and boards that
//! parse, validate and build with straight wires.

use novo_core::Document;
use novo_examples::board::{BoardInput, CircuitRow, Earthing, Phases, RcdPolicy, plan, spec_texts};
use novo_examples::spec_validate::validate;

fn input(phases: Phases, policy: RcdPolicy, earthing: Earthing) -> BoardInput {
    BoardInput {
        id: "test-board".into(),
        name: "Test board".into(),
        plant: "=TST".into(),
        phases,
        earthing,
        main_a: 40.0,
        short_circuit_ka: 6.0,
        rcd_policy: policy,
        spare_share: 0.2,
        dwelling: true,
        ze_ohm: 0.35,
        electrode_ohm: 30.0,
        breaker_parts: Vec::new(),
    }
}

fn row(name: &str, kind: &str, w: f64, count: usize, len: f64) -> CircuitRow {
    CircuitRow {
        name: name.into(),
        kind: kind.into(),
        power_w: w,
        count,
        length_m: len,
        spare: false,
    }
}

fn house() -> Vec<CircuitRow> {
    vec![
        row("Lighting ground floor", "lighting", 600.0, 1, 20.0),
        row("Lighting first floor", "lighting", 500.0, 1, 25.0),
        row("Living room sockets", "sockets", 2300.0, 1, 18.0),
        row("Bedroom sockets", "sockets", 2300.0, 2, 15.0),
        row("Kitchen sockets", "kitchen", 3000.0, 1, 12.0),
        row("Oven", "cooking", 3500.0, 1, 10.0),
        row("Washing machine", "appliance", 2300.0, 1, 10.0),
    ]
}

#[test]
fn a_circuit_is_sized_by_hand_calculation() {
    // 3500 W at 230 V is 15.2 A, so a 16 A breaker; 2.5 mm2 carries 27 A and drops
    // 2 * 0.0225 * 10 * 15.22 / 2.5 / 230 = 1.19 % over 10 m.
    let p = plan(
        &[row("Oven", "cooking", 3500.0, 1, 10.0)],
        &input(Phases::One, RcdPolicy::Group, Earthing::TnS),
    )
    .unwrap();
    let c = &p.circuits[0];
    assert!((c.ib_a - 15.217).abs() < 0.01);
    assert_eq!(c.in_a, 16.0);
    assert_eq!(c.mm2, 2.5);
    assert!((c.drop_percent - 1.19).abs() < 0.02, "{}", c.drop_percent);
    assert!(c.needs_rcd);
}

#[test]
fn a_long_run_takes_a_thicker_cable_for_the_voltage_drop() {
    // 3680 W is 16 A. Over 40 m, 2.5 mm2 would drop 2*0.0225*40*16/2.5/230 = 5.0 %: over the 3 %
    // share, so 4 mm2 (3.1 %) is still over and 6 mm2 (2.1 %) is taken.
    let p = plan(
        &[row("Shed", "sockets", 3680.0, 1, 40.0)],
        &input(Phases::One, RcdPolicy::Group, Earthing::TnS),
    )
    .unwrap();
    assert_eq!(p.circuits[0].mm2, 6.0);
    assert!(p.circuits[0].drop_percent <= 3.0);
}

#[test]
fn rcd_rules_follow_the_clauses_read() {
    let mut inp = input(Phases::One, RcdPolicy::Group, Earthing::TnS);
    let p = plan(&house(), &inp).unwrap();
    // 411.3.3 sockets and 411.3.4 lighting of a dwelling: every circuit has a 30 mA device.
    assert!(p.circuits.iter().all(|c| c.needs_rcd));
    assert!(
        p.circuits
            .iter()
            .all(|c| c.own_rcd.is_some() || c.group.is_some())
    );
    // Lighting is split over more than one group.
    let light_groups: std::collections::BTreeSet<_> = p
        .circuits
        .iter()
        .filter(|c| c.kind == "lighting")
        .filter_map(|c| c.group)
        .collect();
    assert!(light_groups.len() >= 2, "{light_groups:?}");
    // No group has more than five circuits.
    assert!(p.groups.iter().all(|g| g.circuits.len() <= 5));
    // Outside a dwelling, lighting needs none.
    inp.dwelling = false;
    let q = plan(&[row("Hall lights", "lighting", 800.0, 1, 30.0)], &inp).unwrap();
    assert!(!q.circuits[0].needs_rcd);
}

#[test]
fn a_charger_gets_its_own_type_b_device_and_three_phases() {
    let mut rows = house();
    rows.push(row("Charger", "charger", 11000.0, 1, 15.0));
    let p = plan(
        &rows,
        &input(Phases::Three, RcdPolicy::Group, Earthing::TnCs),
    )
    .unwrap();
    let c = p.circuits.iter().find(|c| c.kind == "charger").unwrap();
    assert!(c.three_phase);
    assert_eq!(c.own_rcd.as_ref().unwrap().kind, "B");
    assert_eq!(c.own_rcd.as_ref().unwrap().ma, 30.0);
    // 11000 / (sqrt(3) * 400) = 15.88 A: a 16 A device.
    assert_eq!(c.in_a, 16.0);
}

#[test]
fn tt_adds_a_selective_main_rcd() {
    let p = plan(
        &house(),
        &input(Phases::One, RcdPolicy::Group, Earthing::Tt),
    )
    .unwrap();
    assert!(p.main_rcd);
    assert!(p.notes.iter().any(|n| n.contains("166 ohm")));
}

#[test]
fn single_phase_circuits_are_spread_over_three_phases() {
    let p = plan(
        &house(),
        &input(Phases::Three, RcdPolicy::Mixed, Earthing::TnS),
    )
    .unwrap();
    let spread = p.phase_a.iter().cloned().fold(0.0, f64::max)
        - p.phase_a.iter().cloned().fold(f64::MAX, f64::min);
    assert!(spread < 12.0, "{:?}", p.phase_a);
    assert!(p.phase_a.iter().all(|a| *a > 0.0));
}

#[test]
fn bad_input_is_refused_in_plain_words() {
    let inp = input(Phases::One, RcdPolicy::Group, Earthing::TnS);
    let e = plan(&[row("X", "toaster", 100.0, 1, 5.0)], &inp).unwrap_err();
    assert!(e.0.contains("unknown kind"), "{e}");
    let e = plan(&[row("X", "sockets", 0.0, 1, 5.0)], &inp).unwrap_err();
    assert!(e.0.contains("above 0 W"), "{e}");
    let e = plan(&[], &inp).unwrap_err();
    assert!(e.0.contains("no circuit"), "{e}");
    let e = plan(&[row("Barn", "sockets", 7000.0, 1, 150.0)], &inp).unwrap_err();
    assert!(e.0.contains("voltage drop"), "{e}");
}

fn builds(inp: &BoardInput, rows: &[CircuitRow]) {
    let p = plan(rows, inp).unwrap();
    let texts = spec_texts(&p).unwrap();
    let spec = texts.parse().unwrap();
    assert_eq!(validate(&spec), vec![], "{:?}", inp.phases);
    let mut doc = Document::default();
    novo_examples::build::build_spec(&mut doc, &spec).unwrap();
    // Straight wires only.
    let proj = doc.project();
    let mut slanted = Vec::new();
    for w in proj.wires() {
        let Some(pts) = novo_wiring::geometry::wire_points(proj, w.id) else {
            continue;
        };
        for s in pts.windows(2) {
            if (s[0].x - s[1].x).abs() > 1e-6 && (s[0].y - s[1].y).abs() > 1e-6 {
                slanted.push(format!("{:?}", w.id));
            }
        }
    }
    assert!(slanted.is_empty(), "slanted wires {slanted:?}");
}

#[test]
fn boards_parse_validate_and_build() {
    for (ph, pol, e) in [
        (Phases::One, RcdPolicy::Group, Earthing::TnS),
        (Phases::One, RcdPolicy::Rcbo, Earthing::Tt),
        (Phases::Three, RcdPolicy::Mixed, Earthing::TnCs),
    ] {
        let mut rows = house();
        if ph == Phases::Three {
            rows.push(row("Charger", "charger", 11000.0, 1, 15.0));
        }
        builds(&input(ph, pol, e), &rows);
    }
}

fn kit_dir(id: &str) -> std::path::PathBuf {
    std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../addons/building-kit/pack/data/examples")
        .join(id)
}

/// The kit's example folders are what the generator writes. `BOARD_KIT_WRITE=1` rewrites them.
#[test]
fn the_kit_examples_are_what_the_generator_writes() {
    use novo_examples::board::presets;
    for (inp, rows) in [presets::apartment(), presets::house_ev()] {
        let t = spec_texts(&plan(&rows, &inp).unwrap()).unwrap();
        let dir = kit_dir(&inp.id);
        let files = [
            ("example.toml", &t.example),
            ("devices.toml", &t.devices),
            ("drawing.toml", &t.drawing),
            ("wiring.toml", &t.wiring),
            ("cabinet.toml", &t.cabinet),
        ];
        if std::env::var_os("BOARD_KIT_WRITE").is_some() {
            std::fs::create_dir_all(&dir).unwrap();
            for (f, text) in files {
                std::fs::write(dir.join(f), text).unwrap();
            }
        }
        for (f, text) in files {
            let on_disk = std::fs::read_to_string(dir.join(f))
                .unwrap_or_else(|e| panic!("{}: {e}", dir.join(f).display()));
            assert_eq!(
                &on_disk, text,
                "{} {f} (run with BOARD_KIT_WRITE=1)",
                inp.id
            );
        }
    }
}

fn tight_input() -> (BoardInput, Vec<CircuitRow>) {
    use novo_examples::board::presets;
    let (mut inp, rows) = presets::house_ev();
    inp.id = "tight-board-3ph".into();
    inp.spare_share = 0.25;
    (inp, rows)
}

/// The board the cabinet router could not wire on its smallest fitting enclosure (400 x 600):
/// five "wire through device" warnings. Saved as a spec folder so the router can be fixed
/// against it (`tests/fixtures/tight-board-3ph`; `BOARD_KIT_WRITE=1` rewrites it).
#[test]
fn the_tight_board_is_saved_as_a_router_test_case() {
    let (inp, rows) = tight_input();
    let t = spec_texts(&plan(&rows, &inp).unwrap()).unwrap();
    let dir =
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/tight-board-3ph");
    let files = [
        ("example.toml", &t.example),
        ("devices.toml", &t.devices),
        ("drawing.toml", &t.drawing),
        ("wiring.toml", &t.wiring),
        ("cabinet.toml", &t.cabinet),
    ];
    if std::env::var_os("BOARD_KIT_WRITE").is_some() {
        std::fs::create_dir_all(&dir).unwrap();
        for (f, text) in files {
            std::fs::write(dir.join(f), text).unwrap();
        }
    }
    for (f, text) in files {
        assert_eq!(&std::fs::read_to_string(dir.join(f)).unwrap(), text, "{f}");
    }
}

/// The tight board routes without a wire through a device or a duct over its fill limit.
#[test]
fn the_tight_board_routes_clean_as_asked() {
    let (inp, rows) = tight_input();
    let p = plan(&rows, &inp).unwrap();
    let spec = novo_examples::board::spec(&p).unwrap();
    assert_eq!(novo_examples::board::router_findings(&spec).unwrap(), 0);
}

/// The house board with so many circuits in one enclosure that the router cannot wire it at the
/// 25 % spare room asked for: the wizard grows it until it can.
fn too_small_input() -> (BoardInput, Vec<CircuitRow>) {
    let (mut inp, mut rows) = tight_input();
    inp.id = "too-small-board".into();
    for (row, count) in rows.iter_mut().zip([1, 1, 3, 6, 1, 2, 3, 6, 1, 1, 3]) {
        row.count = count;
    }
    (inp, rows)
}

#[test]
fn the_wizard_grows_a_board_the_router_cannot_wire() {
    let (inp, rows) = too_small_input();
    let asked = novo_examples::board::spec(&plan(&rows, &inp).unwrap()).unwrap();
    assert!(novo_examples::board::router_findings(&asked).unwrap() > 0);
    let built = novo_examples::board::build_clean(&rows, &inp).unwrap();
    assert!(built.grown, "the asked 25 % spare room is too tight");
    assert!(built.spare_share > 0.25);
    assert_eq!(
        novo_examples::board::router_findings(&built.spec).unwrap(),
        0
    );
    // A board that is already wireable is left as asked.
    for (a, r) in [tight_input(), novo_examples::board::presets::apartment()] {
        let b = novo_examples::board::build_clean(&r, &a).unwrap();
        assert!(!b.grown);
        assert_eq!(b.spare_share, a.spare_share);
    }
}

/// The calculations of the program (cable, drop, breaking capacity, short circuit, disconnection,
/// protective conductor) run on both example boards. A failing row is a real finding.
#[test]
fn the_calculations_pass_on_both_example_boards() {
    use novo_checks::calc::tables::TableSet;
    use novo_checks::calc_view::{StarterChoice, calc_sheet};
    use novo_examples::board::presets;
    let mut report = String::new();
    let mut failing = 0;
    for (inp, rows) in [presets::apartment(), presets::house_ev()] {
        let texts = spec_texts(&plan(&rows, &inp).unwrap()).unwrap();
        let mut doc = Document::default();
        novo_examples::build::build_spec(&mut doc, &texts.parse().unwrap()).unwrap();
        let project = doc.project();
        let sheet = calc_sheet(
            project,
            &project.netlist(),
            StarterChoice::default(),
            &TableSet::builtin(),
        );
        report += &format!(
            "== {}: {} circuits, {} failing, {} need inputs; missing {:?}\n",
            inp.id,
            sheet.circuits.len(),
            sheet.failing(),
            sheet.needing_inputs(),
            sheet.missing
        );
        for c in &sheet.circuits {
            if let Some(r) = &c.report {
                if r.has_failure() || std::env::var_os("BOARD_CALC_ALL").is_some() {
                    report += &format!("-- {}\n{}\n", c.tag, r.to_text());
                }
            } else {
                report += &format!("-- {} needs {:?}\n", c.tag, c.missing);
            }
        }
        failing += sheet.failing();
    }
    println!("{report}");
    assert_eq!(failing, 0, "{report}");
}

/// PW-A-065: the single-line diagram of a generated board lists every breaker and its load, and
/// each load's run is as long as the cable to it (not the 6 m inside the cabinet).
#[test]
fn the_single_line_diagram_lists_every_circuit_of_a_board() {
    use novo_checks::single_line::{Kind, single_line_diagram};
    let rows = house();
    let inp = input(Phases::One, RcdPolicy::Group, Earthing::TnS);
    let built = novo_examples::board::build_clean(&rows, &inp).unwrap();
    let mut doc = Document::default();
    novo_examples::build::build_spec(&mut doc, &built.spec).unwrap();
    let diagram = single_line_diagram(
        doc.project(),
        &doc.project().netlist(),
        &novo_checks::calc::tables::TableSet::builtin(),
        &Default::default(),
    );
    let circuits = built.plan.circuits.len();
    let count = |kind: Kind| diagram.nodes.iter().filter(|n| n.kind == kind).count();
    assert_eq!(count(Kind::Breaker), circuits);
    assert_eq!(count(Kind::Load), circuits);
    // The breakers of a group hang under its RCD, not beside it.
    let under_rcd = diagram
        .nodes
        .iter()
        .filter(|n| n.kind == Kind::Breaker)
        .filter(|n| n.parent.is_some_and(|p| diagram.nodes[p].kind == Kind::Rcd))
        .count();
    let grouped = built
        .plan
        .circuits
        .iter()
        .filter(|c| c.group.is_some())
        .count();
    assert_eq!(under_rcd, grouped);
    assert!(grouped > 0);
    let mut lengths: Vec<f64> = diagram
        .nodes
        .iter()
        .filter(|n| n.kind == Kind::Load)
        .filter_map(|n| n.link.as_ref()?.length_m.value)
        .collect();
    let mut given: Vec<f64> = built.plan.circuits.iter().map(|c| c.length_m).collect();
    lengths.sort_by(f64::total_cmp);
    given.sort_by(f64::total_cmp);
    assert_eq!(lengths, given);
}

/// A residual current device rated below the main switch is said in a note and in the Board check
/// (walk finding PW-A-068); the program does not judge it.
#[test]
fn a_residual_current_device_below_the_main_switch_is_noted_not_judged() {
    let (mut inp, rows) = tight_input();
    inp.main_a = 125.0;
    let p = plan(&rows, &inp).unwrap();
    assert!(
        p.groups.iter().any(|g| g.in_a < p.main_switch_a),
        "the test needs a group device below the main switch"
    );
    assert!(
        p.notes
            .iter()
            .any(|n| n.contains("rated below the main switch")
                && n.contains("may need")
                && n.contains("not held")),
        "{:?}",
        p.notes
    );
    let cfg = novo_examples::board::check::BoardConfig::of(&p);
    assert!(cfg.report(None).contains("back-up protection"));
}

/// A board of sixty circuits has no duct over its fill limit (walk finding PW-B-070).
#[test]
fn a_sixty_circuit_board_has_no_overfull_duct() {
    let (mut inp, _) = tight_input();
    inp.id = "sixty-board".into();
    inp.main_a = 125.0;
    let rows: Vec<CircuitRow> = (1..=60)
        .map(|i| CircuitRow {
            name: format!("Room {i}"),
            kind: "sockets".into(),
            power_w: 1500.0,
            count: 1,
            length_m: 12.0,
            ..tight_input().1[0].clone()
        })
        .collect();
    let built = novo_examples::board::build_clean(&rows, &inp).unwrap();
    assert_eq!(
        novo_examples::board::router_findings(&built.spec).unwrap(),
        0
    );
    let mut doc = novo_core::Document::default();
    novo_examples::build::build_spec(&mut doc, &built.spec).unwrap();
    let over = novo_checks::check(doc.project())
        .iter()
        .filter(|p| p.kind == novo_checks::ProblemKind::OverfullDuct)
        .count();
    assert_eq!(over, 0, "{} spare share", built.spare_share);
}

/// The drawn board keeps its demand and its main fuse for the project check.
#[test]
fn the_board_keeps_its_demand_and_main_fuse_as_project_properties() {
    let (inp, rows) = tight_input();
    let p = plan(&rows, &inp).unwrap();
    let spec = novo_examples::board::spec(&p).unwrap();
    let mut doc = Document::default();
    novo_examples::build::build_spec(&mut doc, &spec).unwrap();
    let info = doc.project().info();
    let num = |k: &str| match info.properties.get(k) {
        Some(novo_core::Value::Float(v)) => *v,
        other => panic!("{k}: {other:?}"),
    };
    assert_eq!(num("board.main_a"), inp.main_a);
    assert!((num("board.demand_a") - p.demand_a).abs() < 0.06);
}

/// Each group residual current device and the breakers it feeds carry the same `layout.group`, so
/// the cabinet layout can keep them together (walk finding PW-A-067).
#[test]
fn a_residual_current_device_and_its_breakers_share_a_layout_group() {
    let (inp, rows) = tight_input();
    let p = plan(&rows, &inp).unwrap();
    let spec = novo_examples::board::spec(&p).unwrap();
    let mut doc = Document::default();
    novo_examples::build::build_spec(&mut doc, &spec).unwrap();
    let group_of = |tag_end: &str| {
        doc.project()
            .devices()
            .find(|d| d.tag.to_string().ends_with(tag_end))
            .and_then(|d| match d.properties.get("layout.group") {
                Some(novo_core::Value::Text(t)) => Some(t.clone()),
                _ => None,
            })
    };
    let g = &p.groups[0];
    assert_eq!(
        group_of(&format!("-F{}", 100 + g.n)),
        Some(format!("F{}", 100 + g.n))
    );
    let first = g.circuits[0];
    assert_eq!(
        group_of(&format!("-F{}", p.circuits[first].n)),
        Some(format!("F{}", 100 + g.n))
    );
}

/// The Issues of a board built with this main fuse, only the incoming-supply ones.
fn incoming_findings(main_a: f64) -> Vec<novo_checks::Problem> {
    let (mut inp, rows) = tight_input();
    inp.main_a = main_a;
    let p = plan(&rows, &inp).unwrap();
    let spec = novo_examples::board::spec(&p).unwrap();
    let mut doc = Document::default();
    novo_examples::build::build_spec(&mut doc, &spec).unwrap();
    novo_checks::check(doc.project())
        .into_iter()
        .filter(|p| p.kind == novo_checks::ProblemKind::IncomingSupply)
        .collect()
}

#[test]
fn a_board_whose_demand_is_above_its_main_fuse_says_so_in_the_issues() {
    let (inp, rows) = tight_input();
    let demand = plan(&rows, &inp).unwrap().demand_a;
    // The figure is kept to a tenth of an ampere: just above it passes, a whole ampere under warns.
    let fits = incoming_findings(((demand * 10.0).ceil() / 10.0).max(10.0));
    assert!(
        fits.iter()
            .all(|p| p.severity == novo_checks::Severity::Info),
        "{fits:?}"
    );
    let short = incoming_findings((demand - 1.0).floor().max(10.0));
    assert!(
        short.iter().any(
            |p| p.severity == novo_checks::Severity::Warning && p.message.contains("above the")
        ),
        "{short:?}"
    );
}

#[test]
fn the_two_example_boards_say_the_main_switch_rating_is_not_stated() {
    for (inp, rows) in [
        novo_examples::board::presets::apartment(),
        novo_examples::board::presets::house_ev(),
    ] {
        let p = plan(&rows, &inp).unwrap();
        let spec = novo_examples::board::spec(&p).unwrap();
        let mut doc = Document::default();
        novo_examples::build::build_spec(&mut doc, &spec).unwrap();
        let got: Vec<_> = novo_checks::check(doc.project())
            .into_iter()
            .filter(|p| p.kind == novo_checks::ProblemKind::IncomingSupply)
            .collect();
        // RR-4329-1: the main switch article states no short-circuit withstand, so the check says
        // "not stated" (an information) and never compares the 6 kA of the breakers with it.
        assert!(
            got.iter()
                .all(|p| p.severity == novo_checks::Severity::Info),
            "{}: {got:?}",
            inp.id
        );
        assert_eq!(got.len(), 1, "{}: {got:?}", inp.id);
        assert!(
            got[0]
                .message
                .starts_with("Short-circuit rating not stated")
                && got[0].message.contains("no short-circuit withstand"),
            "{}: {}",
            inp.id,
            got[0].message
        );
    }
}

/// The program's earth-fault study (disconnection times and the residual current rules) on the
/// drawn boards: every circuit passes and the RCD rules find nothing, for both TN presets
/// (a TT supply is not asserted: the study does not see a group RCD through the potential feeds the circuit sheets hang from, so it asks for an RCD in front: finding KQ-11). Ze and RA are planning values, so this proves the drawing carries
/// what the study needs, not that a real supply is fine.
#[test]
fn the_earth_fault_study_passes_on_the_boards() {
    use novo_checks::calc::circuit::Status;
    use novo_checks::protection::earth_fault::{rcd_findings, study};
    use novo_examples::board::presets;
    let (a, a_rows) = presets::apartment();
    let (h, h_rows) = presets::house_ev();
    for (inp, rows) in [(a, a_rows), (h, h_rows)] {
        let texts = spec_texts(&plan(&rows, &inp).unwrap()).unwrap();
        let mut doc = Document::default();
        novo_examples::build::build_spec(&mut doc, &texts.parse().unwrap()).unwrap();
        let project = doc.project();
        let st = study(project, &project.netlist());
        assert!(!st.is_empty(), "{}", inp.id);
        for c in &st {
            assert_eq!(
                c.status,
                Status::Pass,
                "{} {}: {} (rcds {:?})",
                inp.id,
                c.tag,
                c.text,
                c.rcds
                    .iter()
                    .map(|r| (r.tag.clone(), r.idn_ma))
                    .collect::<Vec<_>>()
            );
        }
        let findings = rcd_findings(project, &st);
        assert!(
            findings.iter().all(|f| !f.error),
            "{}: {:?}",
            inp.id,
            findings.iter().map(|f| &f.text).collect::<Vec<_>>()
        );
    }
}

/// PW-B-269: breakers are chosen for the fault current at the board. The parts library holds no
/// modular breaker above 6 kA, so a higher figure refuses with the reason; it is never lowered.
#[test]
fn a_board_is_planned_at_6_ka_and_refused_at_10_and_20() {
    for ka in [6.0, 10.0, 20.0] {
        let mut inp = input(Phases::Three, RcdPolicy::Group, Earthing::TnS);
        inp.short_circuit_ka = ka;
        let got = plan(&house(), &inp);
        if ka <= 6.0 {
            assert!(got.is_ok(), "{ka} kA: {:?}", got.err());
        } else {
            let e = got.unwrap_err().to_string();
            assert!(
                e.contains(&format!("{ka:.1} kA")) && e.contains("parts library"),
                "{ka} kA: {e}"
            );
        }
    }
}

/// The Chint rows of the maker-parts add-on in the shape the board reads (10 kA breakers and
/// RCBOs, 25 kA breakers from 16 A; RCBOs are one phase and neutral only).
fn chint_like_parts() -> Vec<novo_examples::board::BreakerPart> {
    use novo_examples::board::BreakerPart;
    let part =
        |poles: usize, curve: &str, a: f64, icu: f64, rcd: Option<(f64, &str)>| BreakerPart {
            manufacturer: "Chint".into(),
            order_number: format!("T-{poles}{curve}{a}-{icu}-{}", rcd.map_or(0.0, |r| r.0)),
            rated_current_a: a,
            poles,
            curve: curve.into(),
            icu_ka: icu,
            rcd: rcd.map(|(ma, t)| (ma, t.to_owned())),
            confirmed: false,
        };
    let mut out = Vec::new();
    for curve in ["B", "C", "D"] {
        for a in [6.0, 10.0, 13.0, 16.0, 20.0, 25.0, 32.0, 40.0, 50.0, 63.0] {
            for poles in [2, 4] {
                out.push(part(poles, curve, a, 10.0, None));
                if a >= 16.0 {
                    out.push(part(poles, curve, a, 25.0, None));
                }
            }
            if a <= 40.0 && curve != "D" {
                for ma in [30.0, 100.0, 300.0] {
                    out.push(part(2, curve, a, 10.0, Some((ma, "A"))));
                }
            }
        }
    }
    out
}

/// The parts library's breakers lift the 6 kA ceiling: an RCBO board is drawn at 10 kA with parts
/// that break it, the group-RCD board stays refused (its device has only a conditional rating),
/// 20 kA is refused naming the weakest circuit, and without parts nothing above 6 kA is drawn.
#[test]
fn breakers_are_chosen_from_the_parts_library_for_the_fault_level() {
    let mut rows = vec![
        row("Lighting", "lighting", 600.0, 1, 20.0),
        row("Sockets", "sockets", 2300.0, 1, 18.0),
    ];
    rows.push(row("Cooker", "cooking", 3500.0, 1, 10.0));
    let mut inp = input(Phases::One, RcdPolicy::Rcbo, Earthing::TnS);
    inp.breaker_parts = chint_like_parts();
    for ka in [6.0, 10.0] {
        inp.short_circuit_ka = ka;
        let p = plan(&rows, &inp).unwrap_or_else(|e| panic!("{ka} kA: {e}"));
        assert!(p.icu_ka >= ka, "{ka} kA: {}", p.icu_ka);
        if ka > 6.0 {
            assert!(
                p.circuits
                    .iter()
                    .all(|c| c.breaker.as_ref().is_some_and(|b| b.icu_ka >= ka)),
                "every circuit has a part that breaks {ka} kA"
            );
            assert!(p.notes.iter().any(|n| n.contains("not confirmed")));
            let texts = spec_texts(&p).unwrap();
            assert!(
                texts.devices.contains("Chint"),
                "the article names the part"
            );
            // The breakers' rating is not the main switch's: no `incoming.rating_ka` is kept, the
            // note names the switch, and the incoming-supply check says it is not stated.
            assert!(
                p.notes
                    .iter()
                    .any(|n| n.contains("main switch -Q1") && n.contains("not known")),
                "{:?}",
                p.notes
            );
            let mut doc = Document::default();
            novo_examples::build::build_spec(&mut doc, &texts.parse().unwrap()).unwrap();
            let props = &doc.project().info().properties;
            assert!(!props.contains_key("incoming.rating_ka"));
            assert_eq!(
                props.get("board.breaker_rating_ka"),
                Some(&novo_core::Value::Float(p.icu_ka))
            );
            let said: Vec<String> = novo_checks::check(doc.project())
                .into_iter()
                .filter(|f| f.kind == novo_checks::ProblemKind::IncomingSupply)
                .map(|f| f.message)
                .collect();
            assert!(
                said.iter().any(|m| m.contains("not stated")),
                "the check must not read the breakers' {ka} kA as the switch's: {said:?}"
            );
        }
    }
    use novo_examples::board::max_fault_ka;
    let parts = chint_like_parts();
    assert_eq!(
        max_fault_ka(RcdPolicy::Rcbo, Earthing::TnS, Phases::One, &parts),
        10.0
    );
    assert_eq!(
        max_fault_ka(RcdPolicy::Rcbo, Earthing::TnS, Phases::Three, &parts),
        6.0
    );
    assert_eq!(
        max_fault_ka(RcdPolicy::Group, Earthing::TnS, Phases::One, &parts),
        6.0
    );
    assert_eq!(
        max_fault_ka(RcdPolicy::Rcbo, Earthing::TnS, Phases::One, &[]),
        6.0
    );
    inp.short_circuit_ka = 20.0;
    let e = plan(&rows, &inp).unwrap_err().to_string();
    assert!(
        e.contains("weakest device") && e.contains("10 kA") && e.contains("fault current"),
        "{e}"
    );
    inp.short_circuit_ka = 10.0;
    inp.rcd_policy = RcdPolicy::Group;
    let e = plan(&rows, &inp).unwrap_err().to_string();
    assert!(
        e.contains("group residual current devices") && e.contains("back-up"),
        "{e}"
    );
    inp.rcd_policy = RcdPolicy::Rcbo;
    inp.breaker_parts.clear();
    let e = plan(&rows, &inp).unwrap_err().to_string();
    assert!(e.contains("maker-parts add-on"), "{e}");
}

/// PW-B-239: a three-phase TT board with a solar inverter passes its own earth fault study.
#[test]
fn a_three_phase_tt_board_with_a_solar_inverter_passes_the_earth_fault_study() {
    use novo_checks::calc::circuit::Status;
    use novo_checks::protection::earth_fault::{rcd_findings, study};
    for policy in [RcdPolicy::Group, RcdPolicy::Rcbo, RcdPolicy::Mixed] {
        let mut rows = house();
        rows.push(row("Solar inverter", "pv", 4000.0, 1, 12.0));
        let inp = input(Phases::Three, policy, Earthing::Tt);
        let texts = spec_texts(&plan(&rows, &inp).unwrap()).unwrap();
        let mut doc = Document::default();
        novo_examples::build::build_spec(&mut doc, &texts.parse().unwrap()).unwrap();
        let project = doc.project();
        let st = study(project, &project.netlist());
        let bad: Vec<_> = st
            .iter()
            .filter(|c| c.status != Status::Pass)
            .map(|c| format!("{} {:?}: {}", c.tag, c.status, c.text))
            .collect();
        assert!(bad.is_empty(), "{policy:?}: {bad:?}");
        let findings = rcd_findings(project, &st);
        assert!(
            findings.iter().all(|f| !f.error),
            "{policy:?}: {:?}",
            findings.iter().map(|f| &f.text).collect::<Vec<_>>()
        );
    }
}

/// The wire inside the board comes from one table (the check's): 80 A gets 35 mm2, 100 and 125 A
/// get 70 mm2 (rows above 35 mm2 are calculated by us), each carries at least the fuse, and above
/// the last row there is no wire (the board is refused, not drawn with a smaller one).
#[test]
fn the_internal_wire_carries_the_main_fuse_and_stops_at_the_table() {
    use novo_examples::board::internal_mm2;
    for (fuse, mm2) in [(63.0, 25.0), (80.0, 35.0), (100.0, 70.0), (125.0, 70.0)] {
        assert_eq!(internal_mm2(fuse), Some(mm2), "{fuse} A");
        let carries = novo_checks::ampacity(mm2).unwrap();
        assert!(
            carries >= fuse,
            "{mm2} mm2 carries {carries} A for {fuse} A"
        );
    }
    assert_eq!(internal_mm2(125.5), None);
    // A board with a 125 A main fuse is drawn with that wire and says to check the terminals.
    let mut inp = input(Phases::Three, RcdPolicy::Rcbo, Earthing::TnS);
    inp.main_a = 125.0;
    let p = plan(&[row("Lighting", "lighting", 600.0, 1, 10.0)], &inp).unwrap();
    assert!(
        p.notes
            .iter()
            .any(|n| n.contains("70 mm2") && n.contains("terminals")),
        "{:?}",
        p.notes
    );
    let spec = spec_texts(&p).unwrap().parse().unwrap();
    let mut doc = Document::default();
    novo_examples::build::build_spec(&mut doc, &spec).unwrap();
    let main_wires: Vec<f64> = doc
        .project()
        .wires()
        .filter_map(|w| w.cross_section_mm2)
        .filter(|s| *s > 35.0)
        .collect();
    assert!(
        !main_wires.is_empty() && main_wires.iter().all(|s| (*s - 70.0).abs() < 1e-9),
        "{main_wires:?}"
    );
}

/// A board drawn before the wire table grew (50 mm2 behind a 100 or 125 A main fuse) is flagged
/// when it is opened: the wires hang on the main switch-disconnector (and, on a TT board, the
/// selective main residual current device), and the check compares them with the main fuse the
/// board keeps and names that fuse.
#[test]
fn an_old_board_with_50_mm2_behind_a_big_main_fuse_is_flagged() {
    for (main_a, earthing) in [
        (100.0, Earthing::TnS),
        (125.0, Earthing::TnS),
        (110.0, Earthing::Tt),
    ] {
        let mut inp = input(Phases::Three, RcdPolicy::Rcbo, earthing);
        inp.main_a = main_a;
        let p = plan(&[row("Lighting", "lighting", 600.0, 1, 10.0)], &inp).unwrap();
        let spec = spec_texts(&p).unwrap().parse().unwrap();
        let mut doc = Document::default();
        novo_examples::build::build_spec(&mut doc, &spec).unwrap();
        let undersized = |doc: &Document| {
            novo_checks::check(doc.project())
                .into_iter()
                .filter(|p| p.kind == novo_checks::ProblemKind::UndersizedWire)
                .filter(|p| p.severity != novo_checks::Severity::Info)
                .collect::<Vec<_>>()
        };
        assert!(undersized(&doc).is_empty(), "{main_a} A as drawn now");
        let ids: Vec<_> = doc
            .project()
            .wires()
            .filter(|w| w.cross_section_mm2.is_some_and(|s| s > 35.0))
            .map(|w| w.id)
            .collect();
        assert!(!ids.is_empty());
        doc.transact("old wires", |tx| {
            for id in &ids {
                tx.update::<novo_core::Wire>(*id, |w| w.cross_section_mm2 = Some(50.0))?;
            }
            Ok(())
        })
        .unwrap();
        let found = undersized(&doc);
        // One problem on the main switch, and on a TT board one on the main residual current device.
        assert_eq!(
            found.len(),
            if earthing == Earthing::Tt { 2 } else { 1 },
            "{main_a} A: {found:#?}"
        );
        for p in &found {
            assert!(
                p.message
                    .contains(&format!("behind the main fuse of {main_a:.0} A")),
                "{}",
                p.message
            );
        }
    }
}

/// An addition to a board drawn above 6 kA takes its breaker from the parts library too, for a
/// circuit and for a charging point, and is refused when the library has no part for it (strict
/// review of PR 4738): a 6 kA device must not be drawn on a board checked against 10 kA.
#[test]
fn circuits_added_to_a_10_ka_board_get_library_breakers_or_are_refused() {
    use novo_examples::board::addition::plan_addition;
    let rows = vec![
        row("Lighting", "lighting", 600.0, 1, 20.0),
        row("Sockets", "sockets", 2300.0, 1, 18.0),
    ];
    let mut inp = input(Phases::One, RcdPolicy::Rcbo, Earthing::TnS);
    inp.breaker_parts = chint_like_parts();
    inp.short_circuit_ka = 10.0;
    let added = row("Hall sockets", "sockets", 1200.0, 1, 12.0);
    let add = plan_addition(&rows, &inp, std::slice::from_ref(&added), &[], 0).unwrap();
    let c = &add.plan.circuits[add.first_new];
    assert!(
        c.breaker.as_ref().is_some_and(|b| b.icu_ka >= 10.0),
        "{:?}",
        c.breaker
    );
    // A charging point needs a type B residual current device, which the library has no RCBO of:
    // refused, naming the circuit (the same path as "Add charging points").
    let e = plan_addition(
        &rows,
        &inp,
        &[row("Charger", "charger", 2800.0, 1, 15.0)],
        &[],
        0,
    )
    .err()
    .map(|e| e.to_string());
    assert!(
        e.as_deref()
            .is_some_and(|m| m.contains("Charger") && m.contains("parts library")),
        "{e:?}"
    );
    // No part of the right kind in the library: refused, naming the circuit.
    let mut none = inp.clone();
    none.breaker_parts.retain(|p| p.rated_current_a != 16.0);
    let e = plan_addition(
        &rows,
        &none,
        &[row("Hall sockets", "sockets", 1200.0, 1, 12.0)],
        &[],
        0,
    );
    let e = e.err().map(|e| e.to_string());
    assert!(
        e.as_deref()
            .is_some_and(|m| m.contains("Hall sockets") || m.contains("weakest")),
        "{e:?}"
    );
}
