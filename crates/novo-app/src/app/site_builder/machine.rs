//! The generators the Factory builder can run for a machine on the site. A generator builds into
//! an empty project of its own, as it does when it makes a new one, and Generate then appends that
//! project under the machine's structure ([`novo_workflow::append`]).
//!
//! To add one: an arm in [`build`], and `into_site: true` on its row in
//! `novo_addons::kit_content::generators`. A test keeps the two lists equal.

use std::collections::BTreeMap;

use novo_addons::kit_content::generators;
use novo_core::{DeviceTag, Document};
use novo_examples::gallery::template::crane::build_crane_template_on;
use novo_examples::lineup::{
    LineupError, PlcLink, SpecTexts, pump_station_with, ventilation_unit, water_treatment,
};
use novo_examples::spec::Spec;
use novo_site::model::{Instance, Site};

use crate::app::addons::content::{crane_configured_options, param_value};
use crate::app::addons::process_units::{ventilation_input, water_treatment_input};
use crate::app::addons::pump_station::pump_station_input;

/// Whether Generate can draw the schematics of a machine with this generator.
pub(in crate::app) fn runnable(id: &str) -> bool {
    generators::generator(id).is_some_and(|g| g.into_site)
}

/// Machine types a generator would draw as something else: the crane generator makes an
/// overhead crane, whatever the type asked for.
const NO_DESIGN: [&str; 3] = ["crane.gantry", "crane.jib", "crane.monorail"];

/// Whether Generate draws this machine's own design.
pub(in crate::app) fn draws(inst: &Instance) -> bool {
    !NO_DESIGN.contains(&inst.snapshot.module_id.as_str())
        && inst.wizard.get("generator").is_some_and(|g| runnable(g))
}

const FAULT_CURRENT: &str = "short_circuit_ka";
const FAULT_BASIS: &str = "short_circuit_basis";

/// The continuation points that join a machine's own control circuit to the PLC cabinet.
pub(super) const PLC_RUN: &str = "plc_run";
pub(super) const PLC_FB: &str = "plc_fb";

/// Whether this machine's own drawings have a place for the PLC's run command and feedback.
pub(super) fn takes_plc(inst: &Instance) -> bool {
    draws(inst)
        && inst.wizard.get("generator").is_some_and(|g| {
            matches!(
                g.as_str(),
                "generate.pump_station" | "generate.conveyor_section"
            )
        })
}

/// The machine's answers as its generator gets them: the user's, and the fault current of the
/// site's supply, which breakers are picked for.
pub(in crate::app) fn wizard(site: &Site, inst: &Instance) -> BTreeMap<String, String> {
    let mut all = inst.wizard.clone();
    let mut ka = site.supply.short_circuit_ka.value;
    // A board is judged at the board, behind its feeder cable.
    if super::board_feed::is_board(inst) {
        let feed = super::board_feed::feed(site, &inst.wizard);
        ka = feed.ik_ka;
        all.insert(FAULT_BASIS.to_owned(), feed.basis());
    }
    all.insert(FAULT_CURRENT.to_owned(), format!("{ka:.2}"));
    all
}

/// The machine's answers to the generator's questions, typed as the questions are; a question
/// it does not answer takes the generator's default.
fn values(
    spec: &generators::GeneratorSpec,
    wizard: &BTreeMap<String, String>,
) -> BTreeMap<String, serde_json::Value> {
    wizard
        .iter()
        // Every generator is told the site's fault current, though none asks the user for it.
        .filter(|(k, _)| {
            spec.param(k).is_some()
                || [FAULT_CURRENT, FAULT_BASIS, PLC_RUN, PLC_FB].contains(&k.as_str())
        })
        .map(|(k, v)| {
            let value = match serde_json::from_str::<serde_json::Value>(v) {
                Ok(n) if n.is_number() || n.is_boolean() || n.is_array() => n,
                _ => serde_json::Value::String(v.clone()),
            };
            (k.clone(), value)
        })
        .collect()
}

/// What tells one set of drawings from another: the generator and the answers it gets.
pub(in crate::app) fn answers(id: &str, wizard: &BTreeMap<String, String>) -> String {
    let mut text = id.to_owned();
    if let Some(spec) = generators::generator(id) {
        for (k, v) in values(spec, wizard) {
            text.push_str(&format!("\n{k}={v}"));
        }
    }
    text
}

