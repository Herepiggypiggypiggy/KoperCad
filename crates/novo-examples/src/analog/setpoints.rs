//! Alarm and trip setpoint list: every setpoint of every instrument with its raw value, its
//! reset point and what is wrong with it.
//!
//! The raw count limits are those of [`super::scaling`]. The advice on hysteresis is rule of
//! thumb. A trip programmed in a standard PLC is not a safety function, and the report says so.

use super::{Level, Signal, TextPage, counts, signal_at};
use crate::lineup::LineupError;

/// Rows on one list page.
const ROWS: usize = 28;

/// Which of the four classic setpoints.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Limit {
    LowLow,
    Low,
    High,
    HighHigh,
}

impl Limit {
    /// Reads `LL`, `L`, `H` or `HH`, in any case.
    pub fn from_word(word: &str) -> Option<Limit> {
        match word.trim().to_ascii_uppercase().as_str() {
            "LL" => Some(Limit::LowLow),
            "L" => Some(Limit::Low),
            "H" => Some(Limit::High),
            "HH" => Some(Limit::HighHigh),
            _ => None,
        }
    }

    pub fn word(self) -> &'static str {
        match self {
            Limit::LowLow => "LL",
            Limit::Low => "L",
            Limit::High => "H",
            Limit::HighHigh => "HH",
        }
    }

    /// True for a setpoint that fires when the value falls.
    pub fn is_low(self) -> bool {
        matches!(self, Limit::LowLow | Limit::Low)
    }
}

/// The measuring range of one instrument.
#[derive(Debug, Clone, PartialEq)]
pub struct SetpointRange {
    pub tag: String,
    pub low: f64,
    pub high: f64,
    pub unit: String,
    pub signal: Signal,
    /// The transmitter's accuracy in percent of span, when known.
    pub accuracy_pct: Option<f64>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Setpoint {
    pub tag: String,
    pub limit: Limit,
    pub value: f64,
    /// How far the value has to come back before the alarm clears.
    pub hysteresis: f64,
    pub delay_s: f64,
    /// Stops equipment, as opposed to only warning.
    pub trip: bool,
}

/// One row of the list, worked out.
#[derive(Debug, Clone, PartialEq)]
pub struct SetpointRow {
    pub setpoint: Setpoint,
    pub unit: String,
    pub counts: i64,
    /// The value at which it clears again, and its raw count.
    pub reset: f64,
    pub reset_counts: i64,
    pub checks: Vec<(Level, String)>,
}

impl SetpointRow {
    pub fn worst(&self) -> Level {
        self.checks.iter().map(|c| c.0).max().unwrap_or(Level::Ok)
    }
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct SetpointList {
    pub ranges: Vec<SetpointRange>,
    pub setpoints: Vec<Setpoint>,
}

fn raw(r: &SetpointRange, value: f64) -> i64 {
    let percent = (value - r.low) / (r.high - r.low) * 100.0;
    signal_at(r.signal, percent).map_or(0, |s| counts(r.signal, s))
}

impl SetpointList {
    /// Works out every row, ordered by instrument and then from LL to HH.
    pub fn rows(&self) -> Result<Vec<SetpointRow>, LineupError> {
        if self.setpoints.is_empty() {
            return Err(LineupError("there are no setpoints".into()));
        }
        for r in &self.ranges {
            if !(r.low.is_finite() && r.high.is_finite() && r.high > r.low) {
                return Err(LineupError(format!(
                    "{}: the range must run from a low to a higher value",
                    r.tag
                )));
            }
            if signal_at(r.signal, 0.0).is_none() {
                return Err(LineupError(format!(
                    "{}: setpoints need a 4-20 mA or 0-10 V signal",
                    r.tag
                )));
            }
        }
        let mut sorted: Vec<&Setpoint> = self.setpoints.iter().collect();
        sorted.sort_by(|a, b| a.tag.cmp(&b.tag).then(a.limit.cmp(&b.limit)));
        for pair in sorted.windows(2) {
            if pair[0].tag == pair[1].tag && pair[0].limit == pair[1].limit {
                return Err(LineupError(format!(
                    "{} has two {} setpoints",
                    pair[0].tag,
                    pair[0].limit.word()
                )));
            }
        }
        sorted
            .iter()
            .map(|s| {
                let r = self
                    .ranges
                    .iter()
                    .find(|r| r.tag == s.tag)
                    .ok_or_else(|| LineupError(format!("{} has no measuring range", s.tag)))?;
                if !s.value.is_finite() || s.hysteresis < 0.0 || s.delay_s < 0.0 {
                    return Err(LineupError(format!(
                        "{} {}: the value, hysteresis and delay must be numbers, the last two not negative",
                        s.tag,
                        s.limit.word()
                    )));
                }
                Ok(self.row(r, s))
            })
            .collect()
    }

