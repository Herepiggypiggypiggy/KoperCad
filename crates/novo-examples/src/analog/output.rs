//! Analog outputs to valve positioners: load on the output, the raw values the program writes and
//! what the valve does when the signal is lost or the CPU stops.
//!
//! The card's load limits and the positioner's input figures are the user's, with estimates as the
//! starting values. It is assumed that a positioner without a signal goes to the valve's fail
//! position; check that on its data sheet.

use super::{Level, Signal, TextPage};
use crate::lineup::LineupError;

/// Resistance of one metre of copper with 1 mm2 cross section, in ohms, at 20 degrees C.
const COPPER: f64 = 0.0175;
const NOMINAL: f64 = 27648.0;
const ROWS: usize = 28;

/// Where a valve is, or goes to.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Position {
    Closed,
    Open,
    Stays,
}

impl Position {
    pub fn from_word(word: &str) -> Option<Position> {
        match word.trim().to_ascii_lowercase().as_str() {
            "close" | "closed" => Some(Position::Closed),
            "open" => Some(Position::Open),
            "stay" | "stays" => Some(Position::Stays),
            _ => None,
        }
    }

    pub fn words(self) -> &'static str {
        match self {
            Position::Closed => "closed",
            Position::Open => "open",
            Position::Stays => "where it is",
        }
    }
}

/// What the output does when the CPU stops.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum OnStop {
    /// No current or voltage.
    Zero,
    /// The last value.
    Hold,
    /// A fixed command in percent.
    Substitute(f64),
}

impl OnStop {
    pub fn from_word(word: &str) -> Option<OnStop> {
        match word.trim().to_ascii_lowercase().as_str() {
            "" | "zero" => Some(OnStop::Zero),
            "hold" => Some(OnStop::Hold),
            other => other
                .trim_end_matches('%')
                .parse()
                .ok()
                .filter(|v: &f64| (0.0..=100.0).contains(v))
                .map(OnStop::Substitute),
        }
    }
}

/// One output and the valve it drives.
#[derive(Debug, Clone, PartialEq)]
pub struct Valve {
    pub tag: String,
    pub signal: Signal,
    /// Voltage the positioner takes at 20 mA.
    pub positioner_v: f64,
    /// Input resistance of a voltage positioner.
    pub positioner_ohm: f64,
    pub cable_m: f64,
    pub mm2: f64,
    /// Where the valve goes without a signal.
    pub fail: Position,
    /// Where the process needs it.
    pub wanted: Position,
    pub on_stop: OnStop,
    /// The part of the command this valve strokes over, in percent (split range).
    pub range: (f64, f64),
}

/// The output card's limits.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct OutputCard {
    /// Highest load of a current output.
    pub max_load_ohm: f64,
    /// Lowest load of a voltage output.
    pub min_load_ohm: f64,
}

