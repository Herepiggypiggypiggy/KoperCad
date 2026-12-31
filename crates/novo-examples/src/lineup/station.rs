//! The PLC station generator: a list of signal groups (what is wired to the controller) in, a
//! complete PLC cabinet out: incoming supply and 24 V, protected branches, the CPU, the I/O cards
//! sized from the signal counts and a spare share, every channel drawn to its field device, a
//! sized cabinet, parts and wires. Same path as the lineup: five spec files, parsed and built by
//! the generic example builder, so every gate that runs on examples runs on a generated station.
//!
//! Planning values throughout: card sizes, losses and the 24 V budget are estimates, and no
//! maker module is chosen (the kit's family libraries do that later).

use super::station_family::{StationFamily, StationModule};
use super::{
    Block, CableRow, Card, Draft, ExampleHead, LineupError, Part, SpecTexts, devices_text,
    drawing_text, example_text, num, wiring_text,
};

/// What a signal group is wired to: the channel type and the field device drawn on it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SignalKind {
    /// Digital input, a contact that closes when active (push button, limit switch, relay).
    DiNo,
    /// Digital input, a contact that opens when active (float, pressure or flow switch).
    DiNc,
    /// Digital output to a solenoid valve coil.
    DqValve,
    /// Digital output to a relay coil.
    DqRelay,
    /// Digital output to a signal lamp.
    DqLamp,
    /// Analog input from a 2-wire 4 to 20 mA transmitter.
    AiTransmitter,
    /// Analog output to terminals (the actuator is wired on site).
    AoTerminals,
}

impl SignalKind {
    /// The word the wizard table uses.
    pub fn word(self) -> &'static str {
        match self {
            SignalKind::DiNo => "di_no",
            SignalKind::DiNc => "di_nc",
            SignalKind::DqValve => "dq_valve",
            SignalKind::DqRelay => "dq_relay",
            SignalKind::DqLamp => "dq_lamp",
            SignalKind::AiTransmitter => "ai_transmitter",
            SignalKind::AoTerminals => "ao_terminals",
        }
    }

    pub fn from_word(word: &str) -> Option<SignalKind> {
        [
            SignalKind::DiNo,
            SignalKind::DiNc,
            SignalKind::DqValve,
            SignalKind::DqRelay,
            SignalKind::DqLamp,
            SignalKind::AiTransmitter,
            SignalKind::AoTerminals,
        ]
        .into_iter()
        .find(|k| k.word() == word)
    }

    fn family(self) -> Family {
        match self {
            SignalKind::DiNo | SignalKind::DiNc => Family::Di,
            SignalKind::DqValve | SignalKind::DqRelay | SignalKind::DqLamp => Family::Dq,
            SignalKind::AiTransmitter => Family::Ai,
            SignalKind::AoTerminals => Family::Ao,
        }
    }

    /// The device is out on the machine and gets its own cable from the cabinet's terminals.
    fn has_field_cable(self) -> bool {
        matches!(
            self,
            SignalKind::DiNo | SignalKind::DiNc | SignalKind::DqValve | SignalKind::AiTransmitter
        )
    }

    /// Estimated 24 V draw of one active signal in A (sensor supply, coil, lamp).
    fn amps(self) -> f64 {
        match self {
            SignalKind::DiNo | SignalKind::DiNc => 0.01,
            SignalKind::DqValve => 0.13,
            SignalKind::DqRelay => 0.03,
            SignalKind::DqLamp => 0.02,
            SignalKind::AiTransmitter => 0.025,
            SignalKind::AoTerminals => 0.0,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Family {
    Di,
    Dq,
    Ai,
    Ao,
}

impl Family {
    const ALL: [Family; 4] = [Family::Di, Family::Dq, Family::Ai, Family::Ao];

    fn code(self) -> &'static str {
        match self {
            Family::Di => "DI",
            Family::Dq => "DQ",
            Family::Ai => "AI",
            Family::Ao => "AO",
        }
    }

    fn title(self) -> &'static str {
        match self {
            Family::Di => "Digital inputs",
            Family::Dq => "Digital outputs",
            Family::Ai => "Analog inputs",
            Family::Ao => "Analog outputs",
        }
    }

    /// Channels a card of this family can have.
    fn sizes(self) -> &'static [u16] {
        match self {
            Family::Di | Family::Dq => &[8, 16, 32],
            Family::Ai => &[2, 4, 8],
            Family::Ao => &[2, 4],
        }
    }

    /// Channels of one page of channel drawings.
    fn per_page(self) -> usize {
        match self {
            Family::Di | Family::Dq | Family::Ao => 8,
            Family::Ai => 4,
        }
    }
}

/// `count` signals of one kind, named `name 1`, `name 2` (just `name` for one).
#[derive(Debug, Clone, PartialEq)]
pub struct SignalGroup {
    pub name: String,
    pub kind: SignalKind,
    pub count: usize,
    /// The remote I/O node these signals are wired at; empty for the main cabinet.
    pub node: String,
    /// The other end is drawn elsewhere (a feeder's run command or feedback): the channel goes
    /// to a continuation point of this name, with no field device of its own.
    pub link: Option<String>,
}

/// A whole station: the signals and how the cards are cut.
#[derive(Debug, Clone, PartialEq)]
pub struct PlcStation {
    pub id: String,
    pub name: String,
    pub description: String,
    /// The plant tag with its equals sign (`=PLC`).
    pub plant: String,
    pub short_circuit_ka: f64,
    pub groups: Vec<SignalGroup>,
    /// Spare channels to add per card family, in per cent of the signals.
    pub spare_percent: f64,
    /// Channels per card: digital input, digital output, analog input, analog output.
    pub di_per_card: u16,
    pub dq_per_card: u16,
    pub ai_per_card: u16,
    pub ao_per_card: u16,
    /// One-way length of the cable from the main cabinet to each remote node, m (planning value).
    pub remote_cable_m: f64,
    /// Real modules of a maker family; `None` draws planning cards.
    pub family: Option<StationFamily>,
    /// Give every output card its own protected 24 V branch, so one tripped breaker or one
    /// faulty load takes only that card's outputs down.
    pub output_groups: bool,
    /// Draw the signal pages card by card, with each card's spare channels on its page, instead
    /// of by signal type.
    pub pages_by_card: bool,
    /// Signals (by name) whose channel is drawn but not wired to the machine it is meant for:
    /// their pages say so.
    pub open: Vec<String>,
}

/// A station with the usual choices: 16 digital channels, 4 analog inputs, 2 analog outputs per
/// card and a fifth spare.
impl Default for PlcStation {
    fn default() -> Self {
        PlcStation {
            id: "plc-station".into(),
            name: "PLC station".into(),
            description: "PLC cabinet generated from a signal list: 400 V incoming switch, 24 V DC supply with protected branches, a CPU and the I/O cards the signals need, every channel drawn to its field device, a sized cabinet with heat and parts list. Card sizes, losses and the 24 V budget are planning values (estimate); no maker modules are chosen."
                .into(),
            plant: "=PLC".into(),
            short_circuit_ka: 10.0,
            groups: Vec::new(),
            spare_percent: 20.0,
            di_per_card: 16,
            dq_per_card: 8,
            ai_per_card: 4,
            ao_per_card: 2,
            remote_cable_m: 20.0,
            family: None,
            output_groups: false,
            pages_by_card: false,
            open: Vec::new(),
        }
    }
}

/// One card of the plan.
#[derive(Debug, Clone, PartialEq)]
pub struct PlannedStationCard {
    /// `A2`, `A3`...
    pub tag: String,
    /// `DI16`.
    pub layout: String,
    pub signals: usize,
    pub spares: usize,
    /// The maker module, when a family was picked.
    pub module: Option<StationModule>,
}

/// What the plan says, in numbers the wizard can report.
#[derive(Debug, Clone, PartialEq)]
pub struct StationPlan {
    pub cards: Vec<PlannedStationCard>,
    /// Estimated 24 V load in A, with the margin.
    pub load_a: f64,
    /// The power supply chosen, A.
    pub psu_a: u32,
    /// The three 24 V branches `(potential, estimated load A with margin, breaker A)`: CPU and
    /// card supplies, inputs and analog, outputs.
    pub branches: Vec<(String, f64, u32)>,
    /// The remote I/O nodes, in the order their first signal appears.
    pub remotes: Vec<RemotePlan>,
    pub notes: Vec<String>,
    /// The fieldbus to the remote nodes, as the drawing names it.
    pub bus: &'static str,
    /// One-way length of each fieldbus hop to the next node, m (planning value).
    pub bus_hop_m: f64,
}

/// A remote I/O node: its own enclosure with an interface module and cards, fed with 24 V and
/// the fieldbus from the main cabinet.
#[derive(Debug, Clone, PartialEq)]
pub struct RemotePlan {
    pub name: String,
    /// `+RIO1`.
    pub location: String,
    pub cards: Vec<PlannedStationCard>,
    pub branches: Vec<(String, f64, u32)>,
    /// Estimated 24 V load in A, with the margin; the main cabinet's breaker for the node.
    pub load_a: f64,
    pub breaker_a: u32,
    /// Cross-section of the 24 V supply cores and the estimated voltage drop over the cable.
    pub cable_mm2: f64,
    pub drop_v: f64,
}

/// One cabinet's share of the plan.
struct Unit {
    cards: Vec<PlannedStationCard>,
    branches: Vec<(String, f64, u32)>,
    /// Load without the margin, A.
    raw_a: f64,
    notes: Vec<String>,
}

/// Most remote nodes one station takes.
const MAX_NODES: usize = 4;

