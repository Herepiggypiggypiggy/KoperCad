//! Calibration of a field instrument: the expected output at five points with its limits, and the
//! assessment of measured readings (error in percent of span, hysteresis, zero and span).
//!
//! The method is the usual five-point up and down check; no calibration standard is quoted, and the
//! tolerance is the user's figure.

use super::{Level, Signal, signal_at};
use crate::lineup::LineupError;

/// The points of a five-point check, in percent of the range.
pub const POINTS: [f64; 5] = [0.0, 25.0, 50.0, 75.0, 100.0];

/// What is calibrated.
#[derive(Debug, Clone, PartialEq)]
pub struct Calibration {
    pub tag: String,
    /// The output that is measured. A temperature sensor is checked on the value shown.
    pub signal: Signal,
    pub low: f64,
    pub high: f64,
    pub unit: String,
    /// Allowed error in percent of span.
    pub tolerance_pct: f64,
}

/// One point of the sheet.
#[derive(Debug, Clone, PartialEq)]
pub struct Expected {
    pub percent: f64,
    /// The input to apply, in engineering units.
    pub input: f64,
    /// The output it should give, and the limits.
    pub output: f64,
    pub min: f64,
    pub max: f64,
}

/// Measured outputs at one point, going up and coming down.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Reading {
    pub percent: f64,
    pub up: Option<f64>,
    pub down: Option<f64>,
}

/// The result of one point.
#[derive(Debug, Clone, PartialEq)]
pub struct Row {
    pub percent: f64,
    /// Errors in percent of span.
    pub up_pct: Option<f64>,
    pub down_pct: Option<f64>,
    pub hysteresis_pct: Option<f64>,
    pub pass: bool,
}

/// What a set of readings says.
#[derive(Debug, Clone, PartialEq)]
pub struct Assessment {
    pub rows: Vec<Row>,
    pub worst_pct: f64,
    /// Error at 0 % and the change of slope, both in percent of span, when both ends were read.
    pub zero_pct: Option<f64>,
    pub span_pct: Option<f64>,
    pub verdict: Level,
    pub notes: Vec<String>,
}

impl Calibration {
    /// Unit of the measured output.
    pub fn output_unit(&self) -> &str {
        match self.signal {
            Signal::Current => "mA",
            Signal::Voltage => "V",
            Signal::Rtd(_) | Signal::Thermocouple(_) => &self.unit,
        }
    }

    fn check(&self) -> Result<(), LineupError> {
        if self.high.partial_cmp(&self.low) != Some(std::cmp::Ordering::Greater) {
            return Err(LineupError(
                "the range needs a high value above the low value".into(),
            ));
        }
        if !(self.tolerance_pct > 0.0 && self.tolerance_pct <= 20.0) {
            return Err(LineupError(
                "the tolerance is above 0 and at most 20 % of span".into(),
            ));
        }
        Ok(())
    }

    /// The output at `percent` of the range.
    fn output_at(&self, percent: f64) -> f64 {
        signal_at(self.signal, percent)
            .unwrap_or(self.low + (self.high - self.low) * percent / 100.0)
    }

    /// The output's span.
    fn output_span(&self) -> f64 {
        self.output_at(100.0) - self.output_at(0.0)
    }

    /// The five points with their limits.
    pub fn expected(&self) -> Result<Vec<Expected>, LineupError> {
        self.check()?;
        let band = self.output_span() * self.tolerance_pct / 100.0;
        Ok(POINTS
            .iter()
            .map(|&percent| {
                let output = self.output_at(percent);
                Expected {
                    percent,
                    input: self.low + (self.high - self.low) * percent / 100.0,
                    output,
                    min: output - band,
                    max: output + band,
                }
            })
            .collect())
    }

