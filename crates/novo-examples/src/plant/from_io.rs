//! A training plant built from the project's I/O list.
//!
//! Every drawn digital input becomes a button you press and every digital or relay output a lamp, bound to
//! the channel's own address, so a program written against the drawing's I/O list can be tried before
//! there is a machine. Spare channels are skipped. What cannot be built is reported as a gap with the
//! row's station, card and signal, never dropped silently: analog channels (a `lag` or `servo` block
//! needs a gain, a time constant or a range that an I/O list does not hold, so they are written by
//! hand in the block lines), rows without an address, and addresses that are not in the `%IX0.0` / `I0.0` style.

use std::collections::BTreeSet;

use novo_plc::{ChannelType, IoRow};

use super::custom::{Custom, ParseError};

/// A row of the I/O list that the plant could not take over, and why.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Gap {
    pub station: String,
    pub card_tag: String,
    pub signal: String,
    pub address: Option<String>,
    pub reason: String,
}

/// The plant, the block text it was built from and the rows that were left out.
pub struct PlantFromIo {
    pub plant: Custom,
    pub text: String,
    pub gaps: Vec<Gap>,
}

/// `I0.3` or `%IX0.3` become `%IX0.3`; `Q1.0` or `%QX1.0` become `%QX1.0`; anything else is `None`.
fn iec_bit(address: &str) -> Option<String> {
    let a = address.trim().trim_start_matches('%');
    let (kind, rest) = match a.chars().next()? {
        'I' | 'i' => ('I', &a[1..]),
        'Q' | 'q' => ('Q', &a[1..]),
        _ => return None,
    };
    let rest = rest.strip_prefix(['X', 'x']).unwrap_or(rest);
    let (byte, bit) = rest.split_once('.')?;
    let ok = !byte.is_empty()
        && byte.chars().all(|c| c.is_ascii_digit())
        && bit.len() == 1
        && bit.chars().all(|c| ('0'..='7').contains(&c));
    ok.then(|| format!("%{kind}X{byte}.{bit}"))
}

fn identifier(signal: &str, taken: &mut BTreeSet<String>) -> String {
    let mut base = String::new();
    for c in signal.chars() {
        if c.is_ascii_alphanumeric() {
            base.extend(c.to_lowercase());
        } else if !base.is_empty() && !base.ends_with('_') {
            base.push('_');
        }
    }
    let base = base.trim_end_matches('_').to_owned();
    let mut base = base;
    if base.is_empty() || base.starts_with(|c: char| c.is_ascii_digit()) {
        base.insert_str(0, "s_");
    }
    let mut name = base.clone();
    let mut n = 2;
    while !taken.insert(name.clone()) {
        name = format!("{base}_{n}");
        n += 1;
    }
    name
}

/// The part of an I/O row the plant needs.
struct Entry {
    station: String,
    card_tag: String,
    signal: String,
    address: Option<String>,
    kind: ChannelType,
}

/// Builds a plant from the rows of the I/O list. Fails with the gaps when no channel at all could be used.
pub fn from_io_list(rows: &[IoRow]) -> Result<PlantFromIo, Vec<Gap>> {
    let entries: Vec<Entry> = rows
        .iter()
        .map(|r| Entry {
            station: r.station.clone(),
            card_tag: r.card_tag.clone(),
            signal: r.signal.clone(),
            address: r.address.clone(),
            kind: r.kind,
        })
        .collect();
    build(&entries)
}

