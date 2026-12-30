//! The 24 V budget of a PLC station, from the I/O rows of the project: how much current the CPU, the
//! cards and the field devices draw, which power supply and which branch breakers carry it, and what
//! that costs in heat at the supply. All figures are planning estimates (per-channel constants below),
//! not maker values: a kit's module rows may later replace them with data sheet values.
//!
//! Branches follow the cabinets the PLC kit draws: each station has its own three, the CPU or
//! interface module and card supplies (`+24V.PLC`), the inputs and analog (`+24V.IN`) and the
//! outputs (`+24V.OUT`). One power supply carries all of them. Where there is an unnamed station
//! (the CPU's own cabinet), a named station is a remote I/O node with an interface module;
//! where every station is named, each has its own CPU.

use crate::io::IoRow;
use crate::layout::ChannelType;

/// CPU draw in A (S7-1511 class, the figure the kit's module row reads from a data sheet).
pub const CPU_A: f64 = 0.7;
/// Draw of a remote node's interface module in A (planning value).
pub const INTERFACE_A: f64 = 0.4;
/// Backplane draw of one card in A (planning value).
pub const CARD_A: f64 = 0.05;
/// Standard power supply sizes in A.
pub const PSU_SIZES: [u32; 3] = [5, 10, 20];
/// Standard branch breaker sizes in A.
pub const BREAKER_SIZES: [u32; 4] = [2, 4, 6, 10];

/// Field current of one drawn channel in A (planning value): sensor supply, coil or lamp, transmitter.
pub fn channel_amps(kind: ChannelType) -> f64 {
    match kind {
        ChannelType::DigitalInput => 0.01,
        ChannelType::DigitalOutput => 0.13,
        ChannelType::RelayOutput => 0.03,
        ChannelType::AnalogInput => 0.025,
        ChannelType::AnalogOutput => 0.0,
    }
}

/// Field current of one row: an output is judged by what it drives, told by the letter of the
/// device's tag (IEC 81346): a relay or contactor coil `-K` 30 mA, a lamp `-P` or `-H` 20 mA,
/// anything else (a valve) the full output figure.
fn row_amps(row: &IoRow) -> f64 {
    if row.kind == ChannelType::DigitalOutput
        && let Some((tag, _)) = row.connected.first()
    {
        let device = tag.rsplit('-').next().unwrap_or("");
        match device.chars().next() {
            Some('K') => return 0.03,
            Some('P' | 'H') => return 0.02,
            _ => {}
        }
    }
    channel_amps(row.kind)
}

