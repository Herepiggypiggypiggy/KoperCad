//! PW-B-041: the breaking capacity judged is the breaker's own, never a planned figure.

use novo_checks::calc::tables::TableSet;
use novo_checks::calc_view::{StarterChoice, calc_sheet};
use novo_checks::{ProblemKind, Severity, check};
use novo_core::{
    DeviceId, DeviceTag, Document, Endpoint, Part, Pin, Placement, Point, SymbolRole, Value, Wire,
};

/// A breaker with a wired load, on a supply of `supply_ka`.
fn board(supply_ka: f64, description: &str, on_device: &[(&str, Value)]) -> (Document, DeviceId) {
    let mut doc = Document::default();
    let id = doc
        .transact("Board", |tx| {
            tx.set_info(|i| {
                i.properties
                    .insert("supply.short_circuit_ka".into(), supply_ka.into());
            })?;
            let page = tx.add_page("1")?;
            let q = tx.add_device(DeviceTag::product("Q1"), "")?;
            if !description.is_empty() {
                let part = tx.add_part("Maker", "B-1")?;
                tx.update::<Part>(part, |p| p.description = description.to_owned())?;
                tx.assign_part(q, part)?;
            }
            tx.set_property(q, "rated_current_a", Some(16.0.into()))?;
            tx.set_property(q, "trip_curve", Some(Value::Text("C".into())))?;
            for (key, value) in on_device {
                tx.set_property(q, *key, Some(value.clone()))?;
            }
            let breaker = tx.place_symbol(
                page,
                "iec/protection/mcb_1p",
                Placement::at(Point::new(0.0, 0.0)),
                vec![Pin::new("1", 0.0, 0.0), Pin::new("2", 0.0, 10.0)],
                SymbolRole::Device {
                    device: q,
                    main: true,
                },
            )?;
            let lamp = tx.add_device(DeviceTag::product("E1"), "")?;
            let load = tx.place_symbol(
                page,
                "iec/signaling/lamp",
                Placement::at(Point::new(0.0, 40.0)),
                vec![Pin::new("X1", 0.0, 0.0)],
                SymbolRole::Device {
                    device: lamp,
                    main: true,
                },
            )?;
            let wire = tx.connect(Endpoint::pin(breaker, 1), Endpoint::pin(load, 0))?;
            tx.set_property(wire, "length_m", Some(10.0.into()))?;
            tx.update::<Wire>(wire, |w| w.cross_section_mm2 = Some(2.5))?;
            Ok(q)
        })
        .unwrap()
        .0;
    (doc, id)
}

/// The Issues lines about breaking capacity and the status of the Calculations row.
fn judged(doc: &Document) -> (Vec<(Severity, String)>, Option<String>) {
    let netlist = doc.project().netlist();
    let issues = check(doc.project())
        .into_iter()
        .filter(|p| p.kind == ProblemKind::ShortCircuit && p.message.contains("break"))
        .map(|p| (p.severity, p.message))
        .collect();
    let sheet = calc_sheet(
        doc.project(),
        &netlist,
        StarterChoice::default(),
        &TableSet::builtin(),
    );
    let row = sheet.circuits[0].report.as_ref().and_then(|r| {
        r.rows
            .iter()
            .find(|r| r.title == "Breaking capacity")
            .map(|r| format!("{:?}", r.status))
    });
    (issues, row)
}

const PLANNED: &[(&str, Value)] = &[];

