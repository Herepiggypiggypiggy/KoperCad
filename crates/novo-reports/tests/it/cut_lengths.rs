//! Every document that tells the workshop how long to cut a wire gives the
//! same length: the routed length plus the allowance at both ends (B7-849).

use novo_core::{DeviceTag, Document, MountingPlate, Point, RailKind, Wire};
use novo_reports::packet::circuit_sheets;
use novo_reports::{
    AssemblyChecklist, BenchCut, CsvOptions, CutList, Labels, Report, ReportOutput, WireCut,
    WireCutJob, wire_cut_csv, wire_cut_jobs,
};
use novo_tests::motor_starter;

fn cabinet() -> Document {
    let mut doc = Document::default();
    let h = motor_starter(&mut doc).expect("fixture builds");
    doc.transact("Cabinet", |tx| {
        let cab = tx.add_structure(DeviceTag::parse("+CAB")?, "Cabinet", true)?;
        tx.set_plate(
            cab,
            Some(MountingPlate {
                width: 800.0,
                height: 600.0,
                margin: 10.0,
            }),
        )?;
        tx.place_device(h.f1, cab, Point::new(100.0, 100.0), false, None)?;
        tx.place_device(h.k1, cab, Point::new(400.0, 100.0), false, None)?;
        let duct = tx.add_rail(cab, 50.0, 250.0, 700.0, RailKind::Duct)?;
        tx.set_rail_size(duct, 700.0, 50.0, 60.0)?;
        Ok(())
    })
    .expect("layout");
    let wires: Vec<_> = doc.project().wires().map(|w| w.id).collect();
    doc.transact("Sizes", |tx| {
        for id in wires {
            tx.update::<Wire>(id, |w| {
                w.cross_section_mm2 = Some(1.5);
                w.color = Some("BK".into());
            })?;
        }
        Ok(())
    })
    .expect("sizes");
    doc
}

/// `~602` and `602` are the same length.
fn mm(text: &str) -> f64 {
    text.trim_start_matches('~').parse().expect(text)
}

/// The cut length of every row of every table with these columns, keyed by
/// the two ends.
fn lengths(out: &ReportOutput, cut: &str) -> Vec<(String, String, f64)> {
    let mut found = Vec::new();
    for s in &out.sections {
        let (Some(c), Some(f), Some(t)) = (s.column(cut), s.column("from"), s.column("to")) else {
            continue;
        };
        for row in &s.rows {
            // Device and test rows of a circuit sheet have no cut length.
            if row.cells[c].to_string().is_empty() {
                continue;
            }
            found.push((
                row.cells[f].to_string(),
                row.cells[t].to_string(),
                row.cells[c]
                    .to_string()
                    .trim_start_matches('~')
                    .parse()
                    .unwrap_or_else(|_| panic!("{}: {:?}", s.key, row.cells)),
            ));
        }
    }
    found
}

fn job<'a>(jobs: &'a [WireCutJob], from: &str, to: &str) -> &'a WireCutJob {
    jobs.iter()
        .find(|j| j.end_a.designation == from && j.end_b.designation == to)
        .unwrap_or_else(|| panic!("no job {from} to {to}"))
}

#[test]
fn every_document_gives_the_same_cut_length() {
    let doc = cabinet();
    let project = doc.project();
    let jobs = wire_cut_jobs(project);
    assert!(jobs.iter().all(|j| j.cut_mm == j.length_mm + 20.0));

    for (what, out, column) in [
        ("cut list", CutList::default().generate(project), "cut_mm"),
        ("wire production", WireCut.generate(project), "cut"),
        ("bench cut list", BenchCut.generate(project), "cut"),
        ("circuit sheets", circuit_sheets(project, &jobs), "cut"),
        (
            "assembly checklist",
            AssemblyChecklist.generate(project),
            "cut_mm",
        ),
    ] {
        let found = lengths(&out, column);
        assert!(!found.is_empty(), "{what} lists no wire");
        for (from, to, cut) in found {
            assert_eq!(cut, job(&jobs, &from, &to).cut_mm, "{what}: {from} to {to}");
        }
    }

    let csv = wire_cut_csv(&jobs, &CsvOptions::default());
    let header: Vec<&str> = csv.lines().next().unwrap().split(',').collect();
    let at = header
        .iter()
        .position(|h| h.trim_start_matches('\u{feff}') == "Cut mm")
        .expect("Cut mm column");
    for (line, j) in csv.lines().skip(1).zip(&jobs) {
        assert_eq!(mm(line.split(',').nth(at).unwrap()), j.cut_mm, "{line}");
    }

    let labels = Labels.generate(project);
    let pieces = labels.section("cuts").expect("cut piece labels");
    assert_eq!(pieces.rows.len(), jobs.len());
    for (row, j) in pieces.rows.iter().zip(&jobs) {
        let text: Vec<String> = row.cells.iter().map(|c| c.to_string()).collect();
        let text = text.join(" ");
        assert!(text.contains(&format!("{} mm ", j.cut_mm)), "{text}");
    }
}
