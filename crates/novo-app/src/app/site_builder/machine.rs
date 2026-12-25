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
    LineupError, SpecTexts, pump_station, ventilation_unit, water_treatment,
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

/// The project generator `id` makes with its default answers.
pub(in crate::app) fn build(id: &str) -> Result<Document, String> {
    let spec = generators::generator(id).ok_or_else(|| format!("no generator {id}"))?;
    let none = BTreeMap::new();
    let get = |key: &str| param_value(spec, &none, key);
    let mut doc = Document::default();
    let spec = match id {
        "generate.pump_station" => {
            from_texts(pump_station(&pump_station_input(&get)).map(|g| g.texts))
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
                .and_then(|got| got.line.build_spec().map_err(|e| e.to_string()))
        }
        "generate.board_from_room_list" => {
            // Default answers draw the apartment preset: a site has no room list to ask for.
            let (rows, input) = crate::app::addons::content::board_answers(&get);
            let (input, rows) = if rows.is_empty() {
                novo_examples::board::presets::apartment()
            } else {
                (input, rows)
            };
            novo_examples::board::build_clean(&rows, &input)
                .map(|mut built| {
                    // Appended to a site project the cables get new tags, so an entry that names
                    // its cables would match none of them: the entries stay, free for any cable.
                    for entry in &mut built.spec.cabinet.entries {
                        entry.cables.clear();
                    }
                    built.spec
                })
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
