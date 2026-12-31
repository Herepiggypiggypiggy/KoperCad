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

/// Whether the row says its contact opens, in English or Dutch.
fn says_opens(item: &IoItem) -> bool {
    let text = format!("{} {}", item.description, item.plc_tag).to_lowercase();
    text.contains("normally closed")
        || text.contains("normaal gesloten")
        || says(
            item,
            &["nc", "opens", "break", "verbreek", "verbreekcontact"],
        )
}

/// Words that mark a contact which has to be noticed when its wire breaks.
fn safety_word(item: &IoItem) -> bool {
    !says(item, &["no", "makes"])
        && says(
            item,
            &[
                "stop",
                "emergency",
                "estop",
                "guard",
                "noodstop",
                "nood",
                "stopknop",
                "noodstopknop",
            ],
        )
}

fn kind(item: &IoItem) -> SignalKind {
    match item.kind {
        ChannelType::DigitalInput => {
            // A stop or guard contact is drawn opening, so that a broken wire is noticed.
            if says_opens(item) || safety_word(item) {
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

/// What of the list the drawing does not keep as written, one line each, for the person to
/// check.
pub fn import_notes(list: &IoList) -> Vec<String> {
    // rows the reader left out, and columns it ignored
    let mut out: Vec<String> = list
        .notes
        .iter()
        .map(|n| match n.line {
            Some(l) => format!("Line {l}: {}", n.text),
            None => n.text.clone(),
        })
        .collect();
    for item in &list.items {
        let name = if item.tag.is_empty() {
            &item.description
        } else {
            &item.tag
        };
        let mut kept_not = Vec::new();
        if !item.address_text.is_empty() {
            kept_not.push(format!("address {}", item.address_text));
        }
        if !item.plc_tag.is_empty() {
            kept_not.push(format!("program name {}", item.plc_tag));
        }
        if !kept_not.is_empty() {
            out.push(format!(
                "Line {}, {name}: {} not carried over; the cabinet numbers its own.",
                item.line,
                kept_not.join(" and ")
            ));
        }
        if item.kind == ChannelType::DigitalInput && !says_opens(item) && safety_word(item) {
            out.push(format!(
                "Line {}, {name}: drawn as a normally closed contact; write NO in its text if \
                 it makes.",
                item.line
            ));
        }
    }
    out
}

/// One group of one signal per row, names made unique by the tag and then a number.
pub fn signal_groups(list: &IoList) -> Vec<SignalGroup> {
    let mut used = BTreeSet::new();
    // A list that names one station on every row means the PLC itself, not a remote node.
    let stations: BTreeSet<&str> = list.items.iter().map(|i| i.station.as_str()).collect();
    let one = stations.len() == 1;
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
                node: if one {
                    String::new()
                } else {
                    item.station.clone()
                },
                link: None,
            }
        })
        .collect()
}
