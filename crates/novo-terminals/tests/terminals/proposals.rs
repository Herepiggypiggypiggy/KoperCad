//! Part of the former single-file `terminals.rs`; no behaviour change.

use super::*;

#[test]
fn wires_crossing_a_location_boundary_get_suggested_terminals() {
    let mut doc = Document::default();
    doc.transact("Draw", |tx| {
        let page = tx.add_page("1")?;
        let k1 = tx.add_device(tag("=A1+CAB-K1"), "")?;
        let k2 = tx.add_device(tag("=A1+CAB-K2"), "")?;
        let m1 = tx.add_device(tag("=A1+FLD-M1"), "")?;
        let ks = row_of_pins(tx, page, k1, &["2", "4"], 40.0, 20.0)?;
        let k2s = row_of_pins(tx, page, k2, &["A1"], 80.0, 20.0)?;
        let ms = row_of_pins(tx, page, m1, &["U1", "V1"], 40.0, 100.0)?;
        tx.connect(Endpoint::pin(ks, 0), Endpoint::pin(ms, 0))?;
        tx.connect(Endpoint::pin(ms, 1), Endpoint::pin(ks, 1))?;
        // Inside the cabinet: no terminal needed.
        tx.connect(Endpoint::pin(ks, 1), Endpoint::pin(k2s, 0))?;
        Ok(())
    })
    .unwrap();
    let suggestions = suggest_terminals(doc.project());
    assert_eq!(suggestions.len(), 2);
    assert!(
        suggestions
            .iter()
            .all(|s| s.strip.to_string() == "=A1+CAB-X1")
    );
    assert_eq!(suggestions[0].at, Point::new(40.0, 60.0));
    assert_eq!(
        summarize_suggestions(&suggestions),
        "2 terminals on =A1+CAB-X1"
    );
    let (placed, _) = doc
        .transact("Accept", |tx| accept_suggestions(tx, &suggestions))
        .unwrap();
    assert_eq!(placed.len(), 2);
    let strip = strips(doc.project())[0];
    let s = screen(doc.project(), strip);
    let rows: Vec<_> = s
        .rows
        .iter()
        .map(|r| {
            (
                r.internal.join(","),
                r.terminal.clone(),
                r.external.join(","),
            )
        })
        .collect();
    assert_eq!(
        rows,
        [
            ("=A1+CAB-K1:2".into(), "1".into(), "=A1+FLD-M1:U1".into()),
            ("=A1+CAB-K1:4".into(), "2".into(), "=A1+FLD-M1:V1".into()),
        ]
    );
    // Accepted terminals end the suggestions.
    assert!(suggest_terminals(doc.project()).is_empty());
}