    fn row(&self, r: &SetpointRange, s: &Setpoint) -> SetpointRow {
        let span = r.high - r.low;
        let u = &r.unit;
        let reset = if s.limit.is_low() {
            s.value + s.hysteresis
        } else {
            s.value - s.hysteresis
        };
        // without the binary tail: 8.3 minus 0.1 is 8.2
        let reset = (reset * 1e6).round() / 1e6;
        let mut checks = Vec::new();
        if s.value <= r.low || s.value >= r.high {
            checks.push((
                Level::Fail,
                format!("not inside the range {} to {} {u}", r.low, r.high),
            ));
        }
        // the neighbours on the same instrument
        for other in self.setpoints.iter().filter(|o| o.tag == s.tag) {
            if other.limit < s.limit && other.value >= s.value {
                checks.push((
                    Level::Fail,
                    format!("not above the {} setpoint", other.limit.word()),
                ));
            }
        }
        let margin = if s.limit.is_low() {
            s.value - r.low
        } else {
            r.high - s.value
        };
        if let Some(a) = r.accuracy_pct
            && margin > 0.0
            && margin < span * a / 100.0
        {
            checks.push((
                Level::Warn,
                format!("closer to the end of the range than the accuracy of {a} % of span"),
            ));
        }
        if s.hysteresis == 0.0 {
            checks.push((
                Level::Warn,
                "no hysteresis: the alarm can chatter (rule of thumb: 1 % of span)".into(),
            ));
        } else {
            if reset <= r.low || reset >= r.high {
                checks.push((
                    Level::Fail,
                    format!("the reset point {reset} {u} is outside the range, so it cannot clear"),
                ));
            }
            if let Some(a) = r.accuracy_pct
                && s.hysteresis < span * a / 100.0
            {
                checks.push((
                    Level::Warn,
                    "hysteresis smaller than the accuracy (rule of thumb)".into(),
                ));
            }
        }
        if checks.iter().all(|c: &(Level, String)| c.0 == Level::Ok) {
            checks.push((Level::Ok, "no findings".into()));
        }
        SetpointRow {
            unit: r.unit.clone(),
            counts: raw(r, s.value),
            reset,
            reset_counts: raw(r, reset),
            setpoint: s.clone(),
            checks,
        }
    }

    fn signal_of(&self, tag: &str) -> Option<Signal> {
        self.ranges.iter().find(|r| r.tag == tag).map(|r| r.signal)
    }