/// Largest 24 V drop accepted on the node supply cable (5 %).
const MAX_DROP_V: f64 = 1.2;

fn breaker_for(what: &str, amps: f64) -> Result<u32, LineupError> {
    [2u32, 4, 6, 10]
        .into_iter()
        .find(|a| f64::from(*a) >= amps)
        .ok_or_else(|| {
            LineupError(format!(
                "the {what} would carry about {amps:.1} A, more than the largest planning branch breaker (10 A); split the signals into stations"
            ))
        })
}

/// Copper cross-section and voltage drop of a two-core 24 V run of `length` m carrying `amps`
/// (copper 56 m/(ohm mm2), there and back).
fn supply_cable(length: f64, amps: f64) -> Result<(f64, f64), LineupError> {
    [1.5, 2.5, 4.0, 6.0]
        .into_iter()
        .map(|mm2: f64| (mm2, 2.0 * length * amps / (56.0 * mm2)))
        .find(|(_, du)| *du <= MAX_DROP_V)
        .ok_or_else(|| {
            LineupError(format!(
                "{length:.0} m of 24 V cable at {amps:.1} A drops more than {MAX_DROP_V} V even at 6 mm2; shorten the run or give the node its own supply"
            ))
        })
}

/// Planning part of a card: `(order, description, loss W)`.
fn card_part(family: Family, size: u16) -> (&'static str, &'static str, f64) {
    match (family, size) {
        (Family::Di, 8) => (
            "PLC-DI8-24VDC",
            "Digital input card, 8 channels, 24 V DC",
            1.5,
        ),
        (Family::Di, 16) => (
            "PLC-DI16-24VDC",
            "Digital input card, 16 channels, 24 V DC",
            2.0,
        ),
        (Family::Di, _) => (
            "PLC-DI32-24VDC",
            "Digital input card, 32 channels, 24 V DC",
            3.5,
        ),
        (Family::Dq, 8) => (
            "PLC-DQ8-24VDC",
            "Digital output card, 8 channels, 24 V DC, 0.5 A",
            3.0,
        ),
        (Family::Dq, 16) => (
            "PLC-DQ16-24VDC",
            "Digital output card, 16 channels, 24 V DC, 0.5 A",
            5.0,
        ),
        (Family::Dq, _) => (
            "PLC-DQ32-24VDC",
            "Digital output card, 32 channels, 24 V DC, 0.5 A",
            8.0,
        ),
        (Family::Ai, 2) => (
            "PLC-AI2-420MA",
            "Analog input card, 2 channels, 4 to 20 mA",
            1.5,
        ),
        (Family::Ai, 4) => (
            "PLC-AI4-420MA",
            "Analog input card, 4 channels, 4 to 20 mA",
            2.0,
        ),
        (Family::Ai, _) => (
            "PLC-AI8-420MA",
            "Analog input card, 8 channels, 4 to 20 mA",
            3.5,
        ),
        (Family::Ao, 2) => (
            "PLC-AO2-010V",
            "Analog output card, 2 channels, 0 to 10 V",
            2.0,
        ),
        (Family::Ao, _) => (
            "PLC-AO4-010V",
            "Analog output card, 4 channels, 0 to 10 V",
            3.0,
        ),
    }
}

/// Layout words as the card parts carry them (`DI16`); static so the shared `Card` can hold them.
fn layout_word(family: Family, size: u16) -> &'static str {
    match (family, size) {
        (Family::Di, 8) => "DI8",
        (Family::Di, 16) => "DI16",
        (Family::Di, _) => "DI32",
        (Family::Dq, 8) => "DQ8",
        (Family::Dq, 16) => "DQ16",
        (Family::Dq, _) => "DQ32",
        (Family::Ai, 2) => "AI2",
        (Family::Ai, 4) => "AI4",
        (Family::Ai, _) => "AI8",
        (Family::Ao, 2) => "AQ2",
        (Family::Ao, _) => "AQ4",
    }
}

/// Most signals one station takes (a planning limit: more fills the CPU page budget and the
/// cabinet; split the plant into stations).
const MAX_SIGNALS: usize = 256;

/// One signal with the channel it ended on.
struct Signal {
    name: String,
    kind: SignalKind,
    /// 0 for the main cabinet, else the remote node number.
    node: usize,
    link: Option<String>,
    /// Index of the card among the cards of its family, and the channel on it.
    card: usize,
    channel: usize,
}

impl PlcStation {
    /// The card a family has for `f` with at least `wanted` channels, else its largest.
    fn module_for(&self, f: Family, remote: bool) -> Option<(u16, &StationModule)> {
        let fam = self.family.as_ref()?;
        let list = if remote {
            &fam.remote_cards
        } else {
            &fam.cards
        };
        let wanted = self.size_of(f);
        let mut sizes: Vec<(u16, &StationModule)> = list
            .iter()
            .filter(|m| m.channels.len() > 2 && family_of(&m.channels).0 == f)
            .map(|m| (family_of(&m.channels).1, m))
            .filter(|(n, _)| f.sizes().contains(n))
            .collect();
        sizes.sort_by_key(|(n, _)| *n);
        sizes
            .iter()
            .find(|(n, _)| *n >= wanted)
            .or_else(|| sizes.last())
            .copied()
    }

    /// Channels of the card actually used for `f` in the CPU rack or a remote node.
    fn card_size(&self, f: Family, remote: bool) -> u16 {
        self.module_for(f, remote)
            .map_or_else(|| self.size_of(f), |(n, _)| n)
    }

    fn size_of(&self, family: Family) -> u16 {
        match family {
            Family::Di => self.di_per_card,
            Family::Dq => self.dq_per_card,
            Family::Ai => self.ai_per_card,
            Family::Ao => self.ao_per_card,
        }
    }

    /// Checks the input and says what is wrong in plain words.
    pub fn check(&self) -> Result<(), LineupError> {
        let total: usize = self.groups.iter().map(|g| g.count).sum();
        if total == 0 {
            return Err(LineupError(
                "a station needs at least one signal; add a group with a count".into(),
            ));
        }
        if total > MAX_SIGNALS {
            return Err(LineupError(format!(
                "{total} signals are more than one station takes ({MAX_SIGNALS}); split the plant into stations"
            )));
        }
        if let Some(i) = self.groups.iter().position(|g| g.name.trim().is_empty()) {
            return Err(LineupError(format!("row {} has no name", i + 1)));
        }
        for f in Family::ALL {
            let size = self.size_of(f);
            if !f.sizes().contains(&size) {
                let list: Vec<String> = f.sizes().iter().map(u16::to_string).collect();
                return Err(LineupError(format!(
                    "{} cards have {} channels, not {size}",
                    f.title().to_lowercase(),
                    list.join(", ")
                )));
            }
        }
        if self.nodes().len() > MAX_NODES {
            return Err(LineupError(format!(
                "a station takes at most {MAX_NODES} remote I/O nodes"
            )));
        }
        if !(1.0..=100.0).contains(&self.remote_cable_m) {
            return Err(LineupError(
                "the remote node cable is 1 to 100 m (the PROFINET copper limit)".into(),
            ));
        }
        if let Some(fam) = self.family.as_ref().filter(|f| f.coupler.is_none())
            && !self.nodes().is_empty()
        {
            return Err(LineupError(format!(
                "the {} library has no interface module for remote nodes; leave the node column empty",
                fam.name
            )));
        }
        if let Some(fam) = &self.family {
            for g in self.groups.iter().filter(|g| g.count > 0) {
                let remote = !g.node.trim().is_empty();
                if self.module_for(g.kind.family(), remote).is_none() {
                    return Err(LineupError(format!(
                        "{} has no {} module for this station; choose planning values",
                        fam.name,
                        g.kind.family().title().to_lowercase()
                    )));
                }
            }
        }
        if !(0.0..=100.0).contains(&self.spare_percent) {
            return Err(LineupError("spare channels are 0 to 100 per cent".into()));
        }
        Ok(())
    }

    /// The remote node names, in the order their first signal appears.
    fn nodes(&self) -> Vec<&str> {
        let mut out: Vec<&str> = Vec::new();
        for g in self.groups.iter().filter(|g| g.count > 0) {
            let n = g.node.trim();
            if !n.is_empty() && !out.contains(&n) {
                out.push(n);
            }
        }
        out
    }

    /// Signals in order of the groups, with the card and channel each one lands on, per cabinet
    /// and family. Numbering of equal names runs on across cabinets.
    fn signals(&self) -> Vec<Signal> {
        let nodes = self.nodes();
        let mut out = Vec::new();
        for node in 0..=nodes.len() {
            for f in Family::ALL {
                let size = usize::from(self.card_size(f, node > 0));
                let mut n = 0;
                for g in self.groups.iter().filter(|g| {
                    g.kind.family() == f
                        && node
                            == nodes
                                .iter()
                                .position(|x| *x == g.node.trim())
                                .map_or(0, |i| i + 1)
                }) {
                    for i in 0..g.count {
                        out.push(Signal {
                            name: if g.count > 1 {
                                format!("{} {}", g.name, i + 1)
                            } else {
                                g.name.clone()
                            },
                            kind: g.kind,
                            node,
                            link: g.link.clone(),
                            card: n / size,
                            channel: n % size,
                        });
                        n += 1;
                    }
                }
            }
        }
        out
    }

