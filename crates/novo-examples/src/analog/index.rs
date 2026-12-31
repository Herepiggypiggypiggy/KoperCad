//! The instrument index of a project: one list of loops that every instrumentation tool reads and
//! edits, kept in the project file as JSON.

use serde::{Deserialize, Serialize};

use super::{
    FieldDevice, FieldSignal, JunctionBox, Level, Limit, Setpoint, SetpointList, SetpointRange,
    Signal,
};
use crate::lineup::LineupError;

/// The project property the index is kept in.
pub const INDEX_KEY: &str = "plc.instruments.index";

/// How a loop is wired, as the index keeps it.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum IndexSignal {
    #[default]
    Ma,
    V,
    Rtd,
    Thermocouple,
    Digital,
}

impl IndexSignal {
    pub const ALL: [IndexSignal; 5] = [
        IndexSignal::Ma,
        IndexSignal::V,
        IndexSignal::Rtd,
        IndexSignal::Thermocouple,
        IndexSignal::Digital,
    ];

    pub fn words(self) -> &'static str {
        match self {
            IndexSignal::Ma => "4-20 mA",
            IndexSignal::V => "0-10 V",
            IndexSignal::Rtd => "RTD",
            IndexSignal::Thermocouple => "Thermocouple",
            IndexSignal::Digital => "Digital",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct IndexSetpoint {
    /// LL, L, H or HH.
    pub limit: String,
    pub value: f64,
    #[serde(default)]
    pub hysteresis: f64,
    #[serde(default)]
    pub delay_s: f64,
    #[serde(default)]
    pub trip: bool,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct IndexEntry {
    pub tag: String,
    pub service: String,
    pub low: f64,
    pub high: f64,
    pub unit: String,
    pub signal: IndexSignal,
    /// 2, 3 or 4.
    pub wires: u32,
    pub length_m: f64,
    pub mm2: f64,
    /// Junction box the field cable goes to, or empty.
    pub junction: String,
    /// Accuracy in percent of span, 0 when not known.
    pub accuracy_pct: f64,
    pub setpoints: Vec<IndexSetpoint>,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct IndexBox {
    pub name: String,
    pub trunk_m: f64,
    pub mm2: f64,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct InstrumentIndex {
    pub entries: Vec<IndexEntry>,
    pub boxes: Vec<IndexBox>,
}

/// One thing that is wrong or missing for one loop.
#[derive(Debug, Clone, PartialEq)]
pub struct Finding {
    pub tag: String,
    pub level: Level,
    pub text: String,
}

impl InstrumentIndex {
    pub fn from_json(text: &str) -> Result<InstrumentIndex, LineupError> {
        serde_json::from_str(text)
            .map_err(|e| LineupError(format!("the instrument index cannot be read: {e}")))
    }

    pub fn to_json(&self) -> String {
        serde_json::to_string(self).unwrap_or_default()
    }

    pub fn entry(&self, tag: &str) -> Option<&IndexEntry> {
        self.entries.iter().find(|e| e.tag == tag)
    }

    /// Adds `new`, or puts what it says over the entry with the same tag. Empty text, a range of
    /// nothing and an empty setpoint list keep what was there.
    pub fn upsert(&mut self, new: IndexEntry) {
        let Some(old) = self.entries.iter_mut().find(|e| e.tag == new.tag) else {
            self.entries.push(new);
            return;
        };
        if !new.service.is_empty() {
            old.service = new.service;
        }
        if new.high != new.low {
            old.low = new.low;
            old.high = new.high;
            old.signal = new.signal;
        }
        if !new.unit.is_empty() {
            old.unit = new.unit;
        }
        if new.wires > 0 {
            old.wires = new.wires;
        }
        if new.length_m > 0.0 {
            old.length_m = new.length_m;
        }
        if new.mm2 > 0.0 {
            old.mm2 = new.mm2;
        }
        if !new.junction.is_empty() {
            old.junction = new.junction;
        }
        if new.accuracy_pct > 0.0 {
            old.accuracy_pct = new.accuracy_pct;
        }
        if !new.setpoints.is_empty() {
            old.setpoints = new.setpoints;
        }
    }

    /// The ranges of the 4-20 mA and 0-10 V loops, and the tags of the others.
    pub fn ranges(&self) -> (Vec<SetpointRange>, Vec<String>) {
        let mut ranges = Vec::new();
        let mut left_out = Vec::new();
        for e in &self.entries {
            let signal = match e.signal {
                IndexSignal::Ma => Some(Signal::Current),
                IndexSignal::V => Some(Signal::Voltage),
                _ => None,
            };
            match signal {
                Some(signal) => ranges.push(SetpointRange {
                    tag: e.tag.clone(),
                    low: e.low,
                    high: e.high,
                    unit: e.unit.clone(),
                    signal,
                    accuracy_pct: (e.accuracy_pct > 0.0).then_some(e.accuracy_pct),
                }),
                None => left_out.push(e.tag.clone()),
            }
        }
        (ranges, left_out)
    }

    /// Every setpoint of the loops in [`InstrumentIndex::ranges`]. Limits that are not LL, L, H or
    /// HH are left out; [`InstrumentIndex::findings`] names them.
    pub fn setpoints(&self) -> Vec<Setpoint> {
        self.entries
            .iter()
            .filter(|e| matches!(e.signal, IndexSignal::Ma | IndexSignal::V))
            .flat_map(|e| {
                e.setpoints.iter().filter_map(|s| {
                    Some(Setpoint {
                        tag: e.tag.clone(),
                        limit: Limit::from_word(&s.limit)?,
                        value: s.value,
                        hysteresis: s.hysteresis,
                        delay_s: s.delay_s,
                        trip: s.trip,
                    })
                })
            })
            .collect()
    }

    /// The loops that go to a junction box, and the boxes. A box that is named but not described
    /// gets 50 m of 0.75 mm2.
    pub fn field_devices(&self) -> (Vec<FieldDevice>, Vec<JunctionBox>) {
        let devices: Vec<FieldDevice> = self
            .entries
            .iter()
            .filter(|e| !e.junction.is_empty())
            .map(|e| FieldDevice {
                tag: e.tag.clone(),
                junction: e.junction.clone(),
                signal: match e.signal {
                    IndexSignal::Rtd => FieldSignal::Rtd,
                    IndexSignal::Thermocouple => FieldSignal::Thermocouple,
                    IndexSignal::Digital => FieldSignal::Digital,
                    _ => FieldSignal::Current,
                },
                wires: e.wires.clamp(2, 4),
                drop_m: e.length_m,
            })
            .collect();
        let mut boxes: Vec<JunctionBox> = Vec::new();
        for d in &devices {
            if boxes.iter().any(|b| b.name == d.junction) {
                continue;
            }
            let known = self.boxes.iter().find(|b| b.name == d.junction);
            boxes.push(JunctionBox {
                name: d.junction.clone(),
                trunk_m: known.map_or(50.0, |b| b.trunk_m),
                mm2: known.map_or(0.75, |b| b.mm2),
            });
        }
        (devices, boxes)
    }

    /// What is wrong or missing, loop by loop, in the order of the list.
    pub fn findings(&self) -> Vec<Finding> {
        let mut out = Vec::new();
        for (i, e) in self.entries.iter().enumerate() {
            let mut add = |level: Level, text: String| {
                out.push(Finding {
                    tag: e.tag.clone(),
                    level,
                    text,
                });
            };
            if e.tag.trim().is_empty() {
                add(Level::Fail, "a loop has no tag".into());
            } else if self.entries[..i].iter().any(|o| o.tag == e.tag) {
                add(Level::Fail, "the tag is used twice".into());
            }
            if e.signal != IndexSignal::Digital {
                if e.high.partial_cmp(&e.low) != Some(std::cmp::Ordering::Greater) {
                    add(
                        Level::Fail,
                        "the range does not run from low to high".into(),
                    );
                }
                if e.unit.is_empty() {
                    add(Level::Warn, "no unit".into());
                }
            }
            if !(2..=4).contains(&e.wires) {
                add(Level::Warn, "the number of wires is not 2, 3 or 4".into());
            }
            for s in &e.setpoints {
                if Limit::from_word(&s.limit).is_none() {
                    add(Level::Fail, format!("{:?} is not LL, L, H or HH", s.limit));
                }
            }
        }
        // the setpoint checks, one loop at a time so one mistake does not hide the others
        for e in &self.entries {
            let one = InstrumentIndex {
                entries: vec![e.clone()],
                boxes: Vec::new(),
            };
            let (ranges, _) = one.ranges();
            let setpoints = one.setpoints();
            if setpoints.is_empty()
                || e.high.partial_cmp(&e.low) != Some(std::cmp::Ordering::Greater)
            {
                continue;
            }
            match (SetpointList { ranges, setpoints }).rows() {
                Ok(rows) => {
                    for r in rows {
                        for (level, text) in r.checks {
                            if level != Level::Ok {
                                out.push(Finding {
                                    tag: e.tag.clone(),
                                    level,
                                    text: format!("{}: {text}", r.setpoint.limit.word()),
                                });
                            }
                        }
                    }
                }
                Err(err) => out.push(Finding {
                    tag: e.tag.clone(),
                    level: Level::Fail,
                    text: err.to_string(),
                }),
            }
        }
        out
    }

    /// The worst finding of one loop.
    pub fn state(&self, tag: &str) -> Level {
        self.findings()
            .iter()
            .filter(|f| f.tag == tag)
            .map(|f| f.level)
            .max()
            .unwrap_or(Level::Ok)
    }
}