fn planned(ka: f64) -> [(&'static str, Value); 2] {
    [
        ("breaking_capacity_ka", Value::Float(ka)),
        (
            "breaking_capacity_ka_basis",
            Value::Text("estimated".into()),
        ),
    ]
}

#[test]
fn a_part_that_is_too_small_fails_whatever_the_planner_stored() {
    for stored in [PLANNED.to_vec(), planned(100.0).to_vec()] {
        let (doc, _) = board(100.0, "Circuit breaker C 16 A, 6 kA", &stored);
        let (issues, row) = judged(&doc);
        assert_eq!(issues.len(), 1, "{issues:?}");
        assert_eq!(issues[0].0, Severity::Error);
        assert!(issues[0].1.contains("6 kA"), "{}", issues[0].1);
        assert_eq!(row.as_deref(), Some("Fail"));
    }
}

#[test]
fn an_exact_and_a_sufficient_rating_pass() {
    for text in ["C 16 A, 10 kA", "C 16 A, 25 kA"] {
        let (doc, _) = board(10.0, text, PLANNED);
        let (issues, row) = judged(&doc);
        assert!(issues.is_empty(), "{issues:?}");
        assert_eq!(row.as_deref(), Some("Pass"));
    }
}

#[test]
fn an_estimate_alone_is_reported_as_not_known_and_never_passes() {
    let (doc, _) = board(100.0, "Circuit breaker C 16 A", &planned(100.0));
    let (issues, row) = judged(&doc);
    assert_eq!(issues.len(), 1, "{issues:?}");
    assert_eq!(issues[0].0, Severity::Warning);
    assert!(issues[0].1.contains("not known"), "{}", issues[0].1);
    assert_ne!(row.as_deref(), Some("Pass"));
}

#[test]
fn an_entered_value_counts_before_the_text_of_a_part() {
    let entered = [("breaking_capacity_ka", Value::Float(6.0))];
    let (doc, _) = board(10.0, "C 16 A, 10 kA", &entered);
    assert_eq!(judged(&doc).1.as_deref(), Some("Fail"));
    let entered = [("breaking_capacity_ka", Value::Float(10.0))];
    let (doc, _) = board(10.0, "C 16 A", &entered);
    assert_eq!(judged(&doc).1.as_deref(), Some("Pass"));
}

#[test]
fn a_maker_back_up_pair_covers_a_small_breaker_only_up_to_its_limit() {
    // Without an upstream device there is nothing to back it up.
    let pairs = [("backup_pairs", Value::Text("F0=25".into()))];
    let (doc, _) = board(10.0, "C 16 A, 6 kA", &pairs);
    assert_eq!(judged(&doc).1.as_deref(), Some("Fail"));
}

#[test]
fn an_upstream_breaker_in_the_makers_table_covers_the_small_one() {
    for (limit, row) in [("F0=25", "Pass"), ("F0=6", "Fail")] {
        let pairs = [("backup_pairs", Value::Text(limit.into()))];
        let (mut doc, q) = board(10.0, "C 16 A, 6 kA", &pairs);
        doc.transact("Upstream breaker", |tx| {
            let page = tx.project().pages().next().map(|p| p.id).expect("a page");
            let f = tx.add_device(DeviceTag::product("F0"), "")?;
            for (key, value) in [
                ("rated_current_a", Value::Float(63.0)),
                ("breaking_capacity_ka", Value::Float(50.0)),
                ("trip_curve", Value::Text("C".into())),
                ("type_designation", Value::Text("F0".into())),
            ] {
                tx.set_property(f, key, Some(value))?;
            }
            let up = tx.place_symbol(
                page,
                "iec/protection/mcb_1p",
                Placement::at(Point::new(0.0, 0.0)),
                vec![Pin::new("1", 0.0, 0.0), Pin::new("2", 0.0, 10.0)],
                SymbolRole::Device {
                    device: f,
                    main: true,
                },
            )?;
            let down = tx
                .project()
                .symbols()
                .find(|s| matches!(s.role, SymbolRole::Device { device, .. } if device == q))
                .map(|s| s.id)
                .expect("the breaker");
            tx.connect(Endpoint::pin(up, 1), Endpoint::pin(down, 0))?;
            Ok(())
        })
        .unwrap();
        let netlist = doc.project().netlist();
        let sheet = calc_sheet(
            doc.project(),
            &netlist,
            StarterChoice::default(),
            &TableSet::builtin(),
        );
        let entry = sheet.circuits.iter().find(|c| c.tag == "-Q1").unwrap();
        let found = entry
            .report
            .as_ref()
            .unwrap()
            .rows
            .iter()
            .find(|r| r.title == "Breaking capacity")
            .unwrap();
        assert_eq!(format!("{:?}", found.status), row, "{}", found.text);
    }
}
