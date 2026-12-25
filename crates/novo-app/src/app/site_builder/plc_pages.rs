//! The site's PLC cabinet: every wired channel of the site's I/O list drawn to its device by the
//! station generator (supply, 24 V branches, CPU, I/O cards with spares, cabinet).

use novo_core::Document;
use novo_examples::lineup::{PlcStation, SignalGroup, SignalKind};
use novo_site::model::Site;
use novo_site::plan::PlanData;
use novo_site::report::io::{Channel, io_report};
use novo_site::report::{Ratings, cables, load};

/// The stable name of the PLC drawings in the site's ownership marks.
pub(super) const KEY: &str = "plc-project";

/// The most signals one station takes.
const MAX_SIGNALS: usize = 256;

/// The signals the site asks the controller for, and what was left out in plain words.
#[derive(Debug, Clone, Default, PartialEq)]
pub(super) struct Signals {
    pub groups: Vec<SignalGroup>,
    pub notes: Vec<String>,
}

pub(super) fn plan(site: &Site, plan: &PlanData, ratings: &Ratings) -> Signals {
    let balance = load::load_balance(site, ratings);
    let schedule = cables::schedule(site, plan, ratings, &balance);
    let report = io_report(site, ratings, &schedule);
    let mut out = Signals::default();
    // Spare channels are the station generator's to add.
    for p in report.points.iter().filter(|p| p.wired_to.is_some()) {
        let kind = match p.channel {
            Channel::DigitalIn => SignalKind::DiNo,
            Channel::DigitalOut => SignalKind::DqRelay,
            Channel::AnalogIn => SignalKind::AiTransmitter,
            Channel::AnalogOut => SignalKind::AoTerminals,
        };
        out.groups.push(SignalGroup {
            name: p.signal.clone(),
            kind,
            count: 1,
            node: String::new(),
        });
    }
    if out.groups.len() > MAX_SIGNALS {
        out.notes.push(format!(
            "{} signals are more than one station takes ({MAX_SIGNALS}); the PLC pages are not drawn",
            out.groups.len()
        ));
        out.groups.clear();
    }
    out
}

pub(super) fn hash_text(s: &Signals) -> String {
    s.groups
        .iter()
        .map(|g| format!("{};{}", g.name, g.kind.word()))
        .collect::<Vec<_>>()
        .join("\n")
}

pub(super) fn build(site: &Site, s: &Signals) -> Result<Document, String> {
    let station = PlcStation {
        id: "site-plc".to_owned(),
        name: format!("{} PLC cabinet", site.name),
        short_circuit_ka: site.supply.short_circuit_ka.value,
        groups: s.groups.clone(),
        ..PlcStation::default()
    };
    let spec = station.build_spec().map_err(|e| e.to_string())?;
    let mut doc = Document::default();
    novo_examples::build::build_spec(&mut doc, &spec).map_err(|e| e.to_string())?;
    Ok(doc)
}
