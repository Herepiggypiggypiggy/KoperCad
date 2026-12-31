//! What the input card and the program see when a loop carries a given current or voltage: the
//! raw value, the scaled value and the state a commissioning engineer would read.

use super::{AnalogCard, Level, Signal, counts};

/// Raw count at the top of the nominal range.
const NOMINAL: f64 = 27648.0;

/// The loop being injected.
#[derive(Debug, Clone, PartialEq)]
pub struct InjectLoop {
    pub signal: Signal,
    pub card: AnalogCard,
    pub low: f64,
    pub high: f64,
    pub unit: String,
    pub alarm_low: Option<f64>,
    pub alarm_high: Option<f64>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Injection {
    pub counts: i64,
    /// The program's value; `None` when the card reports a fault.
    pub value: Option<f64>,
    pub state: String,
    pub level: Level,
}

impl InjectLoop {
    /// The unit of the injected signal.
    pub fn signal_unit(&self) -> &'static str {
        match self.signal {
            Signal::Voltage => "V",
            _ => "mA",
        }
    }

    /// Lowest and highest signal the injector offers.
    pub fn signal_range(&self) -> (f64, f64) {
        match self.signal {
            Signal::Voltage => (0.0, 12.0),
            _ => (0.0, 24.0),
        }
    }

    /// The signal at `percent` of the range.
    pub fn signal_at(&self, percent: f64) -> f64 {
        super::signal_at(self.signal, percent).unwrap_or(0.0)
    }

    pub fn inject(&self, signal: f64) -> Injection {
        let c = counts(self.signal, signal);
        let break_ma = self.card.data().wire_break_ma;
        if self.signal == Signal::Current && signal < break_ma {
            return Injection {
                counts: 32767,
                value: None,
                state: format!(
                    "broken wire: below {break_ma} mA a card with wire break diagnostics on reads 32767; off, the raw value follows the signal down to 1.185 mA (-4864) and reads -32768 below that. See the card's manual"
                ),
                level: Level::Fail,
            };
        }
        if c == 32767 {
            return Injection {
                counts: c,
                value: None,
                state: "overflow: above the overshoot range".into(),
                level: Level::Fail,
            };
        }
        let value = self.low + (self.high - self.low) * c as f64 / NOMINAL;
        let (state, level) = if self.alarm_high.is_some_and(|a| value >= a) {
            ("high alarm".to_owned(), Level::Warn)
        } else if self.alarm_low.is_some_and(|a| value <= a) {
            ("low alarm".to_owned(), Level::Warn)
        } else if c > NOMINAL as i64 {
            ("above the range (overshoot)".to_owned(), Level::Warn)
        } else if c < 0 {
            ("below the range (undershoot)".to_owned(), Level::Warn)
        } else if self.signal == Signal::Voltage && signal <= 0.0 {
            (
                "bottom of the range, and what a broken 0-10 V wire reads too".to_owned(),
                Level::Warn,
            )
        } else {
            ("normal".to_owned(), Level::Ok)
        };
        Injection {
            counts: c,
            value: Some(value),
            state,
            level,
        }
    }
}
