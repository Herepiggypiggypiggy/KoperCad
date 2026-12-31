//! What add-ons bring as content: templates in File > Templates and examples and in Ctrl K,
//! wizards (a form drawn with the UI kit that feeds one generator the program offers) and parts
//! rows for the catalogue. Reading and checking is `novo_addons::content` and `novo_parts`; this
//! file draws and runs.

use std::collections::BTreeMap;

use eframe::egui;
use novo_addons::Content;
use novo_addons::kit_content::crane_answers;
use novo_addons::kit_content::generators::{self, ParamKind};
use novo_addons::kit_content::wizard::{Answers, FieldDecl, FieldKind, OptionDecl};
use novo_theme::widgets;
use novo_workflow::palette::AddonEntry;
use serde_json::{Value, json};

use super::super::state::Leaving;
use super::super::template::crane::{CraneOptions, Drive};
use super::super::template::plants::{Plant, PlantOptions};
use super::super::{Level, NovoApp};
use super::process_units::{ventilation_input, water_treatment_input};

impl super::AddonsState {
    /// Ctrl K rows for the templates of running add-ons.
    pub(super) fn template_palette_entries(&self) -> Vec<AddonEntry> {
        self.content
            .templates
            .iter()
            .map(|t| AddonEntry {
                id: t.full_id(),
                addon: t.addon_name.clone(),
                label: format!(
                    "{}: {}",
                    if t.template.verb.is_empty() {
                        "New from template"
                    } else {
                        &t.template.verb
                    },
                    t.template.name
                ),
                description: t.template.description.clone(),
                words: format!(
                    "{} {}",
                    if t.template.verb.is_empty() {
                        "template new project".to_owned()
                    } else {
                        t.template.verb.clone()
                    },
                    t.template.keywords.join(" ")
                )
                .to_lowercase(),
            })
            .collect()
    }
}

/// Reads the parts files of the running add-ons. Every row is labelled as the add-on's own data
/// (the part's File line reads "Add-on: <name> (<file>)"). Returns the rows and one line for each
/// file that did not pass.
pub(super) fn read_parts(content: &Content) -> (Vec<novo_parts::CatalogPart>, Vec<String>) {
    let mut rows = Vec::new();
    let mut problems = Vec::new();
    for f in &content.parts {
        match novo_parts::parse_parts_file(&f.text) {
            Ok(parts) => {
                for mut part in parts {
                    if let Some(p) = &mut part.provenance {
                        p.file = format!("Add-on: {} ({})", f.addon_name, f.file);
                    }
                    rows.push(part);
                }
            }
            Err(why) => problems.push(format!("{}: {}: {why}", f.addon_name, f.file)),
        }
    }
    (rows, problems)
}

/// Hands the add-on parts to the catalogue and returns the lines to log.
pub(super) fn apply_parts(content: &Content) -> Vec<String> {
    let (rows, problems) = read_parts(content);
    novo_parts::set_addon_parts(rows);
    problems
}

impl NovoApp {
    /// Runs the add-on template with this full id, or says that it is gone.
    pub(in crate::app) fn open_addon_template(&mut self, full_id: &str) {
        let Some(entry) = self.wb.addons.content.template(full_id).cloned() else {
            self.message(Level::Info, "That template is not available any more");
            return;
        };
        let t = &entry.template;
        match (&t.wizard, &t.generator) {
            (Some(w), _) => {
                let Some(found) = self.wb.addons.content.wizard(&entry.addon_id, w).cloned() else {
                    self.message(Level::Info, "That template's wizard is not available");
                    return;
                };
                let (parts, _) = read_parts(&self.wb.addons.content);
                let profiles = self
                    .wb
                    .addons
                    .content
                    .profiles
                    .iter()
                    .map(|p| OptionDecl {
                        value: p.id.clone(),
                        label: p.label.clone(),
                        when: None,
                    })
                    .collect();
                let kept = self.kept_answers(&found.wizard.generator);
                let workspace = found.wizard.generator == super::crane_workspace::GENERATOR;
                let mut window = super::wizard_window::WizardWindow::new(
                    entry.addon_name.clone(),
                    t.name.clone(),
                    found.wizard,
                    parts,
                    profiles,
                    &kept,
                );
                if workspace {
                    window = window.with_workspace(self.wb.addons.content.clone());
                }
                self.wb.addons.wizard = Some(window);
            }
            (None, Some(g)) => {
                let params = t.params.clone();
                self.run_generator(g, &params, &t.name);
            }
            (None, None) => {}
        }
    }

    /// The parameters the open project kept for this generator (`<prefix>.<param>`, JSON text),
    /// for the wizard to start from; empty when it keeps none or no such project is open.
    pub(super) fn kept_answers(&self, generator: &str) -> BTreeMap<String, Value> {
        let Some(prefix) = generators::kept_prefix(generator) else {
            return BTreeMap::new();
        };
        let Some(doc) = self.backend.document() else {
            return BTreeMap::new();
        };
        let lead = format!("{prefix}.");
        doc.project()
            .info()
            .properties
            .iter()
            .filter_map(|(k, v)| {
                let param = k.strip_prefix(&lead)?;
                let novo_core::Value::Text(text) = v else {
                    return None;
                };
                Some((param.to_owned(), serde_json::from_str(text).ok()?))
            })
            .collect()
    }

    /// The crane kit's "Crane project" wizard: the crane template for the chosen drives, with
    /// every answer kept in the project (`crane.std.*`). The standard-profile page builder reads
    /// these answers; until it lands the pages are the template's own.
    fn new_crane_std(
        &mut self,
        options: super::super::template::crane::CraneOptions,
        kept: Vec<(String, String)>,
    ) {
        let today = super::super::revisions::today();
        self.open_built(
            super::super::template::crane::CRANE_TEMPLATE_NAME,
            |doc| {
                let mut changes =
                    super::super::template::crane::build_crane_template_on(doc, &today, options)?;
                let ((), more) = doc.transact("Crane answers", |tx| {
                    for (key, text) in &kept {
                        novo_checks::standards::set_info_property(tx, key, Some(text.clone().into()))?;
                    }
                    Ok(())
                })?;
                changes.merge(&more);
                Ok(changes)
            },
            "New crane project. Your answers are kept in the project (properties crane.std.*), so the wizard starts from them when you open it again.",
            false,
        );
    }

    /// Whether the template ends in a new project (it does unless its generator only shows a
    /// report, like the crane kit's duty check).
    fn template_opens_project(&self, full_id: &str) -> bool {
        let Some(entry) = self.wb.addons.content.template(full_id) else {
            return true;
        };
        let generator = match (&entry.template.wizard, &entry.template.generator) {
            (Some(w), _) => self
                .wb
                .addons
                .content
                .wizard(&entry.addon_id, w)
                .map(|f| f.wizard.generator.clone()),
            (None, g) => g.clone(),
        };
        generator
            .and_then(|g| generators::generator(&g))
            .is_none_or(|spec| spec.opens_project)
    }

    /// Hands the answers to the generator the program offers and opens the new project.
    pub(super) fn run_generator(&mut self, id: &str, params: &BTreeMap<String, Value>, name: &str) {
        let Some(spec) = generators::generator(id) else {
            self.message(
                Level::Info,
                format!("{name}: the program has no generator {id}"),
            );
            return;
        };
        let get = |key: &str| param_value(spec, params, key);
        let drive = |key: &str| {
            if get(key).as_str() == Some("frequency") {
                Drive::Frequency
            } else {
                Drive::TwoSpeed
            }
        };
        match id {
            "generate.crane_project" => {
                let options = CraneOptions {
                    hoist_units: get("hoist_units").as_u64().unwrap_or(1) as u8,
                    hoist_drive: drive("hoist_drive"),
                    travel_drive: drive("travel_drive"),
                };
                self.new_crane_project(options);
            }
            "generate.crane_std" => {
                let vfd = |key: &str| {
                    if get(key).as_str() == Some("vfd") {
                        Drive::Frequency
                    } else {
                        Drive::TwoSpeed
                    }
                };
                let options = CraneOptions {
                    hoist_units: get("hoist_units").as_u64().unwrap_or(1) as u8,
                    hoist_drive: vfd("drive.hoist.kind"),
                    travel_drive: vfd("drive.bridge.kind"),
                };
                // Every parameter is kept as `crane.std.<param>` (JSON text), so the wizard can be
                // started again from the project, and the generator's answers beside them.
                let mut all: BTreeMap<String, Value> = spec
                    .params
                    .iter()
                    .map(|p| (p.name.to_owned(), get(p.name)))
                    .collect();
                let mut kept: Vec<(String, String)> = all
                    .iter()
                    .map(|(k, v)| (format!("crane.std.{k}"), v.to_string()))
                    .collect();
                kept.push((
                    "crane.std.answers".into(),
                    crane_answers::crane_answers(&all).to_string(),
                ));
                if let Some(picks) = params.get(super::crane_run::PICKS_KEY) {
                    all.insert(super::crane_run::PICKS_KEY.into(), picks.clone());
                }
                match super::crane_run::crane_jobs(&self.wb.addons.content, &all, &kept) {
                    Ok(jobs) => self.open_crane_jobs(jobs),
                    Err(super::crane_run::CraneRunError::NoKit(what)) => {
                        self.message(
                            Level::Info,
                            format!(
                                "The crane kit has no {what} installed, so this is the basic crane template; your answers are kept in it."
                            ),
                        );
                        self.new_crane_std(options, kept);
                    }
                    Err(super::crane_run::CraneRunError::Failed(why)) => {
                        self.message(
                            Level::Error,
                            format!("The crane project could not be made: {why}"),
                        );
                    }
                }
            }
            "generate.crane_configured" => {
                let num = |key: &str| get(key).as_f64().unwrap_or(0.0);
                let inputs = novo_drive::sizing::crane_config::CraneInputs {
                    capacity_kg: num("capacity_kg"),
                    hoist_height_m: num("hoist_height_m"),
                    hoist_speed_m_min: num("hoist_speed_m_min"),
                    falls: get("falls")
                        .as_str()
                        .and_then(|f| f.parse().ok())
                        .unwrap_or(4),
                    span_m: num("span_m"),
                    runway_m: num("runway_m"),
                    trolley_speed_m_min: num("trolley_speed_m_min"),
                    bridge_speed_m_min: num("bridge_speed_m_min"),
                    spectrum: match get("spectrum").as_str() {
                        Some("light") => 1,
                        Some("heavy") => 3,
                        Some("very_heavy") => 4,
                        _ => 2,
                    },
                    lifts_per_hour: num("lifts_per_hour"),
                    hours_per_day: num("hours_per_day"),
                    days_per_year: 250.0,
                    years: num("years"),
                };
                let options = crane_configured_options(&get);
                self.new_crane_configured(options, &inputs);
            }
            "generate.crane_duty_check" => self.run_crane_duty_check(&get),
            "generate.crane_cable_run" => self.run_crane_cable_run(&get),
            "generate.crane_brake_cycle" => self.run_crane_brake_cycle(&get),
            "generate.crane_inspection_book" => self.run_crane_inspection_book(&get),
            "generate.crane_load_spectrum" => self.run_crane_load_spectrum(&get),
            "generate.crane_runway_clearance" => self.run_crane_runway_clearance(&get),
            "generate.crane_anti_collision" => self.run_crane_anti_collision(&get),
            "generate.crane_handover" => self.run_crane_handover(&get),
            "generate.conveyor_plan" => self.run_conveyor_plan(&get),
            "generate.conveyor_zones" => self.run_conveyor_zones(&get),
            "generate.packaging_cell" => self.run_packaging_cell(&get),
            "generate.pump_station" => self.run_pump_station(&get),
            "generate.ventilation_unit" => {
                self.new_ventilation_unit(&ventilation_input(&get));
            }
            "generate.water_treatment" => {
                self.new_water_treatment(&water_treatment_input(&get));
            }
            "generate.mcc_lineup" => self.run_mcc_lineup(&get),
            "generate.mcc_lineup_check" => self.run_mcc_lineup_check(&get),
            "generate.mcc_lineup_import" => self.run_mcc_lineup_import(&get),
            "generate.board_from_room_list" => self.run_board_from_room_list(&get),
            "generate.board_check" => self.run_board_check(&get),
            "generate.board_add_circuit" => self.run_board_add_circuit(&get),
            "generate.conveyor_line" => self.run_conveyor_line(&get),
            "generate.conveyor_section" => {
                let (row, input) = conveyor_section_input(&get);
                self.new_conveyor_line(&[row], &input);
            }
            "generate.plc_station" => self.run_plc_station(&get),
            "generate.plc_analog_loops" => self.run_plc_analog_loops(&get),
            "generate.plc_instruments" => self.run_plc_instruments(&get),
            "generate.plc_calibration" => self.run_plc_calibration(&get),
            "generate.plc_iolink_ports" => self.run_plc_iolink_ports(&get),
            "generate.plc_setpoints" => self.run_plc_setpoints(&get),
            "generate.plc_valve_outputs" => self.run_plc_valve_outputs(&get),
            "generate.plc_junction_boxes" => self.run_plc_junction_boxes(&get),
            "generate.plc_loop_checks" => self.run_plc_loop_checks(&get),
            "generate.plc_barrier_loop" => self.run_plc_barrier_loop(&get),
            "generate.plc_injector" => self.run_plc_injector(&get),
            "generate.plc_loops" => self.wb.addons.loops = Some(Default::default()),
            "generate.plc_power_check" => self.run_plc_power_check(&get),
            "generate.mcc_lineup_rebalance" => self.run_mcc_lineup_rebalance(),
            "generate.plc_bus_check" => self.run_plc_bus_check(&get),
            "generate.mcc_lineup_documents" => self.run_mcc_lineup_documents(),
            "generate.board_documents" => self.run_board_documents(),
            "generate.board_inspection" => self.run_board_inspection(&get),
            "generate.board_charging_points" => self.run_board_charging(&get),
            "generate.pump_station_documents" => self.run_pump_station_documents(),
            "generate.plant_project" => {
                let plant = if get("plant").as_str() == Some("control_centre") {
                    Plant::ControlCentre
                } else {
                    Plant::PumpStation
                };
                let mut options = PlantOptions::new(plant);
                options.count = get("count").as_u64().unwrap_or(2) as u8;
                options.frequency = get("frequency").as_bool().unwrap_or(false);
                options.extra = get("extra").as_bool().unwrap_or(false);
                self.new_plant_project(options);
            }
            _ => self.message(Level::Info, format!("{name}: no builder for {id}")),
        }
    }

