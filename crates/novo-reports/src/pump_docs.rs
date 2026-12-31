//! The documents of a pump station: the pump schedule, the instrument list, the alarm list and the
//! duty point, read from the open project (process and pumping kit).
//!
//! Pumps are the motor feeders whose name starts with "Pump", found the way [`crate::lineup_docs`]
//! finds feeders. Instruments are the field devices `-B<n>` in a `+FLD` location. The duty point is
//! what the pump station configurator stored in the project; a project without it has no such sheet.

use novo_core::{Project, Value};

use crate::lineup_docs::{Feeder, feeders};
use crate::order::{location_of, tag_cmp};
use crate::table::{Cell, Column, ReportOutput, Section};

/// One field instrument.
#[derive(Debug, Clone, PartialEq)]
pub struct Instrument {
    pub tag: String,
    pub service: String,
    pub article: String,
}

/// The pumps of the project, in tag order.
pub fn pumps(project: &Project) -> Vec<Feeder> {
    let mut out = feeders(project);
    out.retain(|f| f.name.starts_with("Pump"));
    out
}

/// The field instruments of the project, in tag order.
pub fn instruments(project: &Project) -> Vec<Instrument> {
    let mut found: Vec<&novo_core::Device> = project
        .devices()
        .filter(|d| location_of(&d.tag).ends_with("FLD"))
        .filter(|d| {
            d.tag.product.first().is_some_and(|p| {
                p.strip_prefix('B')
                    .is_some_and(|n| !n.is_empty() && n.chars().all(|c| c.is_ascii_digit()))
            })
        })
        .collect();
    found.sort_by(|a, b| tag_cmp(&a.tag, &b.tag));
    found
        .into_iter()
        .map(|d| Instrument {
            tag: d.tag.to_string(),
            service: d.description.clone(),
            article: d
                .parts
                .first()
                .and_then(|p| project.part(*p))
                .map_or(String::new(), |p| p.order_number.clone()),
        })
        .collect()
}

fn sheet(report: &str, title: &str, section: Section) -> ReportOutput {
    ReportOutput {
        report: report.into(),
        title: title.into(),
        revision: 0,
        sections: vec![section],
    }
}

/// The pump schedule: one row per pump with the article of each unit.
pub fn pump_schedule(pumps: &[Feeder]) -> ReportOutput {
    let mut s = Section::new(
        "pumps",
        "Pump schedule",
        vec![
            Column::new("pump", "Pump", 14.0),
            Column::new("starter", "Starter", 16.0),
            Column::new("kw", "Motor kW", 10.0).right(),
            Column::new("breaker", "Motor protection", 26.0),
            Column::new("setting", "Setting", 12.0),
            Column::new("contactor", "Contactor", 26.0),
            Column::new("drive", "Drive", 24.0),
            Column::new("motor", "Motor", 26.0),
            Column::new("cable", "Cable", 14.0),
            Column::new("length", "Cable m", 9.0).right(),
        ],
    );
    let number = |v: Option<f64>| v.map_or(Cell::Empty, Cell::Number);
    for f in pumps {
        s.push(
            vec![
                Cell::text(f.name.clone()),
                Cell::text(f.starter.text()),
                number(f.motor_kw),
                Cell::text(f.breaker_article.clone()),
                Cell::text(f.setting.clone()),
                Cell::text(f.contactor_article.clone()),
                Cell::text(f.drive_article.clone()),
                Cell::text(f.motor_article.clone()),
                Cell::text(f.cable_tag.clone()),
                number(f.cable_m),
            ],
            vec![],
        );
    }
    sheet("pump-schedule", "Pump schedule", s)
}

/// The instrument list: the field sensors and what each one does.
pub fn instrument_list(instruments: &[Instrument]) -> ReportOutput {
    let mut s = Section::new(
        "instruments",
        "Instrument list",
        vec![
            Column::new("tag", "Tag", 18.0),
            Column::new("service", "Service", 44.0),
            Column::new("article", "Article", 26.0),
        ],
    );
    for i in instruments {
        s.push(
            vec![
                Cell::text(i.tag.clone()),
                Cell::text(i.service.clone()),
                Cell::text(i.article.clone()),
            ],
            vec![],
        );
    }
    sheet("instrument-list", "Instrument list", s)
}

/// The values the configurator stored, with their units and what they are.
const DUTY_ROWS: [(&str, &str, &str, &str); 8] = [
    ("flow_per_pump_m3h", "Flow per pump", "m3/h", "input"),
    ("head_m", "Head", "m", "formula"),
    ("shaft_kw", "Power at the shaft", "kW", "estimate"),
    ("motor_kw", "Motor rating", "kW", "estimate"),
    ("velocity_ms", "Pipe velocity", "m/s", "formula"),
    (
        "wet_well_m3",
        "Volume between start and stop",
        "m3",
        "estimate",
    ),
    ("vessel_m3", "Membrane vessel, total", "m3", "estimate"),
    ("npsh_available_m", "NPSH available", "m", "formula"),
];

/// The duty point sheet, when the project holds the configurator's values.
pub fn duty_point(project: &Project) -> Option<ReportOutput> {
    let props = &project.info().properties;
    let mut s = Section::new(
        "duty",
        "Duty point",
        vec![
            Column::new("what", "Quantity", 32.0),
            Column::new("value", "Value", 10.0).right(),
            Column::new("unit", "Unit", 8.0),
            Column::new("basis", "Basis", 10.0),
        ],
    );
    let mut any = false;
    for (key, what, unit, basis) in DUTY_ROWS {
        let value = match props.get(&format!("pump.config.{key}")) {
            Some(Value::Text(t)) => t.parse::<f64>().ok(),
            Some(Value::Float(f)) => Some(*f),
            _ => None,
        };
        let Some(v) = value else { continue };
        any = true;
        s.push(
            vec![
                Cell::text(what),
                Cell::Number((v * 1000.0).round() / 1000.0),
                Cell::text(unit),
                Cell::text(basis),
            ],
            vec![],
        );
    }
    any.then(|| sheet("duty-point", "Duty point", s))
}

/// All pump station documents of the project; empty when it has no pump feeder.
pub fn pump_documents(project: &Project) -> Vec<ReportOutput> {
    let p = pumps(project);
    if p.is_empty() {
        return Vec::new();
    }
    let mut out = vec![pump_schedule(&p), instrument_list(&instruments(project))];
    out.extend(crate::alarm_docs::alarm_list(project));
    out.extend(duty_point(project));
    out
}
