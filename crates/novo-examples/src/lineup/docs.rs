//! The documents that need the answers the configurator kept (`mcc.config.*`): the busbar schedule.
//! [`documents`] is the whole set the "Lineup documents" wizard writes.

use novo_core::{Project, Value};
use novo_reports::{Cell, Column, ReportOutput, Section};

use super::rows::{BUSBAR_REFERENCES, LineupConfig};

/// Current per kW at 400 V, the planning value the lineup check uses.
const AMPS_PER_KW: f64 = 1.8;

/// The answers the configurator kept in the project, if it kept any.
pub fn kept_config(project: &Project) -> Option<LineupConfig> {
    let props = &project.info().properties;
    LineupConfig::from_pairs(|key| match props.get(&format!("mcc.config.{key}")) {
        Some(Value::Text(t)) => Some(t.clone()),
        Some(Value::Float(v)) => Some(v.to_string()),
        Some(Value::Int(v)) => Some(v.to_string()),
        _ => None,
    })
}

/// The busbar schedule: per section the planning busbar rating, the estimated load on it and the
/// short-circuit rating of the reference busbar (only where a maker value was read). Bolt sizes and
/// torques are not stated: they come from the maker's data for the busbar system actually used, so
/// the column is left for them rather than filled with a guess.
pub fn busbar_schedule(config: &LineupConfig) -> ReportOutput {
    let mut s = Section::new(
        "busbar",
        "Busbar schedule",
        vec![
            Column::new("section", "Section", 18.0),
            Column::new("feeders", "Feeders", 9.0).right(),
            Column::new("kw", "Connected kW", 13.0).right(),
            Column::new("amps", "Estimated A", 12.0).right(),
            Column::new("rating", "Busbar rating A", 15.0).right(),
            Column::new("load", "Load %", 9.0).right(),
            Column::new("sccr", "Reference short-circuit kA", 24.0).right(),
            Column::new("source", "Reference source", 40.0),
            Column::new("bolts", "Bolts and torque", 28.0),
        ],
    );
    for (title, n, kw) in &config.sections {
        let amps = kw * AMPS_PER_KW * config.diversity;
        let reference = config
            .busbar_a
            .and_then(|b| BUSBAR_REFERENCES.iter().find(|r| b <= r.rated_a));
        s.push(
            vec![
                Cell::text(title.clone()),
                Cell::Int(*n as i64),
                Cell::Number((kw * 10.0).round() / 10.0),
                Cell::Number(amps.round()),
                config.busbar_a.map_or(Cell::Empty, Cell::Number),
                config
                    .busbar_a
                    .map_or(Cell::Empty, |b| Cell::Number((amps / b * 100.0).round())),
                reference.map_or(Cell::Empty, |r| Cell::Number(r.rating_ka)),
                Cell::text(reference.map_or("no maker value read", |r| r.source)),
                Cell::text("from the maker data of the busbar system used"),
            ],
            vec![],
        );
    }
    ReportOutput {
        report: "lineup-busbar".into(),
        title: "Busbar schedule (estimate)".into(),
        revision: 0,
        sections: vec![s],
    }
}

/// Every lineup document of the project: feeder, section, nameplates, routine test records and,
/// when the configurator kept its answers, the busbar schedule. Empty when there is no feeder.
pub fn documents(project: &Project) -> Vec<ReportOutput> {
    let mut docs = novo_reports::lineup_docs::lineup_documents(project);
    if let Some(config) = kept_config(project).filter(|_| !docs.is_empty()) {
        docs.push(busbar_schedule(&config));
    }
    docs
}
