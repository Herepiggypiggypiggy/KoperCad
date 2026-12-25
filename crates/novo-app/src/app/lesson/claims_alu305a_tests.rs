//! What the ALU-305 lessons of group A (the 4-20 mA loop, shield and segregation of the analog cable, the
//! ground loop) quote. Engine claims are read from the real PLC cabinet example (addresses, the transmitter
//! cable, the EMC findings before and after a shield, the live view with a cut loop, the nets of the supply);
//! numbers from instrument practice (loop budget, scaling, earth-loop error) are worked from their
//! formulas here, and every test also checks that the lesson text still says the quoted value, so an edit of
//! either side fails. Registered in the lesson's own `assets/lessons/<id>/claims.toml`.

use novo_core::{Cable, Document, Project};
use novo_learn::check::{Check, Context, Facts};
use novo_plc::index::PlcIndex;
use novo_plc::io::IoRow;
use novo_symbols::{Library, Pack};

use crate::actions::Action;
use crate::app::gate1_tests::Drive;
use novo_learn::lesson::SolveOp;

const LOOP: &str = include_str!("../../../../../assets/lessons/alu-305-analog-loop/lesson.toml");
const SHIELD: &str =
    include_str!("../../../../../assets/lessons/alu-305-analog-shield/lesson.toml");
const GROUND: &str = include_str!("../../../../../assets/lessons/alu-305-ground-loop/lesson.toml");

fn says(text: &str, what: &str) {
    assert!(text.contains(what), "the lesson no longer says `{what}`");
}

fn op(text: &str) -> SolveOp {
    serde_json::from_str(text).unwrap_or_else(|e| panic!("{text}: {e}"))
}

fn plc_cabinet() -> Document {
    let mut doc = crate::backend::new_document("PLC cabinet").unwrap();
    novo_examples::gallery::plc::build_plc_example(&mut doc).unwrap();
    doc
}

fn rows(project: &Project) -> Vec<IoRow> {
    let library = Library::shared(Pack::Iec);
    PlcIndex::build(project, library).io_rows(project)
}

fn transmitter_cable(project: &Project) -> &Cable {
    project
        .cables()
        .find(|c| c.tag.to_string().ends_with("-W4"))
        .expect("the example has the transmitter cable =PLC-W4")
}

// ---------------------------------------------------------------- alu-305-analog-loop

#[test]
fn the_loop_lesson_quotes_the_channel_of_the_tank_pressure_transmitter() {
    let doc = plc_cabinet();
    let all = rows(doc.project());
    let ai0 = all
        .iter()
        .find(|r| r.card_tag.ends_with("-A4") && r.channel == 0 && !r.spare)
        .expect("AI 0 of -A4 carries a signal");
    assert_eq!(ai0.address.as_deref(), Some("%IW2"));
    assert_eq!(ai0.signal, "Tank pressure");
    assert!(
        ai0.terminals.iter().any(|(t, _)| t.ends_with("X3:B6-")),
        "AI 0 ends on -X3:B6-: {:?}",
        ai0.terminals
    );
    assert!(
        ai0.connected.iter().any(|(t, _)| t.ends_with("B6:-")),
        "AI 0 is wired to the - pin of -B6: {:?}",
        ai0.connected
    );
    says(LOOP, "channel **AI 0** of the card **-A4**");
    says(LOOP, "**%IW2**");
    says(LOOP, "**-X3:B6-**");
    says(LOOP, "**-X3:B6+**");
}

#[test]
fn the_loop_lesson_quotes_the_overview_line_of_the_channel() {
    let doc = plc_cabinet();
    let (cards, _issues) =
        crate::app::plc::card::overview(doc.project(), Library::shared(Pack::Iec));
    let a4 = cards
        .iter()
        .find(|c| c.tag.ends_with("-A4"))
        .expect("the overview lists -A4");
    assert!(
        a4.channels.iter().any(|(text, _)| text == "AI 0  %IW2"),
        "{:?}",
        a4.channels
    );
    says(LOOP, "address **%IW2** in the PLC program");
}

