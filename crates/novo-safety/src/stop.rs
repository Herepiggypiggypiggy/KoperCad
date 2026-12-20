//! Stop categories (IEC 60204-1, 9.2.2) and what a safety function that
//! stops the machine has to state about them, with the emergency stop
//! requirements of ISO 13850 in our own words.

use std::fmt;

/// Stop category 0, 1 or 2.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum StopCategory {
    /// Power to the actuators is removed at once.
    C0,
    /// Controlled stop, power removed when the machine stands still.
    C1,
    /// Controlled stop, power stays on at standstill.
    C2,
}

impl StopCategory {
    pub fn from_number(n: i64) -> Option<Self> {
        match n {
            0 => Some(Self::C0),
            1 => Some(Self::C1),
            2 => Some(Self::C2),
            _ => None,
        }
    }

    pub fn number(self) -> u8 {
        match self {
            Self::C0 => 0,
            Self::C1 => 1,
            Self::C2 => 2,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::C0 => "stop category 0 (power off at once)",
            Self::C1 => "stop category 1 (controlled stop, then power off)",
            Self::C2 => "stop category 2 (controlled stop, power stays on)",
        }
    }
}

impl fmt::Display for StopCategory {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.label())
    }
}

/// What a safety function does.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    EmergencyStop,
    ProtectiveStop,
    Other,
}

/// How the function is reset after it has acted.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Reset {
    Manual,
    Automatic,
}

/// What the stop side of one safety function states.
#[derive(Debug, Clone, PartialEq)]
pub struct StopFacts {
    pub kind: Kind,
    pub category: Option<StopCategory>,
    /// Delay or standstill monitoring in seconds, for category 1.
    pub delay_s: Option<f64>,
    pub reset: Reset,
    /// Resetting restarts the machine by itself.
    pub restart_on_reset: bool,
    /// The sensor stays in the stopped state until reset by hand.
    pub latching: bool,
}

/// Findings about the stop side of a function, one sentence each.
pub fn stop_findings(f: &StopFacts) -> Vec<String> {
    let mut out = Vec::new();
    let estop = f.kind == Kind::EmergencyStop;
    match f.category {
        None if estop || f.kind == Kind::ProtectiveStop => out.push(
            "no stop category is stated; say whether it works as category 0, 1 or 2".to_owned(),
        ),
        Some(StopCategory::C2) if estop => {
            out.push("an emergency stop works as stop category 0 or 1, never 2".to_owned())
        }
        Some(StopCategory::C1) => match f.delay_s {
            Some(d) if d.is_finite() && d > 0.0 => {}
            _ => out.push(
                "stop category 1 needs the stop delay or standstill monitoring time stated"
                    .to_owned(),
            ),
        },
        _ => {}
    }
    if estop {
        if f.reset == Reset::Automatic {
            out.push("an emergency stop is reset by hand, not automatically".to_owned());
        }
        if !f.latching {
            out.push("an emergency stop device stays in the stopped state until it is reset by hand (latching)".to_owned());
        }
    }
    if (estop || f.kind == Kind::ProtectiveStop) && f.restart_on_reset {
        out.push(
            "resetting must not restart the machine by itself; a separate start command is needed"
                .to_owned(),
        );
    }
    out
}
