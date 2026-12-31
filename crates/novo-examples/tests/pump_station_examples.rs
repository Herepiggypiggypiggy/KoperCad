//! The example projects the Process and pumping kit ships are the configurator's own output, so
//! they cannot drift from it. `UPDATE_KIT=1 cargo test -p novo-examples --test
//! pump_station_examples` rewrites them.

use novo_examples::lineup::{
    Control, Heater, PumpStationInput, SpecTexts, VentilationInput, WaterTreatmentInput,
    pump_station, ventilation_unit, water_treatment,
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
                    ..defaults.system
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
                    ..defaults.system
                },
                scheme: Scheme {
                    duty: 2,
                    standby: 1,
                },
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

/// The x of an element of a drawing spec, from its `at = [x, y]` line.
fn x_of(element: &str) -> f64 {
    element
        .lines()
        .find_map(|l| l.strip_prefix("at = ["))
        .and_then(|l| l.split(',').next())
        .and_then(|x| x.parse().ok())
        .expect("an element position")
}

/// PW-B-283: the three-phase heater had no PE pin, so the earth core of its cable ended on a
/// bare mark beside the heater and the wire list had no line to it.
#[test]
fn every_three_phase_heater_has_its_earth_core_on_it() {
    let mut heaters = 0;
    for (id, _, texts) in all() {
        for element in texts.drawing.split("[[element]]") {
            if !element.contains("symbol = \"iec/passive/heater_3ph\"") {
                continue;
            }
            let sym = element
                .lines()
                .find_map(|l| l.strip_prefix("id = "))
                .expect("element id")
                .trim_matches('"');
            assert!(
                texts.wiring.contains(&format!("\"{sym}:PE\"")),
                "{id}: no wire ends on {sym}:PE"
            );
            // The earth core comes down beside the three phases of this heater, in the next
            // column of 8 mm, not somewhere else on the page.
            let terminal = texts
                .wiring
                .split("[[wire]]")
                .find(|w| w.contains(&format!("to = \"{sym}:PE\"")))
                .and_then(|w| w.split("from = \"").nth(1))
                .and_then(|w| w.split(':').next())
                .expect("the terminal the earth core comes from");
            let terminal = texts
                .drawing
                .split("[[element]]")
                .find(|e| e.contains(&format!("id = \"{terminal}\"")))
                .expect("the terminal is drawn");
            assert_eq!(
                x_of(terminal),
                x_of(element) + 24.0,
                "{id}: the earth terminal of {sym} is not beside its phases"
            );
            heaters += 1;
        }
        // PW-B-284: the two stages share one part, so its name must fit both.
        assert!(
            !texts.devices.contains("Heater stage 1 4.5 kW"),
            "{id}: the shared heater part is named after stage 1"
        );
    }
    assert_eq!(heaters, 2, "the electric heater example has two stages");
}