    pub fn report(&self) -> Result<String, LineupError> {
        let rows = self.rows()?;
        let fails = rows.iter().filter(|r| r.worst() == Level::Fail).count();
        let warns = rows.iter().filter(|r| r.worst() == Level::Warn).count();
        let mut out = format!(
            "{} {}: {fails} wrong, {warns} to look at\n\n",
            rows.len(),
            if rows.len() == 1 {
                "setpoint"
            } else {
                "setpoints"
            }
        );
        for row in &rows {
            let s = &row.setpoint;
            out.push_str(&format!(
                "{} {} at {} {} = raw {}, clears at {} {} = raw {}, delay {} s, {}\n",
                s.tag,
                s.limit.word(),
                s.value,
                row.unit,
                row.counts,
                row.reset,
                row.unit,
                row.reset_counts,
                s.delay_s,
                if s.trip { "trip" } else { "alarm" }
            ));
            for (level, text) in &row.checks {
                if *level != Level::Ok {
                    let mark = if *level == Level::Fail {
                        "WRONG"
                    } else {
                        "look"
                    };
                    out.push_str(&format!("  {mark}: {text}\n"));
                }
            }
        }
        let analog = |s: Signal| {
            rows.iter()
                .any(|r| self.signal_of(&r.setpoint.tag) == Some(s))
        };
        if analog(Signal::Current) {
            out.push_str(
                "\nBroken wire, 4-20 mA: with the card's wire break diagnostics on it reads 32767, so high limits act and low ones stay silent; off, it reads -32768 and the other way round. Check the card's setting and give the program its own wire break check.\n",
            );
        }
        if analog(Signal::Voltage) {
            out.push_str(
                "\nBroken wire, 0-10 V: it reads as the bottom of the range, so low limits act and high ones stay silent.\n",
            );
        }
        if rows.iter().any(|r| r.setpoint.trip) {
            out.push_str(
                "\nA trip in a standard PLC program is not a safety function. Where a trip protects people or plant, assess it separately.\n",
            );
        }
        Ok(out)
    }

    /// The list as CSV, one row per setpoint.
    pub fn csv(&self) -> Result<String, LineupError> {
        let mut out =
            String::from("tag,limit,value,unit,raw,reset,reset_raw,delay_s,action,result\n");
        for row in self.rows()? {
            let s = &row.setpoint;
            let text = |t: &str| {
                let t = if novo_util::csv::needs_guard(t) {
                    novo_util::csv::guard(t, false)
                } else {
                    t.to_owned()
                };
                novo_util::csv::field(&t, ',')
            };
            out.push_str(&format!(
                "{},{},{},{},{},{},{},{},{},{}\n",
                text(&s.tag),
                s.limit.word(),
                s.value,
                text(&row.unit),
                row.counts,
                row.reset,
                row.reset_counts,
                s.delay_s,
                if s.trip { "trip" } else { "alarm" },
                match row.worst() {
                    Level::Ok => "ok",
                    Level::Warn => "look",
                    Level::Fail => "wrong",
                }
            ));
        }
        Ok(out)
    }

    /// The list pages to add to a project.
    pub fn pages(&self) -> Result<Vec<TextPage>, LineupError> {
        const COLUMNS: [(f64, &str); 9] = [
            (20.0, "Tag"),
            (50.0, "Limit"),
            (68.0, "Setpoint"),
            (112.0, "Raw"),
            (134.0, "Clears at"),
            (178.0, "Raw"),
            (200.0, "Delay"),
            (222.0, "Action"),
            (250.0, "Check"),
        ];
        let rows = self.rows()?;
        Ok(rows
            .chunks(ROWS)
            .enumerate()
            .map(|(p, chunk)| {
                let mut texts: Vec<(f64, f64, String)> = COLUMNS
                    .iter()
                    .map(|(x, h)| (*x, 24.0, (*h).to_owned()))
                    .collect();
                for (n, row) in chunk.iter().enumerate() {
                    let y = 34.0 + 7.0 * n as f64;
                    let s = &row.setpoint;
                    let cells = [
                        s.tag.chars().take(14).collect(),
                        s.limit.word().to_owned(),
                        format!("{} {}", s.value, row.unit),
                        row.counts.to_string(),
                        format!("{} {}", row.reset, row.unit),
                        row.reset_counts.to_string(),
                        format!("{} s", s.delay_s),
                        if s.trip { "trip" } else { "alarm" }.to_owned(),
                        match row.worst() {
                            Level::Ok => "ok",
                            Level::Warn => "look, see report",
                            Level::Fail => "WRONG",
                        }
                        .to_owned(),
                    ];
                    for ((x, _), cell) in COLUMNS.iter().zip(cells) {
                        texts.push((*x, y, cell));
                    }
                }
                TextPage {
                    title: format!("Setpoint list {}", p + 1),
                    texts,
                }
            })
            .collect())
    }
}
