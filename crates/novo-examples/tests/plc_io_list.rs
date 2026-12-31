use novo_examples::lineup::{PlcStation, SignalKind, import_notes, signal_groups};
use novo_plc::generate::read_list;

const LIST: &str = "Tag;Description;Type;Station\n\
S1;Start button;DI;\n\
S2;Stop button NC;DI;\n\
H1;Run lamp;DQ;\n\
Y1;Infeed valve;DQ;Filler\n\
K1;Belt motor;DQ;\n\
B1;Tank level;AI;\n\
B2;Tank level;AI;\n";

#[test]
fn rows_become_named_signals_of_the_right_kind() {
    let groups = signal_groups(&read_list(LIST.as_bytes()).unwrap());
    let kinds: Vec<SignalKind> = groups.iter().map(|g| g.kind).collect();
    assert_eq!(
        kinds,
        [
            SignalKind::DiNo,
            SignalKind::DiNc,
            SignalKind::DqLamp,
            SignalKind::DqValve,
            SignalKind::DqRelay,
            SignalKind::AiTransmitter,
            SignalKind::AiTransmitter,
        ]
    );
    assert_eq!(groups[5].name, "Tank level");
    assert_eq!(groups[6].name, "Tank level B2");
    assert_eq!(groups[3].node, "Filler");
}

#[test]
fn the_list_draws_a_station_with_its_remote_node() {
    let groups = signal_groups(&read_list(LIST.as_bytes()).unwrap());
    let station = PlcStation {
        groups,
        ..PlcStation::default()
    };
    let plan = station.plan().unwrap();
    assert_eq!(plan.remotes.len(), 1);
    assert!(station.build_spec().is_ok());
}

#[test]
fn a_list_naming_one_station_fills_the_cpu_rack_and_says_what_it_does_not_keep() {
    let list = read_list(
        "Tag;Description;Type;Station;Address\n\
         S1;Emergency stop;DI;PLC1;%IX4.3\n\
         H1;Run lamp;DQ;PLC1;\n"
            .as_bytes(),
    )
    .unwrap();
    let groups = signal_groups(&list);
    assert!(groups.iter().all(|g| g.node.is_empty()));
    // A stop contact is drawn opening unless the row says otherwise.
    assert_eq!(groups[0].kind, SignalKind::DiNc);
    let notes = import_notes(&list);
    assert_eq!(notes.len(), 2, "{notes:?}");
    assert!(notes[0].contains("S1") && notes[0].contains("%IX4.3"));
    assert!(notes[1].contains("normally closed"));
}
