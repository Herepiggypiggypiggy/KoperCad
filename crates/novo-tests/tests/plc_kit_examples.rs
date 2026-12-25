//! The PLC kit's example projects are the station generator's own output, so they never drift
//! from it. After a change to the generator, rewrite them with
//! `PLC_EXAMPLES_WRITE=1 cargo nextest run -p novo-tests -E 'binary(plc_kit_examples)'`.

use std::path::Path;

use novo_examples::lineup::{PlcStation, SignalGroup, SignalKind, StationFamily};
use novo_parts::{CatalogPart, parse_parts_file, set_addon_parts};
use novo_plc::family::parse_family;

fn group(name: &str, kind: SignalKind, count: usize, node: &str) -> SignalGroup {
    SignalGroup {
        name: name.into(),
        kind,
        count,
        node: node.into(),
    }
}

fn station(id: &str, name: &str, description: &str, groups: Vec<SignalGroup>) -> PlcStation {
    PlcStation {
        id: id.into(),
        name: name.into(),
        description: format!(
            "{description} Card sizes, losses, cable lengths and the 24 V budget are planning values (estimate); no maker modules are chosen."
        ),
        groups,
        ..PlcStation::default()
    }
}

fn kit(sub: &str) -> std::path::PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../addons/plc-kit/pack/data")
        .join(sub)
}

fn parts() -> Vec<CatalogPart> {
    let mut out = Vec::new();
    for e in std::fs::read_dir(kit("parts")).unwrap() {
        let text = std::fs::read_to_string(e.unwrap().path()).unwrap();
        out.extend(parse_parts_file(&text).unwrap());
    }
    out
}

/// A cabinet drawn with a maker's own modules, one remote node.
fn maker_station(
    family: &str,
    id: &str,
    name: &str,
    description: &str,
    parts: &[CatalogPart],
) -> PlcStation {
    use SignalKind::{AiTransmitter, DiNc, DiNo, DqLamp, DqRelay, DqValve};
    let text = std::fs::read_to_string(kit(&format!("families/{family}.family.toml"))).unwrap();
    let profile = parse_family(&text).unwrap();
    let mut st = station(
        id,
        name,
        description,
        vec![
            group("Push button", DiNo, 4, ""),
            group("Motor relay", DqRelay, 2, ""),
            group("Valve", DqValve, 2, ""),
            group("Pressure", AiTransmitter, 1, ""),
            group("Part sensor", DiNo, 4, "Line"),
            group("Guard switch", DiNc, 2, "Line"),
            group("Stack lamp", DqLamp, 3, "Line"),
        ],
    );
    st.description = format!(
        "{description} The CPU, I/O modules and interface module are the maker's own order numbers; losses and 24 V draw are the maker's where stated, the rest planning values (estimate)."
    );
    st.family = Some(StationFamily::from_profile(&profile, parts).unwrap());
    st.di_per_card = 8;
    st.remote_cable_m = 30.0;
    st
}

fn maker_examples(parts: &[CatalogPart]) -> Vec<PlcStation> {
    vec![
        maker_station(
            "siemens-s7-1500",
            "plc-siemens-line",
            "Siemens S7-1500 line with remote I/O",
            "A machine line on a Siemens S7-1500 cabinet with one remote I/O node over PROFINET.",
            parts,
        ),
        maker_station(
            "beckhoff-ethercat",
            "plc-beckhoff-line",
            "Beckhoff EtherCAT line",
            "A machine line on a Beckhoff controller with one remote I/O node over EtherCAT.",
            parts,
        ),
        maker_station(
            "omron-nx",
            "plc-omron-line",
            "Omron NX line with remote I/O",
            "A machine line on an Omron NX controller with one remote I/O node over EtherCAT.",
            parts,
        ),
    ]
}

