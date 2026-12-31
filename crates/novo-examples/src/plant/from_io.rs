//! A training plant built from the project's I/O list.
//!
//! Every drawn digital input becomes a button you press (a selector, key switch, pull cord or emergency stop a switch that stays) and every digital or relay output a lamp, bound to
//! the channel's own address, so a program written against the drawing's I/O list can be tried before
//! there is a machine. Spare channels are skipped. What cannot be built is reported as a gap with the
//! row's station, card and signal, never dropped silently: analog channels (a `lag` or `servo` block
//! needs a gain, a time constant or a range that an I/O list does not hold, so they are written by
//! hand in the block lines), rows without an address, and addresses that are not in the `%IX0.0` / `I0.0` style.

use std::collections::{BTreeMap, BTreeSet};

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

/// What the drawing says about an input at rest (from the contact or relay wired to it).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DrawnRest {
    /// TRUE at rest: a normally closed contact, or the output of a safety relay that is healthy.
    pub closed: bool,
    /// A held signal (a relay's "ok") that the user drops, instead of a button that is pressed.
    pub latching: bool,
    /// Where it was read, for the list: `normally closed contact -S2`.
    pub why: String,
}

/// Where the rest state of an input came from.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RestSource {
    /// Read from the drawing.
    Drawing(String),
    /// Set by the user in the list.
    User,
    /// Guessed from the signal's name (`(NC)`).
    Name,
    /// Nothing known: treated as normally open.
    Unknown,
}

/// The rest state chosen for one input, shown to the user so a guess is never silent.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InputRest {
    pub address: String,
    pub signal: String,
    pub closed: bool,
    pub latching: bool,
    pub source: RestSource,
    /// The name says stop, emergency, safety, guard or interlock but the drawing gives no contact: check it.
    pub safety_unknown: bool,
}

/// The plant, the block text it was built from and the rows that were left out.
pub struct PlantFromIo {
    pub plant: Custom,
    pub text: String,
    pub gaps: Vec<Gap>,
    /// One entry per input channel taken over.
    pub rests: Vec<InputRest>,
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
    drawn: Option<DrawnRest>,
    spare: bool,
}

/// Builds a plant from the rows of the I/O list, every input normally open unless its name says `(NC)`.
/// Fails with the gaps when no channel at all could be used.
pub fn from_io_list(rows: &[IoRow]) -> Result<PlantFromIo, Vec<Gap>> {
    from_io_list_with(rows, &|_| None, &BTreeMap::new())
}

/// Like [`from_io_list`], with what the drawing says about each input (`drawn`) and the rest states the user set in
/// the list (`user`, by address). Order: the user, then the drawing, then the name.
pub fn from_io_list_with(
    rows: &[IoRow],
    drawn: &dyn Fn(&IoRow) -> Option<DrawnRest>,
    user: &BTreeMap<String, bool>,
) -> Result<PlantFromIo, Vec<Gap>> {
    let entries: Vec<Entry> = rows
        .iter()
        .map(|r| Entry {
            station: r.station.clone(),
            card_tag: r.card_tag.clone(),
            // A wired channel without a name still gets one: the device on it, else its channel number.
            signal: if r.signal.is_empty() && !r.spare {
                r.connected
                    .first()
                    .map_or_else(|| format!("channel {}", r.channel), |(tag, _)| tag.clone())
            } else {
                r.signal.clone()
            },
            address: r.address.clone(),
            kind: r.kind,
            drawn: drawn(r),
            spare: r.spare,
        })
        .collect();
    build(&entries, user)
}

fn says_safety(signal: &str) -> bool {
    let s = signal.to_lowercase();
    [
        "stop",
        "emergency",
        "e-stop",
        "safety",
        "guard",
        "interlock",
        "light curtain",
    ]
    .iter()
    .any(|w| s.contains(w))
}

fn says_nc(signal: &str) -> bool {
    // `nc` as a word of its own: `Stop (NC)` or `Door NC`, not `Sync start`.
    signal
        .to_lowercase()
        .split(|c: char| !c.is_ascii_alphanumeric())
        .any(|w| w == "nc")
}

