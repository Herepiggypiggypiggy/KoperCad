//! What the TIN-205 (PLC fundamentals) and TIN-206 (PLC programming with the simulator) lessons quote.
//! Addresses, rows, spares and tags are read from the real PLC cabinet example; the typed programs are read out of the
//! lesson text and parsed by the real program reader; every test also checks the lesson still says the quoted value, so an
//! edit on either side fails. No standard is quoted by these lessons (the held set has no PLC programming norm).
//! Registered in `assets/lessons/claims.toml`.
//!
//! `replay_of_the_tin_plc_lessons` plays only these lessons through the real window (the full replay plays all of them).

use novo_core::Project;
use novo_plc::commands::{NewCardLayout, add_card};
use novo_plc::index::PlcIndex;
use novo_plc::io::IoRow;
use novo_plc::link::{TagOptions, tag_set};
use novo_plc::{AddressStyle, ChannelType};
use novo_reports::Report as _;
use novo_symbols::{Library, Pack};

const CHANNELS: &str =
    include_str!("../../../../../assets/lessons/tin205-channels-addresses/lesson.toml");
const IO_LIST: &str = include_str!("../../../../../assets/lessons/tin205-io-list/lesson.toml");
const SPARES: &str = include_str!("../../../../../assets/lessons/tin205-spare-policy/lesson.toml");
const FIRST: &str = include_str!("../../../../../assets/lessons/tin206-first-program/lesson.toml");
const SEAL: &str = include_str!("../../../../../assets/lessons/tin206-seal-in/lesson.toml");
const TIMERS: &str = include_str!("../../../../../assets/lessons/tin206-timers/lesson.toml");
const MEETS: &str =
    include_str!("../../../../../assets/lessons/tin206-program-meets-drawing/lesson.toml");
const MIXING: &str = include_str!("../../../../../assets/lessons/tin206-mixing-line/lesson.toml");
const MIXING_ST: &str = include_str!("../../../../../examples/plc-cabinet/plc/program.st");

/// The lesson text without its `#` comment lines: only what a learner can read is claimed.
fn shown(text: &str) -> String {
    text.lines()
        .filter(|l| !l.trim_start().starts_with('#'))
        .collect::<Vec<_>>()
        .join("\n")
}

fn says(text: &str, what: &str) {
    assert!(
        shown(text).contains(what),
        "the lesson no longer says `{what}`"
    );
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

fn row<'a>(all: &'a [IoRow], card: &str, kind: ChannelType, channel: u16) -> &'a IoRow {
    all.iter()
        .find(|r| r.card_tag.ends_with(card) && r.kind == kind && r.channel == channel)
        .unwrap_or_else(|| panic!("no row {card} {kind:?} {channel}"))
}

/// The program the lesson tells the learner to type: the text between `Type: **` and `**` of the how line that starts with
/// the given first words.
fn typed(lesson: &str, starts: &str) -> String {
    let mut lines = lesson
        .lines()
        .skip_while(|l| !l.contains(&format!("Type: **{starts}")));
    let bold = |l: &str| l.split("**").nth(1).map(str::to_owned);
    let mut program = vec![
        lines
            .next()
            .and_then(bold)
            .unwrap_or_else(|| panic!("no typed program starting `{starts}`")),
    ];
    // A long program is typed over several lines, each its own instruction.
    program.extend(
        lines
            .take_while(|l| l.contains("Press Enter, then type: **"))
            .filter_map(bold),
    );
    program.join(" ")
}

#[test]
fn the_channels_lesson_quotes_the_addresses_of_the_plc_cabinet() {
    let project = plc_cabinet();
    let all = rows(&project);
    // Eight inputs to a byte: channel 8 of -A2 is the first bit of byte 1.
    let flow = row(&all, "-A2", ChannelType::DigitalInput, 8);
    assert_eq!(flow.address.as_deref(), Some("%IX1.0"));
    assert_eq!(flow.signal, "Water flow");
    // Analog channels take a word each, after the two bytes of the input card.
    let ai: Vec<_> = (0..4)
        .map(|c| {
            row(&all, "-A4", ChannelType::AnalogInput, c)
                .address
                .clone()
                .unwrap()
        })
        .collect();
    assert_eq!(ai, ["%IW2", "%IW4", "%IW6", "%IW8"]);
    // The lamp is output 4 of -A3; the maintenance button is input 4 of -A2.
    let lamp = row(&all, "-A3", ChannelType::DigitalOutput, 4);
    assert_eq!(lamp.address.as_deref(), Some("%QX0.4"));
    assert_eq!(lamp.signal, "Line running");
    assert_eq!(
        row(&all, "-A2", ChannelType::DigitalInput, 4)
            .address
            .as_deref(),
        Some("%IX0.4")
    );
    for quote in [
        "%IX1.0",
        "%IW2",
        "%IW4",
        "%IW6",
        "%IW8",
        "%QX0.4",
        "%IX0.4 is the maintenance button",
        "16 digital inputs (DI16)",
        "8 digital outputs (DQ8)",
        "4 analog inputs (AI4)",
    ] {
        says(CHANNELS, quote);
    }
}