/// The project generator `id` makes with the machine's answers.
pub(in crate::app) fn build(
    id: &str,
    wizard: &BTreeMap<String, String>,
) -> Result<Document, String> {
    let spec = generators::generator(id).ok_or_else(|| format!("no generator {id}"))?;
    let given = values(spec, wizard);
    let get = |key: &str| param_value(spec, &given, key);
    let plc = PlcLink {
        run: wizard.get(PLC_RUN).cloned(),
        feedback: wizard.get(PLC_FB).cloned(),
    };
    let mut doc = Document::default();
    let spec = match id {
        "generate.pump_station" => {
            from_texts(pump_station_with(&pump_station_input(&get), &plc).map(|g| g.texts))
        }
        "generate.ventilation_unit" => {
            from_texts(ventilation_unit(&ventilation_input(&get)).map(|g| g.texts))
        }
        "generate.water_treatment" => {
            from_texts(water_treatment(&water_treatment_input(&get)).map(|g| g.texts))
        }
        "generate.conveyor_section" => {
            let (row, input) = crate::app::addons::content::conveyor_section_input(&get);
            novo_examples::lineup::conveyor_from_rows(&[row], &input)
                .map_err(|e| e.to_string())
                .and_then(|mut got| {
                    got.line.plc = plc;
                    got.line.build_spec().map_err(|e| e.to_string())
                })
        }
        "generate.board_from_room_list" => {
            // Default answers draw a preset: a site has no room list to ask for. The phases pick
            // the preset (one phase: the apartment, three phases: the house), and a module that
            // names `preset_rows` keeps only that many of its circuits (a sub-board).
            let (rows, input) = crate::app::addons::content::board_answers(&get);
            let (input, rows) = if rows.is_empty() {
                let (mut preset_input, mut preset_rows) =
                    if input.phases == novo_examples::board::Phases::Three {
                        novo_examples::board::presets::house_ev()
                    } else {
                        novo_examples::board::presets::apartment()
                    };
                if let Some(n) = wizard
                    .get("preset_rows")
                    .and_then(|v| v.parse::<usize>().ok())
                {
                    preset_rows.truncate(n.max(1));
                }
                // The fault current is the site's, not the preset's: breakers are chosen for it.
                preset_input.short_circuit_ka = input.short_circuit_ka;
                (preset_input, preset_rows)
            } else {
                (input, rows)
            };
            novo_examples::board::build_clean(&rows, &input)
                .map(|built| built.spec)
                .map_err(|e| e.to_string())
        }
        _ => return template(id, doc, &get),
    }?;
    // A spec build makes its own pages.
    novo_examples::build::build_spec(&mut doc, &spec).map_err(|e| e.to_string())?;
    Ok(doc)
}

/// The example spec a lineup generator wrote.
fn from_texts(texts: Result<SpecTexts, LineupError>) -> Result<Spec, String> {
    texts
        .map_err(|e| e.to_string())?
        .parse()
        .map_err(|e| e.to_string())
}

/// The generators that draw through a template instead of an example spec.
fn template(
    id: &str,
    mut doc: Document,
    get: &dyn Fn(&str) -> serde_json::Value,
) -> Result<Document, String> {
    // Every new project starts with an empty page 1, which the templates expect.
    doc.transact("Page", |tx| tx.add_page("1"))
        .map_err(|e| e.to_string())?;
    match id {
        "generate.crane_configured" => {
            let today = crate::app::revisions::today();
            build_crane_template_on(&mut doc, &today, crane_configured_options(&get))
                .map_err(|e| e.to_string())?;
        }
        _ => return Err(format!("the Factory builder cannot run {id}")),
    }
    Ok(doc)
}

/// The structure a machine's drawings go under: its tag prefix as function, its area as location.
pub(in crate::app) fn structure(site: &Site, inst: &Instance) -> DeviceTag {
    let level = |text: &str| -> Vec<String> {
        let clean: String = text
            .chars()
            .filter(|c| c.is_alphanumeric() || matches!(c, '.' | '_'))
            .collect();
        if clean.is_empty() {
            Vec::new()
        } else {
            vec![clean]
        }
    };
    DeviceTag {
        function: level(&inst.tag_prefix),
        location: inst
            .area
            .and_then(|a| site.areas.get(&a))
            .map(|a| level(&a.code))
            .unwrap_or_default(),
        product: Vec::new(),
    }
}
