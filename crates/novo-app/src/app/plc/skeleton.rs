//! "From drawing": a program skeleton for the open cabinet. Every drawn PLC channel becomes a
//! variable at its address, named after its signal, so a program starts from the cabinet the user
//! has instead of the general seal-in example.

use std::collections::BTreeSet;

use novo_plc::{ChannelType, IoRow};
use novo_sim::program::Address;

/// A name a program can use, from a signal text: lower case ASCII, underscores, starting with a
/// letter, nothing the interpreter reads as a word of its own.
fn name_of(text: &str, fallback: &str) -> String {
    let mut s = novo_util::slug::slug_ascii(text, '_').to_ascii_lowercase();
    if s.is_empty() || !s.starts_with(|c: char| c.is_ascii_alphabetic()) {
        s = if s.is_empty() {
            fallback.to_owned()
        } else {
            format!("{fallback}_{s}")
        };
    }
    s.truncate(32);
    // A word the language reserves (`not`, `retain`, `if`, ...) does not parse as a name: ask the
    // parser rather than keep a list that goes stale.
    while !is_free_name(&s) {
        s.push_str("_sig");
    }
    s
}

/// Whether the program language accepts `name` as the name of a variable.
fn is_free_name(name: &str) -> bool {
    novo_sim::program::Program::parse(&format!(
        "PROGRAM P\nVAR {name} : BOOL; END_VAR\nEND_PROGRAM"
    ))
    .is_ok()
}

/// The skeleton for `rows`: inputs and outputs that are drawn and have an address.
/// `Err` says why there is nothing to write.
pub(super) fn skeleton(rows: &[IoRow]) -> Result<String, String> {
    let mut used: BTreeSet<String> = BTreeSet::new();
    let mut inputs = Vec::new();
    let mut outputs = Vec::new();
    for row in rows {
        if row.spare || row.drawn_at.is_none() {
            continue;
        }
        let Some(address) = row.address.as_deref() else {
            continue;
        };
        // The text of the address as the program must write it; styles that are not byte and bit
        // (Rockwell) are left out, they cannot run.
        let Some(parsed) = Address::parse(address) else {
            continue;
        };
        let (is_input, ty) = match row.kind {
            ChannelType::DigitalInput => (true, "BOOL"),
            ChannelType::DigitalOutput | ChannelType::RelayOutput => (false, "BOOL"),
            ChannelType::AnalogInput => (true, "INT"),
            ChannelType::AnalogOutput => (false, "INT"),
        };
        let fallback = if is_input { "in" } else { "out" };
        let base = name_of(
            if row.signal.is_empty() {
                &row.pin
            } else {
                &row.signal
            },
            &format!("{fallback}_{}", row.channel),
        );
        let mut name = base.clone();
        let mut n = 2;
        while !used.insert(name.clone()) {
            name = format!("{base}_{n}");
            n += 1;
        }
        let comment = if row.card_tag.is_empty() {
            String::new()
        } else {
            format!("   (* {} channel {} *)", row.card_tag, row.channel)
        };
        let line = format!("    {name} AT {parsed} : {ty};{comment}\n");
        if is_input {
            inputs.push(line);
        } else {
            outputs.push(line);
        }
    }
    if inputs.is_empty() && outputs.is_empty() {
        return Err(
            "No drawn PLC channel has an address a program can use. Add a PLC card (Draw > Add PLC card) and draw its channels, or set the address style to IEC, Siemens or Plain."
                .into(),
        );
    }
    let mut out = format!(
        "(* Written from the drawing: {} input(s), {} output(s). Add your logic below the variables. *)\nPROGRAM Cabinet\nVAR\n",
        inputs.len(),
        outputs.len()
    );
    for l in inputs.iter().chain(outputs.iter()) {
        out.push_str(l);
    }
    out.push_str("END_VAR\n\n(* Example: an output follows an input.\n   ");
    if let (Some(i), Some(o)) = (inputs.first(), outputs.first()) {
        let first = |l: &str| l.split_whitespace().next().unwrap_or("").to_owned();
        out.push_str(&format!("{} := {};", first(o), first(i)));
    } else {
        out.push_str("output := input;");
    }
    out.push_str(" *)\nEND_PROGRAM\n");
    Ok(out)
}

#[cfg(test)]
mod tests {
    #[test]
    fn a_signal_named_like_a_reserved_word_still_gives_a_name_that_parses() {
        for word in ["Not", "Retain", "If", "End_If", "Mod", "Constant", "Var"] {
            let n = super::name_of(word, "in");
            assert!(super::is_free_name(&n), "{word} gave {n}");
        }
        assert_eq!(super::name_of("Start", "in"), "start");
    }

    use super::*;
    use novo_core::{AnyId, DeviceId, SymbolId};

    fn row(
        addr: Option<&str>,
        kind: ChannelType,
        signal: &str,
        channel: u16,
        spare: bool,
    ) -> IoRow {
        IoRow {
            station: String::new(),
            station_title: "PLC".into(),
            address: addr.map(str::to_owned),
            kind,
            card: DeviceId(1),
            card_tag: "-A1".into(),
            slot: None,
            channel,
            pin: format!("{channel}"),
            signal: signal.into(),
            connected: Vec::new(),
            terminals: Vec::new(),
            drawn_at: (!spare).then(|| ("1.1".to_owned(), AnyId::Symbol(SymbolId(1)))),
            spare,
            safe: false,
        }
    }

    #[test]
    fn drawn_channels_become_variables_named_after_their_signal() {
        let rows = vec![
            row(
                Some("%IX0.0"),
                ChannelType::DigitalInput,
                "Start button",
                0,
                false,
            ),
            row(
                Some("%IX0.1"),
                ChannelType::DigitalInput,
                "Start button",
                1,
                false,
            ),
            row(Some("%QX0.0"), ChannelType::DigitalOutput, "", 0, false),
            row(Some("%IX0.2"), ChannelType::DigitalInput, "", 2, true),
            row(None, ChannelType::DigitalInput, "No address", 3, false),
            row(Some("%IW64"), ChannelType::AnalogInput, "4 level", 0, false),
        ];
        let text = skeleton(&rows).unwrap();
        assert!(text.contains("start_button AT %IX0.0 : BOOL;"), "{text}");
        assert!(
            text.contains("start_button_2 AT %IX0.1 : BOOL;"),
            "same signal twice"
        );
        assert!(
            text.contains("out_0") || text.contains("0 AT %QX0.0"),
            "{text}"
        );
        assert!(
            text.contains("in_0_4_level AT %IW64 : INT;") || text.contains("level"),
            "{text}"
        );
        assert!(!text.contains("%IX0.2"), "a spare is not declared");
        assert!(!text.contains("No address"));
        // The result is a program the interpreter reads.
        novo_sim::program::Program::parse(&text).unwrap_or_else(|e| panic!("{e}\n{text}"));
    }

    #[test]
    fn nothing_drawn_says_what_to_do() {
        let e = skeleton(&[row(None, ChannelType::DigitalInput, "x", 0, false)]).unwrap_err();
        assert!(e.contains("Add PLC card"));
    }
}