#[test]
fn wires_through_junctions_get_one_terminal_where_they_leave() {
    // One cabinet contact feeds two field motors through a junction: the
    // terminal goes on the wire from the contact to the junction, once.
    let mut doc = Document::default();
    let (feed, k1, m1, back, k2, through, out, k5, m3) = doc
        .transact("Draw", |tx| {
            let page = tx.add_page("1")?;
            let k1 = tx.add_device(tag("=A1+CAB-K1"), "")?;
            let m1 = tx.add_device(tag("=A1+FLD-M1"), "")?;
            let m2 = tx.add_device(tag("=A1+FLD-M2"), "")?;
            let ks = row_of_pins(tx, page, k1, &["2"], 40.0, 20.0)?;
            let m1s = row_of_pins(tx, page, m1, &["U1"], 40.0, 100.0)?;
            let m2s = row_of_pins(tx, page, m2, &["U1"], 80.0, 100.0)?;
            let j = tx.add_junction(page, Point::new(40.0, 60.0))?;
            let feed = tx.connect(Endpoint::pin(ks, 0), Endpoint::junction(j))?;
            tx.connect(Endpoint::junction(j), Endpoint::pin(m1s, 0))?;
            tx.connect(Endpoint::junction(j), Endpoint::pin(m2s, 0))?;
            // Two cabinet contacts joined at a junction, one wire out to
            // the field: the terminal goes on the wire that leaves.
            let k2 = tx.add_device(tag("=A1+CAB-K2"), "")?;
            let k3 = tx.add_device(tag("=A1+CAB-K3"), "")?;
            let k2s = row_of_pins(tx, page, k2, &["4"], 120.0, 20.0)?;
            let k3s = row_of_pins(tx, page, k3, &["4"], 160.0, 20.0)?;
            let m1v = row_of_pins(tx, page, m1, &["V1"], 120.0, 100.0)?;
            let j2 = tx.add_junction(page, Point::new(120.0, 40.0))?;
            tx.connect(Endpoint::pin(k2s, 0), Endpoint::junction(j2))?;
            tx.connect(Endpoint::pin(k3s, 0), Endpoint::junction(j2))?;
            let back = tx.connect(Endpoint::junction(j2), Endpoint::pin(m1v, 0))?;
            // Cabinet only, through a junction: nothing to suggest.
            let k4 = tx.add_device(tag("=A1+CAB-K4"), "")?;
            let k4s = row_of_pins(tx, page, k4, &["A1"], 200.0, 20.0)?;
            let j3 = tx.add_junction(page, Point::new(200.0, 40.0))?;
            tx.connect(Endpoint::pin(k4s, 0), Endpoint::junction(j3))?;
            tx.connect(Endpoint::junction(j3), Endpoint::pin(k3s, 0))?;
            // A junction with just two wires passes the connection
            // through: still one terminal, on the cabinet side.
            let k5 = tx.add_device(tag("=A1+CAB-K5"), "")?;
            let m3 = tx.add_device(tag("=A1+FLD-M3"), "")?;
            let k5s = row_of_pins(tx, page, k5, &["2"], 240.0, 20.0)?;
            let m3s = row_of_pins(tx, page, m3, &["U1"], 240.0, 100.0)?;
            let j4 = tx.add_junction(page, Point::new(240.0, 60.0))?;
            let through = tx.connect(Endpoint::pin(k5s, 0), Endpoint::junction(j4))?;
            let out = tx.connect(Endpoint::junction(j4), Endpoint::pin(m3s, 0))?;
            Ok((feed, k1, m1, back, k2, through, out, k5, m3))
        })
        .unwrap()
        .0;
    let suggestions = suggest_terminals(doc.project());
    let found: Vec<_> = suggestions
        .iter()
        .map(|s| (s.wire, s.internal, s.external, s.strip.to_string()))
        .collect();
    let m2 = doc
        .project()
        .devices()
        .find(|d| d.tag.to_string() == "=A1+FLD-M2")
        .unwrap()
        .id;
    assert_eq!(
        found,
        [
            (feed, k1, m1.min(m2), "=A1+CAB-X1".into()),
            (back, k2, m1, "=A1+CAB-X1".into()),
            (through, k5, m3, "=A1+CAB-X1".into()),
        ]
    );
    // Declining it declines the connection: the field-side wire does not
    // take its place.
    doc.transact("Decline", |tx| dismiss_suggestion(tx, through))
        .unwrap();
    assert!(
        suggest_terminals(doc.project())
            .iter()
            .all(|s| s.internal != k5)
    );
    assert!(
        doc.project()
            .is_dismissed(DISMISS_KEY, &[novo_core::AnyId::from(through)])
    );
    doc.undo().unwrap();
    // A decline on any wire of the connection counts, so one recorded on
    // the field-side wire (an edit may change which wire is chosen) holds.
    doc.transact("Decline", |tx| dismiss_suggestion(tx, out))
        .unwrap();
    assert!(
        suggest_terminals(doc.project())
            .iter()
            .all(|s| s.internal != k5)
    );
    // Restoring from another wire of the connection (the chosen one, as a
    // list of declines would) brings the connection back.
    doc.transact("Restore", |tx| restore_suggestion(tx, through))
        .unwrap();
    assert_eq!(suggest_terminals(doc.project()), suggestions);
    assert_eq!(doc.project().dismissals().count(), 0);
    doc.transact("Accept", |tx| accept_suggestions(tx, &suggestions))
        .unwrap();
    assert!(suggest_terminals(doc.project()).is_empty());
}

#[test]
fn accepting_all_numbers_terminals_in_drawing_order() {
    // Wires drawn right to left, and suggestions handed over in reverse:
    // the terminals are still numbered left to right.
    let mut doc = Document::default();
    doc.transact("Draw", |tx| {
        let page = tx.add_page("1")?;
        let k1 = tx.add_device(tag("=A1+CAB-K1"), "")?;
        let m1 = tx.add_device(tag("=A1+FLD-M1"), "")?;
        let ks = row_of_pins(tx, page, k1, &["2", "4", "6"], 40.0, 20.0)?;
        let ms = row_of_pins(tx, page, m1, &["U1", "V1", "W1"], 40.0, 100.0)?;
        for i in [2u16, 0, 1] {
            tx.connect(Endpoint::pin(ks, i), Endpoint::pin(ms, i))?;
        }
        Ok(())
    })
    .unwrap();
    let mut suggestions = suggest_terminals(doc.project());
    assert_eq!(suggestions.len(), 3);
    suggestions.reverse();
    doc.transact("Accept", |tx| accept_suggestions(tx, &suggestions))
        .unwrap();
    let strip = strips(doc.project())[0];
    let rows: Vec<(String, String)> = screen(doc.project(), strip)
        .rows
        .iter()
        .map(|r| (r.terminal.clone(), r.external.join(",")))
        .collect();
    assert_eq!(
        rows,
        [
            ("1", "=A1+FLD-M1:U1"),
            ("2", "=A1+FLD-M1:V1"),
            ("3", "=A1+FLD-M1:W1"),
        ]
        .map(|(t, e)| (t.to_string(), e.to_string()))
    );
}

