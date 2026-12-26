//! What the ALU-305 lessons of group B (I/O list with spares, PROFINET topology, IO-Link, remote I/O) quote.
//! Engine claims are read from the real PLC cabinet example (the I/O list rows, the cables, a new station's
//! first address); physics (cable drop) is worked from its formula here and guideline tables are not quoted, and every test also checks the lesson text still says the quoted value, so an edit of
//! either side fails. Registered in the lesson's own `assets/lessons/<id>/claims.toml`.

use novo_core::{Cable, Project};
use novo_plc::commands::{NewCardLayout, add_card};
use novo_plc::index::PlcIndex;
use novo_plc::io::IoRow;
use novo_symbols::{Library, Pack};

const SPARES: &str =
    include_str!("../../../../../assets/lessons/alu-305-io-list-spares/lesson.toml");
const TOPOLOGY: &str =
    include_str!("../../../../../assets/lessons/alu-305-profinet-topology/lesson.toml");
const IO_LINK: &str = include_str!("../../../../../assets/lessons/alu-305-io-link/lesson.toml");
const REMOTE: &str = include_str!("../../../../../assets/lessons/alu-305-remote-io/lesson.toml");

/// The lesson text without its `#` comment lines: only what a learner can read is claimed.
fn shown(text: &str) -> String {
    text.lines()
        .filter(|l| !l.trim_start().starts_with('#'))
        .collect::<Vec<_>>()
        .join("\n")
}

fn says(text: &str, what: &str) {
    assert!(text.contains(what), "the lesson no longer says `{what}`");
}

fn plc_cabinet() -> Project {
    let mut doc = crate::backend::new_document("PLC cabinet").unwrap();
    novo_examples::gallery::plc::build_plc_example(&mut doc).unwrap();
    doc.into_project()
}

fn rows(project: &Project) -> Vec<IoRow> {
    let library = Library::shared(Pack::Iec);
    PlcIndex::build(project, library).io_rows(project)
}

fn of_card<'a>(rows: &'a [IoRow], suffix: &str) -> Vec<&'a IoRow> {
    rows.iter()
        .filter(|r| r.card_tag.ends_with(suffix))
        .collect()
}

#[test]
fn the_spares_lesson_quotes_the_spare_rows_of_the_plc_cabinet() {
    let project = plc_cabinet();
    let all = rows(&project);
    let a2 = of_card(&all, "-A2");
    assert_eq!(a2.len(), 16, "-A2 is a 16 input card");
    let spare = a2.iter().filter(|r| r.spare).count();
    assert_eq!(spare, 4, "four of its sixteen channels are spare");
    assert_eq!(a2.len() - spare, 12, "twelve inputs carry a signal");
    assert_eq!(spare as f64 / 16.0 * 100.0, 25.0);
    says(SPARES, "4 of 16 channels: a quarter");
    says(SPARES, "Twelve inputs carry a signal");
    says(SPARES, "25 %");
    // One more signal takes one spare: three of sixteen is 18.75 %.
    assert_eq!((spare - 1) as f64 / 16.0 * 100.0, 18.75);
    says(SPARES, "18.75 %");
    says(SPARES, "3 spare rows");
}

#[test]
fn the_spares_lesson_quotes_the_stop_signal_as_a_break_contact() {
    let project = plc_cabinet();
    let all = rows(&project);
    let stop = all
        .iter()
        .find(|r| r.signal == "Stop")
        .expect("the example has a Stop signal");
    assert!(
        stop.connected
            .iter()
            .any(|(name, _)| name.ends_with("S2:12")),
        "Stop ends on pin 12 of -S2: {:?}",
        stop.connected
    );
    let start = all.iter().find(|r| r.signal == "Start").unwrap();
    assert!(
        start
            .connected
            .iter()
            .any(|(name, _)| name.ends_with("S1:14"))
    );
    says(SPARES, "pin 12 of **-S2**, the break contact (11-12)");
    says(SPARES, "pin 14, a make contact");
}

/// An input the sensor pulls to 0 V sources current: it is a sourcing input, for NPN sensors. A sinking
/// input takes the PNP sensor (PC2-235).
#[test]
fn the_spares_lesson_names_the_input_polarity_the_right_way_round() {
    says(
        SPARES,
        "pulled to 0 V (sourcing inputs, made for NPN sensors)",
    );
    assert!(!shown(SPARES).contains("sinking, NPN"));
}

#[test]
fn the_io_list_names_the_signals_the_spares_lesson_counts() {
    let project = plc_cabinet();
    let all = rows(&project);
    for name in [
        "Start",
        "Stop",
        "Reset",
        "Auto",
        "Maintenance",
        "Emergency stop ok",
        "Conveyor start position",
        "Conveyor end position",
        "Water flow",
        "Tank level low",
        "Air pressure",
        "Mixer motor thermistor",
    ] {
        assert!(all.iter().any(|r| r.signal == name), "no signal {name}");
    }
    // The list the lesson counts: one spare share per card.
    let share = |suffix: &str| {
        let c = of_card(&all, suffix);
        (c.iter().filter(|r| r.spare).count(), c.len())
    };
    assert_eq!(share("-A3"), (2, 8));
    assert_eq!(share("-A4"), (2, 4));
}