fn build(rows: &[Entry]) -> Result<PlantFromIo, Vec<Gap>> {
    let mut text = String::from(
        "# Built from the project's I/O list: inputs are buttons, outputs are lamps.\n",
    );
    let mut gaps = Vec::new();
    let mut taken = BTreeSet::new();
    let mut seen = BTreeSet::new();
    let mut used = 0;
    for r in rows {
        if r.signal.is_empty() {
            continue; // a spare channel
        }
        let gap = |reason: &str| Gap {
            station: r.station.clone(),
            card_tag: r.card_tag.clone(),
            signal: r.signal.clone(),
            address: r.address.clone(),
            reason: reason.to_owned(),
        };
        let Some(address) = r.address.as_deref() else {
            gaps.push(gap("the card has no start address for this channel"));
            continue;
        };
        let (word, wanted) = match r.kind {
            ChannelType::DigitalInput => ("button", 'I'),
            ChannelType::DigitalOutput | ChannelType::RelayOutput => ("lamp", 'Q'),
            ChannelType::AnalogInput | ChannelType::AnalogOutput => {
                gaps.push(gap(
                    "analog channels are not built from the list: add a lag or servo block by hand, it needs a gain or a range",
                ));
                continue;
            }
        };
        let Some(iec) = iec_bit(address).filter(|a| a.as_bytes()[1] == wanted as u8) else {
            gaps.push(gap("the address is not a bit address like %IX0.0 or I0.0"));
            continue;
        };
        if !seen.insert(iec.clone()) {
            gaps.push(gap("another row already uses this address"));
            continue;
        }
        let name = identifier(&r.signal, &mut taken);
        // A stop button wired normally closed rests TRUE; a latching switch that starts TRUE is the honest model.
        let sig = r.signal.to_lowercase();
        let nc = word == "button"
            && (sig.contains("(nc)") || sig.contains(" nc") || sig.contains("nc "));
        if nc {
            text.push_str(&format!("switch {name} address={iec} nc=true\n"));
        } else {
            text.push_str(&format!("{word} {name} address={iec}\n"));
        }
        used += 1;
    }
    if used == 0 {
        return Err(gaps);
    }
    match Custom::parse(&text) {
        Ok(plant) => Ok(PlantFromIo { plant, text, gaps }),
        Err(ParseError { line, message }) => Err(vec![Gap {
            station: String::new(),
            card_tag: String::new(),
            signal: String::new(),
            address: None,
            reason: format!("the generated block text failed at line {line}: {message}"),
        }]),
    }
}

#[cfg(test)]
mod tests {
    use super::super::demo::Demo;
    use super::*;
    use ChannelType::*;

    fn row(kind: ChannelType, address: Option<&str>, signal: &str) -> Entry {
        Entry {
            station: String::new(),
            card_tag: "-A1".into(),
            signal: signal.into(),
            address: address.map(str::to_owned),
            kind,
        }
    }

    #[test]
    fn address_styles_are_read() {
        assert_eq!(iec_bit("%IX0.3").as_deref(), Some("%IX0.3"));
        assert_eq!(iec_bit("I12.7").as_deref(), Some("%IX12.7"));
        assert_eq!(iec_bit("Q1.0").as_deref(), Some("%QX1.0"));
        assert_eq!(iec_bit("%IW64"), None);
        assert_eq!(iec_bit("I0.8"), None);
        assert_eq!(iec_bit("Local:1:I.Data.0"), None);
    }

    #[test]
    fn inputs_become_buttons_outputs_lamps_and_gaps_are_named() {
        let rows = vec![
            row(DigitalInput, Some("%IX0.0"), "Start button"),
            row(DigitalInput, Some("I0.1"), "Stop (NC)"),
            row(DigitalOutput, Some("%QX0.0"), "Motor contactor"),
            row(RelayOutput, Some("Q0.1"), "Motor contactor"),
            row(DigitalInput, Some("%IX0.2"), ""),
            row(AnalogInput, Some("%IW64"), "Level"),
            row(DigitalInput, None, "Door switch"),
            row(DigitalInput, Some("%IX0.0"), "Duplicate address"),
            row(DigitalOutput, Some("%IX0.5"), "Wrong direction"),
        ];
        let built = build(&rows).expect("four channels are usable");
        assert!(built.text.contains("button start_button address=%IX0.0"));
        assert!(built.text.contains("switch stop_nc address=%IX0.1 nc=true"));
        assert!(
            built.plant.operator_defaults().bool_at("%IX0.1"),
            "an NC stop rests TRUE"
        );
        assert!(built.text.contains("lamp motor_contactor address=%QX0.0"));
        assert!(
            built.text.contains("lamp motor_contactor_2 address=%QX0.1"),
            "{}",
            built.text
        );
        let why: Vec<_> = built.gaps.iter().map(|g| g.signal.as_str()).collect();
        assert_eq!(
            why,
            [
                "Level",
                "Door switch",
                "Duplicate address",
                "Wrong direction"
            ]
        );
        assert_eq!(built.plant.block_names().len(), 4);
    }

    #[test]
    fn nothing_usable_is_an_error_with_the_gaps() {
        let rows = vec![
            row(AnalogInput, Some("%IW64"), "Level"),
            row(DigitalInput, Some("%IX0.0"), ""),
        ];
        let gaps = build(&rows)
            .err()
            .expect("no digital channel with a signal");
        assert_eq!(gaps.len(), 1);
        assert!(gaps[0].reason.contains("analog"));
    }
}