#[test]
fn the_siemens_style_writes_the_same_channel_without_the_x() {
    let project = plc_cabinet();
    let library = Library::shared(Pack::Iec);
    let index = PlcIndex::build(&project, library);
    let set = tag_set(
        &project,
        &index,
        AddressStyle::Siemens,
        &TagOptions::default(),
    );
    let flow = set.tags.iter().find(|t| t.comment == "Water flow").unwrap();
    assert_eq!(flow.address_text, "%I1.0");
    says(CHANNELS, "**%I1.0** where IEC 61131 shows **%IX1.0**");
}

#[test]
fn the_io_list_lesson_quotes_the_water_flow_row_and_its_tag() {
    let project = plc_cabinet();
    let all = rows(&project);
    let flow = all.iter().find(|r| r.signal == "Water flow").unwrap();
    assert!(
        flow.terminals.iter().any(|(t, _)| t.ends_with("X1:B3.2")),
        "{:?}",
        flow.terminals
    );
    assert!(
        flow.connected.iter().any(|(c, _)| c.ends_with("B3:14")),
        "{:?}",
        flow.connected
    );
    assert_eq!(
        flow.drawn_at.as_ref().map(|d| d.0.as_str()),
        Some("=PLC+CAB/4.3"),
        "page 4, position 3"
    );
    let library = Library::shared(Pack::Iec);
    let index = PlcIndex::build(&project, library);
    let set = tag_set(&project, &index, AddressStyle::Iec, &TagOptions::default());
    assert!(
        set.tags.iter().any(|t| t.name == "Water_flow"),
        "the tag is the signal with underscores"
    );
    for quote in [
        "**%IX1.0, Water flow**",
        "**=PLC+CAB-X1:B3.2**",
        "**=PLC+FLD-B3:14**",
        "**=PLC+CAB/4.3**",
        "**Water_flow**",
        "Address, Type, Card, Ch. and Pin",
        "Signal, Tag, Terminal, Connected to and Drawn at",
    ] {
        says(IO_LIST, quote);
    }
    // The list on screen and its Export button carry the tag (PC2-348).
    let output = novo_reports::IoList.generate(&project);
    let section = &output.sections[0];
    let col = |key: &str| section.column(key).expect(key);
    assert!(
        section
            .text_rows()
            .iter()
            .any(|r| r[col("signal")] == "Water flow" && r[col("tag")] == "Water_flow"),
        "{:?}",
        section.text_rows()
    );
}

#[test]
fn the_spare_policy_lesson_counts_spares_per_card_and_the_new_cards_first_address() {
    let project = plc_cabinet();
    let all = rows(&project);
    let share = |card: &str| {
        let c: Vec<_> = all.iter().filter(|r| r.card_tag.ends_with(card)).collect();
        (c.iter().filter(|r| r.spare).count(), c.len())
    };
    assert_eq!(share("-A2"), (4, 16));
    assert_eq!(share("-A3"), (2, 8));
    assert_eq!(share("-A4"), (2, 4));
    // A new input card takes the next free byte after the analog card: byte 10.
    let mut doc = crate::backend::new_document("PLC cabinet").unwrap();
    novo_examples::gallery::plc::build_plc_example(&mut doc).unwrap();
    let tag = novo_core::DeviceTag::parse("-A5").unwrap();
    let layout = "DI16".parse().unwrap();
    doc.transact("add card", |tx| {
        add_card(tx, tag, "", NewCardLayout::Typed(layout), "", None)
    })
    .unwrap();
    let project = doc.into_project();
    let all = rows(&project);
    let first = all
        .iter()
        .find(|r| r.card_tag.ends_with("-A5") && r.channel == 0)
        .expect("the new card has rows");
    assert_eq!(first.address.as_deref(), Some("%IX10.0"));
    assert_eq!(
        all.iter()
            .filter(|r| r.card_tag.ends_with("-A5") && r.spare)
            .count(),
        16
    );
    for quote in [
        "**-A2** has 4 of 16 inputs spare",
        "**-A3** has 2 of 8 outputs spare",
        "**-A4** has 2 of 4 analog inputs spare",
        "%IX10.0",
        "bytes 2 to 9",
        "13 of its 16 channels are still spare",
    ] {
        says(SPARES, quote);
    }
}

