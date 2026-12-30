//! The example project (docs/ONBOARDING-DESIGN.md §1): "Open example" on
//! the start panel and in the command field. The builders live in `novo_examples::gallery`
//! (headless, shared with `kopercad-cli example`); this module opens them in the app.

use novo_core::{Document, Result as ModelResult};

/// A shipped example opens with a complete Calculations sheet: what its drawing leaves open gets
/// an estimated planning value, marked as such (walk row AC-12, `novo_examples::calc_inputs`).
fn complete_calc_inputs(doc: &mut Document) {
    // A failure leaves the example as drawn; the sheet then lists what is open, as before.
    let _ = novo_examples::calc_inputs::complete(doc);
}

/// The hand-written builders draw some terminals with the supply or the field cable on the
/// cabinet side. Every built project passes here, so its terminal plans read cabinet inside.
/// A failure leaves the project as drawn.
fn face_terminals_to_cabinet(doc: &mut Document) -> Option<novo_core::ChangeSet> {
    doc.transact("Open example", novo_terminals::face_cabinet)
        .ok()
        .map(|(_, changes)| changes)
}

#[cfg(test)]
pub(in crate::app) use novo_examples::gallery::build_example_with;
#[cfg(test)]
pub(in crate::app) use novo_examples::gallery::worst_margin;
pub(in crate::app) use novo_examples::gallery::{
    EXAMPLE_NAME, build_example, conveyor, door, estop_machine, filling, hall, hoist_basic,
    live_demo, mcc, plc, process_site, pump, site, ventilation, water,
};

/// The heat scenario of the cabinet as stored: the bridge plus the cabinet's own vents and fans.
#[cfg(test)]
pub(in crate::app) fn heat_scenario(
    project: &novo_core::Project,
    cab: novo_core::StructureId,
) -> Option<novo_thermal::model::Scenario> {
    let mut scenario = novo_thermal::bridge::scenario_from_project(
        project,
        cab,
        &novo_thermal::bridge::BridgeOptions::default(),
    )
    .ok()?
    .scenario;
    let (vents, seal) = crate::app::heat::openings_store::parse(
        &crate::app::heat::openings_store::stored_text(project, cab),
    );
    let mut settings = crate::app::heat::settings::HeatSettings::default();
    settings.load(vents, seal);
    settings.apply(&mut scenario);
    Some(scenario)
}
#[cfg(test)]
pub(in crate::app) mod gallery;

use super::{Level, NovoApp};
use eframe::egui;

/// Whether an example (or the factory builder's Generate) builds on a worker. Tests and the QA harness (it starts the app with
/// `KOPERCAD_CONTROL_SHOTS`) build on the calling thread, so a scenario that opens an example and
/// goes on keeps its order; a scenario that wants the worker sets `KOPERCAD_EXAMPLE_BACKGROUND=1`.
pub(super) fn background_wanted() -> bool {
    #[cfg(test)]
    if FORCE_BACKGROUND.with(std::cell::Cell::get) {
        return true;
    }
    !cfg!(test)
        && (std::env::var_os("KOPERCAD_CONTROL_SHOTS").is_none()
            || std::env::var_os("KOPERCAD_EXAMPLE_BACKGROUND").is_some())
}

