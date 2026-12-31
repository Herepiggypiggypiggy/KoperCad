use novo_examples::lineup::{PlcStation, SignalGroup, SignalKind, import_notes, signal_groups};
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

#[test]
fn break_contacts_are_read_in_english_and_dutch_and_skipped_rows_are_reported() {
    let list = read_list(
        "Tag;Description;Type\n\
         S1;Door contact, normally closed;DI\n\
         S2;Stopknop;DI\n\
         S3;Eindschakelaar, verbreekcontact;DI\n\
         S4;Deurcontact normaal gesloten;DI\n\
         S5;Valve closed feedback;DI\n\
         X9;Mystery;QQ\n"
            .as_bytes(),
    )
    .unwrap();
    let kinds: Vec<SignalKind> = signal_groups(&list).iter().map(|g| g.kind).collect();
    let (nc, no) = (SignalKind::DiNc, SignalKind::DiNo);
    assert_eq!(kinds, [nc, nc, nc, nc, no]);
    let notes = import_notes(&list);
    assert!(notes.iter().any(|n| n.starts_with("Line 7: ")), "{notes:?}");
}

fn spec_of(station: &PlcStation) -> String {
    format!("{:?}", station.build_spec().unwrap())
}

fn one(name: &str, kind: SignalKind, node: &str) -> SignalGroup {
    SignalGroup {
        name: name.into(),
        kind,
        count: 1,
        node: node.into(),
        link: None,
    }
}

#[test]
fn a_push_button_is_drawn_as_one_and_a_guard_says_it_is_no_safety_function() {
    let station = PlcStation {
        groups: vec![
            one("Push button", SignalKind::DiNo, ""),
            one("Stop button", SignalKind::DiNc, ""),
            one("Guard switch", SignalKind::DiNc, ""),
        ],
        ..PlcStation::default()
    };
    let spec = spec_of(&station);
    assert!(spec.contains("iec/operators/pushbutton_no"));
    assert!(spec.contains("iec/operators/pushbutton_nc"));
    assert!(spec.contains("not a safety function"));
}

#[test]
fn a_remote_nodes_feeder_is_rated_above_its_branches() {
    let station = PlcStation {
        groups: vec![one("Sensor", SignalKind::DiNo, "Line")],
        ..PlcStation::default()
    };
    let node = &station.plan().unwrap().remotes[0];
    let largest = node.branches.iter().map(|b| b.2).max().unwrap();
    assert!(node.breaker_a > largest, "{} {largest}", node.breaker_a);
}

#[test]
fn a_stop_is_never_drawn_open_without_a_word() {
    let list = read_list(
        "Tag;Description;Type\n\
         S1;Emergency stop no. 1;DI\n\
         S2;Emergency stop No 2;DI\n\
         S3;Guard door no. 4;DI\n\
         S4;Stop button NO;DI\n\
         S5;Stop, normally open;DI\n"
            .as_bytes(),
    )
    .unwrap();
    let kinds: Vec<SignalKind> = signal_groups(&list).iter().map(|g| g.kind).collect();
    let (nc, no) = (SignalKind::DiNc, SignalKind::DiNo);
    assert_eq!(kinds, [nc, nc, nc, no, no]);
    let notes = import_notes(&list);
    for line in ["Line 5, S4:", "Line 6, S5:"] {
        assert!(
            notes
                .iter()
                .any(|n| n.starts_with(line) && n.contains("normally open")),
            "{notes:?}"
        );
    }
}