    /// Cards and branches of one cabinet. `head_a` is the draw of its CPU or interface module,
    /// `first` the number of its first card, `pots` the names of its three branches.
    fn unit(
        &self,
        signals: &[&Signal],
        head_a: f64,
        first: usize,
        pots: [&'static str; 3],
        remote: bool,
    ) -> Result<Unit, LineupError> {
        let mut cards = Vec::new();
        let mut notes = Vec::new();
        let mut index = first;
        let mut raw = head_a;
        let mut card_draw = 0.0;
        for f in Family::ALL {
            let module = self.module_for(f, remote).map(|(_, m)| m.clone());
            let size = usize::from(self.card_size(f, remote));
            let mine: Vec<&&Signal> = signals.iter().filter(|s| s.kind.family() == f).collect();
            if mine.is_empty() {
                continue;
            }
            let wanted = (mine.len() as f64 * (1.0 + self.spare_percent / 100.0)).ceil() as usize;
            let n_cards = wanted.div_ceil(size);
            for c in 0..n_cards {
                let used = mine.iter().filter(|s| s.card == c).count();
                cards.push(PlannedStationCard {
                    tag: format!("A{index}"),
                    layout: layout_word(f, size as u16).to_owned(),
                    signals: used,
                    spares: size - used,
                    module: module.clone(),
                });
                index += 1;
                // the maker's 24 V draw of the module, else a backplane estimate
                let draw = module.as_ref().and_then(|m| m.supply_a).unwrap_or(0.05);
                raw += draw;
                card_draw += draw;
            }
            let spare = n_cards * size - mine.len();
            notes.push(format!(
                "{}: {} signals on {} x {}{}, {} spare channels ({:.0} % asked)",
                f.title(),
                mine.len(),
                n_cards,
                f.code(),
                size,
                spare,
                self.spare_percent
            ));
            if let (Some(m), Some(fam)) = (&module, &self.family) {
                let asked = self.size_of(f);
                let why = if usize::from(asked) == size {
                    String::new()
                } else {
                    format!(" ({} has no {asked} channel module)", fam.name)
                };
                if let Some(last) = notes.last_mut() {
                    last.push_str(&format!(", module {}{why}", m.order));
                }
            }
        }
        if let Some(fam) = &self.family {
            let (max, what) = if remote {
                (fam.remote_cards_max, "a remote node")
            } else {
                (fam.rack_cards_max, "the CPU rack")
            };
            if let Some(max) = max.filter(|max| cards.len() > *max) {
                return Err(LineupError(format!(
                    "{what} of {} takes {max} signal modules, this list needs {}; use larger cards, a remote node or two stations",
                    fam.name,
                    cards.len()
                )));
            }
            let head = match &fam.coupler {
                Some(coupler) if remote => coupler,
                _ => &fam.cpu,
            };
            let draws: Option<f64> = cards
                .iter()
                .map(|c| c.module.as_ref().and_then(|m| m.backplane_a))
                .sum();
            if let (Some(out), Some(draw)) = (head.backplane_out_a, draws)
                && !cards.is_empty()
            {
                let estimated = head.currents_estimated
                    || cards
                        .iter()
                        .any(|c| c.module.as_ref().is_some_and(|m| m.currents_estimated));
                // an estimate may warn but never refuse a station
                if draw > out && !estimated {
                    return Err(LineupError(format!(
                        "the cards of {what} draw {draw:.2} A from the internal bus and {} gives {out:.2} A; use larger cards, a remote node or two stations",
                        head.order
                    )));
                }
                let mut note = format!("Internal bus of {}: {draw:.2} of {out:.2} A", head.order);
                if estimated {
                    note.push_str(" by planning values (estimate, not maker data)");
                    if draw > out {
                        note.push_str("; that is more than it gives, so check the maker's manual");
                    }
                }
                notes.push(note);
            } else if head.backplane_out_a.is_some() {
                let mut missing: Vec<&str> = cards
                    .iter()
                    .filter_map(|c| c.module.as_ref())
                    .filter(|m| m.backplane_a.is_none())
                    .map(|m| m.order.as_str())
                    .collect();
                missing.sort_unstable();
                missing.dedup();
                if !missing.is_empty() {
                    notes.push(format!(
                        "Internal bus of {what} not checked: no bus current for {}",
                        missing.join(", ")
                    ));
                }
            }
        }
        let mut no_loss: Vec<&str> = cards
            .iter()
            .filter_map(|c| c.module.as_ref())
            .filter(|m| m.loss_unknown)
            .map(|m| m.order.as_str())
            .collect();
        no_loss.sort_unstable();
        no_loss.dedup();
        if !no_loss.is_empty() {
            notes.push(format!(
                "No heat loss stated for {}; counted as 0 W",
                no_loss.join(", ")
            ));
        }
        let head_branch = head_a + card_draw;
        let branch_of = |out: bool| -> f64 {
            signals
                .iter()
                .filter(|s| (s.kind.family() == Family::Dq) == out)
                .map(|s| s.kind.amps())
                .sum()
        };
        let out_cards = cards
            .iter()
            .filter(|c| family_of(&c.layout).0 == Family::Dq)
            .count();
        let mut wanted = vec![
            (pots[0].to_owned(), head_branch),
            (pots[1].to_owned(), branch_of(false)),
        ];
        if self.output_groups && out_cards > 1 {
            for c in 0..out_cards {
                let amps = signals
                    .iter()
                    .filter(|s| s.kind.family() == Family::Dq && s.card == c)
                    .map(|s| s.kind.amps())
                    .sum();
                wanted.push((output_pot(pots[2], c), amps));
            }
        } else {
            wanted.push((pots[2].to_owned(), branch_of(true)));
        }
        let mut branches = Vec::new();
        for (pot, amps) in wanted {
            let with_margin = (amps * 1.25 * 100.0).round() / 100.0 + 0.0; // no "-0.0"
            let breaker = breaker_for(&format!("{pot} branch"), with_margin)?;
            branches.push((pot, with_margin, breaker));
        }
        raw += signals.iter().map(|s| s.kind.amps()).sum::<f64>();
        Ok(Unit {
            cards,
            branches,
            raw_a: raw,
            notes,
        })
    }

    /// The cards and the 24 V budget, without drawing anything.
    pub fn plan(&self) -> Result<StationPlan, LineupError> {
        self.check()?;
        let signals = self.signals();
        let of =
            |node: usize| -> Vec<&Signal> { signals.iter().filter(|s| s.node == node).collect() };
        // A1 is the CPU
        let cpu_a = self.family.as_ref().and_then(|f| f.cpu.supply_a);
        let main = self.unit(&of(0), cpu_a.unwrap_or(0.7), 2, pots(0), false)?;
        let mut notes = main.notes;
        let mut load = main.raw_a;
        let mut remotes = Vec::new();
        for (i, name) in self.nodes().into_iter().enumerate() {
            let k = i + 1;
            // A1 is the interface module (0.4 A, estimate)
            let head = self
                .family
                .as_ref()
                .and_then(|f| f.coupler.as_ref()?.supply_a);
            let unit = self.unit(&of(k), head.unwrap_or(0.4), 2, pots(k), true)?;
            load += unit.raw_a;
            let load_a = (unit.raw_a * 1.25 * 100.0).round() / 100.0;
            let carries = breaker_for(&format!("supply of remote node {name}"), load_a)?;
            // one size above the largest branch behind it, so a branch fault trips the branch
            let largest = unit.branches.iter().map(|b| b.2).max().unwrap_or(0);
            let above = [4u32, 6, 10].into_iter().find(|a| *a > largest);
            let breaker_a = carries.max(above.unwrap_or(carries));
            let (cable_mm2, drop_v) = supply_cable(self.remote_cable_m, load_a)?;
            notes.extend(unit.notes.iter().map(|n| format!("Node {name}: {n}")));
            notes.push(format!(
                "Node {name} (+RIO{k}): about {load_a:.1} A on a {breaker_a} A breaker; {cable_mm2} mm2 supply cable of {:.0} m drops about {drop_v:.2} V (estimate)",
                self.remote_cable_m
            ));
            remotes.push(RemotePlan {
                name: name.to_owned(),
                location: format!("+RIO{k}"),
                cards: unit.cards,
                branches: unit.branches,
                load_a,
                breaker_a,
                cable_mm2,
                drop_v,
            });
        }
        let load_a = (load * 1.25 * 100.0).round() / 100.0;
        let psu_a = [5u32, 10, 20]
            .into_iter()
            .find(|a| f64::from(*a) >= load_a)
            .ok_or_else(|| {
                LineupError(format!(
                    "the estimated 24 V load is {load_a:.1} A, more than the largest planning supply (20 A); split the plant into stations"
                ))
            })?;
        notes.push(format!(
            "24 V load about {load_a:.1} A with a quarter margin (estimate); {psu_a} A supply chosen"
        ));
        let list: Vec<String> = main
            .branches
            .iter()
            .map(|(p, a, b)| format!("{p} {a:.1} A on {b} A"))
            .collect();
        notes.push(format!("Branch breakers (estimate): {}", list.join(", ")));
        if !remotes.is_empty() {
            let list: Vec<String> = remotes
                .iter()
                .map(|r: &RemotePlan| {
                    format!(
                        "{} ({}) {:.1} A on {} A, {} mm2, {:.2} V drop",
                        r.name, r.location, r.load_a, r.breaker_a, r.cable_mm2, r.drop_v
                    )
                })
                .collect();
            notes.push(format!("Remote nodes (estimate): {}", list.join("; ")));
        }
        if let Some(fam) = &self.family {
            let coupler = match &fam.coupler {
                Some(c) if !remotes.is_empty() => format!(", interface module {}", c.order),
                _ => String::new(),
            };
            let from = if fam.cpu.currents_estimated {
                "24 V draw and losses are planning values (estimate, not maker data)"
            } else {
                "24 V draw and losses from the maker's data where stated"
            };
            notes.push(format!(
                "{}: CPU {}{coupler}; {from}",
                fam.name, fam.cpu.order
            ));
            if !fam.cpu.channels.is_empty() {
                notes.push(format!(
                    "The CPU's own {} channels are not used by the wizard",
                    fam.cpu.channels
                ));
            }
        }
        Ok(StationPlan {
            cards: main.cards,
            load_a,
            psu_a,
            branches: main.branches,
            remotes,
            notes,
            bus: self.family.as_ref().map_or("PROFINET", |f| f.bus),
            bus_hop_m: self.remote_cable_m,
        })
    }

    /// Generates the five spec files.
    pub fn generate(&self) -> Result<SpecTexts, LineupError> {
        let plan = self.plan()?;
        let signals = self.signals();
        let cab = format!("{}+CAB", self.plant);
        let mut s = Draft::new(self.plant.clone(), cab);
        for k in 0..=plan.remotes.len() {
            for pot in pots(k) {
                s.potential(pot, "dc_positive");
            }
        }
        for k in 1..=plan.remotes.len() {
            s.potential(source_pot(k), "dc_positive");
        }
        for (pot, ..) in plan
            .branches
            .iter()
            .chain(plan.remotes.iter().flat_map(|r| &r.branches))
            .filter(|(p, ..)| (0..=plan.remotes.len()).all(|k| !pots(k).contains(&p.as_str())))
        {
            s.potential(pot, "dc_positive");
        }
        for pot in ["BUS.A", "BUS.B", "BUS.SH", "ETH1", "ETH2"] {
            s.potential(pot, "signal");
        }
        articles(
            &mut s,
            &signals,
            &plan,
            self.family.is_some(),
            self.short_circuit_ka,
        );

        // incoming supply and the 24 V power supply
        let x0 = s.strip(0);
        if let Some(row) = s.strips.iter_mut().find(|(t, _)| *t == x0) {
            row.1 = 5;
        }
        s.strip_takes(&x0, 10.0);
        let page = s.page("Incoming supply and 24 V");
        s.blocks.push(Block {
            page,
            strip: x0,
            mm2: 10.0,
            protection_a: None,
        });
        s.device(
            s.tag("Q0"),
            "Main switch 40 A".into(),
            Part::Article("SD-3P-40A".into()),
        );
        s.device(
            s.tag("Q10"),
            "Control supply breaker".into(),
            Part::Article(super::control_breaker(self.short_circuit_ka).0.into()),
        );
        let psu = match plan.psu_a {
            5 => ("Phoenix Contact", "2904601"),
            10 => ("Generic", "GEN-PSU-24V10A"),
            _ => ("Generic", "GEN-PSU-24V20A"),
        };
        s.device(
            s.tag("G1"),
            format!("24 V DC power supply {} A", plan.psu_a),
            Part::Catalog(psu),
        );
        s.cable_parts.push((
            format!("{}-W0", self.plant),
            Part::Article("CABLE-5G10".into()),
        ));

        branches_page(&mut s, &plan.branches, 0);
        let card_tags = add_cards(&mut s, &plan.cards, "");
        cpu_page(&mut s, &plan, self.family.is_some());
        let family = self.family.as_ref();
        card_supplies(&mut s, &plan.cards, &card_tags, &plan.branches, 0, family);
        let cpu = match &self.family {
            Some(f) => Part::Named(f.cpu.maker.clone(), f.cpu.order.clone()),
            None => Part::Article("PLC-CPU-24VDC".into()),
        };
        s.device_with(
            s.tag("A1"),
            "PLC CPU".into(),
            cpu,
            &[("rail.keep_order", "yes")],
        );

        let mut counters = Counters::default();
        let pages = if self.pages_by_card {
            draw_cards
        } else {
            draw_signals
        };
        pages(
            &mut s,
            &signals,
            0,
            &plan.cards,
            &card_tags,
            &mut counters,
            &self.open,
        );
        lamps_on_the_door(&mut s);

        let main_location = s.cur.clone();
        for (i, r) in plan.remotes.iter().enumerate() {
            let k = i + 1;
            s.cur = main_location.clone();
            node_supply(&mut s, r, k, self.remote_cable_m);
            s.cur = format!("{}{}", self.plant, r.location);
            let coupler = self.family.as_ref().and_then(|f| f.coupler.as_ref());
            node_interface(&mut s, &plan, k, coupler);
            branches_page(&mut s, &r.branches, k);
            let card_tags = add_cards(&mut s, &r.cards, &r.name);
            card_supplies(&mut s, &r.cards, &card_tags, &r.branches, k, family);
            pages(
                &mut s,
                &signals,
                k,
                &r.cards,
                &card_tags,
                &mut counters,
                &self.open,
            );
            lamps_on_the_door(&mut s);
        }
        s.cur = main_location;
        address_remotes(&mut s.cards);
        if !plan.remotes.is_empty() {
            // The nodes are I/O of the CPU: renumbering and the checks must know it.
            s.properties
                .push((novo_plc::card::ONE_CPU.into(), "yes".into()));
            topology_page(&mut s, &plan);
        }

        let description = match &self.family {
            Some(f) => format!(
                "PLC cabinet generated from a signal list with {} modules: 400 V incoming switch, 24 V DC supply with protected branches, every channel drawn to its field device, a sized cabinet with heat and parts list. The 24 V budget and cables are planning values (estimate); check the module choice against the maker's manual.",
                f.name
            ),
            None => self.description.clone(),
        };
        let head = ExampleHead {
            id: &self.id,
            name: &self.name,
            description: &description,
            plant: &self.plant,
            cabinet_loc: "+CAB",
            supply_v: 400.0,
            short_circuit_ka: self.short_circuit_ka,
        };
        let mut sections = String::new();
        for r in &plan.remotes {
            sections.push_str(&format!(
                "\n[[section]]\nlocation = {}\ndescription = {}\nstandalone = true\nauto_entries = true\n",
                super::q(&r.location),
                super::q(&format!("Remote I/O node {}", r.name)),
            ));
        }
        Ok(SpecTexts {
            example: example_text(&s, &head),
            devices: devices_text(&s),
            drawing: drawing_text(&s),
            wiring: wiring_text(&s),
            cabinet: format!(
                "free_space = {}\nduct_allowance = {}\nambient_max_c = {}\ninside_max_c = {}\nfront_clearance_mm = {}\nauto_entries = true\n",
                num(0.25),
                num(0.2),
                num(35.0),
                num(40.0),
                num(1000.0)
            ) + &sections,
        })
    }

    /// Generates and parses in one step.
    pub fn build_spec(&self) -> Result<crate::spec::Spec, LineupError> {
        self.generate()?
            .parse()
            .map_err(|e| LineupError(format!("generated spec does not parse: {e}")))
    }
}

fn family_of(layout: &str) -> (Family, u16) {
    let size: u16 = layout[2..].parse().unwrap_or(0);
    let family = match &layout[..2] {
        "DI" => Family::Di,
        "DQ" => Family::Dq,
        "AI" => Family::Ai,
        _ => Family::Ao,
    };
    (family, size)
}

/// Tag counters per device letter so `Y1`, `Y2`... run on across the groups.
#[derive(Default)]
struct Counters {
    b: usize,
    y: usize,
    k: usize,
    h: usize,
    /// Field cables drawn so far.
    w: usize,
}

impl Counters {
    fn next(&mut self, letter: char) -> usize {
        let c = match letter {
            'B' => &mut self.b,
            'Y' => &mut self.y,
            'K' => &mut self.k,
            _ => &mut self.h,
        };
        *c += 1;
        *c
    }
}

fn articles(
    s: &mut Draft,
    signals: &[Signal],
    plan: &StationPlan,
    maker_modules: bool,
    supply_ka: f64,
) {
    s.article(
        "SD-3P-40A",
        "Switch-disconnector 3 pole, 40 A, lockable handle",
        (54.0, 90.0, 70.0),
        6.0,
        &[
            ("max_ambient_c", 60.0),
            ("poles", 3.0),
            ("rated_current_a", 40.0),
        ],
    );
    s.article(
        super::control_breaker(supply_ka).0,
        &super::control_breaker(supply_ka).1,
        (36.0, 90.0, 70.0),
        3.0,
        &[
            ("max_ambient_c", 60.0),
            ("poles", 2.0),
            ("rated_current_a", 6.0),
        ],
    );
    s.article(
        "CABLE-5G10",
        "Power cable 5G10 mm\u{b2}",
        (0.0, 0.0, 0.0),
        0.0,
        &[],
    );
    if !maker_modules {
        s.article(
            "PLC-CPU-24VDC",
            "PLC CPU 24 V DC, Ethernet, serial fieldbus",
            (45.0, 100.0, 75.0),
            6.0,
            &[("max_ambient_c", 60.0)],
        );
    }
    if !plan.remotes.is_empty() {
        if !maker_modules {
            s.article(
                "PLC-IM-PN",
                &format!(
                    "{} interface module for a remote I/O node, 2 ports",
                    plan.bus
                ),
                (50.0, 117.0, 75.0),
                4.0,
                &[("max_ambient_c", 60.0)],
            );
        }
        s.article(
            bus_article(plan.bus),
            &format!("Industrial Ethernet cable, shielded, for {}", plan.bus),
            (0.0, 0.0, 0.0),
            0.0,
            &[],
        );
        let mut sizes: Vec<f64> = plan.remotes.iter().map(|r| r.cable_mm2).collect();
        sizes.sort_by(f64::total_cmp);
        sizes.dedup();
        for mm2 in sizes {
            s.article(
                &format!("CABLE-3G{mm2}"),
                &format!("Control cable 3G{mm2} mm\u{b2}"),
                (0.0, 0.0, 0.0),
                0.0,
                &[],
            );
        }
    }
    let used: Vec<u32> = plan
        .branches
        .iter()
        .chain(plan.remotes.iter().flat_map(|r| &r.branches))
        .map(|(_, _, b)| *b)
        .chain(plan.remotes.iter().map(|r| r.breaker_a))
        .collect();
    for amps in [2u32, 4, 6, 10] {
        if used.contains(&amps) {
            s.article(
                &format!("MCB-1P-C{amps}-DC"),
                &format!("Miniature circuit breaker 1 pole, C {amps} A, 24 V DC"),
                (18.0, 90.0, 70.0),
                1.0,
                &[
                    ("max_ambient_c", 60.0),
                    ("poles", 1.0),
                    ("rated_current_a", f64::from(amps)),
                ],
            );
        }
    }
    if signals.iter().any(|g| g.kind.has_field_cable()) {
        s.article(
            FIELD_CABLE,
            "Control cable 2x0.75 mm\u{b2}",
            (0.0, 0.0, 0.0),
            0.0,
            &[],
        );
    }
    let mut seen: Vec<&'static str> = Vec::new();
    // A linked signal's device is drawn (and listed) on the other side.
    for sig in signals.iter().filter(|g| g.link.is_none()) {
        if let Some((id, desc, loss)) = field_article(sig.kind, &sig.name)
            && !seen.contains(&id)
        {
            seen.push(id);
            s.article(
                id,
                desc,
                (30.0, 30.0, 60.0),
                loss,
                &[("max_ambient_c", 60.0)],
            );
        }
    }
}

/// Whether the contact is worked by hand, by what the signal is called.
fn is_push_button(name: &str) -> bool {
    let name = name.to_lowercase();
    name.contains("button") || name.contains("knop")
}

/// Whether the signal reads like a guard or a stop.
fn is_guard(name: &str) -> bool {
    let name = name.to_lowercase();
    ["guard", "stop", "emergency", "nood"]
        .iter()
        .any(|w| name.contains(w))
}

const NOT_SAFETY: &str =
    "A guard or stop contact on a standard PLC input is not a safety function.";

/// Whether an opening contact is a float switch: only when the signal says so. A guard, a stop
/// or a door contact is a plain contact.
fn is_float(name: &str) -> bool {
    name.to_lowercase().contains("float")
}

/// The planning article of a field device, `None` when the group has none (analog output).
fn field_article(kind: SignalKind, name: &str) -> Option<(&'static str, &'static str, f64)> {
    Some(match kind {
        SignalKind::DiNo => (
            "SWITCH-NO-1",
            "Switch contact, 1 NO (limit switch, push button or relay contact)",
            0.0,
        ),
        SignalKind::DiNc if is_float(name) => {
            ("FLOAT-NC-10M", "Float switch, 1 NC, 10 m cable", 0.0)
        }
        SignalKind::DiNc => (
            "SWITCH-NC-1",
            "Switch contact, 1 NC (guard, door, stop or limit contact)",
            0.0,
        ),
        SignalKind::DqValve => (
            "VALVE-SOLENOID-24V",
            "Solenoid valve coil 24 V DC, 3 W",
            0.5,
        ),
        SignalKind::DqRelay => ("RELAY-COIL-24V", "Interface relay coil 24 V DC", 0.5),
        SignalKind::DqLamp => ("LAMP-22MM-RED-24V", "Signal lamp 22 mm, red, 24 V DC", 0.5),
        SignalKind::AiTransmitter => (
            "TRANSMITTER-420MA",
            "Process transmitter 4 to 20 mA, 2 wire, 24 V DC",
            0.0,
        ),
        SignalKind::AoTerminals => return None,
    })
}

/// The signal lamps of the current cabinet go on its door; the sensors, valves and relays of the
/// same letters stay where they are.
fn lamps_on_the_door(s: &mut Draft) {
    let lamp = format!("{}-H", s.cur);
    for d in s.devices.iter_mut().filter(|d| d.tag.starts_with(&lamp)) {
        if !d.text_props.iter().any(|(k, _)| *k == "mounting_site") {
            d.text_props.push(("mounting_site", "door"));
        }
    }
}

/// The names of the three 24 V branches of cabinet `node` (0 is the main cabinet).
fn pots(node: usize) -> [&'static str; 3] {
    match node {
        0 => ["+24V.PLC", "+24V.IN", "+24V.OUT"],
        1 => ["+24V.PLC.R1", "+24V.IN.R1", "+24V.OUT.R1"],
        2 => ["+24V.PLC.R2", "+24V.IN.R2", "+24V.OUT.R2"],
        3 => ["+24V.PLC.R3", "+24V.IN.R3", "+24V.OUT.R3"],
        _ => ["+24V.PLC.R4", "+24V.IN.R4", "+24V.OUT.R4"],
    }
}

/// The 24 V feed a cabinet's branches are tapped from.
fn source_pot(node: usize) -> &'static str {
    ["+24V", "+24V.RIO1", "+24V.RIO2", "+24V.RIO3", "+24V.RIO4"][node.min(4)]
}