    /// The MCC kit's lineup configurator: the feeder table and the supply answers become a project
    /// through `novo_examples::lineup`. A table the planning catalogue cannot draw is refused with
    /// the reason in plain words, and nothing is created.
    fn run_mcc_lineup(&mut self, get: &dyn Fn(&str) -> Value) {
        use novo_examples::lineup::{FeederRow, SupplyInput};
        let text = |row: &Value, key: &str| {
            row.get(key)
                .and_then(Value::as_str)
                .unwrap_or("")
                .to_owned()
        };
        let rows: Vec<FeederRow> = get("feeders")
            .as_array()
            .map(|rows| {
                rows.iter()
                    .map(|r| FeederRow {
                        name: text(r, "name"),
                        count: r
                            .get("count")
                            .and_then(Value::as_f64)
                            .unwrap_or(1.0)
                            .max(0.0) as usize,
                        power_kw: r.get("power_kw").and_then(Value::as_f64).unwrap_or(0.0),
                        starter: text(r, "starter"),
                        control: text(r, "control"),
                        length_m: r.get("length_m").and_then(Value::as_f64).unwrap_or(0.0),
                        heater: r.get("heater").and_then(Value::as_bool).unwrap_or(false),
                        spare: r.get("spare").and_then(Value::as_bool).unwrap_or(false),
                        section: text(r, "section"),
                    })
                    .collect()
            })
            .unwrap_or_default();
        let supply = SupplyInput {
            id: "mcc-lineup".into(),
            name: "Motor control centre (configured)".into(),
            plant: "=MCC".into(),
            short_circuit_ka: get("short_circuit_ka").as_f64().unwrap_or(25.0),
            diversity: get("diversity").as_f64().unwrap_or(0.7),
        };
        self.new_mcc_lineup(&rows, &supply);
    }

    /// The Building kit's board wizard: the supply answers and the room list become a project
    /// through `novo_examples::board`. A list the planner cannot draw is refused with the reason
    /// in plain words, and nothing is created.
    fn run_board_from_room_list(&mut self, get: &dyn Fn(&str) -> Value) {
        let (rows, input) = board_answers(get);
        self.new_board(&rows, &input);
    }

    /// The Building kit's circuit wizard: adds circuits to the open board in place, as one undo
    /// step. The old circuits, positions and the user's own edits stay; the new circuits go on a
    /// new sheet, on the least loaded phase, with their own device or in a group device that has
    /// room (with the reason), and into the free room of the cabinet. Refused, with the reason,
    /// when the main fuse cannot carry the new total or the enclosure is full.
    /// The Building kit's charging points: the points share what the main fuse leaves after the
    /// other circuits (static load balancing), and are added to the open board in place.
    fn run_board_charging(&mut self, get: &dyn Fn(&str) -> Value) {
        use novo_examples::board::{charging::plan_charging, kept};
        let Some(doc) = self.backend.document() else {
            self.message(Level::Info, "Charging points need an open board project.");
            return;
        };
        let props = &doc.project().info().properties;
        let text = |key: &str| match props.get(&format!("board.{key}")) {
            Some(novo_core::Value::Text(t)) => Some(t.clone()),
            _ => None,
        };
        let Some((input, rows)) = kept::from_pairs(text) else {
            self.message(
                Level::Info,
                "The open project is not a board from the board wizard (it keeps no room list). \
Create the board with the board wizard of the Building kit first.",
            );
            return;
        };
        let number = |key: &str| get(key).as_f64().unwrap_or(0.0);
        match plan_charging(
            &rows,
            &input,
            number("points").max(0.0) as usize,
            number("kw"),
            number("length_m"),
        ) {
            Ok(c) => self.add_circuits_in_place(c.rows, false, &c.notes),
            Err(e) => self.message(
                Level::Warning,
                format!("The charging points could not be planned: {e}"),
            ),
        }
    }

    fn run_board_add_circuit(&mut self, get: &dyn Fn(&str) -> Value) {
        use novo_examples::board::CircuitRow;
        let number = |row: &Value, key: &str| row.get(key).and_then(Value::as_f64).unwrap_or(0.0);
        let added: Vec<CircuitRow> = get("added")
            .as_array()
            .map(|rows| {
                rows.iter()
                    .map(|r| CircuitRow {
                        name: r
                            .get("name")
                            .and_then(Value::as_str)
                            .unwrap_or("")
                            .to_owned(),
                        kind: r
                            .get("kind")
                            .and_then(Value::as_str)
                            .unwrap_or("")
                            .to_owned(),
                        power_w: number(r, "power_w"),
                        count: number(r, "count").max(1.0) as usize,
                        length_m: number(r, "length_m"),
                        spare: r.get("spare").and_then(Value::as_bool).unwrap_or(false),
                    })
                    .collect()
            })
            .unwrap_or_default();
        if added.is_empty() {
            self.message(Level::Info, "Add at least one circuit row.");
            return;
        }
        let wants_group = get("join").as_str() == Some("group");
        self.add_circuits_in_place(added, wants_group, &[]);
    }

    fn add_circuits_in_place(
        &mut self,
        added: Vec<novo_examples::board::CircuitRow>,
        wants_group: bool,
        intro: &[String],
    ) {
        use novo_examples::board::addition::{plan_addition, used_circuit_number};
        use novo_examples::board::kept;
        let Some(doc) = self.backend.document() else {
            self.message(Level::Info, "Adding a circuit needs an open board project.");
            return;
        };
        let props = &doc.project().info().properties;
        let text = |key: &str| match props.get(&format!("board.{key}")) {
            Some(novo_core::Value::Text(t)) => Some(t.clone()),
            _ => None,
        };
        let Some((input, rows)) = kept::from_pairs(text) else {
            self.message(
                Level::Info,
                "The open project is not a board from the board wizard (it keeps no room list). \
Create the board with the board wizard of the Building kit first.",
            );
            return;
        };
        let used = used_circuit_number(doc.project());
        let first = match plan_addition(&rows, &input, &added, &[], used) {
            Ok(add) => add,
            Err(e) => {
                self.message(Level::Error, format!("The circuit could not be added: {e}"));
                return;
            }
        };
        // Level 2: with "join a group", every new circuit goes to the group with the most room.
        let mut add = first.clone();
        if wants_group && !first.offers.is_empty() {
            let count = first.plan.circuits.len() - first.first_new;
            let mut join: Vec<Option<usize>> = vec![None; count];
            for offer in &first.offers {
                let room = |g: usize| first.plan.groups[g].in_a - first.plan.groups[g].sum_ib_a;
                let better = join[offer.circuit].is_none_or(|g| room(offer.group) > room(g));
                if better {
                    join[offer.circuit] = Some(offer.group);
                }
            }
            if let Ok(joined) = plan_addition(&rows, &input, &added, &join, used) {
                add = joined;
            }
        }
        if !add.main_ok {
            self.message(Level::Warning, add.notes.join(" "));
            return;
        }
        let page = novo_examples::board::addition::next_page_number(doc.project());
        let spec = match novo_examples::board::spec_addition(&add.plan, add.first_new, page) {
            Ok(spec) => spec,
            Err(e) => {
                self.message(Level::Error, format!("The circuit could not be drawn: {e}"));
                return;
            }
        };
        let problems = novo_examples::spec_validate::validate(&spec);
        if !problems.is_empty() {
            let why: Vec<String> = problems.iter().map(ToString::to_string).collect();
            self.message(
                Level::Error,
                format!("The circuit could not be drawn: {}", why.join("; ")),
            );
            return;
        }
        let mut all_rows = rows.clone();
        all_rows.extend(added.iter().cloned());
        let mut keep: Vec<(String, String)> = novo_examples::board::BoardConfig::of(&add.plan)
            .to_pairs()
            .into_iter()
            .map(|(k, v)| (format!("config.{k}"), v))
            .collect();
        keep.extend(kept::to_pairs(&input, &all_rows));
        // The group devices a new circuit joined list their circuits by name.
        let group_names: Vec<(String, String)> = add.plan.circuits[add.first_new..]
            .iter()
            .filter_map(|c| c.group)
            .map(|g| {
                let group = &add.plan.groups[g];
                let names: Vec<&str> = group
                    .circuits
                    .iter()
                    .map(|&i| add.plan.circuits[i].name.as_str())
                    .collect();
                (
                    format!("{}{}-F{}", input.plant, "+CAB", 100 + group.n),
                    format!("Group {} RCD: {}", group.n, names.join(", ")),
                )
            })
            .collect();
        let ok = self.edit_project("Add circuit", |tx| {
            novo_examples::build::append_into(tx, &spec)?;
            for (tag, description) in &group_names {
                let id = novo_core::DeviceTag::parse(tag)
                    .ok()
                    .and_then(|t| tx.project().devices_by_tag(&t).first().copied());
                if let Some(id) = id {
                    tx.update::<novo_core::Device>(id, |d| d.description = description.clone())?;
                }
            }
            for (key, value) in &keep {
                novo_checks::standards::set_info_property(
                    tx,
                    &format!("board.{key}"),
                    Some(value.clone().into()),
                )?;
            }
            // The fingerprint of the drawing as it is now (see the redraw that keeps positions).
            let fingerprint = novo_examples::board::kept::drawing_fingerprint(tx.project());
            novo_checks::standards::set_info_property(
                tx,
                "board.drawing_fingerprint",
                Some(fingerprint.into()),
            )
        });
        if !ok {
            return;
        }
        let mut told = Vec::new();
        for c in &add.plan.circuits[add.first_new..] {
            let how = match (c.group, &c.own_rcd) {
                (Some(g), _) => format!("in group {}", add.plan.groups[g].n),
                (None, Some(_)) => "with its own residual current device".to_owned(),
                (None, None) => "without a residual current device (none required)".to_owned(),
            };
            let phase = if c.three_phase {
                "three phases".to_owned()
            } else {
                format!("phase L{}", c.phase)
            };
            told.push(format!(
                "{}: {} A {} on {phase}, {how}, cable {} mm\u{b2}",
                c.name, c.in_a, c.curve, c.mm2
            ));
        }
        if !wants_group {
            for offer in &first.offers {
                self.message(
                    Level::Info,
                    format!(
                        "It could join a group instead: {}. Undo (Ctrl+Z) and choose \"Join a group with room\" to do that.",
                        offer.reason
                    ),
                );
            }
        }
        let new_page = self.backend.document().and_then(|d| {
            d.project()
                .pages()
                .find(|p| p.name == page.to_string())
                .map(|p| p.id)
        });
        if let Some(id) = new_page {
            self.current_page = Some(id);
        }
        for line in intro {
            self.message(Level::Info, line.clone());
        }
        self.message(
            Level::Info,
            format!(
                "Added to the open board (one undo step, nothing else moved): {}. Estimated demand {:.0} A of the {:.0} A main fuse (estimate). The sheet is called {page}.",
                told.join("; "),
                add.plan.demand_a,
                input.main_a
            ),
        );
    }

    /// The Building kit's board check of the open board project, from the answers the wizard kept
    /// (`board.config.*`). Shows the report and keeps it as the property `board.check.report`.
    fn run_board_check(&mut self, get: &dyn Fn(&str) -> Value) {
        use novo_examples::board::BoardConfig;
        let Some(doc) = self.backend.document() else {
            self.message(Level::Info, "The board check needs an open board project.");
            return;
        };
        let drawing = novo_examples::board::check::drawing_report(doc.project());
        let props = &doc.project().info().properties;
        let text = |key: &str| match props.get(&format!("board.config.{key}")) {
            Some(novo_core::Value::Text(t)) => Some(t.clone()),
            Some(novo_core::Value::Float(v)) => Some(v.to_string()),
            Some(novo_core::Value::Int(v)) => Some(v.to_string()),
            _ => None,
        };
        let diversity = get("diversity").as_f64().filter(|d| *d > 0.0 && *d <= 1.0);
        let report = match BoardConfig::from_pairs(text) {
            Some(config) => format!("{}\n\n{drawing}", config.report(diversity)),
            None => format!(
                "This project keeps no board.config answers (it was not made by the board wizard), so the demand, phase and short-circuit lines are skipped.\n\n{drawing}"
            ),
        };
        let kept = report.clone();
        // Keeping the report is not an edit of the user's: a board without changes of its own
        // stays that way, so adding a circuit later is still allowed.
        let untouched = self.backend.document().is_some_and(|d| !d.can_undo());
        self.edit_project("Board check", |tx| {
            novo_checks::standards::set_info_property(tx, "board.check.report", Some(kept.into()))
        });
        if untouched && let Some(doc) = self.backend.document_mut() {
            doc.clear_history();
        }
        self.wb.addons.sizing_title = Some("Board check");
        self.wb.addons.sizing_report = Some(report);
    }

    /// The Conveyor kit's line configurator: the belt table becomes a sized project through
    /// `novo_examples::lineup::conveyor`. A table it cannot draw is refused in plain words.
    fn run_conveyor_line(&mut self, get: &dyn Fn(&str) -> Value) {
        use novo_examples::lineup::{BeltRow, LineInput};
        let text = |row: &Value, key: &str| {
            row.get(key)
                .and_then(Value::as_str)
                .unwrap_or("")
                .to_owned()
        };
        let number = |row: &Value, key: &str| row.get(key).and_then(Value::as_f64).unwrap_or(0.0);
        let rows: Vec<BeltRow> = get("belts")
            .as_array()
            .map(|rows| {
                rows.iter()
                    .map(|r| BeltRow {
                        name: text(r, "name"),
                        length_m: number(r, "length_m"),
                        width_mm: number(r, "width_mm"),
                        speed_m_s: number(r, "speed_m_s"),
                        load_kg_per_m: number(r, "load_kg_m"),
                        incline_deg: number(r, "incline_deg"),
                        support: text(r, "support"),
                        drive: text(r, "drive"),
                        motor_kw: number(r, "motor_kw"),
                        sensor: r.get("sensor").and_then(Value::as_bool).unwrap_or(false),
                        cable_m: number(r, "cable_m"),
                    })
                    .collect()
            })
            .unwrap_or_default();
        let input = LineInput {
            id: "conveyor-line".into(),
            name: "Conveyor line (configured)".into(),
            plant: "=CNV".into(),
            short_circuit_ka: get("short_circuit_ka").as_f64().unwrap_or(10.0),
            start_delay_s: get("start_delay_s").as_f64().unwrap_or(3.0),
        };
        self.new_conveyor_line(&rows, &input);
    }

