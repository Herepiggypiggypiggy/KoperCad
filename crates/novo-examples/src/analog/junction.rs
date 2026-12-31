//! Field junction boxes and multipair cables: which instrument uses which pair and which terminals
//! in the box and in the cabinet, with spare pairs kept.
//!
//! One screen terminal per instrument is planned in the box. How screens are bonded depends on the
//! site's earthing concept and is not decided here.

use super::{Level, TextPage};
use crate::lineup::LineupError;

/// Resistance of one metre of copper with 1 mm2 cross section, in ohms, at 20 degrees C.
const COPPER: f64 = 0.0175;
const ROWS: usize = 28;

/// The kind of signal, which decides what may share a cable.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FieldSignal {
    Current,
    Rtd,
    Thermocouple,
    Digital,
}

impl FieldSignal {
    pub fn from_word(word: &str) -> Option<FieldSignal> {
        match word.trim().to_ascii_lowercase().as_str() {
            "" | "ma" => Some(FieldSignal::Current),
            "rtd" | "pt100" => Some(FieldSignal::Rtd),
            "tc" | "thermocouple" => Some(FieldSignal::Thermocouple),
            "di" | "do" => Some(FieldSignal::Digital),
            _ => None,
        }
    }

    pub fn words(self) -> &'static str {
        match self {
            FieldSignal::Current => "4-20 mA",
            FieldSignal::Rtd => "RTD",
            FieldSignal::Thermocouple => "thermocouple",
            FieldSignal::Digital => "digital",
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct FieldDevice {
    pub tag: String,
    pub junction: String,
    pub signal: FieldSignal,
    /// Conductors the device needs: 2, 3 or 4.
    pub wires: u32,
    /// Cable from the device to its junction box, in metres.
    pub drop_m: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct JunctionBox {
    pub name: String,
    /// Length of the multipair cable to the cabinet, in metres.
    pub trunk_m: f64,
    pub mm2: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct JunctionPlan {
    /// Pairs in one multipair cable.
    pub pairs_per_cable: u32,
    /// Share of pairs to keep free, in percent.
    pub spare_pct: f64,
    pub boxes: Vec<JunctionBox>,
    pub devices: Vec<FieldDevice>,
}

/// One device on its pairs.
#[derive(Debug, Clone, PartialEq)]
pub struct Allocation {
    pub tag: String,
    pub junction: String,
    pub cable: String,
    pub first_pair: u32,
    pub last_pair: u32,
    /// Terminals in the junction box (strip X1) and in the cabinet (strip X-box), counted from 1.
    pub first_terminal: u32,
    pub last_terminal: u32,
    pub screen_terminal: u32,
    /// Resistance of the loop there and back in copper, in ohms; not meant for a thermocouple.
    pub loop_ohm: f64,
    pub thermocouple: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct CableFill {
    pub name: String,
    pub junction: String,
    pub used: u32,
    pub pairs: u32,
    pub length_m: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct JunctionResult {
    pub allocations: Vec<Allocation>,
    pub cables: Vec<CableFill>,
    pub checks: Vec<(Level, String)>,
}

impl JunctionPlan {
    pub fn allocate(&self) -> Result<JunctionResult, LineupError> {
        let err = |s: String| Err(LineupError(s));
        if self.devices.is_empty() {
            return err("there are no devices".into());
        }
        if self.pairs_per_cable < 2 {
            return err("a multipair cable has at least two pairs".into());
        }
        if !(0.0..100.0).contains(&self.spare_pct) {
            return err("the spare share is 0 to below 100 percent".into());
        }
        // pairs that may be filled, keeping the spare share
        let usable =
            (f64::from(self.pairs_per_cable) * (1.0 - self.spare_pct / 100.0)).floor() as u32;
        if usable < 2 {
            return err("the spare share leaves no room in a cable".into());
        }
        for (i, b) in self.boxes.iter().enumerate() {
            if self.boxes[..i].iter().any(|o| o.name == b.name) {
                return err(format!("{}: the box name is used twice", b.name));
            }
            if !(b.trunk_m >= 0.0 && b.mm2 > 0.0) {
                return err(format!(
                    "{}: the cable needs a length and a cross section",
                    b.name
                ));
            }
        }
        for (i, d) in self.devices.iter().enumerate() {
            if !(2..=4).contains(&d.wires) {
                return err(format!("{}: a device has 2, 3 or 4 wires", d.tag));
            }
            if d.drop_m.is_nan() || d.drop_m < 0.0 {
                return err(format!("{}: the drop length is not negative", d.tag));
            }
            if !self.boxes.iter().any(|b| b.name == d.junction) {
                return err(format!(
                    "{}: there is no junction box {:?}",
                    d.tag, d.junction
                ));
            }
            if self.devices[..i].iter().any(|o| o.tag == d.tag) {
                return err(format!("{}: the tag is used twice", d.tag));
            }
        }
        let mut allocations = Vec::new();
        let mut cables = Vec::new();
        let mut checks = Vec::new();
        for b in &self.boxes {
            let mine: Vec<&FieldDevice> = self
                .devices
                .iter()
                .filter(|d| d.junction == b.name)
                .collect();
            if mine.is_empty() {
                checks.push((Level::Warn, format!("{}: no device uses this box", b.name)));
                continue;
            }
            let mut kinds: Vec<FieldSignal> = Vec::new();
            for d in &mine {
                if !kinds.contains(&d.signal) {
                    kinds.push(d.signal);
                }
            }
            // signal kinds get their own cables
            let mut number = 0;
            let mut terminal = 1;
            for kind in kinds {
                let mut used = usable + 1;
                for d in mine.iter().filter(|d| d.signal == kind) {
                    let pairs = d.wires.div_ceil(2);
                    if used + pairs > usable {
                        number += 1;
                        used = 0;
                        cables.push(CableFill {
                            name: format!("W-{}-{number}", b.name),
                            junction: b.name.clone(),
                            used: 0,
                            pairs: self.pairs_per_cable,
                            length_m: b.trunk_m,
                        });
                    }
                    let cable = cables.last_mut().expect("just made");
                    let length = b.trunk_m + d.drop_m;
                    allocations.push(Allocation {
                        tag: d.tag.clone(),
                        junction: b.name.clone(),
                        cable: cable.name.clone(),
                        first_pair: used + 1,
                        last_pair: used + pairs,
                        first_terminal: terminal,
                        last_terminal: terminal + d.wires - 1,
                        screen_terminal: terminal + d.wires,
                        loop_ohm: 2.0 * length * COPPER / b.mm2,
                        thermocouple: d.signal == FieldSignal::Thermocouple,
                    });
                    used += pairs;
                    cable.used = used;
                    terminal += d.wires + 1;
                }
            }
        }
        if self.devices.iter().any(|d| d.wires == 3) {
            checks.push((
                Level::Warn,
                "3-wire devices use two pairs, one conductor stays free: check that the card's compensation allows it"
                    .into(),
            ));
        }
        if self
            .devices
            .iter()
            .any(|d| d.signal == FieldSignal::Thermocouple)
        {
            checks.push((
                Level::Warn,
                "thermocouples: order extension or compensating cable of their type up to the cold junction, not copper multipair".into(),
            ));
        }
        Ok(JunctionResult {
            allocations,
            cables,
            checks,
        })
    }
}

impl JunctionResult {
    pub fn report(&self) -> String {
        let spare: u32 = self.cables.iter().map(|c| c.pairs - c.used).sum();
        let mut out = format!(
            "{} devices on {} multipair cables, {spare} spare pairs\n\n",
            self.allocations.len(),
            self.cables.len()
        );
        for c in &self.cables {
            out.push_str(&format!(
                "{}: {} of {} pairs, {} m\n",
                c.name, c.used, c.pairs, c.length_m
            ));
            for a in self.allocations.iter().filter(|a| a.cable == c.name) {
                out.push_str(&format!(
                    "  {}: pair {}-{}, terminals {}-{} and screen {}, {}\n",
                    a.tag,
                    a.first_pair,
                    a.last_pair,
                    a.first_terminal,
                    a.last_terminal,
                    a.screen_terminal,
                    if a.thermocouple {
                        "thermocouple cable".to_owned()
                    } else {
                        format!("loop {:.1} Ω", a.loop_ohm)
                    }
                ));
            }
        }
        for (level, text) in &self.checks {
            if *level != Level::Ok {
                out.push_str(&format!("look: {text}\n"));
            }
        }
        out.push_str(
            "\nBox strip X1 and cabinet strip X-<box> use the same numbers. The loop resistance takes the drop cable with the multipair's cross section. Screen bonding follows the site's earthing concept.\n",
        );
        out
    }

    /// The schedule as CSV, one row per device.
    pub fn csv(&self) -> String {
        let cell = |t: &str| {
            let t = if novo_util::csv::needs_guard(t) {
                novo_util::csv::guard(t, false)
            } else {
                t.to_owned()
            };
            novo_util::csv::field(&t, ',')
        };
        let mut out = String::from(
            "tag,box,cable,first_pair,last_pair,first_terminal,last_terminal,screen_terminal,loop_ohm\n",
        );
        for a in &self.allocations {
            out.push_str(&format!(
                "{},{},{},{},{},{},{},{},{}\n",
                cell(&a.tag),
                cell(&a.junction),
                cell(&a.cable),
                a.first_pair,
                a.last_pair,
                a.first_terminal,
                a.last_terminal,
                a.screen_terminal,
                if a.thermocouple {
                    String::new()
                } else {
                    format!("{:.1}", a.loop_ohm)
                }
            ));
        }
        out
    }

    /// The schedule pages to add to a project.
    pub fn pages(&self) -> Vec<TextPage> {
        const COLUMNS: [(f64, &str); 5] = [
            (20.0, "Tag"),
            (60.0, "Cable"),
            (110.0, "Pairs"),
            (140.0, "Terminals (box = cabinet)"),
            (230.0, "Loop"),
        ];
        self.allocations
            .chunks(ROWS)
            .enumerate()
            .map(|(p, chunk)| {
                let mut texts: Vec<(f64, f64, String)> = COLUMNS
                    .iter()
                    .map(|(x, h)| (*x, 24.0, (*h).to_owned()))
                    .collect();
                for (n, a) in chunk.iter().enumerate() {
                    let y = 34.0 + 7.0 * n as f64;
                    let cells = [
                        a.tag.chars().take(20).collect(),
                        a.cable.clone(),
                        format!("{}-{}", a.first_pair, a.last_pair),
                        format!(
                            "{}-{}, screen {}",
                            a.first_terminal, a.last_terminal, a.screen_terminal
                        ),
                        if a.thermocouple {
                            "TC cable".to_owned()
                        } else {
                            format!("{:.1} Ω", a.loop_ohm)
                        },
                    ];
                    for ((x, _), cell) in COLUMNS.iter().zip(cells) {
                        texts.push((*x, y, cell));
                    }
                }
                TextPage {
                    title: format!("Junction schedule {}", p + 1),
                    texts,
                }
            })
            .collect()
    }
}
