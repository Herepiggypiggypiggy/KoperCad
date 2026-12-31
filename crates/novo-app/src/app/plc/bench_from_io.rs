//! "From I/O list" in the test bench: cases written from the drawn PLC channels. The cases only
//! assert what holds for any sound program, so they are a starting point the user extends:
//! every output the program does not set at start is off after a cold start (an output that starts
//! on, such as a healthy lamp, needs its own case), and every digital input switched on and off
//! runs without a runtime fault.

use novo_plc::{ChannelType, IoRow};
use novo_sim::program::Address;

/// At most this many input cases; a big cabinet gets the first ones and a note.
const MAX_INPUT_CASES: usize = 60;

/// The script for `rows`, or why there is nothing to write.
pub(super) fn script(rows: &[IoRow]) -> Result<String, String> {
    let mut outputs: Vec<(String, bool)> = Vec::new();
    let mut inputs: Vec<(String, String)> = Vec::new();
    for row in rows {
        if row.spare || row.drawn_at.is_none() {
            continue;
        }
        let Some(address) = row.address.as_deref().and_then(Address::parse) else {
            continue;
        };
        let label = if row.signal.is_empty() {
            format!("{} channel {}", row.card_tag, row.channel)
        } else {
            row.signal.replace('"', "'")
        };
        match row.kind {
            ChannelType::DigitalOutput | ChannelType::RelayOutput => {
                outputs.push((address.to_string(), true));
            }
            ChannelType::AnalogOutput => outputs.push((address.to_string(), false)),
            ChannelType::DigitalInput => inputs.push((address.to_string(), label)),
            ChannelType::AnalogInput => {}
        }
    }
    if outputs.is_empty() && inputs.is_empty() {
        return Err(
            "No drawn PLC channel has an address a program can use, so there is nothing to test. Draw a PLC card and its channels first (Draw > Add PLC card)."
                .into(),
        );
    }
    let mut out = String::from(
        "(* Written from the I/O list. Starting points: extend them with the cases of your machine. *)\nPERIOD 10 ms\n",
    );
    if !outputs.is_empty() {
        out.push_str("TEST \"every output is off after a cold start\"\n    RUN 100 ms\n");
        for (addr, digital) in &outputs {
            let off = if *digital { "FALSE" } else { "0" };
            out.push_str(&format!("    EXPECT {addr} = {off}\n"));
        }
        out.push_str("END_TEST\n");
    }
    for (addr, label) in inputs.iter().take(MAX_INPUT_CASES) {
        out.push_str(&format!(
            "TEST \"{label} switched on and off runs without a fault\"\n    SET {addr} = TRUE\n    RUN 50 ms\n    SET {addr} = FALSE\n    RUN 50 ms\nEND_TEST\n"
        ));
    }
    if inputs.len() > MAX_INPUT_CASES {
        out.push_str(&format!(
            "(* {} more inputs have no case here. *)\n",
            inputs.len() - MAX_INPUT_CASES
        ));
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use novo_core::{AnyId, DeviceId, SymbolId};
    use novo_sim::program::Suite;

    fn row(addr: &str, kind: ChannelType, signal: &str, spare: bool) -> IoRow {
        IoRow {
            station: String::new(),
            station_title: "PLC".into(),
            address: Some(addr.to_owned()),
            kind,
            card: DeviceId(1),
            card_tag: "-A1".into(),
            slot: None,
            channel: 0,
            pin: "0".into(),
            signal: signal.into(),
            connected: Vec::new(),
            terminals: Vec::new(),
            drawn_at: (!spare).then(|| ("1.1".to_owned(), AnyId::Symbol(SymbolId(1)))),
            spare,
            safe: false,
        }
    }

    #[test]
    fn cases_are_written_per_input_and_one_for_the_outputs_and_the_script_reads() {
        let rows = vec![
            row("%IX0.0", ChannelType::DigitalInput, "Start", false),
            row("%IX0.1", ChannelType::DigitalInput, "Spare", true),
            row("%QX0.0", ChannelType::DigitalOutput, "Motor", false),
            row("%QW2", ChannelType::AnalogOutput, "Speed", false),
        ];
        let text = script(&rows).unwrap();
        assert!(text.contains("EXPECT %QX0.0 = FALSE"));
        assert!(text.contains("EXPECT %QW2 = 0"));
        assert!(text.contains("TEST \"Start switched on and off runs without a fault\""));
        assert!(!text.contains("%IX0.1"));
        let suite = Suite::parse(&text).unwrap();
        assert_eq!(suite.cases.len(), 2);
    }

    #[test]
    fn a_cabinet_without_channels_says_what_to_do() {
        assert!(script(&[]).unwrap_err().contains("Add PLC card"));
    }
}
