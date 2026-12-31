//! The process and pumping kit's generator `generate.pump_station`: the wizard's answers become a
//! project through `novo_examples::lineup::pump_station`. What the program cannot draw is refused
//! in plain words and nothing is created.

use novo_examples::lineup::{Control, PumpStationInput, SpecTexts, pump_station};
use novo_examples::pumping::Basis;
use novo_examples::pumping::duty::Scheme;
use novo_examples::pumping::hydraulics::{Fluid, System};
use serde_json::Value;

use super::super::{Level, NovoApp};

/// The configurator's input from the answers `get` gives.
pub(in crate::app) fn pump_station_input(get: &dyn Fn(&str) -> Value) -> PumpStationInput {
    let num = |key: &str, d: f64| get(key).as_f64().unwrap_or(d);
    let text = |key: &str| get(key).as_str().unwrap_or("").to_owned();
    let pumps = get("pumps").as_u64().unwrap_or(2) as usize;
    let standby = usize::from(text("duty") != "all-duty");
    let defaults = PumpStationInput::default();
    PumpStationInput {
        flow_m3h: num("flow_m3h", defaults.flow_m3h),
        system: System {
            static_head_m: num("static_head_m", defaults.system.static_head_m),
            length_m: num("pipe_length_m", defaults.system.length_m),
            diameter_mm: num("pipe_diameter_mm", defaults.system.diameter_mm),
            roughness_mm: match text("pipe_material").as_str() {
                "plastic" => 0.0015,
                "cast-iron" => 0.26,
                _ => 0.046,
            },
            minor_k: num("fittings_k", defaults.system.minor_k),
            temp_c: num("temperature_c", defaults.system.temp_c),
            fluid: if text("medium") == "seed-oil" {
                Fluid::SeedOil
            } else {
                Fluid::Water
            },
        },
        efficiency: num("efficiency", defaults.efficiency),
        scheme: Scheme {
            duty: pumps.saturating_sub(standby),
            standby,
        },
        vfd: text("drive") == "vfd",
        monitoring: get("monitoring").as_bool().unwrap_or(defaults.monitoring),
        control: match text("control").as_str() {
            "pressure" => Control::Pressure {
                cut_in_bar: num("cut_in_bar", 3.0),
                cut_out_bar: num("cut_out_bar", 4.5),
            },
            "cooling" => Control::Cooling {
                load_kw: num("load_kw", 200.0),
                start_c: num("start_c", 30.0),
                stop_c: num("stop_c", 26.0),
                wet_bulb_c: num("wet_bulb_c", 21.0),
            },
            _ => Control::Level,
        },
        starts_per_hour: num("starts_per_hour", defaults.starts_per_hour),
        cable_m: num("cable_m", defaults.cable_m),
        short_circuit_ka: num("short_circuit_ka", defaults.short_circuit_ka),
        suction_level_m: num("suction_level_m", defaults.suction_level_m),
        suction_loss_m: num("suction_loss_m", defaults.suction_loss_m),
        npsh_required_m: num("npsh_required_m", defaults.npsh_required_m),
        drive_input_ohm: num("drive_input_ohm", defaults.drive_input_ohm),
        ..defaults
    }
}

impl NovoApp {
    /// The pump schedule, instrument list and duty point of the open station as one workbook.
    pub(super) fn run_pump_station_documents(&mut self) {
        let Some(doc) = self.backend.document() else {
            self.message(
                Level::Info,
                "The pump documents need an open pump station project.",
            );
            return;
        };
        let outputs = novo_reports::pump_docs::pump_documents(doc.project());
        if outputs.is_empty() {
            self.message(
                Level::Info,
                "The open project has no pumps to list. The documents read the motor feeders named \
Pump, as the pump station configurator names them.",
            );
            return;
        }
        let sheets: Vec<&str> = outputs.iter().map(|o| o.title.as_str()).collect();
        let pumps = novo_reports::pump_docs::pumps(doc.project()).len();
        let sensors = novo_reports::pump_docs::instruments(doc.project()).len();
        let Some(path) = self.write_documents(&outputs, "pump documents") else {
            return;
        };
        let duty = if sheets.contains(&"Duty point") {
            " The duty point is a planning value from the configurator, not a verified design."
        } else {
            " There is no duty point sheet: only a station made with the configurator holds one."
        };
        self.wb.addons.sizing_title = Some("Pump documents");
        self.wb.addons.sizing_report = Some(format!(
            "Pump documents\n{pumps} pumps and {sensors} field instruments.\nWritten to {}\n\
Sheets: {}. The articles are those of the project.{duty}",
            path.display(),
            sheets.join(", ")
        ));
    }

    pub(super) fn run_pump_station(&mut self, get: &dyn Fn(&str) -> Value) {
        self.new_pump_station(&pump_station_input(get));
    }

    /// Draws the station into a new project and says what was computed.
    pub(in crate::app) fn new_pump_station(&mut self, input: &PumpStationInput) {
        match pump_station(input) {
            Ok(got) => self.open_configured(
                "pump station",
                "pump",
                &input.name,
                &got.texts,
                got.report.to_pairs(),
                got.report.notes,
            ),
            Err(e) => self.message(
                Level::Error,
                format!("The pump station could not be made: {e}"),
            ),
        }
    }

    /// Opens a configurator's drawing as a new project, keeps what was computed as
    /// `<prefix>.config.<key>` and says it.
    pub(super) fn open_configured(
        &mut self,
        what: &'static str,
        prefix: &str,
        name: &str,
        texts: &SpecTexts,
        kept: Vec<(String, String)>,
        notes: Vec<(String, Basis)>,
    ) {
        let spec = match texts.parse() {
            Ok(spec) => spec,
            Err(e) => {
                self.message(Level::Error, format!("The {what} could not be made: {e}"));
                return;
            }
        };
        let prefix = prefix.to_owned();
        self.open_built_then(
            name,
            move |doc| {
                let mut changes = novo_examples::build::build_spec(doc, &spec)
                    .map(|built| built.changes)
                    .map_err(|e| novo_core::ModelError::Refused {
                        what: what.into(),
                        reason: e.to_string(),
                    })?;
                let ((), more) = doc.transact("Keep the sizing", |tx| {
                    for (key, value) in kept {
                        novo_checks::standards::set_info_property(
                            tx,
                            &format!("{prefix}.config.{key}"),
                            Some(value.into()),
                        )?;
                    }
                    Ok(())
                })?;
                changes.merge(&more);
                Ok(changes)
            },
            &format!(
                "New {what} from your answers. Sizes and ratings are planning values, not a verified design."
            ),
            false,
            move |app| {
                for (note, basis) in notes {
                    app.message(Level::Info, format!("{note} ({})", basis.label()));
                }
            },
        );
    }
}