/// The 24 V branches of a cabinet: head (CPU or interface module), inputs and analog, then the
/// outputs, as one branch or one per output card; six to a page.
fn branches_page(s: &mut Draft, branches: &[(String, f64, u32)], node: usize) {
    let head = if node == 0 { "CPU" } else { "interface module" };
    let title = if node == 0 {
        "24 V branches for the PLC"
    } else {
        "24 V branches of the remote node"
    };
    for (pi, chunk) in branches.chunks(6).enumerate() {
        let page = if pi == 0 {
            s.page(title)
        } else {
            s.page(&format!("{title} {}", pi + 1))
        };
        for (j, (pot, _, breaker)) in chunk.iter().enumerate() {
            let i = pi * 6 + j;
            let desc = match i {
                0 => head.to_owned(),
                1 => "inputs and analog".to_owned(),
                _ if branches.len() == 3 => "outputs".to_owned(),
                _ => format!("outputs of card {}", i - 1),
            };
            let x = 40.0 + 24.0 * j as f64;
            let f = s.feed(&page, source_pot(node), (x, 24.0), false);
            let q = s.sym(
                &page,
                "iec/protection/mcb_1p",
                (x, 52.0),
                s.tag(&format!("Q{}", 101 + i)),
            );
            let o = s.feed_dir(&page, pot, (x, 92.0), false, true);
            s.wire(&page, &format!("{f}:1"), &format!("{q}:1"), 1.5, &[], None);
            s.wire(&page, &format!("{q}:2"), &format!("{o}:1"), 1.5, &[], None);
            s.device(
                s.tag(&format!("Q{}", 101 + i)),
                format!("24 V branch: {desc}"),
                Part::Article(format!("MCB-1P-C{breaker}-DC")),
            );
        }
    }
}

