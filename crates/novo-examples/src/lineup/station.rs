//! The PLC station generator: a list of signal groups (what is wired to the controller) in, a
//! complete PLC cabinet out: incoming supply and 24 V, protected branches, the CPU, the I/O cards
//! sized from the signal counts and a spare share, every channel drawn to its field device, a
//! sized cabinet, parts and wires. Same path as the lineup: five spec files, parsed and built by
//! the generic example builder, so every gate that runs on examples runs on a generated station.
//!
//! Planning values throughout: card sizes, losses and the 24 V budget are estimates, and no
//! maker module is chosen (the kit's family libraries do that later).

use super::{
    Block, Card, Draft, ExampleHead, LineupError, Part, SpecTexts, devices_text, drawing_text,
    example_text, num, wiring_text,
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

    /// The branch that feeds the card and its field devices.
    fn branch(self) -> &'static str {
        match self {
            Family::Dq => "+24V.OUT",
            _ => "+24V.IN",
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
    pub branches: Vec<(&'static str, f64, u32)>,
    pub notes: Vec<String>,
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
    /// Index of the card among the cards of its family, and the channel on it.
    card: usize,
    channel: usize,
}

impl PlcStation {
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
        if !(0.0..=100.0).contains(&self.spare_percent) {
            return Err(LineupError("spare channels are 0 to 100 per cent".into()));
        }
        Ok(())
    }

    /// Signals in order of the groups, with the card and channel each one lands on, per family.
    fn signals(&self) -> Vec<Signal> {
        let mut out = Vec::new();
        for f in Family::ALL {
            let size = usize::from(self.size_of(f));
            let mut n = 0;
            for g in self.groups.iter().filter(|g| g.kind.family() == f) {
                for i in 0..g.count {
                    out.push(Signal {
                        name: if g.count > 1 {
                            format!("{} {}", g.name, i + 1)
                        } else {
                            g.name.clone()
                        },
                        kind: g.kind,
                        card: n / size,
                        channel: n % size,
                    });
                    n += 1;
                }
            }
        }
        out
    }

    /// The cards and the 24 V budget, without drawing anything.
    pub fn plan(&self) -> Result<StationPlan, LineupError> {
        self.check()?;
        let signals = self.signals();
        let mut cards = Vec::new();
        let mut notes = Vec::new();
        let mut index = 2; // A1 is the CPU
        let mut load = 0.7; // CPU (estimate)
        for f in Family::ALL {
            let size = usize::from(self.size_of(f));
            let mine: Vec<&Signal> = signals.iter().filter(|s| s.kind.family() == f).collect();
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
                });
                index += 1;
                load += 0.05; // backplane draw of a card (estimate)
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
        }
        let cpu_branch = 0.7 + 0.05 * cards.len() as f64;
        let branch_of = |out: bool| -> f64 {
            signals
                .iter()
                .filter(|s| (s.kind.family() == Family::Dq) == out)
                .map(|s| s.kind.amps())
                .sum()
        };
        let mut branches = Vec::new();
        for (pot, amps) in [
            ("+24V.PLC", cpu_branch),
            ("+24V.IN", branch_of(false)),
            ("+24V.OUT", branch_of(true)),
        ] {
            let with_margin = (amps * 1.25 * 100.0).round() / 100.0;
            let breaker = [2u32, 4, 6, 10]
                .into_iter()
                .find(|a| f64::from(*a) >= with_margin)
                .ok_or_else(|| {
                    LineupError(format!(
                        "the {pot} branch would carry about {with_margin:.1} A, more than the largest planning branch breaker (10 A); split the signals into stations"
                    ))
                })?;
            branches.push((pot, with_margin, breaker));
        }
        load += signals.iter().map(|s| s.kind.amps()).sum::<f64>();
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
        let list: Vec<String> = branches
            .iter()
            .map(|(p, a, b)| format!("{p} {a:.1} A on {b} A"))
            .collect();
        notes.push(format!("Branch breakers (estimate): {}", list.join(", ")));
        Ok(StationPlan {
            cards,
            load_a,
            psu_a,
            branches,
            notes,
        })
    }

    /// Generates the five spec files.
    pub fn generate(&self) -> Result<SpecTexts, LineupError> {
        let plan = self.plan()?;
        let signals = self.signals();
        let cab = format!("{}+CAB", self.plant);
        let mut s = Draft::new(self.plant.clone(), cab);
        for pot in ["+24V.PLC", "+24V.IN", "+24V.OUT"] {
            s.potential(pot, "dc_positive");
        }
        for pot in ["BUS.A", "BUS.B", "BUS.SH", "ETH1", "ETH2"] {
            s.potential(pot, "signal");
        }
        articles(&mut s, &signals, &plan);

        // incoming supply and the 24 V power supply
        let x0 = s.strip(0);
        if let Some(row) = s.strips.iter_mut().find(|(t, _)| *t == x0) {
            row.1 = 5;
        }
        let page = s.page("Incoming supply and 24 V");
        s.blocks.push(Block {
            page,
            strip: x0,
            mm2: 10.0,
        });
        s.device(
            s.tag("Q0"),
            "Main switch 40 A".into(),
            Part::Article("SD-3P-40A".into()),
        );
        s.device(
            s.tag("Q10"),
            "Control supply breaker".into(),
            Part::Article("MCB-2P-C6".into()),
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

        branches_page(&mut s, &plan);
        let card_tags: Vec<String> = plan.cards.iter().map(|c| s.tag(&c.tag)).collect();
        for (c, tag) in plan.cards.iter().zip(&card_tags) {
            let (family, size) = family_of(&c.layout);
            let (order, pdesc, loss) = card_part(family, size);
            s.cards.push(Card {
                tag: tag.clone(),
                description: format!(
                    "{} card {}",
                    family.title(),
                    c.tag.trim_start_matches('A').parse::<usize>().unwrap_or(0) - 1
                ),
                channels: layout_word(family, size),
                order,
                part_description: pdesc,
                loss_w: loss,
                slot: c.tag.trim_start_matches('A').parse::<usize>().unwrap_or(1) - 1,
            });
        }
        cpu_and_supplies(&mut s, &plan, &card_tags);
        s.device(
            s.tag("A1"),
            "PLC CPU".into(),
            Part::Article("PLC-CPU-24VDC".into()),
        );

        let x1 = s.strip(1);
        let mut counters = Counters::default();
        for f in Family::ALL {
            let mine: Vec<&Signal> = signals.iter().filter(|g| g.kind.family() == f).collect();
            if mine.is_empty() {
                continue;
            }
            // the tags of this family's cards, in order
            let first = plan
                .cards
                .iter()
                .position(|c| family_of(&c.layout).0 == f)
                .unwrap_or(0);
            for (pi, chunk) in mine.chunks(f.per_page()).enumerate() {
                let page = s.page(&format!("{}: page {}", f.title(), pi + 1));
                for (j, sig) in chunk.iter().enumerate() {
                    let card = &card_tags[first + sig.card];
                    draw_signal(&mut s, &page, &x1, card, f, j, sig, &mut counters);
                }
            }
        }

        let head = ExampleHead {
            id: &self.id,
            name: &self.name,
            description: &self.description,
            plant: &self.plant,
            cabinet_loc: "+CAB",
            supply_v: 400.0,
            short_circuit_ka: self.short_circuit_ka,
        };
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
            ),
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

fn articles(s: &mut Draft, signals: &[Signal], plan: &StationPlan) {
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
        "MCB-2P-C6",
        "Miniature circuit breaker 2 pole, C 6 A, 6 kA",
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
    s.article(
        "PLC-CPU-24VDC",
        "PLC CPU 24 V DC, Ethernet, serial fieldbus",
        (45.0, 100.0, 75.0),
        6.0,
        &[("max_ambient_c", 60.0)],
    );
    for amps in [2u32, 4, 6, 10] {
        if plan.branches.iter().any(|(_, _, b)| *b == amps) {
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
    let mut seen: Vec<SignalKind> = Vec::new();
    for sig in signals {
        if seen.contains(&sig.kind) {
            continue;
        }
        seen.push(sig.kind);
        if let Some((id, desc, loss)) = field_article(sig.kind) {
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

/// The planning article of a field device, `None` when the group has none (analog output).
fn field_article(kind: SignalKind) -> Option<(&'static str, &'static str, f64)> {
    Some(match kind {
        SignalKind::DiNo => (
            "SWITCH-NO-1",
            "Switch contact, 1 NO (limit switch, push button or relay contact)",
            0.0,
        ),
        SignalKind::DiNc => ("FLOAT-NC-10M", "Float switch, 1 NC, 10 m cable", 0.0),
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

/// The three 24 V branches: CPU, inputs and analog, outputs.
fn branches_page(s: &mut Draft, plan: &StationPlan) {
    let page = s.page("24 V branches for the PLC");
    for (i, (pot, desc)) in [
        ("+24V.PLC", "CPU"),
        ("+24V.IN", "inputs and analog"),
        ("+24V.OUT", "outputs"),
    ]
    .iter()
    .enumerate()
    {
        let x = 40.0 + 24.0 * i as f64;
        let f = s.feed(&page, "+24V", (x, 24.0), false);
        let q = s.sym(
            &page,
            "iec/protection/mcb_1p",
            (x, 52.0),
            s.tag(&format!("Q10{}", i + 1)),
        );
        let o = s.feed_dir(&page, pot, (x, 92.0), false, true);
        s.wire(&page, &format!("{f}:1"), &format!("{q}:1"), 1.5, &[], None);
        s.wire(&page, &format!("{q}:2"), &format!("{o}:1"), 1.5, &[], None);
        s.device(
            s.tag(&format!("Q10{}", i + 1)),
            format!("24 V branch: {desc}"),
            Part::Article(format!("MCB-1P-C{}-DC", plan.branches[i].2)),
        );
    }
}

/// The CPU with its bus terminals and the supply symbol of every card, six to a page.
fn cpu_and_supplies(s: &mut Draft, plan: &StationPlan, card_tags: &[String]) {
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
    let e1 = s.feed(&page, "ETH1", (96.0, 64.0), false);
    let e2 = s.feed_dir(&page, "ETH2", (96.0, 80.0), false, true);
    s.wire(
        &page,
        &format!("{cpu}:P1"),
        &format!("{e1}:1"),
        0.75,
        &[],
        None,
    );
    s.wire(
        &page,
        &format!("{cpu}:P2"),
        &format!("{e2}:1"),
        0.75,
        &[],
        None,
    );
    for (pi, chunk) in plan.cards.chunks(6).enumerate() {
        let page = s.page(&format!("Card supplies {}", pi + 1));
        for (i, c) in chunk.iter().enumerate() {
            let (family, _) = family_of(&c.layout);
            let x = 40.0 + 40.0 * i as f64;
            let a = s.feed(&page, family.branch(), (x, 24.0), false);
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
    }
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
    counters: &mut Counters,
) {
    let ch_name = format!("{} {}", family.code(), sig.channel);
    match sig.kind {
        SignalKind::DiNo | SignalKind::DiNc => {
            let (symbol, p1, p2) = if sig.kind == SignalKind::DiNo {
                ("iec/sensors/proximity_no", "13", "14")
            } else {
                ("iec/sensors/float_nc", "21", "22")
            };
            let x = 40.0 + 36.0 * j as f64;
            let n = counters.next('B');
            let tg = s.tag(&format!("B{n}"));
            let f = s.feed(page, "+24V.IN", (x, 24.0), false);
            let t1 = s.term(page, x1, &format!("B{n}.1"), (x, 44.0), false);
            let b = s.sym(page, symbol, (x, 72.0), tg.clone());
            let t2 = s.term(page, x1, &format!("B{n}.2"), (x, 108.0), false);
            let ch = s.channel(page, card, &ch_name, "iec/plc/digital_input", (x, 132.0));
            s.wire(page, &format!("{f}:1"), &format!("{t1}:1"), 0.75, &[], None);
            s.wire(
                page,
                &format!("{t1}:2"),
                &format!("{b}:{p1}"),
                0.75,
                &[],
                None,
            );
            s.wire(
                page,
                &format!("{b}:{p2}"),
                &format!("{t2}:1"),
                0.75,
                &[],
                None,
            );
            s.wire(
                page,
                &format!("{t2}:2"),
                &format!("{ch}:1"),
                0.75,
                &[],
                None,
            );
            let (art, ..) = field_article(sig.kind).expect("an input has an article");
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
            let tg = s.tag(&format!("{letter}{n}"));
            let ch = s.channel(page, card, &ch_name, "iec/plc/digital_output", (x, 40.0));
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
            let (art, ..) = field_article(sig.kind).expect("an output has an article");
            s.device(tg, sig.name.clone(), Part::Article(art.into()));
        }
        SignalKind::AiTransmitter => {
            let x = 60.0 + 80.0 * j as f64;
            let n = counters.next('B');
            let tg = s.tag(&format!("B{n}"));
            let f = s.feed(page, "+24V.IN", (x, 24.0), false);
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
            s.wire(page, &format!("{f}:1"), &format!("{tp}:1"), 0.75, &[], None);
            s.wire(
                page,
                &format!("{tp}:2"),
                &format!("{tr}:+"),
                0.75,
                &[],
                None,
            );
            s.wire(
                page,
                &format!("{tr}:-"),
                &format!("{tm}:1"),
                0.75,
                &[(x + 8.0, 68.0), (x + 24.0, 68.0)],
                None,
            );
            s.wire(
                page,
                &format!("{tm}:2"),
                &format!("{ch}:1"),
                0.75,
                &[],
                None,
            );
            let (art, ..) = field_article(sig.kind).expect("an input has an article");
            s.device(tg, sig.name.clone(), Part::Article(art.into()));
        }
        SignalKind::AoTerminals => {
            let x = 40.0 + 36.0 * j as f64;
            let n = counters.next('B');
            let ch = s.channel(page, card, &ch_name, "iec/plc/analog_output", (x, 40.0));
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