impl Default for OutputCard {
    fn default() -> Self {
        OutputCard {
            max_load_ohm: 500.0,
            min_load_ohm: 1000.0,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct ValveRow {
    pub valve: Valve,
    pub load_ohm: f64,
    pub cable_ohm: f64,
    /// Raw value at 0, 50 and 100 percent of the valve's stroke.
    pub counts: [i64; 3],
    pub checks: Vec<(Level, String)>,
}

impl ValveRow {
    pub fn worst(&self) -> Level {
        self.checks.iter().map(|c| c.0).max().unwrap_or(Level::Ok)
    }
}

/// The position a command of `percent` puts the valve in; `None` between the ends.
fn at_command(range: (f64, f64), percent: f64) -> Option<Position> {
    if percent <= range.0 {
        Some(Position::Closed)
    } else if percent >= range.1 {
        Some(Position::Open)
    } else {
        None
    }
}

fn row(v: &Valve, card: &OutputCard) -> ValveRow {
    let cable_ohm = 2.0 * v.cable_m * COPPER / v.mm2;
    let mut checks = Vec::new();
    let load_ohm = if v.signal == Signal::Voltage {
        let load = v.positioner_ohm;
        if load < card.min_load_ohm {
            checks.push((
                Level::Fail,
                format!(
                    "load {load:.0} Ω is below the {:.0} Ω the output needs",
                    card.min_load_ohm
                ),
            ));
        }
        let lost = cable_ohm / (cable_ohm + load) * 100.0;
        if lost > 0.1 {
            checks.push((
                Level::Warn,
                format!("the cable takes {lost:.2} % of the signal"),
            ));
        }
        load
    } else {
        let load = cable_ohm + v.positioner_v / 0.02;
        let max = card.max_load_ohm;
        if load > max {
            checks.push((
                Level::Fail,
                format!("load {load:.0} Ω is above the output's {max:.0} Ω"),
            ));
        } else if load > 0.9 * max {
            checks.push((
                Level::Warn,
                format!("load {load:.0} Ω leaves less than 10 % of {max:.0} Ω"),
            ));
        }
        load
    };
    let lost_goes_to = v.fail;
    if lost_goes_to != v.wanted {
        checks.push((
            Level::Fail,
            format!(
                "without a signal the valve goes {}, the process wants it {}",
                lost_goes_to.words(),
                v.wanted.words()
            ),
        ));
    }
    // 0 V is a valid command, 0 %, so a positioner cannot tell it from a broken wire.
    let volts = v.signal == Signal::Voltage;
    if volts && at_command(v.range, 0.0) != Some(v.wanted) {
        checks.push((
            Level::Fail,
            format!(
                "a broken 0-10 V wire looks like 0 %, which does not put the valve {}",
                v.wanted.words()
            ),
        ));
    }
    let on_stop = match v.on_stop {
        OnStop::Zero if volts => OnStop::Substitute(0.0),
        other => other,
    };
    match on_stop {
        // no current: covered by the fail position above
        OnStop::Zero => {}
        OnStop::Hold => {
            if v.wanted != Position::Stays {
                checks.push((
                    Level::Warn,
                    format!(
                        "on CPU stop the output holds its last value, so the valve is not driven {}",
                        v.wanted.words()
                    ),
                ));
            }
        }
        OnStop::Substitute(p) => {
            let reached = at_command(v.range, p);
            if reached != Some(v.wanted) {
                checks.push((
                    Level::Fail,
                    format!(
                        "on CPU stop the output goes to {p} %, which does not put the valve {}",
                        v.wanted.words()
                    ),
                ));
            }
        }
    }
    if checks.is_empty() {
        checks.push((Level::Ok, "no findings".into()));
    }
    let (a, b) = v.range;
    let counts =
        [0.0, 50.0, 100.0].map(|s| ((a + (b - a) * s / 100.0) / 100.0 * NOMINAL).round() as i64);
    ValveRow {
        valve: v.clone(),
        load_ohm,
        cable_ohm,
        counts,
        checks,
    }
}

/// Every valve worked out, in the order given.
pub fn valve_rows(valves: &[Valve], card: &OutputCard) -> Result<Vec<ValveRow>, LineupError> {
    if valves.is_empty() {
        return Err(LineupError("there are no valves".into()));
    }
    for (i, v) in valves.iter().enumerate() {
        let bad = |why: &str| Err(LineupError(format!("{}: {why}", v.tag)));
        if !matches!(v.signal, Signal::Current | Signal::Voltage) {
            return bad("an output is 4-20 mA or 0-10 V");
        }
        if !(v.mm2 > 0.0 && v.cable_m >= 0.0) {
            return bad("the cable needs a length and a cross section");
        }
        if !(v.range.0 >= 0.0 && v.range.1 <= 100.0 && v.range.0 < v.range.1) {
            return bad("the range must run from a low to a higher percent, within 0 to 100");
        }
        if valves[..i].iter().any(|o| o.tag == v.tag) {
            return bad("the tag is used twice");
        }
    }
    Ok(valves.iter().map(|v| row(v, card)).collect())
}

pub fn valves_report(rows: &[ValveRow]) -> String {
    let count = |l: Level| rows.iter().filter(|r| r.worst() == l).count();
    let mut out = format!(
        "{} outputs: {} wrong, {} to look at\n\n",
        rows.len(),
        count(Level::Fail),
        count(Level::Warn)
    );
    for r in rows {
        let v = &r.valve;
        out.push_str(&format!(
            "{}: load {:.0} Ω (cable {:.1} Ω), raw {} at closed, {} at half, {} at open\n",
            v.tag, r.load_ohm, r.cable_ohm, r.counts[0], r.counts[1], r.counts[2]
        ));
        for (level, text) in &r.checks {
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
    out.push_str(
        "\nAssumed: a positioner without a signal goes to the valve's fail position. Load limits and positioner figures are yours or estimates.\n",
    );
    out
}

/// The list pages to add to a project.
pub fn valve_pages(rows: &[ValveRow]) -> Vec<TextPage> {
    const COLUMNS: [(f64, &str); 7] = [
        (20.0, "Tag"),
        (52.0, "Signal"),
        (80.0, "Load"),
        (108.0, "Raw closed / open"),
        (168.0, "No signal"),
        (212.0, "Range"),
        (250.0, "Check"),
    ];
    rows.chunks(ROWS)
        .enumerate()
        .map(|(p, chunk)| {
            let mut texts: Vec<(f64, f64, String)> = COLUMNS
                .iter()
                .map(|(x, h)| (*x, 24.0, (*h).to_owned()))
                .collect();
            for (n, r) in chunk.iter().enumerate() {
                let v = &r.valve;
                let y = 34.0 + 7.0 * n as f64;
                let cells = [
                    v.tag.chars().take(16).collect(),
                    if v.signal == Signal::Voltage {
                        "0-10 V"
                    } else {
                        "4-20 mA"
                    }
                    .to_owned(),
                    format!("{:.0} Ω", r.load_ohm),
                    format!("{} / {}", r.counts[0], r.counts[2]),
                    v.fail.words().to_owned(),
                    format!("{}-{} %", v.range.0, v.range.1),
                    match r.worst() {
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
                title: format!("Valve outputs {}", p + 1),
                texts,
            }
        })
        .collect()
}