/// The name of output card `c`'s branch: `+24V.OUT1`, or `+24V.OUT1.R2` in remote node 2.
fn output_pot(outputs: &str, c: usize) -> String {
    match outputs.split_once(".OUT") {
        Some((head, tail)) => format!("{head}.OUT{}{tail}", c + 1),
        None => format!("{outputs}{}", c + 1),
    }
}

/// The supply of a remote node: its breaker and terminals in the main cabinet, the cable, and the
/// terminals where it arrives in the node.
fn node_supply(s: &mut Draft, r: &RemotePlan, k: usize, length_m: f64) {
    let main = s.cur.clone();
    let node = format!("{}{}", s.plant, r.location);
    let page = s.page(&format!("Supply of remote node {}", r.name));
    let cable = format!("{}-W1{k:02}", s.plant);
    let x3 = s.strip(3);
    s.cur = node;
    let x0 = s.strip(0);
    s.cur = main;
    s.strip_takes(&x3, r.cable_mm2);
    s.strip_takes(&x0, r.cable_mm2);

    let q = format!("Q2{k}");
    let tag = s.tag(&q);
    let f = s.feed(&page, "+24V", (40.0, 24.0), false);
    let b = s.sym(&page, "iec/protection/mcb_1p", (40.0, 44.0), tag.clone());
    s.wire(
        &page,
        &format!("{f}:1"),
        &format!("{b}:1"),
        r.cable_mm2,
        &[],
        None,
    );
    s.device(
        tag,
        format!("24 V supply of remote node {}", r.name),
        Part::Article(format!("MCB-1P-C{}-DC", r.breaker_a)),
    );
    for (i, (name, pot, pe)) in [
        ("24V", "+24V", false),
        ("0V", "0V", false),
        ("PE", "PE", true),
    ]
    .into_iter()
    .enumerate()
    {
        let x = 40.0 + 48.0 * i as f64;
        let name = format!("{name}-{k}");
        let out = s.term(&page, &x3, &name, (x, 68.0), pe);
        let inn = s.term(&page, &x0, &name, (x, 108.0), pe);
        let from = if i == 0 {
            format!("{b}:2")
        } else {
            let f = s.feed(&page, pot, (x, 48.0), pe);
            format!("{f}:1")
        };
        s.wire(&page, &from, &format!("{out}:1"), r.cable_mm2, &[], None);
        s.wire(
            &page,
            &format!("{out}:2"),
            &format!("{inn}:1"),
            r.cable_mm2,
            &[],
            Some(&cable),
        );
        let arrive = if i == 0 { source_pot(k) } else { pot };
        let down = s.feed_dir(&page, arrive, (x, 140.0), pe, true);
        s.wire(
            &page,
            &format!("{inn}:2"),
            &format!("{down}:1"),
            r.cable_mm2,
            &[],
            None,
        );
    }
    s.cables.push(CableRow {
        tag: cable.clone(),
        cores: vec!["1", "2", "PE"],
        mm2: r.cable_mm2,
        length_m,
        description: format!("24 V supply cable to remote node {}", r.name),
        shields: Vec::new(),
    });
    s.cable_parts
        .push((cable, Part::Article(format!("CABLE-3G{}", r.cable_mm2))));
}