    /// The PLC kit's I/O wizard: the signal table and the card choices become a project through
    /// `novo_examples::lineup::PlcStation`. Input the generator cannot draw is refused in words.
    fn run_plc_station(&mut self, get: &dyn Fn(&str) -> Value) {
        use novo_examples::lineup::{PlcStation, SignalGroup, SignalKind};
        let per_card = |key: &str, default: u16| {
            get(key)
                .as_str()
                .and_then(|n| n.parse().ok())
                .or_else(|| get(key).as_u64().map(|n| n as u16))
                .unwrap_or(default)
        };
        let mut groups = Vec::new();
        for row in get("signals").as_array().into_iter().flatten() {
            let word = row.get("kind").and_then(Value::as_str).unwrap_or("");
            let Some(kind) = SignalKind::from_word(word) else {
                self.message(
                    Level::Error,
                    format!("The PLC cabinet could not be made: \"{word}\" is not a signal kind"),
                );
                return;
            };
            groups.push(SignalGroup {
                name: row
                    .get("name")
                    .and_then(Value::as_str)
                    .unwrap_or("")
                    .trim()
                    .to_owned(),
                kind,
                count: row
                    .get("count")
                    .and_then(Value::as_f64)
                    .unwrap_or(1.0)
                    .max(0.0) as usize,
                node: row
                    .get("node")
                    .and_then(Value::as_str)
                    .unwrap_or("")
                    .trim()
                    .to_owned(),
                link: None,
            });
        }
        let station = PlcStation {
            name: "PLC cabinet (configured)".into(),
            id: "plc-station".into(),
            short_circuit_ka: get("short_circuit_ka").as_f64().unwrap_or(10.0),
            spare_percent: get("spare_percent").as_f64().unwrap_or(20.0),
            di_per_card: per_card("di_per_card", 16),
            dq_per_card: per_card("dq_per_card", 8),
            ai_per_card: per_card("ai_per_card", 4),
            ao_per_card: per_card("ao_per_card", 2),
            groups,
            remote_cable_m: get("remote_cable_m").as_f64().unwrap_or(20.0),
            ..PlcStation::default()
        };
        self.new_plc_station(&station);
    }

    /// The PLC kit's 24 V budget of the open project, from its PLC cards and drawn channels.
    /// Shows the report and keeps it as the property `plc.power.report`.
    fn run_plc_power_check(&mut self, get: &dyn Fn(&str) -> Value) {
        let Some(doc) = self.backend.document() else {
            self.message(Level::Info, "The 24 V budget needs an open project.");
            return;
        };
        let library = novo_symbols::Library::shared(novo_symbols::Pack::Iec);
        let project = doc.project();
        let index = novo_plc::PlcIndex::build(project, library);
        let rows = index.io_rows(project);
        let margin = get("margin_percent").as_f64().unwrap_or(25.0);
        let report = novo_plc::budget::budget(&rows, margin).report();
        let kept = report.clone();
        self.edit_project("24 V budget", |tx| {
            novo_checks::standards::set_info_property(tx, "plc.power.report", Some(kept.into()))
        });
        self.wb.addons.sizing_title = Some("24 V budget");
        self.wb.addons.sizing_report = Some(report);
    }