#[test]
fn the_loop_lesson_works_the_numbers_of_the_cable_the_scale_and_the_budget() {
    let doc = plc_cabinet();
    let cable = transmitter_cable(doc.project());
    let length_m = cable.length_m.expect("the cable has a stated length");
    assert_eq!(length_m, 18.0);
    let mm2 = 0.75;
    // Both wires of 18 m of 0.75 mm2 copper, resistivity 0.0178 ohm mm2 / m at room temperature.
    let both_wires = 2.0 * 0.0178 * length_m / mm2;
    assert!((both_wires - 0.8544).abs() < 1e-9);
    assert_eq!(format!("{both_wires:.2}"), "0.85");
    says(LOOP, "18 m of cable (0.85 Ω, both wires)");
    // 12 V needed at the transmitter pins, 20 mA at the top of the range.
    let limit = |supply: f64| (supply - 12.0) / 0.020;
    assert_eq!(limit(24.0), 600.0);
    assert_eq!(limit(20.0), 400.0);
    says(LOOP, "(24 − 12) / 0.020 = 600 Ω");
    says(LOOP, "(20 − 12) / 0.020 = 400 Ω");
    let with_input = 250.0 + both_wires;
    assert_eq!(with_input.round(), 251.0);
    says(LOOP, "the card input (250 Ω)");
    let with_display = with_input + 300.0;
    assert_eq!(with_display.round(), 551.0);
    assert!(with_display < limit(24.0), "fits at 24 V");
    assert!(with_display > limit(20.0), "does not fit at 20 V");
    says(LOOP, "a 300 Ω display: 551 Ω in series");
    // 7.2 mA on a 0 to 10 bar transmitter.
    let bar: f64 = (7.2 - 4.0) / 16.0 * 10.0;
    assert!((bar - 2.0).abs() < 1e-9);
    says(LOOP, "3.2 of 16 mA");
    says(LOOP, "2.0 bar");
}

#[test]
fn the_loop_lesson_quotes_no_ne43_limits_because_the_norm_is_not_held() {
    // The NAMUR NE43 limits come from a recommendation the project does not hold; the lesson sends the
    // learner to the card and transmitter manuals instead of quoting numbers.
    for banned in ["3.6 mA", "3.8 to 20.5", "21.0 mA", "20.5 mA"] {
        assert!(
            !LOOP.contains(banned),
            "the loop lesson must not quote the NE43 limit {banned}"
        );
    }
    says(LOOP, "Take them from the card manual");
}