/// Registers the card parts of one cabinet and returns their tags.
fn add_cards(s: &mut Draft, cards: &[PlannedStationCard], station: &str) -> Vec<String> {
    let tags: Vec<String> = cards.iter().map(|c| s.tag(&c.tag)).collect();
    for (c, tag) in cards.iter().zip(&tags) {
        let (family, size) = family_of(&c.layout);
        let (maker, order, pdesc, loss) = match &c.module {
            Some(m) => (
                m.maker.clone(),
                m.order.clone(),
                m.description.clone(),
                m.loss_w,
            ),
            None => {
                let (order, pdesc, loss) = card_part(family, size);
                (String::new(), order.to_string(), pdesc.to_string(), loss)
            }
        };
        let number: usize = c.tag.trim_start_matches('A').parse().unwrap_or(1);
        s.cards.push(Card {
            tag: tag.clone(),
            station: station.to_owned(),
            description: format!("{} card {}", family.title(), number.saturating_sub(1)),
            channels: layout_word(family, size),
            maker,
            order,
            part_description: pdesc,
            loss_w: loss,
            slot: number.saturating_sub(1),
            start: [None; 2],
        });
    }
    tags
}

/// Remote nodes are I/O of the one CPU, so their bytes follow the cabinet's: without this every
/// node would start at byte 0 again and two channels would answer to one address. The cabinet's
/// own cards come first and get what the program gives them anyway.
fn address_remotes(cards: &mut [Card]) {
    let mut next = [0_u32; 2];
    for c in cards {
        let Ok(layout) = c.channels.parse::<novo_plc::CardLayout>() else {
            continue;
        };
        for space in novo_plc::Space::ALL {
            let bytes = layout.bytes(space);
            if bytes == 0 {
                continue;
            }
            let at = space as usize;
            if layout.has_analog(space) {
                next[at] = next[at].next_multiple_of(2);
            }
            if !c.station.is_empty() {
                c.start[at] = Some(next[at]);
            }
            next[at] += bytes;
        }
    }
}

/// The CPU with its bus terminals, and the fieldbus line through the remote nodes.
fn cpu_page(s: &mut Draft, plan: &StationPlan, maker: bool) {
    let page = s.page("PLC CPU and bus");
    let x2 = s.strip(2);
    let f1 = s.feed(&page, "+24V.PLC", (40.0, 24.0), false);
    let f2 = s.feed(&page, "0V", (48.0, 24.0), false);
    let f3 = s.feed(&page, "PE", (56.0, 24.0), true);
    let cpu = s.sym(&page, "iec/plc/cpu", (40.0, 60.0), s.tag("A1"));
    for (feed, pin) in [(&f1, "L+"), (&f2, "M"), (&f3, "PE")] {
        s.wire(
            &page,
            &format!("{feed}:1"),
            &format!("{cpu}:{pin}"),
            1.5,
            &[],
            None,
        );
    }
    // The planning CPU has an RS-485 port. A maker's CPU is not drawn with one: its ports are
    // on its data sheet, not in the family.
    if !maker {
        for (i, (pin, name, pot)) in [
            ("A", "A", "BUS.A"),
            ("B", "B", "BUS.B"),
            ("SH", "SH", "BUS.SH"),
        ]
        .iter()
        .enumerate()
        {
            let x = 40.0 + 8.0 * i as f64;
            let t = s.term(&page, &x2, name, (x, 112.0), false);
            let d = s.feed_dir(&page, pot, (x, 140.0), false, true);
            s.wire(
                &page,
                &format!("{cpu}:{pin}"),
                &format!("{t}:1"),
                0.75,
                &[],
                None,
            );
            s.wire(&page, &format!("{t}:2"), &format!("{d}:1"), 0.75, &[], None);
        }
    }
    let e1 = s.feed(&page, "ETH1", (96.0, 64.0), false);
    s.wire(
        &page,
        &format!("{cpu}:P1"),
        &format!("{e1}:1"),
        0.75,
        &[],
        None,
    );
    if plan.remotes.is_empty() {
        let e2 = s.feed_dir(&page, "ETH2", (96.0, 80.0), false, true);
        s.wire(
            &page,
            &format!("{cpu}:P2"),
            &format!("{e2}:1"),
            0.75,
            &[],
            None,
        );
        return;
    }
    // the first fieldbus hop leaves the CPU and arrives on the first node's own page
    let hop = link(s, &page, (96.0, 80.0), "PN1", false);
    bus_cable(s, plan, &page, &format!("{cpu}:P2"), &format!("{hop}:1"), 1);
}

/// Longest copper hop of 100BASE-TX Ethernet (PROFINET, EtherCAT, EtherNet/IP), m.
const HOP_LIMIT_M: f64 = 100.0;

/// The line as a list from the CPU to the last node: each station with a planning address, each
/// hop with its cable and length against the copper limit.
fn topology_page(s: &mut Draft, plan: &StationPlan) {
    let page = s.page("Fieldbus topology");
    let mut y = 24.0;
    let mut line = |s: &mut Draft, text: String| {
        s.plain_text(&page, (24.0, y), text);
        y += 8.0;
    };
    line(
        s,
        format!("{} line, {} stations", plan.bus, plan.remotes.len() + 1),
    );
    // EtherCAT addresses follow the position in the line, as in the topology window
    let ethercat = plan.bus == "EtherCAT";
    let cpu = if ethercat { "master" } else { "192.168.0.10" };
    line(s, format!("{}-A1  CPU  {cpu}", s.cur));
    for (i, r) in plan.remotes.iter().enumerate() {
        let k = i + 1;
        line(
            s,
            format!(
                "|  {}-W2{k:02}  {} cable, {:.0} m (limit {HOP_LIMIT_M:.0} m)",
                s.plant, plan.bus, plan.bus_hop_m
            ),
        );
        line(
            s,
            format!(
                "{}{}-A1  interface module, {}  {}",
                s.plant,
                r.location,
                r.name,
                if ethercat {
                    format!("{}", 1000 + k)
                } else {
                    format!("192.168.0.{}", 10 + k)
                }
            ),
        );
    }
    line(
        s,
        format!(
            "Total line {:.0} m. Addresses and lengths are planning values (estimate).",
            plan.bus_hop_m * plan.remotes.len() as f64
        ),
    );
}

/// A continuation point of the fieldbus line, joined by name to the one on the other page.
pub(super) fn link(
    s: &mut Draft,
    page: &str,
    at: (f64, f64),
    name: &str,
    leaves_down: bool,
) -> String {
    let mut e = s.base("interruption", 'f', page, at);
    e.name = Some(name.to_owned());
    e.leaves_down = leaves_down;
    let id = e.id.clone();
    s.elements.push(e);
    id
}

/// The article of the fieldbus cable.
fn bus_article(bus: &str) -> &'static str {
    if bus == "PROFINET" {
        "CABLE-PROFINET"
    } else {
        "CABLE-INDUSTRIAL-ETHERNET"
    }
}

/// Fieldbus hop `k`: the cable that reaches node `k`, drawn where it leaves.
fn bus_cable(s: &mut Draft, plan: &StationPlan, page: &str, from: &str, to: &str, k: usize) {
    let cable = format!("{}-W2{k:02}", s.plant);
    s.wire(page, from, to, 0.34, &[], Some(&cable));
    s.cables.push(CableRow {
        tag: cable.clone(),
        cores: vec!["1"],
        mm2: 0.34,
        length_m: plan.bus_hop_m,
        description: format!("{} cable to {}", plan.bus, plan.remotes[k - 1].name),
        shields: Vec::new(),
    });
    s.cable_parts
        .push((cable, Part::Article(bus_article(plan.bus).into())));
}

/// The interface module of node `k` with its 24 V supply and the fieldbus line through it.
fn node_interface(s: &mut Draft, plan: &StationPlan, k: usize, coupler: Option<&StationModule>) {
    let r = &plan.remotes[k - 1];
    let page = s.page(&format!("Interface module and {}", plan.bus));
    let tag = s.tag("A1");
    let im = s.sym(&page, "iec/plc/remote_io", (64.0, 60.0), tag);
    let f1 = s.feed(&page, pots(k)[0], (64.0, 28.0), false);
    let f2 = s.feed(&page, "0V", (72.0, 28.0), false);
    let f3 = s.feed(&page, "PE", (80.0, 28.0), true);
    for (feed, pin) in [(&f1, "L+"), (&f2, "M"), (&f3, "PE")] {
        s.wire(
            &page,
            &format!("{feed}:1"),
            &format!("{im}:{pin}"),
            1.5,
            &[],
            None,
        );
    }
    let arrive = link(s, &page, (128.0, 72.0), &format!("PN{k}"), false);
    s.wire(
        &page,
        &format!("{arrive}:1"),
        &format!("{im}:P1"),
        0.34,
        &[],
        None,
    );
    match plan.remotes.get(k) {
        Some(_) => {
            let hop = link(s, &page, (128.0, 96.0), &format!("PN{}", k + 1), true);
            bus_cable(
                s,
                plan,
                &page,
                &format!("{im}:P2"),
                &format!("{hop}:1"),
                k + 1,
            );
        }
        None => {
            let end = s.feed_dir(&page, "ETH2", (128.0, 96.0), false, true);
            s.wire(
                &page,
                &format!("{im}:P2"),
                &format!("{end}:1"),
                0.34,
                &[],
                None,
            );
        }
    }
    s.device_with(
        s.tag("A1"),
        format!("{} interface module, {}", plan.bus, r.name),
        match coupler {
            Some(m) => Part::Named(m.maker.clone(), m.order.clone()),
            None => Part::Article("PLC-IM-PN".into()),
        },
        &[("rail.keep_order", "yes")],
    );
}