    /// The PLC kit's analog loop wizard: the loop table becomes a drawn project through
    /// `novo_examples::analog::AnalogProject`, and its budget is shown and kept with the project.
    fn run_plc_analog_loops(&mut self, get: &dyn Fn(&str) -> Value) {
        use novo_examples::analog::{AnalogProject, LoopSpec};
        let number = typed_number;
        let mut loops = Vec::new();
        for (i, row) in get("loops").as_array().into_iter().flatten().enumerate() {
            let text = |k: &str| row.get(k).and_then(Value::as_str).unwrap_or("").trim();
            let or = |k: &str, d: f64| row.get(k).and_then(number).unwrap_or(d);
            let name = match text("name") {
                "" => format!("Loop {}", i + 1),
                n => n.to_owned(),
            };
            let pick = |k: &str, d: &'static str| match text(k) {
                "" => d,
                w => w,
            };
            let Some((signal, wiring)) = LoopSpec::words(pick("signal", "ma"), pick("wiring", "2"))
            else {
                self.message(
                    Level::Error,
                    format!(
                        "The loops could not be drawn: {name} needs a signal ma or v and 2, 3 or 4 wires"
                    ),
                );
                return;
            };
            loops.push(LoopSpec {
                name,
                signal,
                wiring,
                isolated: row
                    .get("isolated")
                    .and_then(Value::as_bool)
                    .unwrap_or(false),
                length_m: or("length_m", 50.0),
                mm2: or("mm2", 0.75),
                low: or("low", 0.0),
                high: or("high", 100.0),
                unit: match text("unit") {
                    "" => "%".to_owned(),
                    u => u.to_owned(),
                },
            });
        }
        let project = AnalogProject {
            short_circuit_ka: get("short_circuit_ka").as_f64().unwrap_or(10.0),
            setup: analog_setup(get),
            loops,
            ..AnalogProject::default()
        };
        self.new_plc_analog_loops(&project);
    }

    /// The PLC kit's instrument list: list pages, a data sheet per instrument and the loop
    /// diagrams, with the loop budgets and a CSV of the list in the window.
    fn run_plc_instruments(&mut self, get: &dyn Fn(&str) -> Value) {
        use novo_examples::analog::{Instrument, InstrumentList, LoopSpec, Measured, Scaling};
        let number = typed_number;
        let parts = get("parts");
        let scaling = get("scaling");
        const FIGURES: [&str; 7] = [
            "sensor_low",
            "sensor_high",
            "plc_low",
            "plc_high",
            "normal",
            "alarm_low",
            "alarm_high",
        ];
        if let Err(why) = check_cells("Scaling", &scaling, &FIGURES)
            .and_then(|()| check_cells("Parts", &parts, &["accuracy_pct", "tx_min_v"]))
        {
            self.message(Level::Error, why);
            return;
        }
        let mut instruments = Vec::new();
        for (i, row) in get("instruments")
            .as_array()
            .into_iter()
            .flatten()
            .enumerate()
        {
            let text = |k: &str| row.get(k).and_then(Value::as_str).unwrap_or("").trim();
            let given = |k: &str| row.get(k).and_then(number);
            let pick = |k: &str, d: &'static str| match text(k) {
                "" => d,
                w => w,
            };
            let tag = match text("tag") {
                "" => format!("B{}", i + 1),
                t => t.to_owned(),
            };
            let measured = Measured::from_word(pick("measured", "other"));
            let words = LoopSpec::words(pick("signal", "ma"), pick("wiring", "2"));
            let (Some(measured), Some((signal, wiring))) = (measured, words) else {
                self.message(
                    Level::Error,
                    format!(
                        "The instruments could not be drawn: {tag} has a measured value, signal or wire count that is not known"
                    ),
                );
                return;
            };
            let part = parts
                .as_array()
                .into_iter()
                .flatten()
                .find(|p| p.get("tag").and_then(Value::as_str).map(str::trim) == Some(&tag));
            let part_text = |k: &str| {
                part.and_then(|p| p.get(k))
                    .and_then(Value::as_str)
                    .unwrap_or("")
                    .trim()
                    .to_owned()
            };
            let part_figure = |k: &str| {
                part.and_then(|p| p.get(k))
                    .and_then(number)
                    .filter(|v| *v > 0.0)
            };
            // Optional figures are typed as text: an empty cell is not known.
            let chain_row = scaling
                .as_array()
                .into_iter()
                .flatten()
                .find(|p| p.get("tag").and_then(Value::as_str).map(str::trim) == Some(&tag));
            let figure = |k: &str| number(chain_row?.get(k)?);
            instruments.push(Instrument {
                scaling: Scaling {
                    sensor_low: figure("sensor_low"),
                    sensor_high: figure("sensor_high"),
                    plc_low: figure("plc_low"),
                    plc_high: figure("plc_high"),
                    normal: figure("normal"),
                    alarm_low: figure("alarm_low"),
                    alarm_high: figure("alarm_high"),
                },
                spec: LoopSpec {
                    name: String::new(),
                    signal,
                    wiring,
                    isolated: row
                        .get("isolated")
                        .and_then(Value::as_bool)
                        .unwrap_or(false),
                    length_m: given("length_m").unwrap_or(50.0),
                    mm2: given("mm2").unwrap_or(0.75),
                    low: given("low").unwrap_or(0.0),
                    high: given("high").unwrap_or(100.0),
                    unit: pick("unit", "%").to_owned(),
                },
                service: text("service").to_owned(),
                measured,
                hart: row.get("hart").and_then(Value::as_bool).unwrap_or(false),
                maker: part_text("maker"),
                model: part_text("model"),
                source: part_text("source"),
                // A blank or zero cell is no figure.
                accuracy_pct: part_figure("accuracy_pct"),
                tx_min_v: part_figure("tx_min_v"),
                tag,
            });
        }
        for (table, rows) in [("Parts", &parts), ("Scaling", &scaling)] {
            for p in rows.as_array().into_iter().flatten() {
                let tag = p.get("tag").and_then(Value::as_str).unwrap_or("").trim();
                if !tag.is_empty() && !instruments.iter().any(|i| i.tag == tag) {
                    self.message(
                        Level::Warning,
                        format!("{table}: no instrument is tagged {tag}, so that row is not used"),
                    );
                }
            }
        }
        let list = InstrumentList {
            short_circuit_ka: get("short_circuit_ka").as_f64().unwrap_or(10.0),
            setup: analog_setup(get),
            instruments,
            ..InstrumentList::default()
        };
        if !self.new_plc_instruments(&list) {
            return;
        }
        let mut index = self.instrument_index();
        for i in &list.instruments {
            index.upsert(index_entry(i));
        }
        self.keep_instrument_index("Instrument index", &index);
    }

    /// The PLC kit's calibration check: the expected output at five points and the judgement of
    /// the readings. It needs no project; with one open the report is kept with it.
    fn run_plc_calibration(&mut self, get: &dyn Fn(&str) -> Value) {
        use novo_examples::analog::{Calibration, LoopSpec, Reading};
        let number = typed_number;
        let Some((signal, _)) = LoopSpec::words(get("signal").as_str().unwrap_or("ma"), "2") else {
            self.message(Level::Error, "That signal is not known".to_owned());
            return;
        };
        let text = |k: &str, d: &str| match get(k).as_str().map(str::trim) {
            Some(s) if !s.is_empty() => s.to_owned(),
            _ => d.to_owned(),
        };
        let calibration = Calibration {
            tag: text("tag", ""),
            signal,
            low: get("low").as_f64().unwrap_or(0.0),
            high: get("high").as_f64().unwrap_or(100.0),
            unit: text("unit", "%"),
            tolerance_pct: get("tolerance_pct").as_f64().unwrap_or(0.5),
        };
        if let Err(why) = check_cells("Readings", &get("readings"), &["percent", "up", "down"]) {
            self.message(Level::Error, why);
            return;
        }
        let readings: Vec<Reading> = get("readings")
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|row| {
                let cell = |k: &str| row.get(k).and_then(number);
                Some(Reading {
                    percent: cell("percent")?,
                    up: cell("up"),
                    down: cell("down"),
                })
            })
            .collect();
        let report = match calibration.report(&readings) {
            Ok(r) => r,
            Err(e) => {
                self.message(
                    Level::Error,
                    format!("The calibration cannot be judged: {e}"),
                );
                return;
            }
        };
        if self.backend.document().is_some() {
            let kept = report.clone();
            let key = match calibration.tag.as_str() {
                "" => "plc.calibration.loop".to_owned(),
                t => format!("plc.calibration.{t}"),
            };
            self.edit_project("Calibration check", |tx| {
                novo_checks::standards::set_info_property(tx, &key, Some(kept.into()))
            });
        }
        self.wb.addons.sizing_title = Some("Calibration");
        self.wb.addons.sizing_report = Some(report);
    }

    /// The PLC kit's alarm and trip setpoint list. With a project open the list is added to it as
    /// pages, replacing the pages an earlier run added.
    fn run_plc_setpoints(&mut self, get: &dyn Fn(&str) -> Value) {
        use novo_examples::analog::{SetpointList, SetpointRange, Signal};
        let number = typed_number;
        let text = |row: &Value, k: &str| {
            row.get(k)
                .and_then(Value::as_str)
                .unwrap_or("")
                .trim()
                .to_owned()
        };
        let mut list = SetpointList::default();
        for row in get("ranges").as_array().into_iter().flatten() {
            let tag = text(row, "tag");
            let signal = match text(row, "signal").to_ascii_lowercase().as_str() {
                "" | "ma" => Signal::Current,
                "v" => Signal::Voltage,
                other => {
                    let why = format!(
                        "The list cannot be made: {tag} has the signal {other:?}, which is not ma or v"
                    );
                    self.message(Level::Error, why);
                    return;
                }
            };
            list.ranges.push(SetpointRange {
                tag,
                low: row.get("low").and_then(number).unwrap_or(0.0),
                high: row.get("high").and_then(number).unwrap_or(100.0),
                unit: text(row, "unit"),
                signal,
                accuracy_pct: row
                    .get("accuracy_pct")
                    .and_then(number)
                    .filter(|v| *v > 0.0),
            });
        }
        if list.ranges.is_empty() {
            list.ranges = self.kept_ranges();
        }
        match setpoints_of(&get("setpoints")) {
            Ok(found) => list.setpoints = found,
            Err(why) => {
                self.message(Level::Error, format!("The list cannot be made: {why}"));
                return;
            }
        }
        // an empty table takes the limits of the loop list; a filled one is kept in it
        let typed = !list.setpoints.is_empty();
        if !typed {
            list.setpoints = self.instrument_index().setpoints();
        }
        let made = list
            .report()
            .and_then(|r| Ok((r, list.csv()?, list.pages()?)));
        let (report, csv, pages) = match made {
            Ok(m) => m,
            Err(e) => {
                self.message(Level::Error, format!("The list cannot be made: {e}"));
                return;
            }
        };
        if typed {
            self.keep_setpoints(&list.setpoints);
        }
        if self.backend.document().is_some() {
            let (kept_report, kept_csv) = (report.clone(), csv.clone());
            self.edit_project("Alarm and trip list", |tx| {
                list_pages(tx, "plc.setpoints", "Alarm and trip list", &pages)?;
                novo_checks::standards::set_info_property(
                    tx,
                    "plc.setpoints.report",
                    Some(kept_report.into()),
                )?;
                novo_checks::standards::set_info_property(
                    tx,
                    "plc.setpoints.csv",
                    Some(kept_csv.into()),
                )
            });
        }
        self.wb.addons.sizing_title = Some("Alarm and trip list");
        self.wb.addons.sizing_report = Some(format!("{report}\nCSV for a spreadsheet:\n{csv}"));
    }

    /// The PLC kit's analog output check for valve positioners. With a project open the list is
    /// added to it as pages.
    fn run_plc_valve_outputs(&mut self, get: &dyn Fn(&str) -> Value) {
        use novo_examples::analog::{
            OnStop, OutputCard, Position, Signal, Valve, valve_pages, valve_rows, valves_report,
        };
        let number = typed_number;
        let mut valves = Vec::new();
        for (i, row) in get("valves").as_array().into_iter().flatten().enumerate() {
            let text = |k: &str| row.get(k).and_then(Value::as_str).unwrap_or("").trim();
            let figure = |k: &str, d: f64| row.get(k).and_then(number).unwrap_or(d);
            let tag = match text("tag") {
                "" => format!("Valve {}", i + 1),
                t => t.to_owned(),
            };
            let signal = match text("signal").to_ascii_lowercase().as_str() {
                "" | "ma" => Some(Signal::Current),
                "v" => Some(Signal::Voltage),
                _ => None,
            };
            let pick = |k: &str| match text(k) {
                "" => Some(Position::Closed),
                w => Position::from_word(w),
            };
            let (Some(signal), Some(fail), Some(wanted), Some(on_stop)) = (
                signal,
                pick("fail"),
                pick("wanted"),
                OnStop::from_word(text("stop")),
            ) else {
                let why = format!(
                    "The outputs cannot be checked: {tag} has a signal, position or stop behaviour that is not known"
                );
                self.message(Level::Error, why);
                return;
            };
            valves.push(Valve {
                tag,
                signal,
                positioner_v: figure("pos_v", 10.0),
                positioner_ohm: figure("pos_ohm", 10_000.0),
                cable_m: figure("cable_m", 20.0),
                mm2: figure("mm2", 0.75),
                fail,
                wanted,
                on_stop,
                range: (figure("range_low", 0.0), figure("range_high", 100.0)),
            });
        }
        let card = OutputCard {
            max_load_ohm: get("max_load_ohm").as_f64().unwrap_or(500.0),
            min_load_ohm: get("min_load_ohm").as_f64().unwrap_or(1000.0),
        };
        let rows = match valve_rows(&valves, &card) {
            Ok(r) => r,
            Err(e) => {
                self.message(Level::Error, format!("The outputs cannot be checked: {e}"));
                return;
            }
        };
        let report = valves_report(&rows);
        if self.backend.document().is_some() {
            let (kept, pages) = (report.clone(), valve_pages(&rows));
            self.edit_project("Valve output check", |tx| {
                list_pages(tx, "plc.outputs", "Valve outputs", &pages)?;
                novo_checks::standards::set_info_property(
                    tx,
                    "plc.outputs.report",
                    Some(kept.into()),
                )
            });
        }
        self.wb.addons.sizing_title = Some("Valve output check");
        self.wb.addons.sizing_report = Some(report);
    }

    /// The PLC kit's junction box and multipair schedule. With a project open the schedule is added
    /// to it as pages.
    fn run_plc_junction_boxes(&mut self, get: &dyn Fn(&str) -> Value) {
        use novo_examples::analog::{FieldDevice, FieldSignal, JunctionBox, JunctionPlan};
        let number = typed_number;
        let text = |row: &Value, k: &str| {
            row.get(k)
                .and_then(Value::as_str)
                .unwrap_or("")
                .trim()
                .to_owned()
        };
        let figure = |row: &Value, k: &str, d: f64| row.get(k).and_then(number).unwrap_or(d);
        let boxes: Vec<JunctionBox> = get("boxes")
            .as_array()
            .into_iter()
            .flatten()
            .map(|row| JunctionBox {
                name: text(row, "name"),
                trunk_m: figure(row, "trunk_m", 50.0),
                mm2: figure(row, "mm2", 0.75),
            })
            .collect();
        let mut devices = Vec::new();
        for row in get("devices").as_array().into_iter().flatten() {
            let tag = text(row, "tag");
            if tag.is_empty() && text(row, "box").is_empty() {
                continue;
            }
            let Some(signal) = FieldSignal::from_word(&text(row, "signal")) else {
                let why = format!(
                    "The schedule cannot be made: {tag} has a signal that is not ma, rtd, tc or di"
                );
                self.message(Level::Error, why);
                return;
            };
            devices.push(FieldDevice {
                tag,
                junction: text(row, "box"),
                signal,
                wires: figure(row, "wires", 2.0) as u32,
                drop_m: figure(row, "drop_m", 10.0),
            });
        }
        // an empty table takes the loops that name a box in the project's loop list
        let mut boxes: Vec<JunctionBox> =
            boxes.into_iter().filter(|b| !b.name.is_empty()).collect();
        if devices.is_empty() {
            let (kept, kept_boxes) = self.instrument_index().field_devices();
            for b in kept_boxes {
                if !boxes.iter().any(|x| x.name == b.name) {
                    boxes.push(b);
                }
            }
            boxes.retain(|b| kept.iter().any(|d| d.junction == b.name));
            devices = kept;
        }
        let plan = JunctionPlan {
            pairs_per_cable: get("pairs").as_f64().unwrap_or(8.0) as u32,
            spare_pct: get("spare_pct").as_f64().unwrap_or(25.0),
            boxes,
            devices,
        };
        let result = match plan.allocate() {
            Ok(r) => r,
            Err(e) => {
                self.message(Level::Error, format!("The schedule cannot be made: {e}"));
                return;
            }
        };
        let report = result.report();
        let csv = result.csv();
        if self.backend.document().is_some() {
            let (kept_report, kept_csv, pages) = (report.clone(), csv.clone(), result.pages());
            self.edit_project("Junction box schedule", |tx| {
                list_pages(tx, "plc.junction", "Junction box schedule", &pages)?;
                novo_checks::standards::set_info_property(
                    tx,
                    "plc.junction.report",
                    Some(kept_report.into()),
                )?;
                novo_checks::standards::set_info_property(
                    tx,
                    "plc.junction.csv",
                    Some(kept_csv.into()),
                )
            });
        }
        self.wb.addons.sizing_title = Some("Junction box schedule");
        self.wb.addons.sizing_report = Some(format!("{report}\nCSV for a spreadsheet:\n{csv}"));
    }

    /// The measuring ranges of the instrument list kept in the open project, for the wizards whose
    /// instruments table was left empty.
    fn kept_ranges(&mut self) -> Vec<novo_examples::analog::SetpointRange> {
        let (ranges, left_out) = self.instrument_index().ranges();
        if !ranges.is_empty() {
            self.note_left_out(&left_out);
            return ranges;
        }
        let Some(csv) = self.backend.document().and_then(|d| {
            match d.project().info().properties.get("plc.instruments.csv") {
                Some(novo_core::Value::Text(t)) => Some(t.clone()),
                _ => None,
            }
        }) else {
            return Vec::new();
        };
        let (ranges, left_out) = novo_examples::analog::ranges_from_csv(&csv);
        self.note_left_out(&left_out);
        ranges
    }

    /// Puts the limits of a filled setpoint table into the loops of the same tag.
    fn keep_setpoints(&mut self, setpoints: &[novo_examples::analog::Setpoint]) {
        let mut index = self.instrument_index();
        for e in &mut index.entries {
            let found: Vec<_> = setpoints
                .iter()
                .filter(|s| s.tag == e.tag)
                .map(|s| novo_examples::analog::IndexSetpoint {
                    limit: s.limit.word().to_owned(),
                    value: s.value,
                    hysteresis: s.hysteresis,
                    delay_s: s.delay_s,
                    trip: s.trip,
                })
                .collect();
            if !found.is_empty() {
                e.setpoints = found;
            }
        }
        self.keep_instrument_index("Instrument index", &index);
    }

    fn note_left_out(&mut self, left_out: &[String]) {
        if !left_out.is_empty() {
            let why = format!(
                "From the project's instrument list, left out (not 4-20 mA or 0-10 V): {}",
                left_out.join(", ")
            );
            self.message(Level::Info, why);
        }
    }

    /// The PLC kit's loop check sheets. With a project open they are added to it as pages.
    fn run_plc_loop_checks(&mut self, get: &dyn Fn(&str) -> Value) {
        use novo_examples::analog::{
            AnalogCard, SetpointRange, Signal, check_sheets, sheet_pages, sheets_report,
        };
        let number = typed_number;
        let text = |row: &Value, k: &str| {
            row.get(k)
                .and_then(Value::as_str)
                .unwrap_or("")
                .trim()
                .to_owned()
        };
        let mut ranges = Vec::new();
        for row in get("ranges").as_array().into_iter().flatten() {
            let tag = text(row, "tag");
            let signal = match text(row, "signal").to_ascii_lowercase().as_str() {
                "" | "ma" => Signal::Current,
                "v" => Signal::Voltage,
                other => {
                    let why = format!(
                        "The sheets cannot be made: {tag} has the signal {other:?}, which is not ma or v"
                    );
                    self.message(Level::Error, why);
                    return;
                }
            };
            ranges.push(SetpointRange {
                tag,
                low: row.get("low").and_then(number).unwrap_or(0.0),
                high: row.get("high").and_then(number).unwrap_or(100.0),
                unit: text(row, "unit"),
                signal,
                accuracy_pct: None,
            });
        }
        if ranges.is_empty() {
            ranges = self.kept_ranges();
        }
        let card = get("card")
            .as_str()
            .and_then(AnalogCard::from_word)
            .unwrap_or(AnalogCard::Generic);
        let made = setpoints_of(&get("setpoints"))
            .map(|s| match s.is_empty() {
                true => self.instrument_index().setpoints(),
                false => s,
            })
            .and_then(|s| check_sheets(&ranges, &s, card).map_err(|e| e.to_string()));
        let sheets = match made {
            Ok(s) => s,
            Err(why) => {
                self.message(Level::Error, format!("The sheets cannot be made: {why}"));
                return;
            }
        };
        let report = sheets_report(&sheets);
        if self.backend.document().is_some() {
            let (kept, pages) = (report.clone(), sheet_pages(&sheets));
            self.edit_project("Loop check sheets", |tx| {
                list_pages(tx, "plc.loopcheck", "Loop check sheet", &pages)?;
                novo_checks::standards::set_info_property(
                    tx,
                    "plc.loopcheck.report",
                    Some(kept.into()),
                )
            });
        }
        self.wb.addons.sizing_title = Some("Loop check sheets");
        self.wb.addons.sizing_report = Some(report);
    }

    /// The PLC kit's IO-Link port check: length, cross section, current and voltage per port. It
    /// needs no project; with one open the report is kept with it.
    fn run_plc_iolink_ports(&mut self, get: &dyn Fn(&str) -> Value) {
        use novo_examples::analog::{IoLinkPort, check_ports, ports_report};
        let number = typed_number;
        let ports: Vec<IoLinkPort> = get("devices")
            .as_array()
            .into_iter()
            .flatten()
            .enumerate()
            .map(|(i, row)| {
                let cell = |k: &str| row.get(k).and_then(number);
                IoLinkPort {
                    name: row
                        .get("name")
                        .and_then(Value::as_str)
                        .filter(|n| !n.trim().is_empty())
                        .map_or_else(|| format!("Port {}", i + 1), str::to_owned),
                    cable_m: cell("cable_m").unwrap_or(5.0),
                    mm2: cell("mm2").unwrap_or(0.34),
                    current_ma: cell("current_ma").unwrap_or(100.0),
                    min_v: cell("min_v").filter(|v| *v > 0.0),
                    class_b: row.get("class_b").and_then(Value::as_bool).unwrap_or(false),
                }
            })
            .collect();
        let supply = get("supply_v").as_f64().unwrap_or(24.0);
        let tolerance = get("tolerance_pct").as_f64().unwrap_or(10.0);
        let report = match check_ports(&ports, supply, tolerance) {
            Ok(r) => ports_report(&r),
            Err(e) => {
                self.message(Level::Error, format!("The ports cannot be checked: {e}"));
                return;
            }
        };
        if self.backend.document().is_some() {
            let kept = report.clone();
            self.edit_project("IO-Link port check", |tx| {
                novo_checks::standards::set_info_property(
                    tx,
                    "plc.iolink.report",
                    Some(kept.into()),
                )
            });
        }
        self.wb.addons.sizing_title = Some("IO-Link port check");
        self.wb.addons.sizing_report = Some(report);
    }

    /// The PLC kit's zener barrier loop check. It needs no project; with one open the report is
    /// kept with it.
    fn run_plc_barrier_loop(&mut self, get: &dyn Fn(&str) -> Value) {
        use novo_examples::analog::{Barrier, BarrierLoop, Entity};
        let number = |k: &str, d: f64| get(k).as_f64().unwrap_or(d);
        // 0 means the certificate figure is not at hand.
        let figure = |k: &str| get(k).as_f64().filter(|v| *v > 0.0);
        let loop_ = BarrierLoop {
            tag: get("tag").as_str().map(str::trim).unwrap_or("").to_owned(),
            barrier: get("barrier")
                .as_str()
                .and_then(Barrier::from_word)
                .unwrap_or(Barrier::HigherOhm),
            supply_v: number("supply_v", 24.0),
            tolerance_pct: number("tolerance_pct", 5.0),
            loop_max_ma: number("loop_max_ma", 22.0),
            tx_min_v: number("tx_min_v", 12.0),
            length_m: number("length_m", 100.0),
            mm2: number("mm2", 0.75),
            card_ohm: number("card_ohm", 67.0),
            cable_pf_per_m: number("cable_pf_m", 200.0),
            cable_uh_per_m: number("cable_uh_m", 1.0),
            co_nf: figure("co_nf"),
            lo_uh: figure("lo_uh"),
            tx: Entity {
                ui_v: figure("ui_v"),
                ii_ma: figure("ii_ma"),
                pi_mw: figure("pi_mw"),
                ci_nf: figure("ci_nf"),
                li_uh: figure("li_uh"),
            },
        };
        let report = match loop_.report() {
            Ok(r) => r,
            Err(e) => {
                self.message(Level::Error, format!("The loop cannot be checked: {e}"));
                return;
            }
        };
        if self.backend.document().is_some() {
            let kept = report.clone();
            let key = match loop_.tag.as_str() {
                "" => "plc.barrier.loop".to_owned(),
                t => format!("plc.barrier.{t}"),
            };
            self.edit_project("Barrier loop check", |tx| {
                novo_checks::standards::set_info_property(tx, &key, Some(kept.into()))
            });
        }
        self.wb.addons.sizing_title = Some("Ex barrier loop");
        self.wb.addons.sizing_report = Some(report);
    }

    /// Opens the loop signal injector on the loop the wizard describes.
    fn run_plc_injector(&mut self, get: &dyn Fn(&str) -> Value) {
        use novo_examples::analog::{AnalogCard, InjectLoop, LoopSpec};
        let text = |k: &str, d: &str| match get(k).as_str().map(str::trim) {
            Some(s) if !s.is_empty() => s.to_owned(),
            _ => d.to_owned(),
        };
        let Some((signal, _)) = LoopSpec::words(&text("signal", "ma"), "2") else {
            self.message(Level::Error, "That signal is not known".to_owned());
            return;
        };
        let low = get("low").as_f64().unwrap_or(0.0);
        let high = get("high").as_f64().unwrap_or(100.0);
        if high <= low {
            self.message(
                Level::Error,
                "The range needs a high value above the low value".to_owned(),
            );
            return;
        }
        let alarm = |k: &str| typed_number(&get(k));
        for (name, k) in [("Low alarm", "alarm_low"), ("High alarm", "alarm_high")] {
            if let Err(why) = check_number(name, &get(k)) {
                self.message(Level::Error, why);
                return;
            }
        }
        let loop_ = InjectLoop {
            signal,
            card: get("card")
                .as_str()
                .and_then(AnalogCard::from_word)
                .unwrap_or(AnalogCard::Generic),
            low,
            high,
            unit: text("unit", "%"),
            alarm_low: alarm("alarm_low"),
            alarm_high: alarm("alarm_high"),
        };
        let signal = loop_.signal_at(50.0);
        self.wb.addons.injector = Some(super::injector::Injector {
            tag: text("tag", "Loop"),
            loop_,
            signal,
        });
    }

    /// The PLC kit's fieldbus line check of a device list: segments, addresses and limits. It
    /// needs no project; with one open the report is also kept as `plc.bus.report`.
    fn run_plc_bus_check(&mut self, get: &dyn Fn(&str) -> Value) {
        use novo_examples::lineup::{BusDevice, BusKind, BusLine};
        let word = get("bus");
        let Some(kind) = BusKind::from_word(word.as_str().unwrap_or("profinet")) else {
            self.message(Level::Error, format!("{word} is not a bus"));
            return;
        };
        let devices = get("devices")
            .as_array()
            .into_iter()
            .flatten()
            .map(|row| BusDevice {
                name: row
                    .get("name")
                    .and_then(Value::as_str)
                    .filter(|n| !n.trim().is_empty())
                    .unwrap_or("Device")
                    .to_owned(),
                cable_m: row.get("cable_m").and_then(Value::as_f64).unwrap_or(0.0),
            })
            .collect();
        let line = BusLine {
            kind,
            baud_kbit: get("baud_kbit")
                .as_str()
                .and_then(|b| b.parse().ok())
                .unwrap_or(19.2),
            devices,
        };
        let report = match line.plan() {
            Ok(plan) => plan.report(&line),
            Err(e) => {
                // The wizard stays open with the typed rows and says why (PW-B-034).
                let why = format!("The bus line does not work: {e}");
                self.wb.addons.refusal = Some(why.clone());
                self.message(Level::Error, why);
                return;
            }
        };
        if self.backend.document().is_some() {
            let kept = report.clone();
            self.edit_project("Bus line check", |tx| {
                novo_checks::standards::set_info_property(tx, "plc.bus.report", Some(kept.into()))
            });
        }
        self.wb.addons.sizing_title = Some("Bus line check");
        self.wb.addons.sizing_report = Some(report);
    }

    /// The template of an add-on that was asked for (a card, Ctrl K) and the wizard window.
    /// Called every frame.
    pub(super) fn addon_content_windows(&mut self, ctx: &egui::Context) {
        if let Some(id) = self.wb.addons.pending_template.take() {
            self.wb.shell.centre = None;
            if self.template_opens_project(&id) {
                self.leave_then(ctx, Leaving::AddonTemplate(id));
            } else {
                // A check opens no project: the open one stays, and it is what the check reads.
                self.open_addon_template(&id);
            }
        }
        if let Some((addon, id)) = self.wb.addons.pending_example.take() {
            self.wb.shell.centre = None;
            self.leave_then(ctx, Leaving::AddonExample(addon, id));
        }
        self.draw_injector(ctx);
        self.draw_loops(ctx);
        if let Some(report) = self.wb.addons.sizing_report.take() {
            let modal = super::super::panel::modal_fill(
                ctx,
                "addon_sizing_report",
                self.wb
                    .addons
                    .sizing_title
                    .unwrap_or("Crane sizing")
                    .to_owned(),
                [novo_theme::dialog_width::MEDIUM, 560.0],
                |ui| {
                    super::super::panel::fill_above(ui, 36.0, |ui| {
                        for line in report.lines() {
                            ui.label(line);
                        }
                    });
                    ui.horizontal(|ui| {
                        if ui.button("Copy report").clicked() {
                            ui.ctx().copy_text(report.clone());
                        }
                        if let Some(csv) = csv_part(&report)
                            && ui
                                .button("Copy CSV")
                                .on_hover_text("For pasting into a spreadsheet")
                                .clicked()
                        {
                            ui.ctx().copy_text(csv.to_owned());
                        }
                    });
                },
            );
            if !modal.should_close() {
                self.wb.addons.sizing_report = Some(report);
            }
        }
        let Some(mut window) = self.wb.addons.wizard.take() else {
            return;
        };
        let (open, params) = super::wizard_window::draw(ctx, &mut window);
        if let Some(params) = params {
            self.submit_wizard(window, &params);
            return;
        }
        if open {
            self.wb.addons.wizard = Some(window);
        }
    }

    /// Runs the wizard's generator. A wizard whose answers are refused stays open with every
    /// answer as typed, says why and marks the rows the reason names.
    pub(super) fn submit_wizard(
        &mut self,
        mut window: super::wizard_window::WizardWindow,
        params: &BTreeMap<String, Value>,
    ) {
        let generator = window.wizard.generator.clone();
        self.wb.addons.refusal = None;
        self.run_generator(&generator, params, &window.template_name);
        if let Some(why) = self.wb.addons.refusal.take() {
            window.refused = Some(why);
            self.wb.addons.wizard = Some(window);
        }
    }

    /// Cards of add-on templates and examples under the Start centre's own, for those matching
    /// `query`, one section per add-on. A click opens the template or example. Returns how many
    /// were shown.
    pub(in crate::app) fn start_addon_cards(
        &mut self,
        ui: &mut egui::Ui,
        query: &str,
        (columns, width, height): (usize, f32, f32),
    ) -> usize {
        let q = query.trim().to_lowercase();
        let matches = |hay: &[&str]| {
            q.is_empty()
                || q.split_whitespace()
                    .all(|w| hay.iter().any(|h| h.to_lowercase().contains(w)))
        };
        let mut entries: Vec<CardEntry> = Vec::new();
        for t in &self.wb.addons.content.templates {
            let mut hay = vec![
                t.template.name.as_str(),
                t.template.description.as_str(),
                t.addon_name.as_str(),
            ];
            hay.extend(t.template.keywords.iter().map(String::as_str));
            if matches(&hay) {
                entries.push(CardEntry {
                    addon_name: t.addon_name.clone(),
                    name: t.template.name.clone(),
                    description: t.template.description.clone(),
                    pick: Pick::Template(t.full_id()),
                });
            }
        }
        for e in &self.wb.addons.examples {
            let addon_name = self
                .wb
                .addons
                .set
                .get(&e.addon)
                .and_then(|a| a.manifest.as_ref())
                .map_or_else(|| e.addon.clone(), |m| m.addon.name.clone());
            if matches(&[&e.name, &e.description, &addon_name, "example"]) {
                entries.push(CardEntry {
                    addon_name,
                    name: e.name.clone(),
                    description: e.description.clone(),
                    pick: Pick::Example(e.addon.clone(), e.id.clone()),
                });
            }
        }
        let pal = crate::theme::ui_palette();
        let mut names: Vec<String> = entries.iter().map(|e| e.addon_name.clone()).collect();
        names.sort();
        names.dedup();
        for name in names {
            ui.add_space(8.0);
            ui.label(egui::RichText::new(&name).strong());
            ui.add_space(4.0);
            let own: Vec<&CardEntry> = entries.iter().filter(|e| e.addon_name == name).collect();
            for line in own.chunks(columns.max(1)) {
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 10.0;
                    for t in line {
                        if addon_card(ui, t, width, height, pal) {
                            match &t.pick {
                                Pick::Template(id) => {
                                    self.wb.addons.pending_template = Some(id.clone())
                                }
                                Pick::Example(a, id) => {
                                    self.wb.addons.pending_example = Some((a.clone(), id.clone()))
                                }
                            }
                        }
                    }
                });
                ui.add_space(10.0);
            }
        }
        entries.len()
    }
}