    /// Judges measured readings.
    pub fn assess(&self, readings: &[Reading]) -> Result<Assessment, LineupError> {
        self.check()?;
        let span = self.output_span();
        let mut rows = Vec::new();
        let mut worst = 0.0_f64;
        let mut ends = [None, None];
        for r in readings {
            if !(0.0..=100.0).contains(&r.percent) {
                return Err(LineupError("a point is 0 to 100 % of the range".into()));
            }
            if rows.iter().any(|x: &Row| x.percent == r.percent) {
                return Err(LineupError(format!("{} % is listed twice", r.percent)));
            }
            let error = |v: f64| (v - self.output_at(r.percent)) / span * 100.0;
            let (up, down) = (r.up.map(error), r.down.map(error));
            if up.is_none() && down.is_none() {
                continue;
            }
            for e in [up, down].into_iter().flatten() {
                worst = worst.max(e.abs());
            }
            let mean = match (up, down) {
                (Some(a), Some(b)) => (a + b) / 2.0,
                (a, b) => a.or(b).unwrap_or(0.0),
            };
            if r.percent == 0.0 {
                ends[0] = Some(mean);
            } else if r.percent == 100.0 {
                ends[1] = Some(mean);
            }
            let limit = self.tolerance_pct + 1e-9;
            rows.push(Row {
                percent: r.percent,
                up_pct: up,
                down_pct: down,
                hysteresis_pct: up.zip(down).map(|(a, b)| (a - b).abs()),
                pass: [up, down].into_iter().flatten().all(|e| e.abs() <= limit),
            });
        }
        if rows.is_empty() {
            return Err(LineupError("enter at least one reading".into()));
        }
        rows.sort_by(|a, b| a.percent.total_cmp(&b.percent));
        let zero_pct = ends[0];
        let span_pct = ends[0].zip(ends[1]).map(|(z, f)| f - z);
        let mut notes = Vec::new();
        let failed = rows.iter().any(|r| !r.pass);
        let points_read = POINTS
            .iter()
            .filter(|p| rows.iter().any(|r| r.percent == **p))
            .count();
        if points_read < POINTS.len() {
            notes.push(format!(
                "only {points_read} of the 5 points were read, so this is not a full calibration"
            ));
        }
        if failed && let (Some(z), Some(s)) = (zero_pct, span_pct) {
            if z.abs() > self.tolerance_pct / 2.0 {
                notes.push(format!("adjust the zero: it is off by {z:+.3} % of span"));
            }
            if s.abs() > self.tolerance_pct / 2.0 {
                notes.push(format!("adjust the span: it is off by {s:+.3} %"));
            }
        }
        if let Some(h) = rows
            .iter()
            .filter_map(|r| r.hysteresis_pct)
            .reduce(f64::max)
            && h > self.tolerance_pct / 2.0
        {
            notes.push(format!(
                "hysteresis {h:.3} % of span: adjusting zero and span cannot remove it"
            ));
        }
        if !failed && worst > self.tolerance_pct * 0.75 {
            notes.push("the worst error uses more than three quarters of the tolerance".into());
        }
        let verdict = if failed {
            Level::Fail
        } else if points_read < POINTS.len() || worst > self.tolerance_pct * 0.75 {
            Level::Warn
        } else {
            Level::Ok
        };
        Ok(Assessment {
            rows,
            worst_pct: worst,
            zero_pct,
            span_pct,
            verdict,
            notes,
        })
    }

    /// The sheet and, with readings, their assessment as text.
    pub fn report(&self, readings: &[Reading]) -> Result<String, LineupError> {
        let unit = self.output_unit().to_owned();
        let mut out = format!(
            "Calibration{}{}: {} to {} {}, tolerance {} % of span\n\n",
            if self.tag.is_empty() { "" } else { " " },
            self.tag,
            self.low,
            self.high,
            self.unit,
            self.tolerance_pct
        );
        for e in self.expected()? {
            out.push_str(&format!(
                "  {:>3.0} %  apply {:.3} {}  expect {:.3} {unit}  ({:.3} to {:.3})\n",
                e.percent, e.input, self.unit, e.output, e.min, e.max
            ));
        }
        if readings.iter().all(|r| r.up.is_none() && r.down.is_none()) {
            return Ok(out);
        }
        let a = self.assess(readings)?;
        let pct = |v: Option<f64>| v.map_or("-".to_owned(), |v| format!("{v:+.3} %"));
        out.push_str("\nMeasured, error in percent of span:\n");
        for r in &a.rows {
            out.push_str(&format!(
                "  {:>3.0} %  up {}  down {}  {}\n",
                r.percent,
                pct(r.up_pct),
                pct(r.down_pct),
                if r.pass { "pass" } else { "FAIL" }
            ));
        }
        out.push_str(&format!(
            "worst error {:.3} %, zero {}, span {}\nResult: {}\n",
            a.worst_pct,
            pct(a.zero_pct),
            pct(a.span_pct),
            match a.verdict {
                Level::Ok => "PASS",
                Level::Warn => "PASS, check the notes",
                Level::Fail => "FAIL",
            }
        ));
        for n in &a.notes {
            out.push_str(&format!("  {n}\n"));
        }
        Ok(out)
    }
}