/// The supply symbol of every card of a cabinet, six to a page.
fn card_supplies(
    s: &mut Draft,
    cards: &[PlannedStationCard],
    card_tags: &[String],
    branches: &[(String, f64, u32)],
    node: usize,
    family: Option<&StationFamily>,
) {
    let mut outputs = 0;
    let mut branch_of = |c: &PlannedStationCard| match family_of(&c.layout).0 {
        Family::Dq => {
            outputs += 1;
            // one branch per output card when there are more than three branches
            let own = branches.get(1 + outputs).filter(|_| branches.len() > 3);
            own.map_or_else(|| pots(node)[2].to_owned(), |(p, ..)| p.clone())
        }
        _ => pots(node)[1].to_owned(),
    };
    if family.is_some_and(|f| f.id.starts_with("wago")) {
        let mut groups: Vec<(String, Vec<&str>)> = Vec::new();
        for (c, tag) in cards.iter().zip(card_tags) {
            let branch = branch_of(c);
            // a new module at every change of branch along the rack
            match groups.last_mut().filter(|g| g.0 == branch) {
                Some(g) => g.1.push(tag),
                None => groups.push((branch, vec![tag])),
            }
        }
        wago_supplies(s, &groups, cards.len());
        return;
    }
    for (pi, chunk) in cards.chunks(6).enumerate() {
        let page = s.page(&format!("Card supplies {}", pi + 1));
        for (i, c) in chunk.iter().enumerate() {
            let x = 40.0 + 40.0 * i as f64;
            let branch = branch_of(c);
            let a = s.feed(&page, &branch, (x, 24.0), false);
            let b = s.feed(&page, "0V", (x + 8.0, 24.0), false);
            let tag = &card_tags[pi * 6 + i];
            let ps = s.sym(&page, "iec/plc/power_supply", (x, 56.0), tag.clone());
            s.wire(
                &page,
                &format!("{a}:1"),
                &format!("{ps}:L+"),
                1.0,
                &[],
                None,
            );
            s.wire(&page, &format!("{b}:1"), &format!("{ps}:M"), 1.0, &[], None);
        }
        if chunk.iter().any(|c| c.module.is_some()) {
            s.plain_text(
                &page,
                (24.0, 96.0),
                "Card supplies are planning connections: check the data sheet for how each \
                 module is fed."
                    .into(),
            );
        }
    }
}

/// A WAGO rack: its modules take 24 V over the power jumper contacts, so each branch feeds
/// a 750-602 supply module placed before its cards, and the rack ends in a 750-600.
fn wago_supplies(s: &mut Draft, groups: &[(String, Vec<&str>)], cards: usize) {
    let mut next = cards + 2;
    let mut part = |s: &mut Draft, order: &str, description: String| {
        let tag = s.tag(&format!("A{next}"));
        next += 1;
        let part = Part::Named("WAGO".into(), order.into());
        s.device_with(
            tag.clone(),
            description,
            part,
            // the end module has no symbol: "reserved" adds its device
            &[("rail.keep_order", "yes"), ("reserved", "yes")],
        );
        tag
    };
    for (pi, chunk) in groups.chunks(6).enumerate() {
        let page = s.page(&format!("Card supplies {}", pi + 1));
        for (i, (branch, fed)) in chunk.iter().enumerate() {
            let x = 40.0 + 40.0 * i as f64;
            let a = s.feed(&page, branch, (x, 24.0), false);
            let b = s.feed(&page, "0V", (x + 8.0, 24.0), false);
            let tag = part(s, "750-602", format!("Field supply of {}", fed.join(", ")));
            let ps = s.sym(&page, "iec/plc/power_supply", (x, 56.0), tag.clone());
            for (feed, pin) in [(&a, "L+"), (&b, "M")] {
                s.wire(
                    &page,
                    &format!("{feed}:1"),
                    &format!("{ps}:{pin}"),
                    1.0,
                    &[],
                    None,
                );
            }
            let text = format!("{tag} supplies {}; mount it in front.", fed.join(", "));
            s.plain_text(&page, (24.0, 96.0 + 8.0 * i as f64), text);
        }
    }
    part(s, "750-600", "End module".into());
}

/// The signal pages card by card: every channel of the card in order, spare ones as open
/// channel symbols, so a card can be read and wired from its own page.
fn draw_cards(
    s: &mut Draft,
    signals: &[Signal],
    node: usize,
    cards: &[PlannedStationCard],
    card_tags: &[String],
    counters: &mut Counters,
    open: &[String],
) {
    if !signals.iter().any(|g| g.node == node) {
        return;
    }
    let x1 = s.strip(1);
    let mut index_in = [0usize; 4];
    for (c, card) in cards.iter().enumerate() {
        let f = family_of(&card.layout).0;
        let slot = Family::ALL.iter().position(|a| *a == f).unwrap_or(0);
        let index = index_in[slot];
        index_in[slot] += 1;
        let mine: Vec<&Signal> = signals
            .iter()
            .filter(|g| g.node == node && g.kind.family() == f && g.card == index)
            .collect();
        let tag = &card_tags[c];
        let channels: Vec<usize> = (0..card.signals + card.spares).collect();
        for (pi, chunk) in channels.chunks(f.per_page()).enumerate() {
            let title = format!("{} on {tag}", f.title());
            let page = if pi == 0 {
                s.page(&title)
            } else {
                s.page(&format!("{title}, page {}", pi + 1))
            };
            if f == Family::Ao {
                s.text(&page, AO_FIELD_SIDE_OPEN, (40.0, 112.0));
            }
            for (j, &k) in chunk.iter().enumerate() {
                if let Some(sig) = mine.get(k) {
                    draw_signal(s, &page, &x1, tag, f, j, sig, pots(node)[1], counters);
                    if open.contains(&sig.name) {
                        let y = if f == Family::Dq { 112.0 } else { 154.0 };
                        s.text(&page, "NOT WIRED", (32.0 + 36.0 * j as f64, y));
                    }
                } else {
                    let (x, y, symbol) = match f {
                        Family::Di => (40.0 + 36.0 * j as f64, 132.0, "iec/plc/digital_input"),
                        Family::Dq => (40.0 + 36.0 * j as f64, 40.0, "iec/plc/digital_output"),
                        Family::Ai => (84.0 + 80.0 * j as f64, 124.0, "iec/plc/analog_input"),
                        Family::Ao => (40.0 + 36.0 * j as f64, 40.0, "iec/plc/analog_output"),
                    };
                    let name = format!("{} {k}", f.code());
                    s.spare_channel(&page, tag, &name, symbol, (x, y));
                }
            }
            if f == Family::Di
                && chunk
                    .iter()
                    .any(|&k| mine.get(k).is_some_and(|g| is_guard(&g.name)))
            {
                s.plain_text(&page, (24.0, 184.0), NOT_SAFETY.into());
            }
            if chunk
                .iter()
                .any(|&k| mine.get(k).is_some_and(|g| open.contains(&g.name)))
            {
                let y = if f == Family::Dq { 128.0 } else { 170.0 };
                s.text(&page, NOT_WIRED, (40.0, y));
            }
        }
    }
}

/// The channel pages of one cabinet, family by family.
fn draw_signals(
    s: &mut Draft,
    signals: &[Signal],
    node: usize,
    cards: &[PlannedStationCard],
    card_tags: &[String],
    counters: &mut Counters,
    open: &[String],
) {
    if !signals.iter().any(|g| g.node == node) {
        return;
    }
    let x1 = s.strip(1);
    for f in Family::ALL {
        let mine: Vec<&Signal> = signals
            .iter()
            .filter(|g| g.node == node && g.kind.family() == f)
            .collect();
        if mine.is_empty() {
            continue;
        }
        // the tags of this family's cards, in order
        let first = cards
            .iter()
            .position(|c| family_of(&c.layout).0 == f)
            .unwrap_or(0);
        for (pi, chunk) in mine.chunks(f.per_page()).enumerate() {
            let page = s.page(&format!("{}: page {}", f.title(), pi + 1));
            if f == Family::Ao {
                s.text(&page, AO_FIELD_SIDE_OPEN, (40.0, 112.0));
            }
            for (j, sig) in chunk.iter().enumerate() {
                let card = &card_tags[first + sig.card];
                draw_signal(s, &page, &x1, card, f, j, sig, pots(node)[1], counters);
                if open.contains(&sig.name) {
                    let y = if f == Family::Dq { 112.0 } else { 154.0 };
                    s.text(&page, "NOT WIRED", (32.0 + 36.0 * j as f64, y));
                }
            }
            if chunk.iter().any(|g| open.contains(&g.name)) {
                let y = if f == Family::Dq { 128.0 } else { 170.0 };
                s.text(&page, NOT_WIRED, (40.0, y));
            }
            if f == Family::Di && chunk.iter().any(|g| is_guard(&g.name)) {
                s.plain_text(&page, (24.0, 184.0), NOT_SAFETY.into());
            }
        }
    }
}

