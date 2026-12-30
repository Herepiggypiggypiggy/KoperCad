//! No generator, template or shipped example may wire two parts together just because it drew one
//! on top of the other (B7-449). The crane generator's sweeps count the same in
//! `novo-tests/tests/crane_matrix.rs`.

use novo_core::{Document, Project};
use novo_examples::analog::{
    AnalogCard, AnalogProject, Instrument, InstrumentList, Isolator, LoopSpec, Measured, Rtd,
    Setup, Signal, Wiring,
};
use novo_examples::board::{BoardInput, CircuitRow, Earthing, Phases, RcdPolicy};
use novo_examples::gallery::template::plants::{Plant, PlantOptions, build_plant_template_on};
use novo_examples::lineup::{
    BeltRow, FeederRow, LineInput, PlcStation, PumpStationInput, SignalGroup, SignalKind,
    SupplyInput, VentilationInput, WaterTreatmentInput,
};
use novo_examples::overlap::touch_joins;
use novo_examples::spec::Spec;

fn check(what: &str, project: &Project, bad: &mut Vec<String>) {
    bad.extend(touch_joins(project).iter().map(|j| format!("{what}: {j}")));
}

fn built(what: &str, spec: &Spec, bad: &mut Vec<String>) {
    let mut doc = Document::default();
    novo_examples::build::build_spec(&mut doc, spec).unwrap_or_else(|e| panic!("{what}: {e}"));
    check(what, doc.project(), bad);
}

#[test]
fn no_shipped_example_is_wired_by_parts_that_overlap() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let mut bad = Vec::new();
    for example in novo_examples::all_examples(&root) {
        let mut doc = Document::default();
        (example.build)(&mut doc).unwrap_or_else(|e| panic!("{}: {e}", example.id));
        check(example.id, doc.project(), &mut bad);
    }
    assert!(
        bad.is_empty(),
        "{} touching joins:\n{}",
        bad.len(),
        bad.join("\n")
    );
}

#[test]
fn no_plant_template_variant_is_wired_by_parts_that_overlap() {
    let mut bad = Vec::new();
    for plant in [Plant::PumpStation, Plant::ControlCentre] {
        for (extra, frequency) in [(false, false), (true, false), (false, true), (true, true)] {
            if frequency && plant == Plant::ControlCentre {
                continue;
            }
            for count in [1, plant.max_count()] {
                let mut options = PlantOptions::new(plant);
                (options.extra, options.frequency, options.count) = (extra, frequency, count);
                let mut doc = Document::default();
                build_plant_template_on(&mut doc, "2026-01-01", options).expect("template");
                let what = format!("{plant:?} extra {extra} drive {frequency} x{count}");
                check(&what, doc.project(), &mut bad);
            }
        }
    }
    assert!(
        bad.is_empty(),
        "{} touching joins:\n{}",
        bad.len(),
        bad.join("\n")
    );
}