/// The board wizard's answers: the room list and the supply, from the values `get` gives.
pub(in crate::app) fn board_answers(
    get: &dyn Fn(&str) -> Value,
) -> (
    Vec<novo_examples::board::CircuitRow>,
    novo_examples::board::BoardInput,
) {
    use novo_examples::board::{BoardInput, CircuitRow, Earthing, Phases, RcdPolicy};
    let text = |row: &Value, key: &str| {
        row.get(key)
            .and_then(Value::as_str)
            .unwrap_or("")
            .to_owned()
    };
    let rows: Vec<CircuitRow> = get("rooms")
        .as_array()
        .map(|rows| {
            rows.iter()
                .map(|r| CircuitRow {
                    name: text(r, "name"),
                    kind: text(r, "kind"),
                    power_w: r.get("power_w").and_then(Value::as_f64).unwrap_or(0.0),
                    count: r
                        .get("count")
                        .and_then(Value::as_f64)
                        .unwrap_or(1.0)
                        .max(0.0) as usize,
                    length_m: r.get("length_m").and_then(Value::as_f64).unwrap_or(0.0),
                    spare: r.get("spare").and_then(Value::as_bool).unwrap_or(false),
                })
                .collect()
        })
        .unwrap_or_default();
    let word = |key: &str| get(key).as_str().unwrap_or("").to_owned();
    let input = BoardInput {
        id: "distribution-board".into(),
        name: "Distribution board (configured)".into(),
        plant: "=BRD".into(),
        phases: Phases::parse(&{
            // A site module names its phases as a number, the wizard as a word.
            let p = get("phases");
            p.as_str()
                .map(str::to_owned)
                .or_else(|| p.as_i64().map(|n| n.to_string()))
                .unwrap_or_default()
        })
        .unwrap_or(Phases::One),
        earthing: Earthing::parse(&word("earthing")).unwrap_or(Earthing::TnCs),
        main_a: get("main_a").as_f64().unwrap_or(35.0),
        short_circuit_ka: get("short_circuit_ka").as_f64().unwrap_or(6.0),
        rcd_policy: RcdPolicy::parse(&word("rcd_policy")).unwrap_or(RcdPolicy::Group),
        spare_share: get("spare_share").as_f64().unwrap_or(0.25),
        dwelling: get("dwelling").as_bool().unwrap_or(true),
        ze_ohm: get("ze_ohm").as_f64().unwrap_or(0.35),
        electrode_ohm: get("electrode_ohm").as_f64().unwrap_or(30.0),
    };
    (rows, input)
}

/// A generator's parameter: what the answers set, else its default.
pub(in crate::app) fn param_value(
    spec: &generators::GeneratorSpec,
    params: &BTreeMap<String, Value>,
    key: &str,
) -> Value {
    params
        .get(key)
        .cloned()
        .or_else(|| {
            spec.param(key).map(|p| match p.kind {
                ParamKind::Int { default, .. } => json!(default),
                ParamKind::Number { default, .. } => json!(default),
                ParamKind::Choice { default, .. } => json!(default),
                ParamKind::Bool { default } => json!(default),
                ParamKind::Text { default, .. } => json!(default),
                ParamKind::Rows { .. } => json!([]),
            })
        })
        .unwrap_or(Value::Null)
}

/// The drawing choices of `generate.crane_configured` from its answers.
pub(in crate::app) fn crane_configured_options(get: &dyn Fn(&str) -> Value) -> CraneOptions {
    let drive = |key: &str| {
        if get(key).as_str() == Some("frequency") {
            Drive::Frequency
        } else {
            Drive::TwoSpeed
        }
    };
    CraneOptions {
        hoist_units: get("hoist_units")
            .as_str()
            .and_then(|n| n.parse().ok())
            .or_else(|| get("hoist_units").as_u64().map(|n| n as u8))
            .unwrap_or(1),
        hoist_drive: drive("hoist_drive"),
        travel_drive: drive("travel_drive"),
    }
}

/// What a Start centre card of an add-on opens.
enum Pick {
    Template(String),
    Example(String, String),
}

/// One card of an add-on in the Start centre.
struct CardEntry {
    addon_name: String,
    name: String,
    description: String,
    pick: Pick,
}