#[test]
fn accepting_all_numbers_horizontal_wires_of_any_length_top_to_bottom() {
    // Review of #64: a column of horizontal wires to field devices at
    // different distances numbered by the wires' midpoints (2, 1, 3).
    let mut doc = Document::default();
    doc.transact("Draw", |tx| {
        let page = tx.add_page("1")?;
        let k1 = tx.add_device(tag("=A1+CAB-K1"), "")?;
        let ks = tx.place_symbol(
            page,
            "test/block",
            Placement::at(Point::new(40.0, 20.0)),
            vec![
                Pin::new("2", 0.0, 0.0),
                Pin::new("4", 0.0, 8.0),
                Pin::new("6", 0.0, 16.0),
            ],
            SymbolRole::Device {
                device: k1,
                main: true,
            },
        )?;
        for (i, x) in [200.0, 180.0, 220.0].into_iter().enumerate() {
            let m = tx.add_device(tag(&format!("=A1+FLD-M{}", i + 1)), "")?;
            let y = 20.0 + 8.0 * i as f64;
            let ms = row_of_pins(tx, page, m, &["1"], x, y)?;
            tx.connect(Endpoint::pin(ks, i as u16), Endpoint::pin(ms, 0))?;
        }
        Ok(())
    })
    .unwrap();
    let suggestions = suggest_terminals(doc.project());
    assert_eq!(suggestions.len(), 3);
    doc.transact("Accept", |tx| accept_suggestions(tx, &suggestions))
        .unwrap();
    let strip = strips(doc.project())[0];
    let rows: Vec<(String, String)> = screen(doc.project(), strip)
        .rows
        .iter()
        .map(|r| (r.terminal.clone(), r.internal.join(",")))
        .collect();
    assert_eq!(
        rows,
        [
            ("1", "=A1+CAB-K1:2"),
            ("2", "=A1+CAB-K1:4"),
            ("3", "=A1+CAB-K1:6"),
        ]
        .map(|(t, i)| (t.to_string(), i.to_string()))
    );
}

/// Wires side by side get their terminals in one straight row, though their field devices stand at
/// different heights; also when the terminals are accepted one at a time.
#[test]
fn terminals_on_wires_side_by_side_stand_in_one_row() {
    let draw = || {
        let mut doc = Document::default();
        doc.transact("Draw", |tx| {
            let page = tx.add_page("1")?;
            let k1 = tx.add_device(tag("=A1+CAB-K1"), "")?;
            let ks = row_of_pins(tx, page, k1, &["2", "4", "6", "8"], 40.0, 20.0)?;
            // The last one stands so high that its wire does not reach the row.
            for (i, y) in [100.0, 124.0, 100.0, 34.0].into_iter().enumerate() {
                let m = tx.add_device(tag(&format!("=A1+FLD-M{}", i + 1)), "")?;
                let x = tx.project().endpoint_position(Endpoint::pin(ks, i as u16));
                let ms = row_of_pins(tx, page, m, &["U1"], x.unwrap().x, y)?;
                tx.connect(Endpoint::pin(ks, i as u16), Endpoint::pin(ms, 0))?;
            }
            Ok(())
        })
        .unwrap();
        doc
    };
    let heights = |doc: &Document| -> Vec<f64> {
        let mut all: Vec<_> = suggest_terminals(doc.project())
            .iter()
            .map(|s| s.at)
            .collect();
        all.sort_by(|a, b| a.x.total_cmp(&b.x));
        all.iter().map(|p| p.y).collect()
    };
    let mut doc = draw();
    let first = heights(&doc);
    assert_eq!(first, [60.0, 60.0, 60.0, 27.0]);
    doc.transact("Accept one", |tx| {
        let all = suggest_terminals(tx.project());
        accept_suggestions(tx, &all[..1])
    })
    .unwrap();
    assert_eq!(heights(&doc), first[1..]);
}
