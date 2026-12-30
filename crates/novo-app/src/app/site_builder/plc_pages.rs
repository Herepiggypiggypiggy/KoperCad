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
    /// Signals drawn in the PLC cabinet that do not reach their machine's circuit, each with
    /// whether the controller commands it (an output) or reads it back.
    pub open: Vec<(String, bool)>,
    pub notes: Vec<String>,
}

pub(super) fn plan(site: &Site, plan: &PlanData, ratings: &Ratings) -> Signals {
    let balance = load::load_balance(site, ratings);
    let schedule = cables::schedule(site, plan, ratings, &balance);
    let report = io_report(site, ratings, &schedule);
    let mut out = Signals::default();
    // A second controller's signals get a cabinet of their own.
    let first = report
        .points
        .iter()
        .find(|p| p.wired_to.is_some())
        .map(|p| p.station);
    // Spare channels are the station generator's to add.
    for p in report.points.iter().filter(|p| p.wired_to.is_some()) {
        let kind = match p.channel {
            Channel::DigitalIn => SignalKind::DiNo,
            Channel::DigitalOut => SignalKind::DqRelay,
            Channel::AnalogIn => SignalKind::AiTransmitter,
            Channel::AnalogOut => SignalKind::AoTerminals,
        };
        // The run command and feedback of a switchboard feeder are drawn there.
        let link = p.wired_to.as_ref().and_then(|(other, port)| {
            let inst = site.instances.get(other)?;
            let what = match (p.channel, port.as_str()) {
                (Channel::DigitalOut, "run_cmd") => "RUN",
                (Channel::DigitalIn, "run_fb") => "FB",
                _ => return None,
            };
            (super::feeders::feeds(ratings, site, inst) || super::machine::takes_plc(inst))
                .then(|| super::feeders::link_name(inst, what))
        });
        // A relay whose contact goes nowhere, or a feedback drawn as a stand-in sensor.
        let output = p.channel == Channel::DigitalOut;
        let feedback = p.channel == Channel::DigitalIn
            && p.wired_to
                .as_ref()
                .is_some_and(|(_, port)| port == "run_fb");
        if link.is_none() && (output || feedback) {
            out.open.push((p.signal.clone(), output));
        }
        out.groups.push(SignalGroup {
            name: p.signal.clone(),
            kind,
            count: 1,
            node: if Some(p.station) == first {
                String::new()
            } else {
                p.station_tag.clone()
            },
            link,
        });
    }
    if out.groups.len() > MAX_SIGNALS {
        out.notes.push(format!(
            "{} signals are more than one station takes ({MAX_SIGNALS}); the PLC pages are not drawn",
            out.groups.len()
        ));
        out.groups.clear();
        out.open.clear();
    }
    if !out.open.is_empty() {
        out.notes.push(format!(
            "{} PLC signal(s) do not reach their machine's own circuit: marked NOT WIRED on the PLC pages",
            out.open.len()
        ));
    }
    out
}

/// The site with, on each machine whose own drawings take the PLC, the names of the points that
/// join them: the machine's generator draws them.
pub(super) fn with_links(site: &Site, s: &Signals) -> Site {
    let mut out = site.clone();
    for inst in out.instances.values_mut() {
        if !super::machine::takes_plc(inst) {
            continue;
        }
        for (key, what) in [
            (super::machine::PLC_RUN, "RUN"),
            (super::machine::PLC_FB, "FB"),
        ] {
            let name = super::feeders::link_name(inst, what);
            if s.groups.iter().any(|g| g.link.as_ref() == Some(&name)) {
                inst.wizard.insert(key.to_owned(), name);
            }
        }
    }
    out
}

pub(super) fn hash_text(s: &Signals) -> String {
    s.groups
        .iter()
        .map(|g| format!("{};{};{};{:?}", g.name, g.kind.word(), g.node, g.link))
        .collect::<Vec<_>>()
        .join("\n")
}

pub(super) fn build(site: &Site, s: &Signals) -> Result<Document, String> {
    let station = PlcStation {
        id: "site-plc".to_owned(),
        name: format!("{} PLC cabinet", site.name),
        short_circuit_ka: site.supply.short_circuit_ka.value,
        groups: s.groups.clone(),
        open: s.open.iter().map(|(name, _)| name.clone()).collect(),
        ..PlcStation::default()
    };
    let spec = station.build_spec().map_err(|e| e.to_string())?;
    let mut doc = Document::default();
    novo_examples::build::build_spec(&mut doc, &spec).map_err(|e| e.to_string())?;
    Ok(doc)
}