/// One template card; `true` when it was clicked.
fn addon_card(
    ui: &mut egui::Ui,
    t: &CardEntry,
    width: f32,
    height: f32,
    pal: &novo_theme::Palette,
) -> bool {
    let (rect, response) = ui.allocate_exact_size(egui::vec2(width, height), egui::Sense::click());
    let fill = if response.hovered() {
        pal.hover
    } else {
        pal.control
    };
    ui.painter().rect(
        rect,
        6.0,
        fill,
        egui::Stroke::new(1.0, pal.border_subtle),
        egui::StrokeKind::Inside,
    );
    let left = rect.left() + 14.0;
    let inner = (rect.width() - 28.0).max(20.0);
    let mut title = egui::text::LayoutJob::simple(
        t.name.clone(),
        egui::FontId::proportional(14.0),
        pal.text_primary,
        inner,
    );
    title.wrap.max_rows = 1;
    let title = ui.painter().layout_job(title);
    let mut line = egui::text::LayoutJob::simple(
        t.description.clone(),
        egui::FontId::proportional(12.0),
        pal.text_secondary,
        inner,
    );
    line.wrap.max_rows = 2;
    let line = ui.painter().layout_job(line);
    let block = title.size().y + 3.0 + line.size().y;
    let top = rect.center().y - block / 2.0;
    let title_h = title.size().y;
    ui.painter()
        .galley(egui::pos2(left, top), title, pal.text_primary);
    ui.painter().galley(
        egui::pos2(left, top + title_h + 3.0),
        line,
        pal.text_secondary,
    );
    response.widget_info(|| {
        egui::WidgetInfo::labeled(
            egui::WidgetType::Button,
            true,
            format!("{} ({})", t.name, t.addon_name),
        )
    });
    response
        .on_hover_text(format!("{}: {}", t.addon_name, t.name))
        .clicked()
}

/// One field of a wizard form.
/// One field of a page. `offered` is what a `choice` or `pick` offers now (see
/// `Wizard::options_of`).
pub(super) fn field_row(
    ui: &mut egui::Ui,
    ctx: &egui::Context,
    f: &FieldDecl,
    offered: &[OptionDecl],
    answers: &mut Answers,
) {
    ui.add_space(4.0);
    let tag = if f.estimate { " (estimate)" } else { "" };
    let unit = if f.unit.is_empty() {
        String::new()
    } else {
        format!(" [{}]", f.unit)
    };
    ui.label(format!("{}{unit}{tag}", f.label));
    if !f.help.is_empty() {
        super::super::window_help::add(ctx, format!("{}: {}", f.label, f.help));
    }
    let value = answers.entry(f.id.clone()).or_insert(Value::Null);
    match f.kind {
        FieldKind::Number => number_field(ui, f, value),
        FieldKind::Text => {
            let mut text = value.as_str().unwrap_or_default().to_owned();
            if ui
                .add(egui::TextEdit::singleline(&mut text).desired_width(f32::INFINITY))
                .changed()
            {
                *value = json!(text);
            }
        }
        FieldKind::Choice | FieldKind::Pick if offered.is_empty() => {
            ui.label(
                egui::RichText::new("Nothing fits the earlier answers")
                    .small()
                    .color(crate::theme::ui_palette().text_tertiary),
            );
        }
        FieldKind::Choice | FieldKind::Pick => {
            let labels: Vec<&str> = offered.iter().map(|o| o.label.as_str()).collect();
            let mut at = offered
                .iter()
                .position(|o| Some(o.value.as_str()) == value.as_str())
                .unwrap_or(0);
            if labels.len() <= 4 && f.kind == FieldKind::Choice && segments_fit(ui, &labels) {
                if widgets::segmented(ui, &mut at, &labels) {
                    *value = json!(offered[at].value);
                }
            } else if novo_theme::kit::dropdown(ui, ("wizard_choice", &f.id), &mut at, &labels) {
                *value = json!(offered[at].value);
            }
        }
        FieldKind::Toggle => {
            let mut on = value.as_bool().unwrap_or(false);
            if ui.checkbox(&mut on, &f.label).changed() {
                *value = json!(on);
            }
        }
        FieldKind::Table => table_field(ui, f, value),
    }
}

/// Whether the options fit side by side in the width left, even with the least padding the
/// segments take. A row that would run past the edge (a narrow answer rail) is a dropdown instead,
/// so every option can be reached.
fn segments_fit(ui: &egui::Ui, labels: &[&str]) -> bool {
    let font = egui::TextStyle::Button.resolve(ui.style());
    let text: f32 = labels
        .iter()
        .map(|l| {
            ui.painter()
                .layout_no_wrap((*l).to_owned(), font.clone(), egui::Color32::PLACEHOLDER)
                .size()
                .x
        })
        .sum();
    let count = labels.len() as f32;
    // Least padding per side (2), the gap between segments (2) and the frame margin (4).
    text + count * 4.0 + (count - 1.0) * 2.0 + 4.0 <= ui.available_width()
}

fn number_field(ui: &mut egui::Ui, f: &FieldDecl, value: &mut Value) {
    let (lo, hi) = (f.min.unwrap_or(f64::MIN), f.max.unwrap_or(f64::MAX));
    let whole = f.min.is_some_and(|m| m.fract() == 0.0)
        && f.step.is_none_or(|s| s.fract() == 0.0)
        && f.default
            .as_ref()
            .and_then(Value::as_f64)
            .is_none_or(|d| d.fract() == 0.0);
    let mut x = value.as_f64().unwrap_or(lo.max(0.0));
    // A short whole-number range reads best as segments, like the built-in template windows.
    if whole && f.max.is_some() && hi - lo < 6.0 {
        let labels: Vec<String> = (lo as i64..=hi as i64).map(|n| n.to_string()).collect();
        let labels: Vec<&str> = labels.iter().map(String::as_str).collect();
        let mut at = (x - lo).clamp(0.0, hi - lo) as usize;
        if widgets::segmented(ui, &mut at, &labels) {
            *value = json!(lo as i64 + at as i64);
        }
        return;
    }
    let mut field = novo_theme::kit::NumberField::new(&mut x)
        .range(lo..=hi)
        .step(f.step.unwrap_or(1.0));
    if whole {
        field = field.decimals(0);
    }
    // The field centres itself in the height it is given: give it one row, not the rest of the form.
    let height = ui.spacing().interact_size.y;
    let size = egui::vec2(ui.available_width(), height);
    if ui.allocate_ui(size, |ui| ui.add(field).changed()).inner {
        *value = if whole {
            json!(x.round() as i64)
        } else {
            json!(x)
        };
    }
}

fn column_label(c: &novo_addons::kit_content::wizard::ColumnDecl) -> String {
    if c.unit.is_empty() {
        c.label.clone()
    } else {
        format!("{} [{}]", c.label, c.unit)
    }
}

fn table_cell(
    ui: &mut egui::Ui,
    f: &FieldDecl,
    c: &novo_addons::kit_content::wizard::ColumnDecl,
    n: usize,
    row: &mut Value,
    text_width: f32,
) {
    use novo_addons::kit_content::wizard::ColumnType;
    match (c.kind, row.get_mut(&c.id)) {
        (ColumnType::Number, Some(v)) => {
            let mut x = v.as_f64().unwrap_or(0.0);
            let (lo, hi) = (c.min.unwrap_or(f64::MIN), c.max.unwrap_or(f64::MAX));
            let mut field = novo_theme::kit::NumberField::new(&mut x).range(lo..=hi);
            if c.integer {
                field = field.decimals(0).step(1.0).width(64.0);
            }
            if ui.add(field).changed() {
                *v = json!(if c.integer { x.round() } else { x });
            }
        }
        (ColumnType::Text, Some(v)) => {
            let mut s = v.as_str().unwrap_or("").to_owned();
            if ui
                .add(egui::TextEdit::singleline(&mut s).desired_width(text_width))
                .changed()
            {
                s.truncate(60);
                *v = json!(s);
            }
        }
        (ColumnType::Choice, Some(v)) => {
            let labels: Vec<&str> = c.options.iter().map(|o| o.label.as_str()).collect();
            let mut at = c
                .options
                .iter()
                .position(|o| Some(o.value.as_str()) == v.as_str())
                .unwrap_or(0);
            if novo_theme::kit::dropdown(ui, ("wizard_cell", &f.id, &c.id, n), &mut at, &labels) {
                *v = json!(c.options[at].value);
            }
        }
        (ColumnType::Toggle, Some(v)) => {
            let mut on = v.as_bool().unwrap_or(false);
            if ui.checkbox(&mut on, "").changed() {
                *v = json!(on);
            }
        }
        _ => {
            ui.label("");
        }
    }
}

/// Where the reason a wizard was refused is kept while the window is drawn.
pub(super) fn refusal_id() -> egui::Id {
    egui::Id::new("wizard_refusal")
}

/// Whether `why` names `row`: by its first text cell, or by its number when it has none.
pub(super) fn row_is_named(
    why: &str,
    columns: &[novo_addons::kit_content::wizard::ColumnDecl],
    n: usize,
    row: &Value,
) -> bool {
    use novo_addons::kit_content::wizard::ColumnType;
    let name = columns
        .iter()
        .find(|c| c.kind == ColumnType::Text)
        .and_then(|c| row.get(&c.id))
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty());
    // a row left without a name is called by its number, such as "Loop 3" or "B3"
    let fallbacks = [
        format!("Loop {}", n + 1),
        format!("B{}", n + 1),
        format!("row {}", n + 1),
    ];
    let names: Vec<&str> = match name {
        Some(name) => vec![name],
        None => fallbacks.iter().map(String::as_str).collect(),
    };
    let free = |c: Option<char>| !c.is_some_and(char::is_alphanumeric);
    names.iter().any(|name| {
        why.match_indices(name).any(|(at, found)| {
            free(why[..at].chars().next_back()) && free(why[at + found.len()..].chars().next())
        })
    })
}

fn bad_row_mark(
    ui: &mut egui::Ui,
    columns: &[novo_addons::kit_content::wizard::ColumnDecl],
    n: usize,
    row: &Value,
) {
    let why: Option<String> = ui.data(|d| d.get_temp(refusal_id()));
    if why.is_some_and(|why| row_is_named(&why, columns, n, row)) {
        ui.colored_label(crate::theme::ui_palette().error, "Check this row");
    }
}

fn table_field(ui: &mut egui::Ui, f: &FieldDecl, value: &mut Value) {
    let mut rows = value.as_array().cloned().unwrap_or_default();
    let max = f.max_rows.unwrap_or(32);
    let mut remove = None;
    // A table that is wider than the panel stacks each row as a small card instead of scrolling sideways.
    ui.set_min_width(440.0);
    let stacked = ui.available_width() < f.columns.len() as f32 * 105.0 + 90.0;
    if stacked {
        for (n, row) in rows.iter_mut().enumerate() {
            egui::Frame::group(ui.style()).show(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.label(egui::RichText::new(format!("Row {}", n + 1)).strong());
                    if widgets::ghost_button(ui, "Remove").clicked() {
                        remove = Some(n);
                    }
                    bad_row_mark(ui, &f.columns, n, row);
                });
                // Cells go left to right and start a new line when the next one would pass the panel edge
                // (a wrapped layout decides per widget, so it cut cells off).
                let room = ui.available_width() - 8.0;
                let width_of = |c: &novo_addons::kit_content::wizard::ColumnDecl| match c.kind {
                    novo_addons::kit_content::wizard::ColumnType::Choice => 156.0,
                    _ if c.integer => 70.0,
                    _ => 104.0,
                };
                let mut lines: Vec<Vec<&novo_addons::kit_content::wizard::ColumnDecl>> =
                    vec![Vec::new()];
                let mut used = 0.0;
                for c in &f.columns {
                    let w = width_of(c) + 8.0;
                    if used + w > room && !lines.last().is_some_and(|l| l.is_empty()) {
                        lines.push(Vec::new());
                        used = 0.0;
                    }
                    used += w;
                    lines.last_mut().expect("a line").push(c);
                }
                for line in lines {
                    ui.horizontal(|ui| {
                        for c in line {
                            ui.vertical(|ui| {
                                ui.set_width(width_of(c));
                                ui.label(egui::RichText::new(column_label(c)).small());
                                table_cell(ui, f, c, n, row, 96.0);
                            });
                        }
                    });
                }
            });
        }
    } else {
        egui::Grid::new(("wizard_table", &f.id)).show(ui, |ui| {
            for c in &f.columns {
                ui.label(egui::RichText::new(column_label(c)).small());
            }
            ui.end_row();
            for (n, row) in rows.iter_mut().enumerate() {
                for c in &f.columns {
                    table_cell(ui, f, c, n, row, 120.0);
                }
                if widgets::ghost_button(ui, "Remove").clicked() {
                    remove = Some(n);
                }
                bad_row_mark(ui, &f.columns, n, row);
                ui.end_row();
            }
        });
    }
    if let Some(n) = remove {
        rows.remove(n);
    }
    ui.horizontal(|ui| {
        if rows.len() < max && widgets::ghost_button(ui, "Add row").clicked() {
            rows.push(novo_addons::kit_content::wizard::new_row(&f.columns));
        }
    });
    // Paste rows: a spreadsheet copy or CSV text, one line per row, checked like typed rows.
    let id = egui::Id::new(("wizard_paste", &f.id));
    egui::CollapsingHeader::new(format!("Paste rows (the table takes at most {max})"))
        .id_salt(id)
        .show(ui, |ui| {
            let mut text: String = ui.data_mut(|d| d.get_temp(id).unwrap_or_default());
            let mut problem: String =
                ui.data_mut(|d| d.get_temp(id.with("why")).unwrap_or_default());
            // A long list scrolls inside its box, so the button and the page stay in reach
            // (PW-B-012, PW-B-039).
            egui::ScrollArea::vertical()
                .id_salt(id.with("box"))
                .max_height(96.0)
                .show(ui, |ui| {
                    let edit = egui::TextEdit::multiline(&mut text)
                        .desired_rows(3)
                        .desired_width(f32::INFINITY)
                        .hint_text("Paste rows from a spreadsheet, one line per row");
                    if ui.add(edit).changed() {
                        problem.clear();
                    }
                });
            // The column order a pasted line must follow (PW-A-060).
            let order = f
                .columns
                .iter()
                .map(column_label)
                .collect::<Vec<_>>()
                .join("; ");
            ui.label(
                egui::RichText::new(format!("Columns in this order: {order}"))
                    .small()
                    .weak(),
            );
            let pressed = widgets::ghost_button(ui, "Add pasted rows").clicked();
            if pressed {
                match novo_addons::kit_content::wizard::parse_rows(&f.columns, &text) {
                    Ok(new) if rows.len() + new.len() > max => {
                        problem = format!("at most {max} rows");
                    }
                    Ok(new) => {
                        rows.extend(new);
                        text.clear();
                        problem.clear();
                    }
                    Err(why) => problem = why,
                }
            }
            if !problem.is_empty() {
                let pal = crate::theme::ui_palette();
                let why = ui.label(egui::RichText::new(&problem).small().color(pal.error));
                // After a long paste the reason is below the fold: bring it into view.
                if pressed {
                    why.scroll_to_me(Some(egui::Align::Max));
                }
            }
            ui.data_mut(|d| {
                d.insert_temp(id, text);
                d.insert_temp(id.with("why"), problem);
            });
        });
    *value = Value::Array(rows);
}