#[test]
fn no_generator_wires_parts_that_overlap() {
    let mut bad = Vec::new();

    let feeders: Vec<FeederRow> = ["dol", "reversing", "star-delta", "soft", "drive"]
        .into_iter()
        .map(|starter| FeederRow {
            name: format!("Motor {starter}"),
            count: 3,
            power_kw: 7.5,
            starter: starter.into(),
            control: "local".into(),
            length_m: 30.0,
            heater: false,
            spare: false,
            section: String::new(),
        })
        .collect();
    let supply = SupplyInput {
        id: "touch".into(),
        name: "Touch".into(),
        plant: "=ROW".into(),
        short_circuit_ka: 15.0,
        diversity: 0.7,
    };
    let lineup = novo_examples::lineup::lineup_from_rows(&feeders, &supply).expect("lineup");
    built(
        "MCC lineup",
        &lineup.lineup.build_spec().expect("spec"),
        &mut bad,
    );

    let belts: Vec<BeltRow> = (1..=6)
        .map(|n| BeltRow {
            name: format!("Belt {n}"),
            length_m: 6.0,
            width_mm: 500.0,
            speed_m_s: 0.5,
            load_kg_per_m: 15.0,
            incline_deg: 0.0,
            support: "rollers".into(),
            drive: "auto".into(),
            motor_kw: 0.0,
            sensor: true,
            cable_m: 12.0,
        })
        .collect();
    let line = LineInput {
        id: "touch".into(),
        name: "Touch".into(),
        plant: "=CNV".into(),
        short_circuit_ka: 10.0,
        start_delay_s: 3.0,
    };
    let line = novo_examples::lineup::conveyor_from_rows(&belts, &line).expect("line");
    built(
        "conveyor line",
        &line.line.build_spec().expect("spec"),
        &mut bad,
    );

    for phases in [Phases::One, Phases::Three] {
        let input = BoardInput {
            id: "touch".into(),
            name: "Touch".into(),
            plant: "=TST".into(),
            phases,
            earthing: Earthing::TnS,
            main_a: 40.0,
            short_circuit_ka: 6.0,
            rcd_policy: RcdPolicy::Group,
            spare_share: 0.2,
            dwelling: true,
            ze_ohm: 0.35,
            electrode_ohm: 30.0,
        };
        let rows: Vec<CircuitRow> = [
            ("Lighting", "lighting", 600.0),
            ("Sockets", "sockets", 2300.0),
            ("Kitchen", "kitchen", 3000.0),
            ("Oven", "cooking", 3500.0),
            ("Washer", "appliance", 2300.0),
        ]
        .into_iter()
        .map(|(name, kind, power_w)| CircuitRow {
            name: name.into(),
            kind: kind.into(),
            power_w,
            count: 2,
            length_m: 15.0,
            spare: false,
        })
        .collect();
        let board = novo_examples::board::build_clean(&rows, &input).expect("board");
        built(&format!("board {phases:?}"), &board.spec, &mut bad);
    }

    let group = |name: &str, kind| SignalGroup {
        name: name.into(),
        kind,
        count: 10,
        node: String::new(),
        link: None,
    };
    let station = PlcStation {
        groups: vec![
            group("Limit", SignalKind::DiNo),
            group("Switch", SignalKind::DiNc),
            group("Valve", SignalKind::DqValve),
            group("Relay", SignalKind::DqRelay),
            group("Lamp", SignalKind::DqLamp),
            group("Level", SignalKind::AiTransmitter),
            group("Speed", SignalKind::AoTerminals),
        ],
        ..PlcStation::default()
    };
    built(
        "PLC station",
        &station.build_spec().expect("spec"),
        &mut bad,
    );

    let loop_of = |name: &str, signal, wiring, isolated| LoopSpec {
        name: name.into(),
        signal,
        wiring,
        isolated,
        length_m: 50.0,
        mm2: 0.75,
        low: 0.0,
        high: 100.0,
        unit: "C".into(),
    };
    let setup = Setup {
        ambient_c: 20.0,
        panel_m: 0.0,
        card: AnalogCard::Generic,
        isolator: Isolator::Generic,
        ..Setup::default()
    };
    let loops = [Signal::Current, Signal::Voltage]
        .into_iter()
        .flat_map(|signal| {
            [Wiring::Three, Wiring::Four]
                .into_iter()
                .flat_map(move |wiring| [false, true].map(|i| (signal, wiring, i)))
        })
        .enumerate()
        .map(|(n, (signal, wiring, i))| loop_of(&format!("Loop {n}"), signal, wiring, i))
        .collect();
    let analog = AnalogProject {
        loops,
        setup: setup.clone(),
        ..AnalogProject::default()
    };
    built(
        "analog loops",
        &analog.build_spec().expect("spec"),
        &mut bad,
    );

    let mut list = InstrumentList::default();
    list.setup.card = AnalogCard::Generic;
    list.instruments = [
        (Signal::Current, Wiring::Two),
        (Signal::Voltage, Wiring::Three),
        (Signal::Rtd(Rtd::Pt100), Wiring::Three),
    ]
    .into_iter()
    .enumerate()
    .map(|(n, (signal, wiring))| Instrument {
        tag: format!("TT{}", 101 + n),
        service: "Tank outlet".into(),
        measured: Measured::Temperature,
        spec: loop_of("", signal, wiring, false),
        maker: String::new(),
        model: String::new(),
        source: String::new(),
        accuracy_pct: None,
        tx_min_v: None,
        hart: false,
        scaling: Default::default(),
    })
    .collect();
    let instruments = list.project().expect("instruments");
    built(
        "instrument list",
        &instruments.build_spec().expect("spec"),
        &mut bad,
    );

    let pumps = novo_examples::lineup::pump_station(&PumpStationInput::default()).expect("pumps");
    built(
        "pump station",
        &pumps.texts.parse().expect("spec"),
        &mut bad,
    );
    let air = novo_examples::lineup::ventilation_unit(&VentilationInput::default()).expect("air");
    built(
        "ventilation unit",
        &air.texts.parse().expect("spec"),
        &mut bad,
    );
    let water =
        novo_examples::lineup::water_treatment(&WaterTreatmentInput::default()).expect("water");
    built(
        "water treatment",
        &water.texts.parse().expect("spec"),
        &mut bad,
    );

    assert!(
        bad.is_empty(),
        "{} touching joins:\n{}",
        bad.len(),
        bad.join("\n")
    );
}

#[test]
fn the_check_sees_an_overlap_and_lets_parts_placed_pin_to_pin_be() {
    use novo_core::{Endpoint, Placement, Point, Project};
    use novo_wiring::edit::{PlaceOptions, place};

    let coil = novo_symbols::Library::shared(novo_symbols::Pack::Iec)
        .get("iec/coils/relay")
        .expect("the relay coil");
    // Two wired coils: `k2_y` 100 lays the second on the first, 84 stands it on top, pin to pin.
    let found = |k2_y: f64| {
        let mut doc = Document::new(Project::new(""));
        doc.transact("Two coils", |tx| {
            let page = tx.add_page("1")?;
            let put = |tx: &mut novo_core::Tx<'_>, x: f64, y: f64| {
                let at = Placement::at(Point::new(x, y));
                place(tx, page, coil, at, &PlaceOptions::new())
            };
            let k1 = put(tx, 100.0, 100.0)?;
            let k2 = put(tx, 100.0, k2_y)?;
            let k3 = put(tx, 160.0, 100.0)?;
            let k4 = put(tx, 200.0, 100.0)?;
            // The pins that meet: K1's A1, and K2's A1 (laid over) or A2 (pin to pin).
            let other = u16::from(k2_y < 100.0);
            tx.connect(Endpoint::pin(k1, 0), Endpoint::pin(k3, 0))?;
            tx.connect(Endpoint::pin(k2, other), Endpoint::pin(k4, 0))?;
            Ok(())
        })
        .expect("builds");
        touch_joins(doc.project())
    };
    assert_eq!(found(100.0).len(), 1, "{:?}", found(100.0));
    assert_eq!(found(84.0), Vec::<String>::new());
}
