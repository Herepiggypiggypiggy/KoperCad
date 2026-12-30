//! A machine's I/O list (as `novo_plc::generate::read_list` reads it) turned into the signals the
//! station generator draws. Every row is one signal and keeps its own name; its station, when the
//! list has one, becomes the remote I/O node it is wired at.

use std::collections::BTreeSet;

use novo_plc::generate::{IoItem, IoList};
use novo_plc::layout::ChannelType;

use super::{SignalGroup, SignalKind};

/// Words in a row's text that say what an output drives or how a contact switches.
fn says(item: &IoItem, words: &[&str]) -> bool {
    let text = format!("{} {} {}", item.tag, item.description, item.plc_tag).to_lowercase();
    text.split(|c: char| !c.is_alphanumeric())
        .any(|w| words.contains(&w))
}

fn kind(item: &IoItem) -> SignalKind {
    match item.kind {
        ChannelType::DigitalInput => {
            if says(item, &["nc", "opens", "break"]) {
                SignalKind::DiNc
            } else {
                SignalKind::DiNo
            }
        }
        ChannelType::DigitalOutput | ChannelType::RelayOutput => {
            if says(item, &["lamp", "light", "beacon", "lampje"]) {
                SignalKind::DqLamp
            } else if says(item, &["valve", "solenoid", "ventiel", "klep"]) {
                SignalKind::DqValve
            } else {
                SignalKind::DqRelay
            }
        }
        ChannelType::AnalogInput => SignalKind::AiTransmitter,
        ChannelType::AnalogOutput => SignalKind::AoTerminals,
    }
}

/// One group of one signal per row, names made unique by the tag and then a number.
pub fn signal_groups(list: &IoList) -> Vec<SignalGroup> {
    let mut used = BTreeSet::new();
    list.items
        .iter()
        .map(|item| {
            let base = if item.description.is_empty() {
                &item.tag
            } else {
                &item.description
            };
            let base = if base.is_empty() { "Signal" } else { base };
            let mut name = base.to_owned();
            if used.contains(&name) && !item.tag.is_empty() && item.tag != base {
                name = format!("{base} {}", item.tag);
            }
            let mut n = 2;
            while used.contains(&name) {
                name = format!("{base} {n}");
                n += 1;
            }
            used.insert(name.clone());
            SignalGroup {
                name,
                kind: kind(item),
                count: 1,
                node: item.station.clone(),
                link: None,
            }
        })
        .collect()
}