/// Said on a page with a channel that does not reach its machine.
const NOT_WIRED: &str = "NOT WIRED: this channel is not connected to the machine's own circuit, so it does not work as drawn. Wire it there by hand.";

/// Said on every analog output page: the station draws no field device for these (PW-B-236).
const AO_FIELD_SIDE_OPEN: &str =
    "Field side left open: connect the drive, positioner or actuator at terminals AO+ and AO-.";

/// The cable to a sensor or a valve; its length is a planning value.
const FIELD_CABLE: &str = "CABLE-2X0.75";
const FIELD_CABLE_M: f64 = 10.0;

/// The next field cable: its tag, listed with two cores to `device`.
fn field_cable(s: &mut Draft, counters: &mut Counters, device: &str) -> String {
    counters.w += 1;
    let tag = format!("{}-W{}", s.plant, 300 + counters.w);
    s.cables.push(CableRow {
        tag: tag.clone(),
        cores: vec!["1", "2"],
        mm2: 0.75,
        length_m: FIELD_CABLE_M,
        description: format!("Field cable to {device}"),
        shields: Vec::new(),
    });
    s.cable_parts
        .push((tag.clone(), Part::Article(FIELD_CABLE.into())));
    tag
}

/// One signal on its page: the field device, its terminals and the channel symbol of the card.
#[allow(clippy::too_many_arguments)]
fn draw_signal(
    s: &mut Draft,
    page: &str,
    x1: &str,
    card: &str,
    family: Family,
    j: usize,
    sig: &Signal,
    supply: &str,
    counters: &mut Counters,
) {
    let ch_name = format!("{} {}", family.code(), sig.channel);
    if let Some(name) = &sig.link {
        let x = 40.0 + 36.0 * j as f64;
        let output = family == Family::Dq;
        let symbol = if output {
            "iec/plc/digital_output"
        } else {
            "iec/plc/digital_input"
        };
        let (ch_y, to_y) = if output { (40.0, 100.0) } else { (132.0, 72.0) };
        let ch = s.channel(page, card, &ch_name, symbol, (x, ch_y));
        s.name_channel(&ch, &sig.name);
        let to = link(s, page, (x, to_y), name, !output);
        s.wire(
            page,
            &format!("{ch}:1"),
            &format!("{to}:1"),
            0.75,
            &[],
            None,
        );
        return;
    }
    match sig.kind {
        SignalKind::DiNo | SignalKind::DiNc => {
            let (symbol, p1, p2) = if is_push_button(&sig.name) {
                match sig.kind {
                    SignalKind::DiNo => ("iec/operators/pushbutton_no", "13", "14"),
                    _ => ("iec/operators/pushbutton_nc", "11", "12"),
                }
            } else if sig.kind == SignalKind::DiNo {
                ("iec/sensors/proximity_no", "13", "14")
            } else if is_float(&sig.name) {
                ("iec/sensors/float_nc", "21", "22")
            } else {
                ("iec/sensors/proximity_nc", "21", "22")
            };
            let x = 40.0 + 36.0 * j as f64;
            let n = counters.next('B');
            let tg = format!("{}+FLD-B{n}", s.plant);
            let w = field_cable(s, counters, &sig.name);
            let f = s.feed(page, supply, (x, 24.0), false);
            let t1 = s.term(page, x1, &format!("B{n}.1"), (x, 44.0), false);
            let b = s.sym(page, symbol, (x, 72.0), tg.clone());
            let t2 = s.term(page, x1, &format!("B{n}.2"), (x, 108.0), false);
            let ch = s.channel(page, card, &ch_name, "iec/plc/digital_input", (x, 132.0));
            s.name_channel(&ch, &sig.name);
            s.wire(page, &format!("{f}:1"), &format!("{t1}:1"), 0.75, &[], None);
            s.wire(
                page,
                &format!("{t1}:2"),
                &format!("{b}:{p1}"),
                0.75,
                &[],
                Some(&w),
            );
            s.wire(
                page,
                &format!("{b}:{p2}"),
                &format!("{t2}:1"),
                0.75,
                &[],
                Some(&w),
            );
            s.wire(
                page,
                &format!("{t2}:2"),
                &format!("{ch}:1"),
                0.75,
                &[],
                None,
            );
            let (art, ..) = field_article(sig.kind, &sig.name).expect("an input has an article");
            s.device(tg, sig.name.clone(), Part::Article(art.into()));
        }
        SignalKind::DqValve | SignalKind::DqRelay | SignalKind::DqLamp => {
            let (symbol, letter, a, b2) = match sig.kind {
                SignalKind::DqValve => ("iec/coils/solenoid_valve", 'Y', "A1", "A2"),
                SignalKind::DqRelay => ("iec/coils/relay", 'K', "A1", "A2"),
                _ => ("iec/signalling/lamp_red", 'H', "X1", "X2"),
            };
            let x = 40.0 + 36.0 * j as f64;
            let n = counters.next(letter);
            // a valve sits on the machine, a relay in the cabinet, a lamp on its door
            let in_field = sig.kind == SignalKind::DqValve;
            let tg = if in_field {
                format!("{}+FLD-{letter}{n}", s.plant)
            } else {
                s.tag(&format!("{letter}{n}"))
            };
            let ch = s.channel(page, card, &ch_name, "iec/plc/digital_output", (x, 40.0));
            s.name_channel(&ch, &sig.name);
            if in_field {
                let w = field_cable(s, counters, &sig.name);
                let t1 = s.term(page, x1, &format!("{letter}{n}.1"), (x, 56.0), false);
                let c = s.sym(page, symbol, (x, 80.0), tg.clone());
                let t2 = s.term(page, x1, &format!("{letter}{n}.2"), (x, 104.0), false);
                let z = s.feed_dir(page, "0V", (x, 124.0), false, true);
                s.wire(
                    page,
                    &format!("{ch}:1"),
                    &format!("{t1}:1"),
                    0.75,
                    &[],
                    None,
                );
                for (from, to) in [
                    (format!("{t1}:2"), format!("{c}:{a}")),
                    (format!("{c}:{b2}"), format!("{t2}:1")),
                ] {
                    s.wire(page, &from, &to, 0.75, &[], Some(&w));
                }
                s.wire(page, &format!("{t2}:2"), &format!("{z}:1"), 0.75, &[], None);
            } else {
                let c = s.sym(page, symbol, (x, 64.0), tg.clone());
                let z = s.feed_dir(page, "0V", (x, 100.0), false, true);
                s.wire(
                    page,
                    &format!("{c}:{a}"),
                    &format!("{ch}:1"),
                    0.75,
                    &[],
                    None,
                );
                s.wire(
                    page,
                    &format!("{c}:{b2}"),
                    &format!("{z}:1"),
                    0.75,
                    &[],
                    None,
                );
            }
            let (art, ..) = field_article(sig.kind, &sig.name).expect("an output has an article");
            s.device(tg, sig.name.clone(), Part::Article(art.into()));
        }
        SignalKind::AiTransmitter => {
            let x = 60.0 + 80.0 * j as f64;
            let n = counters.next('B');
            let tg = format!("{}+FLD-B{n}", s.plant);
            let w = field_cable(s, counters, &sig.name);
            let f = s.feed(page, supply, (x, 24.0), false);
            let tp = s.term(page, x1, &format!("B{n}+"), (x, 44.0), false);
            let tr = s.sym(page, "iec/sensors/transmitter", (x, 76.0), tg.clone());
            let tm = s.term(page, x1, &format!("B{n}-"), (x + 24.0, 100.0), false);
            let ch = s.channel(
                page,
                card,
                &ch_name,
                "iec/plc/analog_input",
                (x + 24.0, 124.0),
            );
            s.name_channel(&ch, &sig.name);
            s.wire(page, &format!("{f}:1"), &format!("{tp}:1"), 0.75, &[], None);
            s.wire(
                page,
                &format!("{tp}:2"),
                &format!("{tr}:+"),
                0.75,
                &[],
                Some(&w),
            );
            s.wire(
                page,
                &format!("{tr}:-"),
                &format!("{tm}:1"),
                0.75,
                &[(x + 8.0, 68.0), (x + 24.0, 68.0)],
                Some(&w),
            );
            s.wire(
                page,
                &format!("{tm}:2"),
                &format!("{ch}:1"),
                0.75,
                &[],
                None,
            );
            let (art, ..) = field_article(sig.kind, &sig.name).expect("an input has an article");
            s.device(tg, sig.name.clone(), Part::Article(art.into()));
        }
        SignalKind::AoTerminals => {
            let x = 40.0 + 36.0 * j as f64;
            let n = counters.next('B');
            let ch = s.channel(page, card, &ch_name, "iec/plc/analog_output", (x, 40.0));
            s.name_channel(&ch, &sig.name);
            let t1 = s.term(page, x1, &format!("AO{n}+"), (x, 80.0), false);
            let z = s.feed(page, "0V", (x + 12.0, 52.0), false);
            let t2 = s.term(page, x1, &format!("AO{n}-"), (x + 12.0, 80.0), false);
            s.wire(
                page,
                &format!("{ch}:1"),
                &format!("{t1}:1"),
                0.75,
                &[],
                None,
            );
            s.wire(page, &format!("{z}:1"), &format!("{t2}:1"), 0.75, &[], None);
        }
    }
}