#[test]
fn the_topology_lesson_quotes_no_guideline_tables_because_none_is_held() {
    // The PI guideline tables (line depth, load bands, name syntax, copper length) are not held, so the
    // lesson teaches the rule and sends the learner to the guideline for the figures.
    for banned in [
        "7 at 1 ms",
        "14 at 2 ms",
        "58 at 8 ms",
        "45 at most",
        "under 20 %",
        "100 m",
        "63",
    ] {
        assert!(
            !shown(TOPOLOGY).contains(banned),
            "the topology lesson must not quote `{banned}`"
        );
    }
    says(
        TOPOLOGY,
        "Look the figure up in the PROFINET design guideline",
    );
}

#[test]
fn the_topology_example_has_the_ring_the_lesson_describes() {
    // The ring is read from the example's own spec: CPU P1 to node P1 and node P2 to CPU P2.
    let wiring = include_str!("../../../../../examples/emc/wiring.toml");
    assert!(wiring.contains("from = \"s134:P1\"") && wiring.contains("to = \"s140:P1\""));
    assert!(wiring.contains("from = \"s140:P2\"") && wiring.contains("to = \"s134:P2\""));
    let drawing = include_str!("../../../../../examples/emc/drawing.toml");
    assert!(drawing.contains("symbol = \"iec/plc/remote_io\""));
    assert!(drawing.contains("tag = \"=A1+CAB-A3\""));
}

#[test]
fn the_io_link_lesson_works_the_cable_drop() {
    // Copper loop, both wires: 2 x 0.0178 ohm mm2/m over 0.34 mm2, and Ohm's law at 1 A. Physics only: the
    // IO-Link limits themselves are not held and not quoted.
    let per_metre: f64 = 2.0 * 0.0178 / 0.34;
    assert!((per_metre - 0.105).abs() < 0.001, "{per_metre}");
    says(IO_LINK, "0.105 ohm per metre of cable");
    let r: f64 = per_metre * 20.0;
    assert!((r - 2.09).abs() < 0.01, "{r}");
    says(IO_LINK, "about 2.1 ohm");
    says(IO_LINK, "about 2.1 V gone from a 24 V supply");
    for banned in ["6.0 ohm", "1.2 ohm", "about 57 m", "200 mA"] {
        assert!(
            !shown(IO_LINK).contains(banned),
            "the lesson must not quote `{banned}`"
        );
    }
}

#[test]
fn the_remote_io_lesson_quotes_the_machine_sensor_cable() {
    let project = plc_cabinet();
    let cable = project
        .all::<Cable>()
        .find(|c| c.tag.to_string().ends_with("W2"))
        .expect("the example has the machine sensor cable");
    assert_eq!(cable.cores.len(), 12);
    assert_eq!(cable.length_m, Some(25.0));
    assert_eq!(cable.cores.len() as f64 * 25.0, 300.0);
    says(REMOTE, "12 cores, 25 m");
    says(
        REMOTE,
        "12 cores of 0.75 mm2 over 25 m: 300 m of copper core",
    );
}

#[test]
fn a_new_station_counts_its_own_bytes_from_zero() {
    let mut doc = crate::backend::new_document("PLC cabinet").unwrap();
    novo_examples::gallery::plc::build_plc_example(&mut doc).unwrap();
    let tag = novo_core::DeviceTag::parse("-A9").unwrap();
    let layout = "DI8".parse().unwrap();
    doc.transact("add station card", |tx| {
        add_card(tx, tag, "", NewCardLayout::Typed(layout), "RIO1", None)
    })
    .unwrap();
    let project = doc.into_project();
    let all = rows(&project);
    let first = all
        .iter()
        .find(|r| r.station == "RIO1")
        .expect("the station has rows");
    let address = first.address.clone().unwrap_or_default();
    assert!(address.ends_with("0.0"), "first address of RIO1: {address}");
    let cabinet = all.iter().find(|r| r.station.is_empty()).unwrap();
    assert!(cabinet.address.clone().unwrap_or_default().ends_with("0.0"));
    says(
        REMOTE,
        "Byte 0 again: every station has its own address space",
    );
}

#[test]
fn a_lesson_on_the_plc_cabinet_or_the_emc_example_opens_that_example() {
    // `@example:plc-cabinet` and `@example:emc` used to open nothing in `open_lesson_project`.
    use crate::app::gate1_tests::Drive;
    for (lesson, tag_end) in [
        ("alu-305-io-list-spares", "-A2"),
        ("alu-305-profinet-topology", "-A3"),
    ] {
        let dir = tempfile::tempdir().unwrap();
        let mut d = Drive::new(&dir.path().join("untitled"));
        // No wall-clock auto-advance while the test works: a ticked step moves on after `advance_after`, and
        // on a slow machine the next step (and its planted fault) arrived mid-test (KOP-402 flake).
        d.app.learn.advance_after = std::time::Duration::from_secs(3600);
        d.app.start_lesson_now(lesson);
        d.frame();
        d.frame();
        let project = d.app.backend.document().unwrap().project();
        assert!(
            project
                .devices()
                .any(|x| x.tag.to_string().ends_with(tag_end)),
            "{lesson} did not open its example (no device {tag_end})"
        );
    }
}