#[cfg(test)]
thread_local! {
    /// A test that wants the real app's path (the worker) sets this on its own thread.
    pub(in crate::app) static FORCE_BACKGROUND: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

/// What a caller does once the project it asked for is open.
type Then = Box<dyn FnOnce(&mut NovoApp)>;

/// An example or a generated project being built on a worker thread.
pub(in crate::app) struct ExampleJob {
    rx: std::sync::mpsc::Receiver<Result<Document, String>>,
    name: String,
    welcome: String,
    /// Said after the welcome, once the project is open.
    notes: Vec<String>,
    /// An example opens as saved; a generated project is the person's own, unsaved.
    saved: bool,
    started: std::time::Instant,
    /// The lesson whose project this is, and the notice about the project it replaced: the
    /// lesson starts when the build lands (not before, or the landing would end it).
    pub(in crate::app) lesson: Option<(String, Option<String>)>,
    /// What the caller still has to do once its project is open (say a note, show a result).
    then: Option<Then>,
    /// The project belongs to what a running lesson asked for: landing must not end the lesson.
    keep_lesson: bool,
}

impl NovoApp {
    /// Replaces the open project with a fresh copy of the example. It is an
    /// untitled project like any other, marked saved so that closing it
    /// untouched leaves nothing under Unsaved; the first edit makes it
    /// dirty and the usual autosave and Unsaved flow take over.
    pub(super) fn open_example(&mut self) {
        self.open_built_example(EXAMPLE_NAME, build_example);
    }

    /// The starter with less room at its door, which the lessons about warnings start from.
    pub(super) fn open_tight_door_example(&mut self) {
        self.open_built_example(
            EXAMPLE_NAME,
            novo_examples::gallery::build_tight_door_example,
        );
    }

    /// The EMC example: the starter plus a drive, a motor cable and signals.
    pub(super) fn open_emc_example(&mut self) {
        self.open_built_example(
            super::emc::demo::EMC_EXAMPLE_NAME,
            super::emc::demo::build_emc_example,
        );
    }

    /// The motor control centre example: four feeders and a full cabinet.
    pub(super) fn open_mcc_example(&mut self) {
        self.open_built_example(self::mcc::MCC_EXAMPLE_NAME, self::mcc::build_mcc_example);
    }

    /// The PLC cabinet example: CPU, I/O cards and a full cabinet.
    pub(super) fn open_plc_example(&mut self) {
        self.open_built_example(self::plc::PLC_EXAMPLE_NAME, self::plc::build_plc_example);
    }

    /// The pump station example: two frequency drives, pressure control and a full cabinet.
    pub(super) fn open_pump_example(&mut self) {
        self.open_built_example(
            self::pump::PUMP_EXAMPLE_NAME,
            self::pump::build_pump_example,
        );
    }

    /// The roller door example (small): reversing starter, limit switches, cabinet.
    pub(super) fn open_door_example(&mut self) {
        self.open_built_example(
            self::door::DOOR_EXAMPLE_NAME,
            self::door::build_door_example,
        );
    }

    /// The basic hoist example (small): one hoist with brake and two limits, reversing starter, cabinet.
    pub(super) fn open_hoist_basic_example(&mut self) {
        self.open_built_example(
            self::hoist_basic::HOIST_BASIC_EXAMPLE_NAME,
            self::hoist_basic::build_hoist_basic_example,
        );
    }

    /// The live demo example: a clean one-sheet motor starter for the live view.
    pub(super) fn open_live_demo_example(&mut self) {
        self.open_built_example(
            self::live_demo::LIVE_DEMO_EXAMPLE_NAME,
            self::live_demo::build_live_demo_example,
        );
    }

    /// The safety machine example: a two-channel emergency stop on a safety relay.
    pub(super) fn open_estop_machine_example(&mut self) {
        self.open_built_example(
            self::estop_machine::ESTOP_MACHINE_EXAMPLE_NAME,
            self::estop_machine::build_estop_machine_example,
        );
    }

    /// The conveyor line example (medium): three belts in sequence, sensors, cabinet.
    pub(super) fn open_conveyor_example(&mut self) {
        self.open_built_example(
            self::conveyor::CONVEYOR_EXAMPLE_NAME,
            self::conveyor::build_conveyor_example,
        );
    }

    /// The ventilation unit example (small): supply fan on a drive, extract fan, cabinet.
    pub(super) fn open_ventilation_example(&mut self) {
        self.open_built_example(
            self::ventilation::VENTILATION_EXAMPLE_NAME,
            self::ventilation::build_ventilation_example,
        );
    }

    /// The water treatment plant example (medium): six motor feeders, two on drives, cabinet.
    pub(super) fn open_water_example(&mut self) {
        self.open_built_example(
            self::water::WATER_EXAMPLE_NAME,
            self::water::build_water_example,
        );
    }

    /// The production hall MCC example (large): 21 motor feeders, 17 pages, four enclosures.
    pub(super) fn open_hall_example(&mut self) {
        self.open_built_example(
            self::hall::HALL_EXAMPLE_NAME,
            self::hall::build_hall_example,
        );
    }

    /// The bottle filling line example (large): PLC, drive, safety, cabinet.
    pub(super) fn open_filling_example(&mut self) {
        self.open_built_example(
            self::filling::FILLING_EXAMPLE_NAME,
            self::filling::build_filling_example,
        );
    }

    /// The site cabinet example (largest): a cabinet lineup of seven sections, 36 motors.
    pub(super) fn open_site_example(&mut self) {
        self.open_built_example(
            self::site::SITE_EXAMPLE_NAME,
            self::site::build_site_example,
        );
    }

    /// The process site example (very large): a cabinet lineup of eleven sections, 51 motors, PLC, safety relays, 24 on drives.
    pub(super) fn open_process_site_example(&mut self) {
        self.open_built_example(
            self::process_site::PROCESS_SITE_EXAMPLE_NAME,
            self::process_site::build_process_site_example,
        );
    }

    /// File > Templates and examples > Overhead crane: a structure tree, a few
    /// empty pages and the cover pages, in a new unsaved project.
    pub(super) fn new_crane_project(&mut self, options: super::template::crane::CraneOptions) {
        let today = super::revisions::today();
        self.open_built(
            super::template::crane::CRANE_TEMPLATE_NAME,
            |doc| super::template::crane::build_crane_template_on(doc, &today, options),
            "New crane project. The mains supply and the circuits are connected, so it runs in the live view; set the ratings in Issues. Cover pages: Project settings > Project information.",
            false,
        );
    }

    /// The crane kit's configurator: the crane template for the chosen drives, the crane picture
    /// sized to the answers, and the first sizing (rope, motors, brake, wheel loads, duty group)
    /// kept in the project as the property `crane.config.report` and shown in a window.
    pub(super) fn new_crane_configured(
        &mut self,
        options: super::template::crane::CraneOptions,
        inputs: &novo_drive::sizing::crane_config::CraneInputs,
    ) {
        let sizing = match novo_drive::sizing::crane_config::size_crane_default(inputs) {
            Ok(s) => s,
            Err(e) => {
                self.message(Level::Error, format!("The crane could not be sized: {e}"));
                return;
            }
        };
        let powers = super::template::crane::motor_powers(&sizing, options.hoist_units);
        let mut report = sizing.report();
        if let (units, Some(each)) = (options.hoist_units, powers.hoist_kw)
            && units > 1
        {
            report.push_str(&format!(
                "\nThe hoist motor above is for the whole hoist. It is shared by {units} hoist units: each unit's motor is {each} kW.\n"
            ));
        }
        let today = super::revisions::today();
        let (span, runway) = (inputs.span_m, inputs.runway_m);
        let height = inputs.hoist_height_m;
        let kept = report.clone();
        let (capacity, group) = (inputs.capacity_kg, sizing.crane_group);
        let answers = inputs.to_pairs();
        let motor_kw = sizing.value("hoist.motor_kw").unwrap_or(0.0);
        let motors_text = novo_checks::sizing_mismatch::motors_text(
            &super::template::crane::expected_motors(options, &powers),
        );
        self.open_built(
            super::template::crane::CRANE_TEMPLATE_NAME,
            |doc| {
                let mut changes = super::template::crane::build_crane_template_sized(
                    doc, &today, options, &powers,
                )?;
                let ((), more) = doc.transact("Crane sizing", |tx| {
                    use novo_checks::standards::set_info_property as set;
                    set(tx, "crane3d.span_m", Some(span.into()))?;
                    set(tx, "crane3d.runway_m", Some(runway.into()))?;
                    set(tx, "crane.config.capacity_kg", Some(capacity.into()))?;
                    // The project information pages print these.
                    use novo_reports::front_keys as front;
                    let tonnes = (capacity / 1000.0).to_string();
                    set(tx, front::CRANE_SWL_T, Some(tonnes.into()))?;
                    set(tx, front::CRANE_SPAN_M, Some(span.to_string().into()))?;
                    set(tx, front::CRANE_LIFT_M, Some(height.to_string().into()))?;
                    let duty = format!("A{group} (estimate)");
                    set(tx, front::CRANE_DUTY, Some(duty.into()))?;
                    for (key, value) in answers {
                        set(tx, &format!("crane.config.{key}"), Some(value.into()))?;
                    }
                    set(tx, "crane.config.hoist_motor_kw", Some(motor_kw.into()))?;
                    set(
                        tx,
                        novo_checks::sizing_mismatch::MOTORS_KEY,
                        Some(motors_text.clone().into()),
                    )?;
                    set(tx, "crane.config.group", Some(i64::from(group).into()))?;
                    set(tx, "crane.config.report", Some(kept.clone().into()))
                })?;
                changes.merge(&more);
                // The breakers, contactors and wires follow the drawn motors, and the list is kept
                // for the check "Sizing and drawing".
                let rows = super::template::crane_parts::rate_parts(doc, options, &powers)?;
                let ((), more) = doc.transact("Crane parts", |tx| {
                    novo_checks::standards::set_info_property(
                        tx,
                        novo_checks::sizing_mismatch::PARTS_KEY,
                        Some(super::template::crane_parts::rows_text(&rows).into()),
                    )
                })?;
                changes.merge(&more);
                Ok(changes)
            },
            "New crane project, sized from your answers. The sizing is an estimate: see the window and the property crane.config.report. The mains supply and the circuits are connected, so it runs in the live view.",
            false,
        );
        self.wb.addons.sizing_title = None;
        self.wb.addons.sizing_report = Some(report);
    }

    /// A project drawn from a feeder table by the MCC kit's configurator.
    pub(in crate::app) fn new_mcc_lineup(
        &mut self,
        rows: &[novo_examples::lineup::FeederRow],
        supply: &novo_examples::lineup::SupplyInput,
    ) {
        use novo_examples::lineup::separation::{Form, Mounting};
        self.new_mcc_lineup_with(rows, supply, Form::F1, Mounting::Fixed);
    }

    /// The same with the form of separation and the way the units sit, kept with the answers.
    pub(in crate::app) fn new_mcc_lineup_with(
        &mut self,
        rows: &[novo_examples::lineup::FeederRow],
        supply: &novo_examples::lineup::SupplyInput,
        form: novo_examples::lineup::separation::Form,
        mounting: novo_examples::lineup::separation::Mounting,
    ) {
        let mut got = match novo_examples::lineup::lineup_from_rows(rows, supply) {
            Ok(got) => got,
            Err(e) => {
                self.message(Level::Error, format!("The lineup could not be made: {e}"));
                return;
            }
        };
        let spec = match got.lineup.build_spec() {
            Ok(spec) => spec,
            Err(e) => {
                self.message(Level::Error, format!("The lineup could not be made: {e}"));
                return;
            }
        };
        got.config.form = form;
        got.config.mounting = mounting;
        let name = supply.name.clone();
        let kept = got.config.to_pairs();
        let incoming = got.config.incoming_pairs();
        let mut notes = vec![format!(
            "Incoming switch sized for about {:.0} A (estimate from the feeder list and the diversity).",
            got.demand_a_estimate
        )];
        notes.extend(got.notes);
        self.open_built_in_background(
            &name,
            move |doc| {
                let mut changes = novo_examples::build::build_spec(doc, &spec)
                    .map(|built| built.changes)
                    .map_err(|e| novo_core::ModelError::Refused {
                        what: "Motor control centre".into(),
                        reason: e.to_string(),
                    })?;
                // The answers the lineup check reads later (Lineup check, MCC kit).
                let ((), more) = doc.transact("MCC lineup answers", |tx| {
                    for (key, value) in kept {
                        novo_checks::standards::set_info_property(
                            tx,
                            &format!("mcc.config.{key}"),
                            Some(value.into()),
                        )?;
                    }
                    // What the Issues list compares: the incoming switch with the demand and the
                    // supply (`novo_checks::ProblemKind::IncomingSupply`).
                    for (key, value) in incoming {
                        novo_checks::standards::set_info_property(tx, &key, Some(value))?;
                    }
                    // The front matter of the reports reads the control voltage from here; the
                    // lineup's control supply is 24 V DC (PW-A-028).
                    novo_checks::standards::set_info_property(
                        tx,
                        "crane.control",
                        Some("24 V DC".into()),
                    )?;
                    Ok(())
                })?;
                changes.merge(&more);
                Ok(changes)
            },
            "New motor control centre from your feeder list. Sizes and ratings are planning values, not a verified design.",
            notes,
        );
    }

    /// A project drawn from a room list by the Building kit's board wizard.
    pub(in crate::app) fn new_board(
        &mut self,
        rows: &[novo_examples::board::CircuitRow],
        input: &novo_examples::board::BoardInput,
    ) {
        let built = match novo_examples::board::build_clean(rows, input) {
            Ok(built) => built,
            Err(e) => {
                self.message(Level::Error, format!("The board could not be made: {e}"));
                return;
            }
        };
        if built.grown {
            self.message(
                Level::Info,
                format!(
                    "With {:.0} % spare room the enclosure was too tight to wire; the board is drawn with {:.0} % so every wire has a way.",
                    input.spare_share * 100.0,
                    built.spare_share * 100.0
                ),
            );
        }
        let plan = built.plan;
        let spec = built.spec;
        let name = input.name.clone();
        let mut kept: Vec<(String, String)> = novo_examples::board::BoardConfig::of(&plan)
            .to_pairs()
            .into_iter()
            .map(|(k, v)| (format!("config.{k}"), v))
            .collect();
        kept.extend(novo_examples::board::kept::to_pairs(input, rows));
        self.open_built(
            &name,
            |doc| {
                let mut changes = novo_examples::build::build_spec(doc, &spec)
                    .map(|built| built.changes)
                    .map_err(|e| novo_core::ModelError::Refused {
                        what: "Distribution board".into(),
                        reason: e.to_string(),
                    })?;
                // The answers the board check reads later (Board check, Building kit).
                let ((), more) = doc.transact("Board answers", |tx| {
                    for (key, value) in kept {
                        novo_checks::standards::set_info_property(
                            tx,
                            &format!("board.{key}"),
                            Some(value.into()),
                        )?;
                    }
                    Ok(())
                })?;
                changes.merge(&more);
                Ok(changes)
            },
            "New distribution board from your room list. Ratings, cable sizes and voltage drops are planning values, not a verified design.",
            false,
        );
        // What is drawn now (after the generated pages are in), so a later circuit wizard can tell
        // a hand edit from none, also after save and reopen. Not an undo step.
        if let Some(doc) = self.backend.document_mut() {
            let fingerprint = novo_examples::board::kept::drawing_fingerprint(doc.project());
            let done = doc.transact("Board fingerprint", |tx| {
                novo_checks::standards::set_info_property(
                    tx,
                    "board.drawing_fingerprint",
                    Some(fingerprint.into()),
                )
            });
            if done.is_ok() {
                doc.clear_history();
            }
        }
        // The notes first and the summary last: the status line shows the last message, and the
        // summary is what the person asked for.
        for note in &plan.notes {
            self.message(Level::Info, note.clone());
        }
        self.message(
            Level::Info,
            format!(
                "{} circuits, {} residual current device group(s); estimated demand {:.0} A against a main fuse of {:.0} A (estimate).",
                plan.circuits.len(),
                plan.groups.len(),
                plan.demand_a,
                input.main_a
            ),
        );
    }

    /// A project drawn from a belt table by the Conveyor kit's configurator.
    pub(in crate::app) fn new_conveyor_line(
        &mut self,
        rows: &[novo_examples::lineup::BeltRow],
        input: &novo_examples::lineup::LineInput,
    ) {
        let got = match novo_examples::lineup::conveyor_from_rows(rows, input) {
            Ok(got) => got,
            Err(e) => {
                self.message(Level::Error, format!("The line could not be made: {e}"));
                return;
            }
        };
        let spec = match got.line.build_spec() {
            Ok(spec) => spec,
            Err(e) => {
                self.message(Level::Error, format!("The line could not be made: {e}"));
                return;
            }
        };
        let name = input.name.clone();
        self.open_built(
            &name,
            |doc| {
                novo_examples::build::build_spec(doc, &spec)
                    .map(|built| built.changes)
                    .map_err(|e| novo_core::ModelError::Refused {
                        what: "Conveyor line".into(),
                        reason: e.to_string(),
                    })
            },
            "New conveyor line from your belt table. Sizes and ratings are planning values (estimate), not a verified design.",
            false,
        );
        for note in got.notes {
            self.message(Level::Info, note);
        }
    }

    /// A project drawn from a signal list by the PLC kit's I/O wizard.
    pub(in crate::app) fn new_plc_station(&mut self, station: &novo_examples::lineup::PlcStation) {
        let (plan, spec) = match station.plan().and_then(|p| Ok((p, station.build_spec()?))) {
            Ok(got) => got,
            Err(e) => {
                self.message(
                    Level::Error,
                    format!("The PLC cabinet could not be made: {e}"),
                );
                return;
            }
        };
        let name = station.name.clone();
        self.open_built(
            &name,
            |doc| {
                novo_examples::build::build_spec(doc, &spec)
                    .map(|built| built.changes)
                    .map_err(|e| novo_core::ModelError::Refused {
                        what: "PLC cabinet".into(),
                        reason: e.to_string(),
                    })
            },
            "New PLC cabinet from your signal list. Card sizes, losses and the 24 V load are planning values; no maker modules are chosen.",
            false,
        );
        for note in plan.notes {
            self.message(Level::Info, note);
        }
    }

    /// A project drawn from the PLC kit's analog loop table, with its budget shown and kept.
    pub(in crate::app) fn new_plc_analog_loops(
        &mut self,
        project: &novo_examples::analog::AnalogProject,
    ) {
        let (report, spec) = match project
            .report()
            .and_then(|r| Ok((r, project.build_spec()?)))
        {
            Ok(got) => got,
            Err(e) => {
                self.message(Level::Error, format!("The loops could not be drawn: {e}"));
                return;
            }
        };
        self.open_built(
            &project.name,
            |doc| {
                novo_examples::build::build_spec(doc, &spec)
                    .map(|built| built.changes)
                    .map_err(|e| novo_core::ModelError::Refused {
                        what: "Analog loops".into(),
                        reason: e.to_string(),
                    })
            },
            "New project with your analog loops. Figures without a data sheet are estimates; the budget is in the window.",
            false,
        );
        let kept = report.clone();
        self.edit_project("Analog loop budget", |tx| {
            novo_checks::standards::set_info_property(tx, "plc.analog.report", Some(kept.into()))
        });
        self.wb.addons.sizing_title = Some("Analog loop budget");
        self.wb.addons.sizing_report = Some(report);
    }

    /// A project drawn from the PLC kit's instrument list, with its report and CSV shown and kept.
    pub(in crate::app) fn new_plc_instruments(
        &mut self,
        list: &novo_examples::analog::InstrumentList,
    ) {
        let built = list
            .project()
            .and_then(|p| Ok((list.report()?, list.csv()?, p.build_spec()?)));
        let (report, csv, spec) = match built {
            Ok(got) => got,
            Err(e) => {
                self.message(
                    Level::Error,
                    format!("The instruments could not be drawn: {e}"),
                );
                return;
            }
        };
        self.open_built(
            &list.name,
            |doc| {
                novo_examples::build::build_spec(doc, &spec)
                    .map(|built| built.changes)
                    .map_err(|e| novo_core::ModelError::Refused {
                        what: "Instrument list".into(),
                        reason: e.to_string(),
                    })
            },
            "New project with your instrument list, data sheets and loop diagrams. Figures without a data sheet are estimates.",
            false,
        );
        let (kept_report, kept_csv) = (report.clone(), csv.clone());
        self.edit_project("Instrument list", |tx| {
            novo_checks::standards::set_info_property(
                tx,
                "plc.instruments.report",
                Some(kept_report.into()),
            )?;
            novo_checks::standards::set_info_property(
                tx,
                "plc.instruments.csv",
                Some(kept_csv.into()),
            )
        });
        self.wb.addons.sizing_title = Some("Instrument list");
        self.wb.addons.sizing_report = Some(format!("{report}\nCSV for a spreadsheet:\n{csv}"));
    }

    /// File > Templates and examples > Pump station / Motor control centre.
    pub(super) fn new_plant_project(&mut self, options: super::template::plants::PlantOptions) {
        let today = super::revisions::today();
        self.open_built(
            options.plant.project_name(),
            |doc| super::template::plants::build_plant_template_on(doc, &today, options),
            "New project. The mains supply and the control are connected, so it runs in the live view. Cover pages: Project settings > Project information.",
            false,
        );
    }

    fn open_built_example(
        &mut self,
        name: &str,
        build: fn(&mut Document) -> ModelResult<novo_core::ChangeSet>,
    ) {
        self.open_built_example_in_background(
            name,
            build,
            "This is an example. Edit freely; Ctrl+S keeps your own copy.",
        );
    }

    /// Builds an example on a worker thread, so a big one (planning and cooling eight cabinet
    /// sections takes tens of seconds) never freezes the window. The open project stays as it is
    /// until the build lands. Tests and the headless harness build on the calling thread.
    fn open_built_example_in_background(
        &mut self,
        name: &str,
        build: fn(&mut Document) -> ModelResult<novo_core::ChangeSet>,
        welcome: &'static str,
    ) {
        if !background_wanted() {
            self.open_built(name, build, welcome, true);
            return;
        }
        self.start_example_job(name, build, welcome);
    }

    /// The worker part of [`Self::open_built_example_in_background`].
    pub(super) fn start_example_job(
        &mut self,
        name: &str,
        build: fn(&mut Document) -> ModelResult<novo_core::ChangeSet>,
        welcome: &'static str,
    ) {
        self.start_build_job(name, welcome.to_owned(), Vec::new(), true, move |doc| {
            build(doc).map_err(|e| e.to_string())?;
            face_terminals_to_cabinet(doc);
            complete_calc_inputs(doc);
            Ok(())
        });
    }

    /// A generated project too big to draw between two frames (a long feeder list takes tens of
    /// seconds): as [`Self::open_built`] with `saved` false, but drawn on a worker, so the window
    /// stays alive and shows how long it has been. `notes` are said once it is open. Tests and
    /// the headless harness draw on the calling thread.
    pub(super) fn open_built_in_background(
        &mut self,
        name: &str,
        build: impl FnOnce(&mut Document) -> ModelResult<novo_core::ChangeSet> + Send + 'static,
        welcome: &str,
        notes: Vec<String>,
    ) {
        if !background_wanted() {
            self.open_built(name, build, welcome, false);
            for note in notes {
                self.message(Level::Info, note);
            }
            return;
        }
        self.start_build_job(name, welcome.to_owned(), notes, false, move |doc| {
            build(doc).map_err(|e| e.to_string())?;
            face_terminals_to_cabinet(doc);
            // As `open_built`: a failure leaves the project as built.
            let _ = novo_examples::calc_inputs::complete_tracked(doc);
            Ok(())
        });
    }

    /// An example an add-on carries: as [`Self::open_built`] with `saved` true, but built on a
    /// worker in the real app. The crane kit's two-crane runway sizes and heat-checks its
    /// cabinets as it builds, which froze the window for over a minute in a debug build.
    pub(in crate::app) fn open_addon_built_in_background(
        &mut self,
        name: &str,
        build: impl FnOnce(&mut Document) -> ModelResult<novo_core::ChangeSet> + Send + 'static,
        welcome: &str,
    ) {
        self.open_built_then(name, build, welcome, true, |_| {});
    }

    /// As [`Self::open_built`], on a worker in the real app, with `then` run once the project is
    /// open. For projects that size and heat-check cabinets as they are drawn (tens of seconds).
    /// False when nothing will open.
    pub(in crate::app) fn open_built_then(
        &mut self,
        name: &str,
        build: impl FnOnce(&mut Document) -> ModelResult<novo_core::ChangeSet> + Send + 'static,
        welcome: &str,
        saved: bool,
        then: impl FnOnce(&mut NovoApp) + 'static,
    ) -> bool {
        if !background_wanted() {
            let opened = self.open_built(name, build, welcome, saved);
            if opened {
                then(self);
            }
            return opened;
        }
        let started =
            self.start_build_job(name, welcome.to_owned(), Vec::new(), saved, move |doc| {
                build(doc).map_err(|e| e.to_string())?;
                face_terminals_to_cabinet(doc);
                // As `open_built`: a failure leaves the project as built.
                let _ = novo_examples::calc_inputs::complete_tracked(doc);
                Ok(())
            });
        if started && let Some(job) = self.example_job.as_mut() {
            job.then = Some(Box::new(then));
        }
        started
    }

    /// A lesson asked for the project that is now building.
    pub(in crate::app) fn keep_lesson_through_build(&mut self) {
        if let Some(job) = self.example_job.as_mut() {
            job.keep_lesson = true;
        }
    }

    fn start_build_job(
        &mut self,
        name: &str,
        welcome: String,
        notes: Vec<String>,
        saved: bool,
        build: impl FnOnce(&mut Document) -> Result<(), String> + Send + 'static,
    ) -> bool {
        let (tx, rx) = std::sync::mpsc::channel();
        let title = name.to_owned();
        let spawned = std::thread::Builder::new()
            .name("example-build".into())
            .stack_size(64 << 20)
            .spawn(move || {
                let built = crate::backend::new_document(&title)
                    .map_err(|e| e.to_string())
                    .and_then(|mut doc| {
                        build(&mut doc)?;
                        Ok(doc)
                    });
                let _ = tx.send(built);
            });
        if let Err(e) = spawned {
            self.message(Level::Error, format!("Could not build the project: {e}"));
            return false;
        }
        // A newer request replaces an older one still running: its answer is dropped.
        self.example_job = Some(ExampleJob {
            rx,
            name: name.to_owned(),
            welcome,
            notes,
            saved,
            started: std::time::Instant::now(),
            lesson: None,
            then: None,
            keep_lesson: false,
        });
        true
    }

    /// Picks up a finished example build, once per frame.
    pub(super) fn poll_example_job(&mut self, ctx: &egui::Context) {
        let Some(job) = &self.example_job else {
            return;
        };
        let built = match job.rx.try_recv() {
            Ok(b) => b,
            Err(std::sync::mpsc::TryRecvError::Empty) => {
                ctx.request_repaint_after(std::time::Duration::from_millis(100));
                return;
            }
            Err(std::sync::mpsc::TryRecvError::Disconnected) => {
                Err("the build stopped without an answer".to_owned())
            }
        };
        let job = self.example_job.take().expect("checked above");
        match built {
            Ok(document) => {
                if let Err(e) = self.backend.adopt_document(document) {
                    self.message(Level::Error, format!("Could not open the project: {e}"));
                    return;
                }
                self.project_path = None;
                self.current_page = None;
                // A lesson's own example replaces the project without ending the lesson.
                self.learn_keep_through_open(job.lesson.is_some() || job.keep_lesson);
                self.document_replaced();
                self.learn_keep_through_open(false);
                self.fix_current_page();
                if let Some(doc) = self.backend.document_mut() {
                    if job.saved {
                        doc.mark_saved();
                    }
                    doc.clear_history();
                }
                self.message(Level::Info, job.welcome);
                for note in job.notes {
                    self.message(Level::Info, note);
                }
                if let Some((id, left)) = job.lesson {
                    self.finish_lesson_start(&id, left);
                }
                if let Some(then) = job.then {
                    then(self);
                }
            }
            Err(e) => self.message(Level::Error, format!("Could not draw {}: {e}", job.name)),
        }
    }

    /// A small box while a project builds: the window stays alive and says what it waits for.
    /// Clicks do not reach the project underneath, which the new one is about to replace.
    pub(super) fn example_job_overlay(&mut self, ctx: &egui::Context) {
        let Some(job) = &self.example_job else {
            return;
        };
        let seconds = job.started.elapsed().as_secs();
        let text = format!("Building {} ({seconds} s)", job.name);
        super::panel::modal(ctx, "example_job_overlay", "Building", [360.0, 0.0], |ui| {
            ui.horizontal(|ui| {
                ui.spinner();
                ui.label(text);
            });
        });
    }

    /// Opens a project drawn by `build`. An example starts as saved (nothing
    /// to ask about on close); a template is a new project the person owns.
    pub(in crate::app) fn open_built(
        &mut self,
        name: &str,
        build: impl FnOnce(&mut Document) -> ModelResult<novo_core::ChangeSet>,
        welcome: &str,
        saved: bool,
    ) -> bool {
        if let Err(e) = self.backend.new_project(name) {
            self.message(Level::Error, format!("Could not open the project: {e}"));
            return false;
        }
        self.project_path = None;
        self.current_page = None;
        // The shared path for examples and kit generators: a built project opens with a complete
        // Calculations sheet. Only open inputs are filled, each marked as an estimate (AC-12).
        let built = self.backend.document_mut().map(|doc| {
            build(doc).map(|mut changes| {
                if let Some(more) = face_terminals_to_cabinet(doc) {
                    changes.merge(&more);
                }
                // A failure leaves the project as built; the sheet then lists what is open.
                if let Ok(more) = novo_examples::calc_inputs::complete_tracked(doc) {
                    changes.merge(&more);
                }
                changes
            })
        });
        let opened = matches!(built, Some(Ok(_)));
        match built {
            Some(Ok(changes)) => self.backend.record(&changes),
            Some(Err(e)) => {
                self.message(Level::Error, format!("Could not draw the example: {e}"));
            }
            None => {}
        }
        // Resets the views and adds the generated pages (contents, terminal
        // and cable diagrams), which belong to the example too.
        self.document_replaced();
        self.fix_current_page();
        if let Some(doc) = self.backend.document_mut() {
            if saved {
                doc.mark_saved();
            }
            // Opening starts with an empty history, like a fresh project:
            // Ctrl+Z must not silently undo the example's own drawing.
            doc.clear_history();
        }
        self.message(Level::Info, welcome);
        opened
    }
}

#[cfg(test)]
mod tests {
    mod background;
    pub(super) mod cabinet_fit;
    mod crane_sim;
    mod gallery;
    mod general;
    mod jib_crane;
    mod new;
}
