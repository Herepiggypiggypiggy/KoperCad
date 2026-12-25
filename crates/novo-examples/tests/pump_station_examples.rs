//! The example projects the Process and pumping kit ships are the configurator's own output, so
//! they cannot drift from it. `UPDATE_KIT=1 cargo test -p novo-examples --test
//! pump_station_examples` rewrites them.

use novo_examples::lineup::{
    Control, DosingStationInput, Heater, PumpStationInput, SpecTexts, VentilationInput,
    WaterTreatmentInput, dosing_station, pump_station, ventilation_unit, water_treatment,
};
use novo_examples::pumping::duty::Scheme;
use novo_examples::pumping::hydraulics::{Fluid, System};

fn inputs() -> Vec<(&'static str, PumpStationInput)> {
    let defaults = PumpStationInput::default();
    vec![
        (
            "sump-pit-duplex",
            PumpStationInput {
                name: "Drainage sump, two pumps (example)".into(),
                ..PumpStationInput::default()
            },
        ),
        (
            "oil-transfer-vfd",
            PumpStationInput {
                name: "Seed oil transfer, three pumps on drives (example)".into(),
                flow_m3h: 45.0,
                system: System {
                    static_head_m: 8.0,
                    length_m: 80.0,
                    diameter_mm: 125.0,
                    temp_c: 25.0,
                    fluid: Fluid::SeedOil,
                    ..defaults.system.clone()
                },
                scheme: Scheme {
                    duty: 2,
                    standby: 1,
                },
                vfd: true,
                ..PumpStationInput::default()
            },
        ),
        (
            "booster-set",
            PumpStationInput {
                name: "Booster set, two duty pumps and a standby (example)".into(),
                flow_m3h: 24.0,
                control: Control::Pressure {
                    cut_in_bar: 3.0,
                    cut_out_bar: 4.5,
                },
                system: System {
                    length_m: 60.0,
                    diameter_mm: 80.0,
                    temp_c: 10.0,
                    ..defaults.system.clone()
                },
                scheme: Scheme {
                    duty: 2,
                    standby: 1,
                },
                ..PumpStationInput::default()
            },
        ),
        (
            "booster-constant-pressure",
            PumpStationInput {
                name: "Booster set on drives, constant pressure (example)".into(),
                flow_m3h: 24.0,
                control: Control::Pressure {
                    cut_in_bar: 3.0,
                    cut_out_bar: 4.5,
                },
                system: System {
                    length_m: 60.0,
                    diameter_mm: 80.0,
                    temp_c: 10.0,
                    ..defaults.system.clone()
                },
                scheme: Scheme {
                    duty: 2,
                    standby: 1,
                },
                vfd: true,
                ..PumpStationInput::default()
            },
        ),
        (
            "sewage-lift",
            PumpStationInput {
                name: "Sewage lift, two submersible pumps with monitoring (example)".into(),
                flow_m3h: 54.0,
                system: System {
                    static_head_m: 6.5,
                    length_m: 210.0,
                    diameter_mm: 125.0,
                    roughness_mm: 0.0015,
                    minor_k: 12.0,
                    temp_c: 15.0,
                    fluid: Fluid::Water,
                },
                // A wide impeller lets solids through and costs efficiency.
                efficiency: 0.5,
                monitoring: true,
                starts_per_hour: 12.0,
                cable_m: 20.0,
                ..PumpStationInput::default()
            },
        ),
        (
            "storm-water-four",
            PumpStationInput {
                name: "Storm water, three duty pumps and a standby (example)".into(),
                flow_m3h: 540.0,
                system: System {
                    static_head_m: 5.0,
                    length_m: 60.0,
                    diameter_mm: 350.0,
                    roughness_mm: 0.26,
                    minor_k: 6.0,
                    temp_c: 10.0,
                    fluid: Fluid::Water,
                },
                efficiency: 0.7,
                scheme: Scheme {
                    duty: 3,
                    standby: 1,
                },
                monitoring: true,
                starts_per_hour: 10.0,
                cable_m: 25.0,
                ..PumpStationInput::default()
            },
        ),
        (
            "cooling-water-tower",
            PumpStationInput {
                name: "Cooling water, basin and tower with two pumps (example)".into(),
                flow_m3h: 60.0,
                control: Control::Cooling {
                    load_kw: 300.0,
                    start_c: 30.0,
                    stop_c: 26.0,
                    wet_bulb_c: 21.0,
                },
                system: System {
                    static_head_m: 7.0,
                    length_m: 40.0,
                    diameter_mm: 125.0,
                    minor_k: 10.0,
                    ..defaults.system.clone()
                },
                efficiency: 0.7,
                starts_per_hour: 6.0,
                ..PumpStationInput::default()
            },
        ),
    ]
}

/// Every example: its id, the id the generator gives it, and the generated files.
fn all() -> Vec<(&'static str, &'static str, SpecTexts)> {
    let mut out: Vec<(&str, &str, SpecTexts)> = inputs()
        .into_iter()
        .map(|(id, input)| {
            let got = pump_station(&input).expect(id);
            (id, "pump-station-configured", got.texts)
        })
        .collect();
    for (id, name, vfd, heater) in [
        (
            "ahu-water-coil",
            "Air handling unit with a water coil (example)",
            true,
            Heater::WaterCoil,
        ),
        (
            "ahu-electric-heater",
            "Air handling unit with a two-stage electric heater (example)",
            false,
            Heater::Electric { stages: 2 },
        ),
    ] {
        let got = ventilation_unit(&VentilationInput {
            name: name.into(),
            vfd,
            heater,
            ..VentilationInput::default()
        })
        .expect(id);
        out.push((id, "ventilation-unit-configured", got.texts));
    }
    let got = water_treatment(&WaterTreatmentInput {
        name: "Water treatment with backwash, dosing and UV (example)".into(),
        ..WaterTreatmentInput::default()
    })
    .expect("treatment-skid");
    out.push(("treatment-skid", "water-treatment-configured", got.texts));
    let got = dosing_station(&DosingStationInput {
        name: "Dosing station with a contact tank, two pumps (example)".into(),
        ..DosingStationInput::default()
    })
    .expect("dosing-station");
    out.push(("dosing-station", "dosing-station-configured", got.texts));
    out
}

#[test]
fn kit_example_files_match_the_generator() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../addons/process-pumping/pack/data/examples");
    let update = std::env::var_os("UPDATE_KIT").is_some();
    for (id, generated, mut texts) in all() {
        texts.example = texts
            .example
            .replace(&format!("id = \"{generated}\""), &format!("id = \"{id}\""));
        let dir = root.join(id);
        for (file, text) in [
            ("example.toml", &texts.example),
            ("devices.toml", &texts.devices),
            ("drawing.toml", &texts.drawing),
            ("wiring.toml", &texts.wiring),
            ("cabinet.toml", &texts.cabinet),
        ] {
            let path = dir.join(file);
            if update {
                std::fs::create_dir_all(&dir).unwrap();
                std::fs::write(&path, text).unwrap();
            }
            let kept = std::fs::read_to_string(&path).unwrap_or_default();
            assert!(
                &kept == text,
                "{id}/{file} is not the configurator's output; run with UPDATE_KIT=1"
            );
        }
    }
}
