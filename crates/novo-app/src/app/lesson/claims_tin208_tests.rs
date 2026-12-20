//! What the four power and protection lessons (TIN-208) say about the pump station, checked
//! against the engines: the cable-drop figures, the short-circuit rows, the protection window's
//! verdicts and the single-line report's fault levels. The lesson text is the claim; these tests
//! read it against the code.

use novo_checks::calc::tables::TableSet;
use novo_checks::calc_view::{CalcSheet, StarterChoice, calc_sheet};
use novo_core::{Document, Project, Value, Wire};
use novo_examples::build::build_spec;
use novo_examples::spec::embedded::pump_station;

fn station() -> Document {
    let mut doc = Document::new(Project::new("tin208"));
    build_spec(&mut doc, &pump_station()).unwrap();
    doc
}

fn dev(doc: &mut Document, who: &str, key: &str, v: Value) {
    let id = doc
        .project()
        .devices()
        .find(|d| d.tag.to_string().ends_with(who))
        .unwrap_or_else(|| panic!("no device {who}"))
        .id;
    doc.transact("d", |tx| tx.set_property(id, key, Some(v)))
        .unwrap();
}

fn wire(doc: &mut Document, num: &str, key: &str, v: f64) {
    let id = doc
        .project()
        .all::<Wire>()
        .find(|w| w.number.as_deref() == Some(num))
        .unwrap_or_else(|| panic!("no wire {num}"))
        .id;
    doc.transact("w", |tx| tx.set_property(id, key, Some(Value::Float(v))))
        .unwrap();
}

fn sheet(doc: &Document) -> CalcSheet {
    let p = doc.project();
    calc_sheet(
        p,
        &p.netlist(),
        StarterChoice::default(),
        &TableSet::builtin(),
    )
}

/// The text of every row of one circuit, joined, plus the circuit's smallest section.
fn rows(doc: &Document, who: &str) -> (String, Option<Option<f64>>) {
    let s = sheet(doc);
    let c = s
        .circuits
        .iter()
        .find(|c| c.tag.ends_with(who))
        .unwrap_or_else(|| panic!("no circuit {who}"));
    let text = c
        .report
        .as_ref()
        .map(|r| {
            r.rows
                .iter()
                .map(|row| format!("{:?} {} | {}", row.status, row.title, row.text))
                .collect::<Vec<_>>()
                .join("\n")
        })
        .unwrap_or_default();
    (text, c.smallest_section_mm2)
}

#[test]
fn the_cable_drop_lesson_quotes_the_drop_and_the_smallest_section() {
    let mut doc = station();
    dev(&mut doc, "-Q1", "rated_current_a", Value::Float(10.0));
    wire(&mut doc, "17", "length_m", 40.0);
    wire(&mut doc, "17", "load_current_a", 5.0);
    let (text, _) = rows(&doc, "-Q1");
    println!("{text}");
    assert!(text.contains("0.71") && text.contains("100 kA"), "{text}");
    wire(&mut doc, "17", "length_m", 400.0);
    let (text, smallest) = rows(&doc, "-Q1");
    println!("{text}");
    assert!(text.contains("7.15"), "{text}");
    assert_eq!(smallest, Some(Some(4.0)));
}

#[test]
fn the_short_circuit_lesson_quotes_the_breaking_capacity_and_the_minimum_fault() {
    let mut doc = station();
    dev(&mut doc, "-Q10", "breaking_capacity_ka", Value::Float(6.0));
    dev(&mut doc, "-Q10", "trip_curve", Value::Text("C".into()));
    wire(&mut doc, "10", "length_m", 40.0);
    let (text, smallest) = rows(&doc, "-Q10");
    println!("{text}");
    assert!(text.contains("10 kA") && text.contains("6 kA"), "{text}");
    assert_eq!(smallest, Some(None), "no listed section passes");
    assert!(text.contains("343") && text.contains("0.1 s"), "{text}");
    dev(&mut doc, "-Q10", "breaking_capacity_ka", Value::Float(10.0));
    wire(&mut doc, "10", "length_m", 250.0);
    let (text, _) = rows(&doc, "-Q10");
    println!("{text}");
    assert!(
        text.contains("55 A") && text.contains("0.15 s") && text.contains("8.93"),
        "{text}"
    );
}

#[test]
fn the_protection_lesson_quotes_the_cable_damage_verdicts() {
    let mut doc = station();
    let verdicts = |doc: &Document| {
        let p = doc.project();
        let study = novo_checks::protection::model::Study::read(p, &p.netlist());
        let line = novo_reports::single_line::build(p);
        let plot = novo_checks::protection::plot::CoordinationPlot::read(p, &study, &line);
        assert!(plot.motors.is_empty());
        plot.checks
            .iter()
            .map(|c| format!("{:?}: {}", c.status, c.text))
            .collect::<Vec<_>>()
            .join("\n")
    };
    for (a, want) in [
        (10.0, "not guaranteed"),
        (16.0, "too slow at 77 A: the cable is damaged after 5.0 s"),
        (6.0, "clears before the cable is damaged from 77 A to 545 A"),
    ] {
        dev(&mut doc, "-Q1", "rated_current_a", Value::Float(a));
        let t = verdicts(&doc);
        println!("{a}: {t}");
        assert!(t.contains(want), "{a} A: {t}");
    }
}

#[test]
fn the_single_line_lesson_quotes_the_fault_levels_after_one_length() {
    let mut doc = station();
    wire(&mut doc, "17", "length_m", 30.0);
    let line = novo_reports::single_line::build(doc.project());
    for n in &line.nodes {
        println!(
            "{} {:?} ik {:?} exact {}",
            n.tag, n.kind, n.ik_ka.value, n.ik_exact
        );
    }
    // Only the breaker after a complete run would be exact; here the length sits below -Q1.
    for who in ["-K1", "-U1"] {
        let n = line.nodes.iter().find(|n| n.tag.ends_with(who)).unwrap();
        let ik = n.ik_ka.value.unwrap();
        assert!((ik - 1.15).abs() < 0.01, "{who}: {ik}");
    }
    let q1 = line.nodes.iter().find(|n| n.tag.ends_with("-Q1")).unwrap();
    assert!(
        q1.ik_ka.value.unwrap() > 9.9 && !q1.ik_exact,
        "-Q1 keeps its ceiling"
    );
}

#[test]
fn the_other_breaker_stays_a_ceiling() {
    let mut doc = station();
    wire(&mut doc, "17", "length_m", 30.0);
    let line = novo_reports::single_line::build(doc.project());
    let q2 = line.nodes.iter().find(|n| n.tag.ends_with("-Q2")).unwrap();
    assert!(!q2.ik_exact && q2.ik_ka.value.unwrap() > 9.9);
}