impl NovoApp {
    /// The MCC kit's lineup check of the open lineup project, from the answers the configurator
    /// kept (`mcc.config.*`). Shows the report and keeps it as the property `mcc.check.report`.
    fn run_mcc_lineup_check(&mut self, get: &dyn Fn(&str) -> Value) {
        use novo_examples::lineup::LineupConfig;
        let Some(doc) = self.backend.document() else {
            self.message(
                Level::Info,
                "The lineup check needs an open lineup project.",
            );
            return;
        };
        let props = &doc.project().info().properties;
        let text = |key: &str| match props.get(&format!("mcc.config.{key}")) {
            Some(novo_core::Value::Text(t)) => Some(t.clone()),
            Some(novo_core::Value::Float(v)) => Some(v.to_string()),
            Some(novo_core::Value::Int(v)) => Some(v.to_string()),
            _ => None,
        };
        let Some(config) = LineupConfig::from_pairs(text) else {
            self.message(
                Level::Info,
                "The open project is not a configured lineup (it keeps no mcc.config answers). \
Create the lineup with the MCC lineup configurator of the MCC kit.",
            );
            return;
        };
        let diversity = get("diversity").as_f64().filter(|d| *d > 0.0 && *d <= 1.0);
        let report = config.report(diversity);
        let kept = report.clone();
        self.edit_project("Lineup check", |tx| {
            novo_checks::standards::set_info_property(tx, "mcc.check.report", Some(kept.into()))
        });
        self.wb.addons.sizing_title = Some("Lineup check");
        self.wb.addons.sizing_report = Some(report);
    }

    /// The crane kit's duty class and motor check: from the answers the open crane project keeps
    /// (`crane.config.*`) or from the typed ones. Shows the report and, for a project, keeps it
    /// as the property `crane.duty.report`.
    fn run_crane_duty_check(&mut self, get: &dyn Fn(&str) -> Value) {
        use novo_drive::sizing::crane_config::CraneInputs;
        use novo_drive::sizing::duty_check::{DutyInputs, check_duty_default};
        let num = |key: &str| get(key).as_f64().unwrap_or(0.0);
        let typed = || CraneInputs {
            capacity_kg: num("capacity_kg"),
            hoist_height_m: num("hoist_height_m"),
            hoist_speed_m_min: num("hoist_speed_m_min"),
            falls: get("falls")
                .as_str()
                .and_then(|f| f.parse().ok())
                .unwrap_or(4),
            spectrum: match get("spectrum").as_str() {
                Some("light") => 1,
                Some("heavy") => 3,
                Some("very_heavy") => 4,
                _ => 2,
            },
            lifts_per_hour: num("lifts_per_hour"),
            hours_per_day: num("hours_per_day"),
            years: num("years"),
            ..CraneInputs::default()
        };
        let mut from_project = get("from_project").as_bool().unwrap_or(true);
        let mut used_typed_because_no_answers = false;
        let (crane, motor_kw) = if from_project {
            let Some(doc) = self.backend.document() else {
                self.refuse_wizard(
                    Level::Info,
                    "The duty check needs an open crane project, or untick \"Use the open crane project\" \
to check the answers typed in this window.",
                );
                return;
            };
            let props = &doc.project().info().properties;
            let number = |key: &str| match props.get(&format!("crane.config.{key}")) {
                Some(novo_core::Value::Float(v)) => Some(*v),
                Some(novo_core::Value::Int(v)) => Some(*v as f64),
                _ => None,
            };
            match CraneInputs::from_pairs(number) {
                Some(inputs) => (inputs, number("hoist_motor_kw")),
                None => {
                    // A crane drawn by the project wizard keeps no mechanical answers: the typed
                    // ones are used, and the report is not kept in the project.
                    self.message(
                        Level::Info,
                        "The open project keeps no crane answers (only a crane made by the \
configurator does), so the answers typed in this window were used.",
                    );
                    from_project = false;
                    used_typed_because_no_answers = true;
                    (typed(), Some(num("motor_kw")).filter(|k| *k > 0.0))
                }
            }
        } else {
            (typed(), Some(num("motor_kw")).filter(|k| *k > 0.0))
        };
        let motor_kw = if from_project {
            // The typed motor, when given, overrides the one the configurator sized.
            Some(num("motor_kw")).filter(|k| *k > 0.0).or(motor_kw)
        } else {
            motor_kw
        };
        match check_duty_default(&DutyInputs { crane, motor_kw }) {
            Ok(check) => {
                let mut report = check.report();
                if used_typed_because_no_answers {
                    // The report itself says whose answers it used (PW-B-256).
                    report = format!(
                        "Answers used: the ones typed in the wizard window. The open project keeps no \
crane answers (only a crane made by the configurator does).\n\n{report}"
                    );
                }
                if from_project {
                    let kept = report.clone();
                    self.edit_project("Crane duty check", |tx| {
                        novo_checks::standards::set_info_property(
                            tx,
                            "crane.duty.report",
                            Some(kept.into()),
                        )
                    });
                }
                self.wb.addons.sizing_title = Some("Crane duty check");
                self.wb.addons.sizing_report = Some(report);
            }
            Err(e) => {
                self.refuse_wizard(Level::Error, format!("The duty check could not run: {e}"))
            }
        }
    }

    /// The Conveyor kit's safety zone plan from the belt table. Opens no project.
    fn run_conveyor_zones(&mut self, get: &dyn Fn(&str) -> Value) {
        use novo_examples::lineup::conveyor::zones::{BeltInfo, ZoneRules, report};
        let num = |key: &str, d: f64| get(key).as_f64().unwrap_or(d);
        let belts: Vec<BeltInfo> = get("belts")
            .as_array()
            .into_iter()
            .flatten()
            .map(|r| BeltInfo {
                name: r
                    .get("name")
                    .and_then(Value::as_str)
                    .unwrap_or("")
                    .to_owned(),
                length_m: r.get("length_m").and_then(Value::as_f64).unwrap_or(0.0),
                speed_m_s: r.get("speed_m_s").and_then(Value::as_f64).unwrap_or(0.0),
                accessible: r.get("accessible").and_then(Value::as_bool).unwrap_or(true),
            })
            .collect();
        let rules = ZoneRules {
            cord_span_m: num("cord_span_m", 25.0),
            max_belts_per_zone: num("max_belts_per_zone", 3.0) as usize,
            react_s: num("react_s", 0.1),
            stop_decel_m_s2: num("stop_decel_m_s2", 2.0),
            max_run_on_m: num("max_run_on_m", 0.3),
        };
        match report(&belts, &rules) {
            Ok(text) => {
                self.wb.addons.sizing_title = Some("Conveyor safety zones");
                self.wb.addons.sizing_report = Some(text);
            }
            Err(e) => self.message(
                Level::Error,
                format!("The safety zone plan could not be written: {e}"),
            ),
        }
    }

    /// The Conveyor kit's packaging cell plan from the machine table. Opens no project.
    fn run_packaging_cell(&mut self, get: &dyn Fn(&str) -> Value) {
        use novo_examples::lineup::conveyor::cell::{Machine, Target, report};
        let machines: Vec<Machine> = get("machines")
            .as_array()
            .into_iter()
            .flatten()
            .map(|r| Machine {
                name: r
                    .get("name")
                    .and_then(Value::as_str)
                    .unwrap_or("")
                    .to_owned(),
                rate_per_min: r.get("rate_per_min").and_then(Value::as_f64).unwrap_or(0.0),
                availability: r
                    .get("availability_pct")
                    .and_then(Value::as_f64)
                    .unwrap_or(0.0)
                    / 100.0,
                mttr_min: r.get("mttr_min").and_then(Value::as_f64).unwrap_or(0.0),
            })
            .collect();
        let target = Target {
            items_per_min: get("target_per_min").as_f64().unwrap_or(100.0),
            pitch_mm: get("pitch_mm").as_f64().unwrap_or(100.0),
        };
        match report(&machines, &target) {
            Ok(text) => {
                self.wb.addons.sizing_title = Some("Packaging cell plan");
                self.wb.addons.sizing_report = Some(text);
            }
            Err(e) => self.message(
                Level::Error,
                format!("The packaging cell plan could not be written: {e}"),
            ),
        }
    }

    /// The Conveyor kit's line planning report from the typed answers: shows it in the sizing
    /// window. Opens no project.
    fn run_conveyor_plan(&mut self, get: &dyn Fn(&str) -> Value) {
        use novo_examples::lineup::conveyor::belt::{BeltLoad, Support};
        use novo_examples::lineup::conveyor::plan::{PlanInput, report};
        use novo_examples::lineup::conveyor::sorting::DiverterKind;
        let num = |key: &str, d: f64| get(key).as_f64().unwrap_or(d);
        let text = |key: &str, d: &str| get(key).as_str().unwrap_or(d).to_owned();
        let input = PlanInput {
            name: "Conveyor belt".into(),
            belt: BeltLoad {
                length_m: num("length_m", 12.0),
                width_mm: num("width_mm", 600.0),
                speed_m_s: num("speed_m_s", 0.8),
                load_kg_per_m: num("load_kg_m", 15.0),
                incline_deg: num("incline_deg", 0.0),
                support: Support::parse(&text("support", "rollers")).unwrap_or(Support::Rollers),
            },
            item_mm: num("item_mm", 400.0),
            gap_mm: num("gap_mm", 600.0),
            loaded_h: num("loaded_h", 6.0),
            empty_h: num("empty_h", 2.0),
            diverters: num("diverters", 3.0) as u32,
            diverter_kind: DiverterKind::parse(&text("diverter_kind", "pusher"))
                .unwrap_or(DiverterKind::Pusher),
            first_diverter_m: num("first_diverter_m", 2.0),
            diverter_pitch_m: num("diverter_pitch_m", 1.5),
            scan_s: num("scan_s", 0.1),
            plc_s: num("plc_s", 0.05),
            zones: num("zones", 6.0) as u32,
            item_kg: num("item_kg", 12.0),
            lift_height_m: num("lift_height_m", 0.0),
            turntable_m: num("turntable_m", 0.0),
        };
        match report(&input) {
            Ok(text) => {
                self.wb.addons.sizing_title = Some("Conveyor line plan");
                self.wb.addons.sizing_report = Some(text);
            }
            Err(e) => self.message(
                Level::Error,
                format!("The line plan could not be written: {e}"),
            ),
        }
    }

    /// The crane kit's cable reel and festoon check: cable length and voltage drop of one run, from
    /// the typed answers. Shows the report; keeps nothing in a project.
    fn run_crane_cable_run(&mut self, get: &dyn Fn(&str) -> Value) {
        use novo_drive::sizing::cable_run::{CableRunInputs, Carrier, check_cable_run_default};
        use novo_drive::sizing::drive_design::RuleSet;
        let num = |key: &str| get(key).as_f64().unwrap_or(0.0);
        let inputs = CableRunInputs {
            carrier: if get("carrier").as_str() == Some("reel") {
                Carrier::Reel
            } else {
                Carrier::Festoon
            },
            travel_m: num("travel_m"),
            fixed_m: num("fixed_m"),
            current_a: num("current_a"),
            starting_a: num("starting_a"),
            section_mm2: num("section_mm2"),
        };
        match check_cable_run_default(&inputs) {
            Ok(check) => {
                self.wb.addons.sizing_title = Some("Cable reel and festoon check");
                self.wb.addons.sizing_report = Some(check.report(&inputs, &RuleSet::default()));
            }
            Err(e) => self.message(Level::Error, format!("The cable check could not run: {e}")),
        }
    }

    /// The crane kit's brake heat check over a working cycle, from the typed answers.
    fn run_crane_brake_cycle(&mut self, get: &dyn Fn(&str) -> Value) {
        use novo_drive::sizing::brake_cycle::{BrakeCycleInputs, check_brake_cycle};
        let num = |key: &str| get(key).as_f64().unwrap_or(0.0);
        let inputs = BrakeCycleInputs {
            load_kg: num("load_kg"),
            speed_m_s: num("speed_m_s"),
            rotor_inertia_kg_m2: num("rotor_inertia_kg_m2"),
            shaft_rpm: num("shaft_rpm"),
            stop_distance_m: num("stop_distance_m"),
            lowering_share: num("lowering_share"),
            stops_per_hour: num("stops_per_hour"),
            brake_mass_kg: num("brake_mass_kg"),
            rating_w: num("rating_w"),
        };
        match check_brake_cycle(&inputs) {
            Ok(check) => {
                self.wb.addons.sizing_title = Some("Brake heat check");
                self.wb.addons.sizing_report = Some(check.report(&inputs));
            }
            Err(e) => self.message(Level::Error, format!("The brake check could not run: {e}")),
        }
    }

    /// The crane kit's inspection book, from the typed rows. Shows the report; keeps nothing.
    fn run_crane_inspection_book(&mut self, get: &dyn Fn(&str) -> Value) {
        use novo_drive::sizing::inspection_book::{Entry, inspection_book, report};
        let text = |row: &Value, key: &str| {
            row.get(key)
                .and_then(Value::as_str)
                .unwrap_or_default()
                .trim()
                .to_owned()
        };
        let number = |row: &Value, key: &str| row.get(key).and_then(Value::as_f64);
        let entries: Vec<Entry> = get("rows")
            .as_array()
            .map(|rows| {
                rows.iter()
                    .filter(|r| !text(r, "part").is_empty())
                    .map(|r| Entry {
                        part: text(r, "part"),
                        interval_days: number(r, "interval").unwrap_or(0.0),
                        days_since: number(r, "since"),
                        note: text(r, "note"),
                    })
                    .collect()
            })
            .unwrap_or_default();
        let lines = inspection_book(&entries, get("warn_days").as_f64().unwrap_or(30.0));
        self.wb.addons.sizing_title = Some("Inspection book");
        self.wb.addons.sizing_report = Some(report(&lines));
    }

