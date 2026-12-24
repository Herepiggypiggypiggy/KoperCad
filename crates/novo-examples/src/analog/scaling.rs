//! Scaling and range checks: the chain from the process value over the signal and the input card's
//! raw count to the value the program computes.
//!
//! The raw value limits are read from the Siemens S7-1500 AI manual (A5E36649087-AB, the current and
//! voltage measuring ranges). The planning card takes the same limits, as an estimate. The advice on
//! turndown and operating point is rule of thumb, and says so.

use super::{AnalogCard, Level, SIEMENS_AI_MANUAL, Signal};

/// Raw count at the top of the nominal range.
const NOMINAL: f64 = 27648.0;
/// Highest raw count of the overshoot range.
const OVERSHOOT: f64 = 32511.0;
/// Lowest raw count of the undershoot range of a 4-20 mA input.
const UNDERSHOOT: f64 = -4864.0;

/// What the user knows beyond the transmitter's range.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Scaling {
    /// What the sensor element can measure.
    pub sensor_low: Option<f64>,
    pub sensor_high: Option<f64>,
    /// The range the program scales with, when it differs from the transmitter's.
    pub plc_low: Option<f64>,
    pub plc_high: Option<f64>,
    /// Where the process normally runs.
    pub normal: Option<f64>,
    pub alarm_low: Option<f64>,
    pub alarm_high: Option<f64>,
}

/// One point of the chain.
#[derive(Debug, Clone, PartialEq)]
pub struct Point {
    pub percent: f64,
    pub value: f64,
    /// Current in mA or voltage in V.
    pub signal: f64,
    pub counts: i64,
    /// What the program reads.
    pub reads: f64,
}

/// The scaling of one instrument and what is wrong with it.
#[derive(Debug, Clone, PartialEq)]
pub struct Chain {
    pub points: Vec<Point>,
    pub lines: Vec<String>,
    pub checks: Vec<(Level, String)>,
}

impl Chain {
    pub fn worst(&self) -> Level {
        self.checks.iter().map(|c| c.0).max().unwrap_or(Level::Ok)
    }
}

/// The signal at `percent` of the transmitter's range.
pub fn signal_at(signal: Signal, percent: f64) -> Option<f64> {
    match signal {
        Signal::Current => Some(4.0 + 0.16 * percent),
        Signal::Voltage => Some(0.1 * percent),
        Signal::Rtd(_) | Signal::Thermocouple(_) => None,
    }
}

/// The raw count the card gives for `signal` in mA or V.
pub fn counts(signal_kind: Signal, signal: f64) -> i64 {
    let c = match signal_kind {
        Signal::Voltage => signal / 10.0 * NOMINAL,
        _ => (signal - 4.0) / 16.0 * NOMINAL,
    };
    if c > OVERSHOOT {
        32767
    } else if signal_kind == Signal::Current && c < UNDERSHOOT - 0.5 {
        -32768
    } else {
        c.round() as i64
    }
}

/// The chain of one instrument from its range `low..high`.
///
/// `None` for a temperature sensor, which the card turns into a temperature itself.
pub fn chain(
    signal: Signal,
    card: AnalogCard,
    (low, high): (f64, f64),
    unit: &str,
    s: &Scaling,
) -> Option<Chain> {
    signal_at(signal, 0.0)?;
    let span = high - low;
    let (plc_low, plc_high) = (s.plc_low.unwrap_or(low), s.plc_high.unwrap_or(high));
    let reads = |c: i64| plc_low + (plc_high - plc_low) * c as f64 / NOMINAL;
    let points: Vec<Point> = [0.0, 25.0, 50.0, 75.0, 100.0]
        .into_iter()
        .filter_map(|percent| {
            let sig = signal_at(signal, percent)?;
            let c = counts(signal, sig);
            Some(Point {
                percent,
                value: low + span * percent / 100.0,
                signal: sig,
                counts: c,
                reads: reads(c),
            })
        })
        .collect();
    let mut lines = Vec::new();
    let mut checks = Vec::new();
    let from = if card == AnalogCard::Generic {
        "estimate, the Siemens manual's limits".to_owned()
    } else {
        format!("manual {SIEMENS_AI_MANUAL}")
    };
    lines.push(format!(
        "raw value 0 to {NOMINAL} over the range; one count = {:.5} {unit} ({from})",
        span / NOMINAL
    ));
    let at = |c: f64| low + span * c / NOMINAL;
    match signal {
        Signal::Current => lines.push(format!(
            "overflow above {:.4} {unit} (22.81 mA), underflow below {:.4} {unit} (1.185 mA)",
            at(OVERSHOOT),
            at(UNDERSHOOT)
        )),
        _ => lines.push(format!(
            "overflow above {:.4} {unit} (11.759 V)",
            at(OVERSHOOT)
        )),
    }

    let error = points
        .iter()
        .map(|p| (p.reads - p.value).abs())
        .fold(0.0, f64::max);
    if error > span.abs() * 0.001 {
        checks.push((
            Level::Fail,
            format!(
                "the program scales {plc_low} to {plc_high} {unit} but the transmitter gives {low} to {high}: it reads up to {error:.4} {unit} wrong"
            ),
        ));
    } else {
        checks.push((
            Level::Ok,
            "the program's scaling matches the transmitter".into(),
        ));
    }

    if let (Some(lo), Some(hi)) = (s.sensor_low, s.sensor_high) {
        if hi <= lo {
            checks.push((
                Level::Fail,
                "the sensor limits are the wrong way round".into(),
            ));
        } else if low < lo || high > hi {
            checks.push((
                Level::Fail,
                format!("the range {low} to {high} leaves the sensor limits {lo} to {hi} {unit}"),
            ));
        } else {
            let turndown = (hi - lo) / span;
            let level = if turndown > 10.0 {
                Level::Warn
            } else {
                Level::Ok
            };
            checks.push((
                level,
                format!(
                    "turndown {turndown:.1} : 1 (rule of thumb: above 10 : 1 check the accuracy on the data sheet)"
                ),
            ));
        }
    }
    if let Some(v) = s.normal {
        let pct = (v - low) / span * 100.0;
        let level = if !(0.0..=100.0).contains(&pct) {
            Level::Fail
        } else if !(20.0..=80.0).contains(&pct) {
            Level::Warn
        } else {
            Level::Ok
        };
        checks.push((
            level,
            format!(
                "normal value {v} {unit} sits at {pct:.0} % of the range (rule of thumb: 20 to 80 %)"
            ),
        ));
    }
    for (name, limit) in [("low", s.alarm_low), ("high", s.alarm_high)] {
        let Some(v) = limit else { continue };
        if v <= low || v >= high {
            checks.push((
                Level::Fail,
                format!(
                    "the {name} alarm at {v} {unit} is not inside the range, so it cannot be told from a saturated signal"
                ),
            ));
        } else {
            checks.push((
                Level::Ok,
                format!(
                    "{name} alarm at {v} {unit} = raw {}",
                    ((v - plc_low) / (plc_high - plc_low) * NOMINAL).round()
                ),
            ));
        }
    }
    if let (Some(a), Some(b)) = (s.alarm_low, s.alarm_high)
        && a >= b
    {
        checks.push((
            Level::Fail,
            "the low alarm is not below the high alarm".into(),
        ));
    }
    Some(Chain {
        points,
        lines,
        checks,
    })
}