#[test]
fn a_cut_loop_goes_dark_at_the_transmitter_in_the_live_view() {
    let dir = tempfile::tempdir().unwrap();
    let mut d = Drive::new(&dir.path().join("untitled"));
    let ctx = d.ctx.clone();
    d.app.run(&ctx, Action::OpenPlcExample);
    d.frame();
    d.frame();
    d.app.run_command(&ctx, "sim.live", None);
    d.frame();
    d.frame();
    let lit = |d: &mut Drive, pin: &str| {
        d.app
            .learn_facts()
            .live_pins
            .iter()
            .any(|p| p.ends_with(pin))
    };
    assert!(lit(&mut d, "-B6:+"), "the loop has its 24 V at the + pin");
    d.app
        .solve_op(
            &ctx,
            &op(r#"{"fault": {"defect": "conductor_open", "at": "-B6:+"}}"#),
        )
        .unwrap()
        .unwrap();
    d.frame();
    d.frame();
    assert!(
        !lit(&mut d, "-B6:+"),
        "the cut loop has no voltage at the + pin"
    );
    assert!(
        d.app.learn_facts().faults.iter().any(|f| f == "-B6:+"),
        "the fault check `fault = -B6:+` holds"
    );
    d.app
        .solve_op(&ctx, &op(r#"{"repair": "*"}"#))
        .unwrap()
        .unwrap();
    d.frame();
    d.frame();
    assert!(lit(&mut d, "-B6:+"), "repaired: the pin is lit again");
}

// ---------------------------------------------------------------- alu-305-analog-shield

fn emc(project: &Project) -> novo_emc::Report {
    novo_emc::project::analyse_project(project)
}

fn count(report: &novo_emc::Report, rule: &str) -> usize {
    report.findings.iter().filter(|f| f.rule == rule).count()
}

#[test]
fn the_shield_lesson_quotes_the_findings_of_the_unshielded_analog_cable() {
    let doc = plc_cabinet();
    let before = emc(doc.project());
    let e14: Vec<_> = before
        .findings
        .iter()
        .filter(|f| f.rule == "EMC-14")
        .collect();
    assert_eq!(
        e14.len(),
        1,
        "one analog wire leaves the cabinet unshielded"
    );
    assert!(e14[0].message.contains("Analog and sensor"));
    assert!(
        e14[0]
            .message
            .contains("leaves the cabinet without a shield")
    );
    let e02 = before
        .findings
        .iter()
        .find(|f| f.rule == "EMC-02" && f.message.contains("(Power) for 411 mm at 50 mm"))
        .expect("an analog wire runs parallel to power at 50 mm");
    assert!(e02.message.contains("the planning distance is 200 mm"));
    assert!(
        count(&before, "EMC-01") > 0,
        "analog wires share a duct with power"
    );
    say_all(&[
        "**EMC-14**",
        "**EMC-02**",
        "**EMC-01**",
        "at 50 mm",
        "planning distance is 200 mm",
    ]);
    // The class the lesson names in the check window.
    assert_eq!(
        novo_emc::class::EmcClass::Analog.label(),
        "Analog and sensor"
    );
    says(SHIELD, "**Analog and sensor**");
}

fn say_all(parts: &[&str]) {
    for p in parts {
        says(SHIELD, p);
    }
}

#[test]
fn a_shield_core_clears_emc_14_and_leaves_the_distance_findings() {
    let mut doc = plc_cabinet();
    let cable = transmitter_cable(doc.project());
    let (id, cores) = (cable.id, cable.cores.len());
    assert_eq!(
        cores, 4,
        "the cable has four cores, so the fifth is the shield"
    );
    let before = emc(doc.project());
    let (n01, n02) = (count(&before, "EMC-01"), count(&before, "EMC-02"));
    doc.transact("Add a shield", |tx| {
        novo_cables::add_shield(tx, id).map(|_| ())
    })
    .unwrap();
    // The lesson step ticks on `cable = { name = "=PLC-W4", cores_at_least = 5 }`.
    let check: Check =
        serde_json::from_str(r#"{"cable": {"name": "=PLC-W4", "cores_at_least": 5}}"#).unwrap();
    assert!(holds(&check, &doc), "the fifth core ticks the step");
    let after = emc(doc.project());
    assert_eq!(count(&after, "EMC-14"), 0, "the shield clears EMC-14");
    assert_eq!(
        count(&after, "EMC-01"),
        n01,
        "a shield does not move the wires"
    );
    assert_eq!(count(&after, "EMC-02"), n02);
    // Connecting it to PE at the cabinet end changes nothing the check asks.
    doc.transact("Connect the shield", |tx| {
        novo_cables::connect_shield(tx, id, 4, Some(novo_cables::ShieldConnection::Pe))
    })
    .unwrap();
    assert_eq!(count(&emc(doc.project()), "EMC-14"), 0);
    says(SHIELD, "The cable gets a fifth core, **SH**");
    says(SHIELD, "**EMC-14** for the analog wire is gone");
    says(SHIELD, "**EMC-02** and **EMC-01** are still there");
}

#[test]
fn the_programs_own_shield_repair_states_unstated_ends_all_round() {
    let mut doc = plc_cabinet();
    let id = transmitter_cable(doc.project()).id;
    let fix = novo_emc::Fix::AddShield { cable: id.raw() };
    assert!(fix.hint().contains("shielded cable"));
    doc.transact("EMC fix", |tx| {
        novo_emc::project::apply(tx, &fix).map(|_| ())
    })
    .unwrap();
    let cable = transmitter_cable(doc.project());
    assert!(cable.cores.iter().any(|c| c.shield));
    for key in ["emc.shield_a", "emc.shield_b"] {
        assert_eq!(
            cable.properties.get(key),
            Some(&novo_core::Value::Text("360".into())),
            "{key} is stated as all round"
        );
    }
    says(SHIELD, "**Use a shielded cable**");
    says(SHIELD, "all round (360 degrees)");
}

fn holds(check: &Check, doc: &Document) -> bool {
    let netlist = doc.project().netlist();
    let events = std::collections::BTreeSet::new();
    check.eval(&Context {
        project: doc.project(),
        netlist: &netlist,
        facts: &Facts::default(),
        events: &events,
    })
}

// ---------------------------------------------------------------- alu-305-ground-loop

#[test]
fn the_supply_of_the_loops_floats_in_the_plc_cabinet() {
    let doc = plc_cabinet();
    let joined: Check =
        serde_json::from_str(r#"{"wire": {"from": "-G1:L-", "to": "-G1:PE"}}"#).unwrap();
    assert!(!holds(&joined, &doc), "no wire joins -G1:L- and -G1:PE");
    // The loops really hang on that supply: the card's 0 V is the supply's 0 V.
    for pin in ["-A4:M", "-G1:L-"] {
        let on_0v: Check = serde_json::from_str(&format!(
            r#"{{"potential": {{"wire": "{pin}", "is": "0V"}}}}"#
        ))
        .unwrap();
        assert!(holds(&on_0v, &doc), "{pin} is on the potential 0V");
    }
    let pe: Check =
        serde_json::from_str(r#"{"potential": {"wire": "-G1:L-", "is": "PE"}}"#).unwrap();
    assert!(!holds(&pe, &doc), "the 0 V is not on PE");
    says(
        GROUND,
        "no wire joins the 0 V of **-G1** (marked 0V on the page) to its PE",
    );
}

#[test]
fn the_ground_loop_lesson_works_its_error_sum() {
    // 0.5 V across the 250 ohm card input alone: 2 mA, 12.5 percent of the 16 mA span.
    let ma: f64 = 0.5 / 250.0 * 1000.0;
    assert!((ma - 2.0).abs() < 1e-9);
    assert!((ma / 16.0 * 100.0 - 12.5).abs() < 1e-9);
    says(GROUND, "0.5 V / 250 Ω = 2 mA");
    says(GROUND, "2 of 16 mA is 12.5 percent");
    // The three-percent figure of the wrong answer: 0.5 mA of 16 mA.
    assert_eq!(format!("{:.1}", 0.5 / 16.0 * 100.0), "3.1");
}

// ---------------------------------------------------------------- loop budget (Check window)

fn loop_findings(project: &Project) -> Vec<String> {
    novo_checks::check(project)
        .into_iter()
        .map(|p| p.message)
        .filter(|m| m.starts_with("Loop of "))
        .collect()
}

fn state_loop(doc: &mut Document, supply: f64, min: f64, max_ma: f64, series: f64) {
    let b6 = doc
        .project()
        .devices()
        .find(|d| d.tag.to_string().ends_with("-B6"))
        .expect("the example has the transmitter -B6")
        .id;
    doc.transact("State the loop", |tx| {
        for (key, v) in [
            (novo_checks::loop_budget::SUPPLY_V, supply),
            (novo_checks::loop_budget::MIN_V, min),
            (novo_checks::loop_budget::MAX_MA, max_ma),
            (novo_checks::loop_budget::SERIES_OHM, series),
        ] {
            tx.set_property(b6, key, Some(novo_core::Value::Float(v)))?;
        }
        Ok(())
    })
    .unwrap();
}

#[test]
fn the_loop_budget_check_is_silent_until_the_transmitter_states_its_numbers() {
    let doc = plc_cabinet();
    assert!(loop_findings(doc.project()).is_empty());
}

#[test]
fn the_loop_budget_check_flags_a_loop_over_its_budget_and_one_with_unknown_wires() {
    let mut doc = plc_cabinet();
    // 24 V, 12 V minimum, 22 mA: 545 ohm. 250 ohm of card input leaves room, but the wires of the
    // example carry no length or section, so the budget is not proven.
    state_loop(&mut doc, 24.0, 12.0, 22.0, 250.0);
    let f = loop_findings(doc.project());
    assert_eq!(f.len(), 1, "{f:?}");
    assert!(f[0].contains("not proven"), "{}", f[0]);
    assert!(f[0].contains("of 545.5 ohm used"), "{}", f[0]);
    // 600 ohm in series is over the budget whatever the wires are.
    state_loop(&mut doc, 24.0, 12.0, 22.0, 600.0);
    let f = loop_findings(doc.project());
    assert_eq!(f.len(), 1, "{f:?}");
    assert!(f[0].contains("over (estimate)"), "{}", f[0]);
    assert!(
        f[0].contains("the budget is 545.5 ohm at 22 mA"),
        "{}",
        f[0]
    );
}

#[test]
fn the_loop_lesson_quotes_what_the_loop_budget_check_says_for_its_numbers() {
    let mut doc = plc_cabinet();
    state_loop(&mut doc, 20.0, 12.0, 20.0, 550.0);
    let f = loop_findings(doc.project());
    assert_eq!(f.len(), 1, "{f:?}");
    assert!(
        f[0].starts_with("Loop of =PLC+FLD-B6: 550.8 ohm in series"),
        "{}",
        f[0]
    );
    assert!(
        f[0].contains("the budget is 400 ohm at 20 mA (20 V supply, 12 V minimum)"),
        "{}",
        f[0]
    );
    for quoted in [
        "**=PLC+FLD-B6**",
        "20 V, 12 V, 20 mA and 550 Ω",
        "reports 550.8 Ω against 400 Ω",
        "plus 0.8 Ω of wire",
    ] {
        says(LOOP, quoted);
    }
}