    /// The crane kit's load spectrum sheet, from the typed lifts. Shows the report; keeps nothing.
    fn run_crane_load_spectrum(&mut self, get: &dyn Fn(&str) -> Value) {
        use novo_drive::sizing::load_spectrum::{Lift, load_spectrum};
        let lifts: Vec<Lift> = get("rows")
            .as_array()
            .map(|rows| {
                rows.iter()
                    .map(|r| Lift {
                        load_kg: r.get("load").and_then(Value::as_f64).unwrap_or(0.0),
                        count: r.get("count").and_then(Value::as_f64).unwrap_or(0.0),
                    })
                    .collect()
            })
            .unwrap_or_default();
        match load_spectrum(get("rated_kg").as_f64().unwrap_or(0.0), &lifts) {
            Ok(sheet) => {
                self.wb.addons.sizing_title = Some("Load spectrum sheet");
                self.wb.addons.sizing_report = Some(sheet.report());
            }
            Err(novo_drive::InputError::Inconsistent {
                what: "no lifts are listed",
            }) => self.message(
                Level::Info,
                "Add at least one lift (a load and how many times) to show the sheet.",
            ),
            Err(e) => self.message(
                Level::Error,
                format!("The load spectrum sheet could not be made: {e}"),
            ),
        }
    }

    /// The crane kit's runway end clearance check, from the typed answers.
    fn run_crane_runway_clearance(&mut self, get: &dyn Fn(&str) -> Value) {
        use novo_drive::sizing::runway_clearance::{ClearanceInputs, check_clearance};
        let num = |key: &str| get(key).as_f64().unwrap_or(0.0);
        let inputs = ClearanceInputs {
            speed_m_s: num("speed_m_s"),
            delay_s: num("delay_s"),
            deceleration_m_s2: num("deceleration_m_s2"),
            limit_to_stop_m: num("limit_to_stop_m"),
            buffer_stroke_m: num("buffer_stroke_m"),
        };
        match check_clearance(&inputs) {
            Ok(check) => {
                self.wb.addons.sizing_title = Some("Runway end clearance");
                self.wb.addons.sizing_report = Some(check.report(&inputs));
            }
            Err(e) => self.message(
                Level::Error,
                format!("The clearance check could not run: {e}"),
            ),
        }
    }

    /// The crane kit's anti-collision distance check of two cranes, from the typed answers.
    fn run_crane_anti_collision(&mut self, get: &dyn Fn(&str) -> Value) {
        use novo_drive::sizing::anti_collision::{CraneApproach, check_anti_collision};
        let num = |key: &str| get(key).as_f64().unwrap_or(0.0);
        let crane = |n: u8| CraneApproach {
            speed_m_s: num(&format!("speed{n}_m_s")),
            delay_s: num(&format!("delay{n}_s")),
            deceleration_m_s2: num(&format!("decel{n}_m_s2")),
        };
        let gap = num("sensor_distance_m");
        match check_anti_collision(&crane(1), &crane(2), gap) {
            Ok(check) => {
                self.wb.addons.sizing_title = Some("Anti-collision distance");
                self.wb.addons.sizing_report = Some(check.report(gap));
            }
            Err(e) => self.message(
                Level::Error,
                format!("The distance check could not run: {e}"),
            ),
        }
    }

    /// Says why a wizard's generator could not run: the wizard window stays open with the reason
    /// (a message alone is hidden behind it) and the message line says it too.
    fn refuse_wizard(&mut self, level: Level, why: impl Into<String>) {
        let why = why.into();
        self.wb.addons.refusal = Some(why.clone());
        self.message(level, why);
    }

    /// The crane kit's handover documents (data sheet, test and inspection checklist, class
    /// table) of the open crane project, from the answers the configurator keeps. Shows them and
    /// keeps the text as the property `crane.handover.report`.
    fn run_crane_handover(&mut self, get: &dyn Fn(&str) -> Value) {
        use novo_drive::sizing::crane_config::CraneInputs;
        use novo_drive::sizing::handover::{Document, handover};
        let Some(doc) = self.backend.document() else {
            self.refuse_wizard(
                Level::Info,
                "The handover documents need an open crane project.",
            );
            return;
        };
        let props = &doc.project().info().properties;
        let number = |key: &str| match props.get(&format!("crane.config.{key}")) {
            Some(novo_core::Value::Float(v)) => Some(*v),
            Some(novo_core::Value::Int(v)) => Some(*v as f64),
            _ => None,
        };
        let Some(inputs) = CraneInputs::from_pairs(number) else {
            self.refuse_wizard(
                Level::Info,
                "The open project is not a configured crane (it keeps no crane.config answers). \
Create the crane with the Crane kit configurator first.",
            );
            return;
        };
        let which = get("document")
            .as_str()
            .and_then(Document::from_id)
            .unwrap_or(Document::All);
        match handover(&inputs, which) {
            Ok(text) => {
                let kept = text.clone();
                self.edit_project("Crane handover documents", |tx| {
                    novo_checks::standards::set_info_property(
                        tx,
                        "crane.handover.report",
                        Some(kept.into()),
                    )
                });
                self.wb.addons.sizing_title = Some("Crane handover");
                self.wb.addons.sizing_report = Some(text);
            }
            Err(e) => self.refuse_wizard(
                Level::Error,
                format!("The handover documents could not be written: {e}"),
            ),
        }
    }
}

/// The one belt and the line settings of the Conveyor kit's section generator: a section on its
/// own, for the Factory builder or as a new project. The motor is sized from the belt, the end
/// sensor is off unless asked for, and the cable is the usual 12 m.
pub(in crate::app) fn conveyor_section_input(
    get: &dyn Fn(&str) -> Value,
) -> (
    novo_examples::lineup::BeltRow,
    novo_examples::lineup::LineInput,
) {
    let num = |key: &str, d: f64| get(key).as_f64().unwrap_or(d);
    let text = |key: &str, d: &str| get(key).as_str().unwrap_or(d).to_owned();
    let item = text("item", "bottle-1l");
    // Drums, IBC totes and pallets ride on rollers and weigh far more per metre than bottles.
    let heavy = ["drum", "ibc", "pallet"]
        .iter()
        .any(|h| item.starts_with(h));
    let row = novo_examples::lineup::BeltRow {
        // The item names the conveyor and sets the usual load per metre.
        name: if heavy {
            format!("Roller conveyor for {item}")
        } else {
            format!("Belt for {item}")
        },
        length_m: num("length_m", 6.0),
        width_mm: num("width_mm", 500.0),
        speed_m_s: num("speed_m_s", 0.5),
        load_kg_per_m: num("load_kg_m", if heavy { 400.0 } else { 15.0 }),
        incline_deg: num("incline_deg", 0.0),
        support: text("support", "rollers"),
        drive: text("drive", "auto"),
        // The heavy roller module is planned with a 1.5 kW gear motor.
        motor_kw: num("motor_kw", if heavy { 1.5 } else { 0.0 }),
        sensor: get("sensor").as_bool().unwrap_or(false),
        cable_m: 12.0,
    };
    let input = novo_examples::lineup::LineInput {
        id: "conveyor-section".into(),
        name: "Conveyor section".into(),
        plant: "=CNV".into(),
        short_circuit_ka: num("short_circuit_ka", 10.0),
        start_delay_s: 3.0,
    };
    (row, input)
}

/// The settings the analog loop and instrument list wizards share.
fn analog_setup(get: &dyn Fn(&str) -> Value) -> novo_examples::analog::Setup {
    use novo_examples::analog::{AnalogCard, Isolator, Setup, TcReference};
    let defaults = Setup::default();
    let number = |k: &str, d: f64| get(k).as_f64().unwrap_or(d);
    Setup {
        card: get("card")
            .as_str()
            .and_then(AnalogCard::from_word)
            .unwrap_or(defaults.card),
        isolator: get("isolator")
            .as_str()
            .and_then(Isolator::from_word)
            .unwrap_or(defaults.isolator),
        supply_v: number("supply_v", defaults.supply_v),
        tolerance_pct: number("tolerance_pct", defaults.tolerance_pct),
        ambient_c: number("ambient_c", defaults.ambient_c),
        tx_min_v: number("tx_min_v", defaults.tx_min_v),
        loop_max_ma: number("loop_max_ma", defaults.loop_max_ma),
        wire_break_ma: number("wire_break_ma", defaults.wire_break_ma),
        sensor_error_k: number("sensor_error_k", defaults.sensor_error_k),
        rtd_mismatch_pct: number("rtd_mismatch_pct", defaults.rtd_mismatch_pct),
        tc_reference: match get("tc_reference").as_str() {
            Some("external") => TcReference::ExternalRtd,
            _ => defaults.tc_reference,
        },
        shield_both_ends: get("shield").as_str() == Some("both_ends"),
        ..defaults
    }
}

/// Writes a list onto pages of its own, marked with `key` and put after the project's last page.
/// An earlier run's pages are used again and its texts removed; anything the user put on them
/// stays. Pages left over and empty are removed.
fn list_pages(
    tx: &mut novo_core::Tx,
    key: &str,
    title: &str,
    pages: &[novo_examples::analog::TextPage],
) -> novo_core::Result<()> {
    let old: Vec<_> = tx
        .project()
        .texts()
        .filter(|t| t.properties.contains_key(key))
        .map(|t| t.id)
        .collect();
    for id in old {
        tx.remove(id)?;
    }
    let mut mine: Vec<_> = tx
        .project()
        .pages_in_order()
        .iter()
        .filter(|p| p.properties.contains_key(key))
        .map(|p| p.id)
        .collect();
    let spare = mine.split_off(pages.len().min(mine.len()));
    for (i, sheet) in pages.iter().enumerate() {
        let page = match mine.get(i) {
            Some(p) => *p,
            None => {
                let structure = tx
                    .project()
                    .pages_in_order()
                    .last()
                    .map(|p| p.structure.clone())
                    .unwrap_or_default();
                let name = tx.project().next_page_name(&structure);
                let new = tx.add_page(name)?;
                tx.update::<novo_core::Page>(new, |p| {
                    p.structure = structure;
                    // not a circuit diagram in the table of contents
                    p.kind = novo_core::PageKind::Overview;
                })?;
                tx.set_property(new, key, Some("1".to_owned().into()))?;
                new
            }
        };
        let heading = format!("{title}: {}", sheet.title);
        tx.update::<novo_core::Page>(page, |p| p.title = heading)?;
        for (x, y, text) in &sheet.texts {
            let id = tx.add_text(
                page,
                novo_core::TextContent::Literal { text: text.clone() },
                novo_core::TextPlacement {
                    offset: novo_core::Point::new(*x, *y),
                    ..Default::default()
                },
                None,
            )?;
            tx.set_property(id, key, Some("1".to_owned().into()))?;
        }
    }
    for page in spare {
        let c = tx.project().page_contents(page);
        if c.symbols.is_empty()
            && c.junctions.is_empty()
            && c.texts.is_empty()
            && c.wires.is_empty()
        {
            tx.remove(page)?;
        }
    }
    Ok(())
}

/// A number as typed, with a decimal point or comma.
fn typed_number(v: &Value) -> Option<f64> {
    v.as_f64().or_else(|| {
        v.as_str()
            .and_then(|s| s.trim().replace(',', ".").parse().ok())
            .filter(|n: &f64| n.is_finite())
    })
}

/// Refuses a cell that holds something but no number: dropping it would hide what was typed.
fn check_number(what: &str, v: &Value) -> Result<(), String> {
    match v.as_str().map(str::trim) {
        Some(s) if !s.is_empty() && typed_number(v).is_none() => {
            Err(format!("{what}: {s:?} is not a number"))
        }
        _ => Ok(()),
    }
}

/// [`check_number`] for the number columns of a table.
fn check_cells(table: &str, rows: &Value, columns: &[&str]) -> Result<(), String> {
    for (n, row) in rows.as_array().into_iter().flatten().enumerate() {
        for column in columns {
            if let Some(v) = row.get(column) {
                check_number(&format!("{table}, row {}, {column}", n + 1), v)?;
            }
        }
    }
    Ok(())
}

/// The setpoints typed in a wizard table.
fn setpoints_of(rows: &Value) -> Result<Vec<novo_examples::analog::Setpoint>, String> {
    use novo_examples::analog::{Limit, Setpoint};
    let number = typed_number;
    rows.as_array()
        .into_iter()
        .flatten()
        .map(|row| {
            let text = |k: &str| row.get(k).and_then(Value::as_str).unwrap_or("").trim();
            let figure = |k: &str| row.get(k).and_then(number).unwrap_or(0.0);
            let tag = text("tag").to_owned();
            let limit = Limit::from_word(text("limit"))
                .ok_or_else(|| format!("{tag} has a limit that is not LL, L, H or HH"))?;
            Ok(Setpoint {
                tag,
                limit,
                value: figure("value"),
                hysteresis: figure("hysteresis"),
                delay_s: figure("delay_s"),
                trip: row.get("trip").and_then(Value::as_bool).unwrap_or(false),
            })
        })
        .collect()
}

/// What the instrument index keeps of a drawn instrument.
fn index_entry(i: &novo_examples::analog::Instrument) -> novo_examples::analog::IndexEntry {
    use novo_examples::analog::{IndexEntry, IndexSignal, Signal, Wiring};
    IndexEntry {
        tag: i.tag.clone(),
        service: i.service.clone(),
        low: i.spec.low,
        high: i.spec.high,
        unit: i.spec.unit.clone(),
        signal: match i.spec.signal {
            Signal::Current => IndexSignal::Ma,
            Signal::Voltage => IndexSignal::V,
            Signal::Rtd(_) => IndexSignal::Rtd,
            Signal::Thermocouple(_) => IndexSignal::Thermocouple,
        },
        wires: match i.spec.wiring {
            Wiring::Two => 2,
            Wiring::Three => 3,
            Wiring::Four => 4,
        },
        length_m: i.spec.length_m,
        mm2: i.spec.mm2,
        accuracy_pct: i.accuracy_pct.unwrap_or(0.0),
        ..IndexEntry::default()
    }
}

/// The CSV at the end of a report, when it has one.
fn csv_part(report: &str) -> Option<&str> {
    report
        .split_once("CSV for a spreadsheet:\n")
        .map(|(_, csv)| csv)
        .filter(|csv| !csv.trim().is_empty())
}

#[cfg(test)]
mod csv_tests {
    use super::csv_part;

    #[test]
    fn the_csv_is_what_follows_its_heading() {
        assert_eq!(
            csv_part("a\n\nCSV for a spreadsheet:\nx,y\n1,2\n"),
            Some("x,y\n1,2\n")
        );
        assert_eq!(csv_part("no table here"), None);
    }
}