/// One branch of the budget.
#[derive(Debug, Clone, PartialEq)]
pub struct Branch {
    /// The station the branch feeds; empty for the unnamed one.
    pub station: String,
    pub name: &'static str,
    pub what: &'static str,
    /// Estimated load with the margin, A.
    pub load_a: f64,
    /// Smallest standard breaker that carries it; `None` when even the largest does not.
    pub breaker_a: Option<u32>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Budget {
    pub stations: usize,
    pub cards: usize,
    pub drawn_channels: usize,
    pub spare_channels: usize,
    pub branches: Vec<Branch>,
    /// Sum of the branches with the margin, A.
    pub total_a: f64,
    /// Smallest standard supply that carries it; `None` when even the largest does not.
    pub psu_a: Option<u32>,
    pub margin_percent: f64,
}

/// The budget of every station of the project's I/O rows.
pub fn budget(rows: &[IoRow], margin_percent: f64) -> Budget {
    let k = 1.0 + margin_percent / 100.0;
    let round = |a: f64| (a * k * 100.0).round() / 100.0;
    let mut stations: Vec<&str> = rows.iter().map(|r| r.station.as_str()).collect();
    stations.sort_unstable();
    stations.dedup();
    let mut cards: Vec<_> = rows.iter().map(|r| r.card).collect();
    cards.sort_unstable();
    cards.dedup();
    let drawn = rows.iter().filter(|r| !r.spare).count();
    let spare = rows.len() - drawn;
    let has_cabinet = stations.first() == Some(&"");
    let mut branches = Vec::new();
    let mut raw = 0.0;
    for &station in &stations {
        let mine = || rows.iter().filter(move |r| r.station == station);
        let mut own: Vec<_> = mine().map(|r| r.card).collect();
        own.sort_unstable();
        own.dedup();
        let head = if has_cabinet && !station.is_empty() {
            INTERFACE_A
        } else {
            CPU_A
        };
        let supply = head + own.len() as f64 * CARD_A;
        let sum = |out: bool| -> f64 {
            mine()
                .filter(|r| !r.spare)
                .filter(|r| {
                    matches!(
                        r.kind,
                        ChannelType::DigitalOutput | ChannelType::RelayOutput
                    ) == out
                })
                .map(row_amps)
                .sum()
        };
        let (inputs, outputs) = (sum(false), sum(true));
        raw += supply + inputs + outputs;
        let make = |name, what, a: f64| {
            let load = round(a);
            Branch {
                station: station.to_owned(),
                name,
                what,
                load_a: load,
                breaker_a: BREAKER_SIZES.into_iter().find(|b| f64::from(*b) >= load),
            }
        };
        branches.push(make("+24V.PLC", "CPU and card supplies", supply));
        branches.push(make("+24V.IN", "inputs and analog", inputs));
        branches.push(make("+24V.OUT", "outputs", outputs));
    }
    let total_a = round(raw);
    Budget {
        stations: stations.len(),
        cards: cards.len(),
        drawn_channels: drawn,
        spare_channels: spare,
        branches,
        total_a,
        psu_a: PSU_SIZES.into_iter().find(|a| f64::from(*a) >= total_a),
        margin_percent,
    }
}

impl Budget {
    /// The report, in plain words.
    pub fn report(&self) -> String {
        if self.cards == 0 {
            return "The open project has no PLC cards, so there is no 24 V budget to check."
                .into();
        }
        let mut out = vec![format!(
            "24 V budget (estimate, {:.0} % margin): {} station{}, {} card{}, {} drawn and {} spare channels.",
            self.margin_percent,
            self.stations,
            if self.stations == 1 { "" } else { "s" },
            self.cards,
            if self.cards == 1 { "" } else { "s" },
            self.drawn_channels,
            self.spare_channels
        )];
        let mut station = None;
        for b in &self.branches {
            if self.stations > 1 && station != Some(&b.station) {
                station = Some(&b.station);
                out.push(if b.station.is_empty() {
                    "Cabinet of the CPU:".to_owned()
                } else {
                    format!("Station {}:", b.station)
                });
            }
            out.push(match b.breaker_a {
                Some(a) => format!("  {} ({}): about {:.2} A, breaker {a} A", b.name, b.what, b.load_a),
                None => format!(
                    "  {} ({}): about {:.2} A, more than the largest planning breaker ({} A): split it",
                    b.name,
                    b.what,
                    b.load_a,
                    BREAKER_SIZES[BREAKER_SIZES.len() - 1]
                ),
            });
        }
        out.push(match self.psu_a {
            Some(a) => format!("  Total about {:.2} A: a {a} A power supply carries it.", self.total_a),
            None => format!(
                "  Total about {:.2} A: more than the largest planning supply ({} A): split the plant into stations.",
                self.total_a,
                PSU_SIZES[PSU_SIZES.len() - 1]
            ),
        });
        out.push(
            "Per-channel currents are planning values (inputs 10 mA, valve outputs 130 mA, relay coils 30 mA, lamps 20 mA, transmitters 25 mA, CPU 0.7 A, interface module 0.4 A, cards 50 mA). Replace them with the data sheet values of your modules."
                .into(),
        );
        out.join("\n")
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use novo_core::DeviceId;

    fn row(card: u64, kind: ChannelType, spare: bool) -> IoRow {
        IoRow {
            station: String::new(),
            station_title: "PLC".into(),
            address: None,
            kind,
            card: DeviceId::from(card),
            card_tag: format!("-A{card}"),
            slot: None,
            safe: false,
            channel: 0,
            pin: String::new(),
            signal: String::new(),
            connected: Vec::new(),
            terminals: Vec::new(),
            drawn_at: None,
            spare,
        }
    }

    #[test]
    fn a_hand_calculated_station() {
        // one station, two cards; 10 inputs, 4 outputs, 2 analog in, 3 spares; 25 % margin
        let mut rows = Vec::new();
        for _ in 0..10 {
            rows.push(row(1, ChannelType::DigitalInput, false));
        }
        for _ in 0..4 {
            rows.push(row(2, ChannelType::DigitalOutput, false));
        }
        for _ in 0..2 {
            rows.push(row(1, ChannelType::AnalogInput, false));
        }
        for _ in 0..3 {
            rows.push(row(2, ChannelType::DigitalOutput, true));
        }
        let b = budget(&rows, 25.0);
        // CPU 0.7 + 2 cards x 0.05 = 0.8 A, x 1.25 = 1.00 A
        assert_eq!(b.branches[0].load_a, 1.0);
        // inputs 10 x 0.01 + 2 x 0.025 = 0.15 A, x 1.25 = 0.1875 -> 0.19 A
        assert_eq!(b.branches[1].load_a, 0.19);
        // outputs 4 x 0.13 = 0.52 A, x 1.25 = 0.65 A
        assert_eq!(b.branches[2].load_a, 0.65);
        assert_eq!(b.branches[2].breaker_a, Some(2));
        // total 0.8 + 0.15 + 0.52 = 1.47 A, x 1.25 = 1.8375 -> 1.84 A: 5 A supply
        assert_eq!(b.total_a, 1.84);
        assert_eq!(b.psu_a, Some(5));
        assert_eq!((b.drawn_channels, b.spare_channels, b.cards), (16, 3, 2));
    }

    #[test]
    fn a_branch_over_the_largest_breaker_says_so() {
        let rows: Vec<IoRow> = (0..90)
            .map(|_| row(1, ChannelType::DigitalOutput, false))
            .collect();
        let b = budget(&rows, 25.0);
        assert_eq!(b.branches[2].breaker_a, None);
        assert!(b.report().contains("split it"));
    }

    #[test]
    fn a_remote_node_has_its_own_branches_and_an_interface_module() {
        let mut rows = vec![row(1, ChannelType::DigitalOutput, false)];
        for card in [2, 3] {
            for _ in 0..40 {
                let mut r = row(card, ChannelType::DigitalOutput, false);
                r.station = "Infeed".into();
                r.connected = vec![("=PLC+RIO1-K1:A1".into(), DeviceId::from(9).into())];
                rows.push(r);
            }
        }
        let b = budget(&rows, 25.0);
        assert_eq!(b.branches.len(), 6);
        // the node: interface 0.4 + 2 cards 0.1 = 0.5 A, x 1.25 = 0.63 A
        assert_eq!(b.branches[3].load_a, 0.63);
        // 80 relay coils x 0.03 = 2.4 A, x 1.25 = 3 A: a 4 A breaker, not a 10 A problem
        assert_eq!(b.branches[5].load_a, 3.0);
        assert_eq!(b.branches[5].breaker_a, Some(4));
        assert!(b.report().contains("Station Infeed:"));
    }

    #[test]
    fn no_cards_no_budget() {
        assert!(budget(&[], 25.0).report().contains("no PLC cards"));
    }
}