fn build(rows: &[Entry], user: &BTreeMap<String, bool>) -> Result<PlantFromIo, Vec<Gap>> {
    let mut text = String::from(
        "# Built from the project's I/O list: inputs are buttons (selectors and emergency stops are switches), outputs are lamps.\n",
    );
    let mut gaps = Vec::new();
    let mut rests = Vec::new();
    let mut taken = BTreeSet::new();
    let mut seen = BTreeSet::new();
    let mut used = 0;
    for r in rows {
        if r.spare {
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
        let mut latching = false;
        if word == "button" {
            let (closed, source) = if let Some(&c) = user.get(&iec) {
                (c, RestSource::User)
            } else if let Some(d) = &r.drawn {
                latching = d.latching;
                (d.closed, RestSource::Drawing(d.why.clone()))
            } else if says_nc(&r.signal) {
                (true, RestSource::Name)
            } else {
                (false, RestSource::Unknown)
            };
            if user.contains_key(&iec)
                && let Some(d) = &r.drawn
            {
                latching = d.latching;
            }
            rests.push(InputRest {
                address: iec.clone(),
                signal: r.signal.clone(),
                closed,
                latching,
                safety_unknown: source == RestSource::Unknown && says_safety(&r.signal),
                source,
            });
            let kind = if latching { "switch" } else { "button" };
            if closed {
                text.push_str(&format!("{kind} {name} address={iec} nc=true\n"));
            } else {
                text.push_str(&format!("{kind} {name} address={iec}\n"));
            }
        } else {
            text.push_str(&format!("{word} {name} address={iec}\n"));
        }
        used += 1;
    }
    if used == 0 {
        return Err(gaps);
    }
    match Custom::parse(&text) {
        Ok(plant) => Ok(PlantFromIo {
            plant,
            text,
            gaps,
            rests,
        }),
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
            drawn: None,
            spare: signal.is_empty(),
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
        let built = build(&rows, &BTreeMap::new()).expect("four channels are usable");
        assert!(built.text.contains("button start_button address=%IX0.0"));
        assert!(built.text.contains("button stop_nc address=%IX0.1 nc=true"));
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

    fn with_drawn(signal: &str, address: &str, drawn: Option<DrawnRest>) -> Entry {
        let mut e = row(DigitalInput, Some(address), signal);
        e.drawn = drawn;
        e
    }

    #[test]
    fn a_stop_button_with_a_normally_closed_contact_rests_true_and_says_where_that_came_from() {
        let rows = vec![with_drawn(
            "Stop",
            "%IX0.1",
            Some(DrawnRest {
                closed: true,
                latching: false,
                why: "normally closed contact -S2".into(),
            }),
        )];
        let built = build(&rows, &BTreeMap::new()).unwrap();
        assert!(built.text.contains("button stop address=%IX0.1 nc=true"));
        let r = &built.rests[0];
        assert!(r.closed && !r.safety_unknown);
        assert_eq!(
            r.source,
            RestSource::Drawing("normally closed contact -S2".into())
        );
    }

    #[test]
    fn an_emergency_stop_ok_from_a_safety_relay_rests_true_as_a_held_signal() {
        let rows = vec![with_drawn(
            "Emergency stop ok",
            "%IX0.5",
            Some(DrawnRest {
                closed: true,
                latching: true,
                why: "safety relay -K1".into(),
            }),
        )];
        let built = build(&rows, &BTreeMap::new()).unwrap();
        assert!(
            built
                .text
                .contains("switch emergency_stop_ok address=%IX0.5 nc=true")
        );
        assert!(built.plant.operator_defaults().bool_at("%IX0.5"));
        assert!(!built.rests[0].safety_unknown);
    }

    #[test]
    fn an_input_with_no_known_contact_is_normally_open_and_a_safety_name_is_flagged() {
        let rows = vec![
            with_drawn("Start", "%IX0.0", None),
            with_drawn("Door guard", "%IX0.2", None),
        ];
        let built = build(&rows, &BTreeMap::new()).unwrap();
        assert_eq!(built.rests[0].source, RestSource::Unknown);
        assert!(
            !built.rests[0].safety_unknown,
            "a start button is not a safety signal"
        );
        assert!(
            built.rests[1].safety_unknown,
            "a guard with no known contact must be checked by hand"
        );
        assert!(!built.rests[1].closed);
    }

    #[test]
    fn the_rest_state_the_user_sets_beats_the_drawing() {
        let rows = vec![with_drawn(
            "Stop",
            "%IX0.1",
            Some(DrawnRest {
                closed: true,
                latching: false,
                why: "normally closed contact -S2".into(),
            }),
        )];
        let user = BTreeMap::from([("%IX0.1".to_owned(), false)]);
        let built = build(&rows, &user).unwrap();
        assert!(!built.rests[0].closed);
        assert_eq!(built.rests[0].source, RestSource::User);
        assert!(!built.text.contains("nc=true"));
    }

    #[test]
    fn nc_in_a_name_counts_only_as_a_word_of_its_own() {
        assert!(says_nc("Stop (NC)") && says_nc("door nc") && says_nc("NC stop"));
        assert!(!says_nc("Sync start") && !says_nc("Incoming supply ok") && !says_nc("Function"));
    }

    #[test]
    fn nothing_usable_is_an_error_with_the_gaps() {
        let rows = vec![
            row(AnalogInput, Some("%IW64"), "Level"),
            row(DigitalInput, Some("%IX0.0"), ""),
        ];
        let gaps = build(&rows, &BTreeMap::new())
            .err()
            .expect("no digital channel with a signal");
        assert_eq!(gaps.len(), 1);
        assert!(gaps[0].reason.contains("analog"));
    }

    /// A wired channel whose device has no description is still a signal, named after the device; only a
    /// spare channel is left out.
    #[test]
    fn a_wired_channel_without_a_name_is_not_a_spare() {
        let wired = Entry {
            signal: "-S1".into(),
            ..row(DigitalInput, Some("%IX0.0"), "-S1")
        };
        let built = build(&[wired], &BTreeMap::new()).unwrap();
        assert!(built.text.contains("s1"), "{}", built.text);
        let spare = row(DigitalInput, Some("%IX0.1"), "");
        assert!(build(&[spare], &BTreeMap::new()).is_err());
    }
}
