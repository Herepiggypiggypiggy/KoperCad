//! Part of the former single-file `reports.rs`; no behaviour change.

use super::*;

#[test]
fn wire_list_runs_pin_to_pin() {
    let (doc, _) = starter();
    let wires = report(&doc, "wires");
    // The first eight columns; the cut length has its own tests.
    let first_eight = |rows: Vec<Vec<String>>| -> Vec<Vec<String>> {
        rows.into_iter().map(|r| r[..8].to_vec()).collect()
    };
    assert_eq!(
        first_eight(rows(&wires, "wires")),
        strings(&[
            &["", "=A1+CAB-F1:2", "=A1+CAB-K1:1", "L1", "", "", "", "1.1"],
            &["", "=A1+CAB-K1:2", "=A1+CAB-F2:1", "L1", "", "", "", "1.1"],
            &["", "=A1+CAB-F2:2", "=A1+CAB-X1:1", "L1", "", "", "", "1.1"],
            &[
                "",
                "=A1+CAB-X1:1",
                "=A1+FLD-M1:U1",
                "L1",
                "",
                "1.5",
                "=A1-W1 BK",
                "1.1"
            ],
            &["", "=A1+CAB-F1:4", "=A1+CAB-K1:3", "L2", "", "", "", "1.2"],
            &["", "=A1+CAB-K1:4", "=A1+CAB-F2:3", "L2", "", "", "", "1.2"],
            &["", "=A1+CAB-F2:4", "=A1+CAB-X1:2", "L2", "", "", "", "1.2"],
            &[
                "",
                "=A1+CAB-X1:2",
                "=A1+FLD-M1:V1",
                "L2",
                "",
                "1.5",
                "=A1-W1 BN",
                "1.2"
            ],
            &["", "=A1+CAB-F1:6", "=A1+CAB-K1:5", "L3", "", "", "", "1.2"],
            &["", "=A1+CAB-K1:6", "=A1+CAB-F2:5", "L3", "", "", "", "1.2"],
            &["", "=A1+CAB-F2:6", "=A1+CAB-X1:3", "L3", "", "", "", "1.2"],
            &[
                "",
                "=A1+CAB-X1:3",
                "=A1+FLD-M1:W1",
                "L3",
                "",
                "1.5",
                "=A1-W1 GY",
                "1.2"
            ],
            &[
                "",
                "=A1+CAB-X1:PE",
                "=A1+FLD-M1:PE",
                "PE",
                "",
                "1.5",
                "=A1-W1 GNYE",
                "1.2"
            ],
            &["", "=A1+CAB-F3:2", "=A1+CAB-S0:11", "L", "", "", "", "2.1"],
            // The T-junction below -S0 becomes a daisy chain, top to bottom.
            &["", "=A1+CAB-S0:12", "=A1+CAB-S1:13", "L", "", "", "", "2.1"],
            &["", "=A1+CAB-S1:13", "=A1+CAB-K1:13", "L", "", "", "", "2.1"],
            &["", "=A1+CAB-S1:14", "=A1+CAB-K1:14", "L", "", "", "", "2.1"],
            &["", "=A1+CAB-K1:14", "=A1+CAB-F2:95", "L", "", "", "", "2.2"],
            &["", "=A1+CAB-F2:96", "=A1+CAB-K1:A1", "L", "", "", "", "2.1"],
        ])
    );
    // The supply feeds (L1 into -F1, -K1:A2 to N) are not wiring work.
    let all = rows(&wires, "wires");
    assert!(
        !all.iter()
            .any(|r| r[1].ends_with(":A2") || r[2].ends_with(":A2"))
    );
    // Rows point back at their wires.
    assert!(wires.sections[0].rows.iter().all(|r| !r.sources.is_empty()));
}

#[test]
fn wire_list_reads_numbers_colours_and_joins_interruption_points() {
    let (mut doc, h) = starter();
    doc.transact("Number and continue", |tx| {
        let wire = tx
            .project()
            .wires_at(Endpoint::pin(h.k1_coil, 0))
            .next()
            .expect("coil wire");
        tx.update::<Wire>(wire, |w| {
            w.number = Some("12".into());
            w.color = Some("BU".into());
            w.cross_section_mm2 = Some(0.75);
        })?;
        // -K1:A2 continues to page 3 through an interruption point "N1".
        let page3 = tx.add_page("3")?;
        let on2 = tx.place_symbol(
            h.control_page,
            "iec/connectivity/interruption",
            Placement::at(Point::new(80.0, 184.0)),
            vec![Pin::new("1", 0.0, 0.0)],
            SymbolRole::Interruption { name: "N1".into() },
        )?;
        let on3 = tx.place_symbol(
            page3,
            "iec/connectivity/interruption",
            Placement::at(Point::new(20.0, 20.0)),
            vec![Pin::new("1", 0.0, 0.0)],
            SymbolRole::Interruption { name: "N1".into() },
        )?;
        let h1 = tx.add_device(DeviceTag::parse("=A1+CAB-H1")?, "Lamp")?;
        let lamp = tx.place_symbol(
            page3,
            "iec/signalling/lamp",
            Placement::at(Point::new(20.0, 40.0)),
            vec![Pin::new("X1", 0.0, 0.0), Pin::new("X2", 0.0, 16.0)],
            SymbolRole::Device {
                device: h1,
                main: true,
            },
        )?;
        tx.connect(Endpoint::pin(h.k1_coil, 1), Endpoint::pin(on2, 0))?;
        tx.connect(Endpoint::pin(on3, 0), Endpoint::pin(lamp, 1))?;
        Ok(())
    })
    .expect("edit");
    let wires = report(&doc, "wires");
    let all = rows(&wires, "wires");
    let coil = all
        .iter()
        .find(|r| r[2] == "=A1+CAB-K1:A1")
        .expect("coil row");
    assert_eq!(coil[0], "12");
    assert_eq!(coil[4], "BU");
    assert_eq!(coil[5], "0.75");
    let numeric = &wires.sections[0].rows[all
        .iter()
        .position(|r| r[2] == "=A1+CAB-K1:A1")
        .expect("row")]
    .cells[5];
    assert_eq!(numeric, &Cell::Number(0.75));
    // -K1:A2 now reaches -H1:X2 on page 3 (it also touches the N feed).
    let across = all
        .iter()
        .find(|r| r[1] == "=A1+CAB-K1:A2")
        .expect("continued connection");
    assert_eq!(across[2], "=A1+CAB-H1:X2");
    assert_eq!(across[3], "N");
}