#[test]
fn the_typed_programs_read_and_use_the_addresses_the_lessons_name() {
    use novo_sim::program::Program;
    let jog = typed(SEAL, "PROGRAM Jog");
    let delay = typed(TIMERS, "PROGRAM Delay");
    let wrong = typed(MEETS, "PROGRAM Wrong");
    for (name, text) in [
        ("jog", &jog),
        ("delay", &delay),
        ("wrong", &wrong),
        ("mixing", &MIXING_ST.to_owned()),
    ] {
        Program::parse(text).unwrap_or_else(|e| panic!("{name} does not read: {e}"));
    }
    // The addresses the programs use are the ones of the I/O list.
    let project = plc_cabinet();
    let all = rows(&project);
    let at = |a: &str| {
        all.iter()
            .find(|r| r.address.as_deref() == Some(a))
            .unwrap()
    };
    assert_eq!(at("%IX0.0").signal, "Start");
    assert_eq!(at("%IX0.1").signal, "Stop");
    assert_eq!(at("%QX0.0").signal, "Conveyor contactor");
    assert_eq!(at("%QX0.4").signal, "Line running");
    // The wrong program writes a spare output: a row with no signal and nothing drawn.
    let spare = at("%QX0.6");
    assert!(
        spare.spare && spare.drawn_at.is_none(),
        "%QX0.6 is a spare channel"
    );
    says(MEETS, "**%QX0.6**");
    says(MEETS, "The conveyor contactor is on **%QX0.0**");
    // The timer preset is three seconds in the text and in the program.
    assert!(delay.contains("PT := T#3s"));
    says(TIMERS, "three seconds");
    // The mixing line lesson's variables are in the shipped program.
    for name in ["start", "stop_ok", "flow", "air_ok"] {
        assert!(MIXING_ST.contains(name), "{name} is in program.st");
    }
    says(MIXING, "start, stop_ok, flow, air_ok");
    // The seal-in the first lesson loads is the window's Example: Start, Stop and the conveyor.
    says(FIRST, "**%IX0.0**");
}

#[test]
fn the_lessons_quote_no_standard() {
    // There is no PLC programming norm in the held set (handoff/norms): the lessons name the program window's own
    // behaviour and nothing a standard requires. `IEC 61131` appears only as the name of an address style in the menu.
    for (name, text) in [
        ("channels", CHANNELS),
        ("io-list", IO_LIST),
        ("spares", SPARES),
        ("first", FIRST),
        ("seal-in", SEAL),
        ("timers", TIMERS),
        ("meets", MEETS),
        ("mixing", MIXING),
    ] {
        let t = shown(text);
        for banned in [
            "clause",
            "Clause",
            "according to",
            "is required by",
            "NEN",
            "ISO ",
        ] {
            assert!(!t.contains(banned), "{name} quotes a standard (`{banned}`)");
        }
    }
    assert_eq!(
        shown(CHANNELS).matches("IEC 61131").count(),
        4,
        "only as a menu name: text and Dutch text of two steps"
    );
}

#[test]
fn replay_of_the_tin_plc_lessons() {
    use crate::app::gate1_tests::Drive;
    let ids = [
        "plc-panel",
        "plc-io",
        "tin205-channels-addresses",
        "tin205-io-list",
        "tin205-spare-policy",
        "tin206-first-program",
        "tin206-seal-in",
        "tin206-timers",
        "tin206-program-meets-drawing",
        "tin206-mixing-line",
    ];
    let mut failed = Vec::new();
    for id in ids {
        let dir = tempfile::tempdir().unwrap();
        let mut d = Drive::new(&dir.path().join("untitled"));
        d.app.learn.reload();
        d.app.learn.use_progress_file(dir.path().join("learn.json"));
        d.app.learn.advance_after = std::time::Duration::ZERO;
        for (step, outcome) in d.replay_lesson(id) {
            let shown = format!("{outcome:?}");
            if shown.starts_with("Failed") || shown.starts_with("Unsupported") {
                failed.push(format!("{id}/{step}: {shown}"));
            }
        }
    }
    assert!(
        failed.is_empty(),
        "steps that did not replay:\n{}",
        failed.join("\n")
    );
}