fn examples() -> Vec<PlcStation> {
    use SignalKind::{AiTransmitter, AoTerminals, DiNc, DiNo, DqLamp, DqRelay, DqValve};
    let compact = station(
        "plc-compact-machine",
        "Compact machine with PLC",
        "A small machine on one PLC cabinet: buttons, limit switches, two valves, lamps and a pressure transmitter.",
        vec![
            group("Push button", DiNo, 4, ""),
            group("Limit switch", DiNc, 4, ""),
            group("Valve", DqValve, 2, ""),
            group("Lamp", DqLamp, 3, ""),
            group("Motor relay", DqRelay, 1, ""),
            group("Pressure", AiTransmitter, 1, ""),
        ],
    );
    let mut conveyor = station(
        "plc-conveyor-remote-io",
        "Conveyor with remote I/O",
        "A conveyor whose discharge end has its own remote I/O box, fed with 24 V and PROFINET from the PLC cabinet.",
        vec![
            group("Push button", DiNo, 3, ""),
            group("Belt running", DiNo, 2, ""),
            group("Belt motor relay", DqRelay, 2, ""),
            group("Stack lamp", DqLamp, 3, ""),
            group("Part sensor", DiNo, 4, "Discharge"),
            group("Guard switch", DiNc, 2, "Discharge"),
            group("Diverter valve", DqValve, 2, "Discharge"),
        ],
    );
    conveyor.remote_cable_m = 35.0;
    let mut sorting = station(
        "plc-sorting-line",
        "Sorting line with two I/O nodes",
        "A sorting line with remote I/O at the infeed and at the sorter on one PROFINET line, with a topology page.",
        vec![
            group("Push button", DiNo, 4, ""),
            group("Motor relay", DqRelay, 3, ""),
            group("Speed reference", AoTerminals, 1, ""),
            group("Light barrier", DiNo, 3, "Infeed"),
            group("Weight", AiTransmitter, 1, "Infeed"),
            group("Position sensor", DiNo, 6, "Sorter"),
            group("Pusher valve", DqValve, 4, "Sorter"),
        ],
    );
    sorting.remote_cable_m = 40.0;
    let mut pumps = station(
        "plc-pump-station",
        "Pump station with card pages",
        "Two pumps and a level measurement, with a protected 24 V branch for each output card and the signal pages drawn card by card with their spare channels.",
        vec![
            group("Level switch", DiNc, 4, ""),
            group("Pump running", DiNo, 2, ""),
            group("Pump fault", DiNc, 2, ""),
            group("Tank level", AiTransmitter, 2, ""),
            group("Pump relay", DqRelay, 6, ""),
            group("Valve", DqValve, 4, ""),
            group("Alarm lamp", DqLamp, 4, ""),
        ],
    );
    pumps.dq_per_card = 8;
    pumps.output_groups = true;
    pumps.pages_by_card = true;
    vec![compact, conveyor, sorting, pumps]
}

#[test]
fn the_committed_examples_are_what_the_generator_makes() {
    let base =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../addons/plc-kit/pack/data/examples");
    let write = std::env::var_os("PLC_EXAMPLES_WRITE").is_some();
    let parts = parts();
    set_addon_parts(parts.clone());
    for st in examples().into_iter().chain(maker_examples(&parts)) {
        let dir = base.join(&st.id);
        let t = st.generate().unwrap_or_else(|e| panic!("{}: {e}", st.id));
        for (file, text) in [
            ("example.toml", &t.example),
            ("devices.toml", &t.devices),
            ("drawing.toml", &t.drawing),
            ("wiring.toml", &t.wiring),
            ("cabinet.toml", &t.cabinet),
        ] {
            let path = dir.join(file);
            if write {
                std::fs::create_dir_all(&dir).unwrap();
                std::fs::write(&path, text).unwrap();
            }
            let kept = std::fs::read_to_string(&path).unwrap_or_default();
            assert!(kept == *text, "{}/{file} is out of date", st.id);
        }
    }
}
