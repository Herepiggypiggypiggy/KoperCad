//! Resistance thermometers and thermocouples wired straight to the input card: lead resistance
//! error, the card's error, the cold junction and cable length. No sensor or thermocouple standard
//! is quoted: the sensor's sensitivity and tolerance are planning figures, the card figures are
//! read from the maker's manual.

use super::{AnalogCard, Level, LoopResult, LoopSpec, Setup, Signal, Wiring, ohm_per_m};
use crate::lineup::LineupError;

/// The platinum element.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Rtd {
    Pt100,
    Pt1000,
}

impl Rtd {
    pub(super) fn name(self) -> &'static str {
        match self {
            Rtd::Pt100 => "Pt100",
            Rtd::Pt1000 => "Pt1000",
        }
    }

    /// Ohm per kelvin near room temperature (planning figure).
    fn ohm_per_k(self) -> f64 {
        match self {
            Rtd::Pt100 => 0.385,
            Rtd::Pt1000 => 3.85,
        }
    }
}

/// The thermocouple type.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tc {
    J,
    K,
    N,
    T,
}

impl Tc {
    pub(super) fn name(self) -> &'static str {
        match self {
            Tc::J => "J",
            Tc::K => "K",
            Tc::N => "N",
            Tc::T => "T",
        }
    }

    /// The Siemens card's operational limit for this type, kelvin (manual).
    fn card_error_k(self) -> f64 {
        match self {
            Tc::J => 1.9,
            Tc::K => 2.4,
            Tc::N => 2.9,
            Tc::T => 2.4,
        }
    }
}

/// Where a thermocouple's cold junction is measured.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TcReference {
    /// The sensor inside the card.
    Internal,
    /// A resistance thermometer at the card's reference channel.
    ExternalRtd,
}

/// Longest shielded cable the Siemens manual allows, in metres.
const SIEMENS_RTD_M: f64 = 200.0;
const SIEMENS_TC_M: f64 = 50.0;

pub(super) fn evaluate(l: &LoopSpec, s: &Setup) -> Result<LoopResult, LineupError> {
    let core = ohm_per_m(l.mm2, s.ambient_c)? * l.length_m;
    let card = s.card.data();
    let siemens = s.card == AnalogCard::SiemensAi8RtdTc;
    let mut r = LoopResult {
        name: l.name.clone(),
        wire_ohm: 0.0,
        burden_ohm: 0.0,
        output_ohm: None,
        device_v: None,
        cable_error_v: None,
        max_length_m: None,
        accuracy_rss_pct: 0.0,
        accuracy_worst_pct: 0.0,
        lines: Vec::new(),
        checks: Vec::new(),
    };
    if s.card == AnalogCard::SiemensAi8UiHf {
        r.checks.push((
            Level::Fail,
            format!(
                "{} has no resistance thermometer or thermocouple input",
                card.name
            ),
        ));
    }
    let mut parts: Vec<f64> = vec![s.sensor_error_k];
    let max = match l.signal {
        Signal::Rtd(element) => {
            r.wire_ohm = 2.0 * core;
            r.lines.push(format!(
                "{}, {}-wire to {}; {:.0} m of {} mm2 ({core:.2} ohm per core at {:.0} C)",
                element.name(),
                l.wiring.cores(),
                card.name,
                l.length_m,
                l.mm2,
                s.ambient_c
            ));
            let k = element.ohm_per_k();
            let (lead_k, how) = match l.wiring {
                Wiring::Two => ((2.0 * core) / k, "both leads add to the reading"),
                Wiring::Three => (
                    core * s.rtd_mismatch_pct / 100.0 / k,
                    "the card removes equal leads; what is left is the difference between cores",
                ),
                Wiring::Four => (0.0, "4-wire measurement, the leads drop out"),
            };
            r.lines
                .push(format!("lead error {lead_k:.2} K: {how} (estimate)"));
            let level = if lead_k <= 0.5 {
                Level::Ok
            } else if lead_k <= 2.0 {
                Level::Warn
            } else {
                Level::Fail
            };
            r.checks.push((
                level,
                format!("lead error {lead_k:.2} K (planning limits: 0.5 K fine, over 2 K not)"),
            ));
            if siemens && l.wiring == Wiring::Two {
                r.checks.push((
                    Level::Fail,
                    "the card measures 2-wire only for PTC sensors; use 3 or 4 wires".into(),
                ));
            }
            // The manual's operational limit for a standard range platinum sensor.
            let card_k = if siemens { 1.5 } else { 1.0 };
            parts.extend([card_k, lead_k]);
            siemens.then_some(SIEMENS_RTD_M)
        }
        Signal::Thermocouple(tc) => {
            r.lines.push(format!(
                "thermocouple type {} to {}; {:.0} m of extension cable",
                tc.name(),
                card.name,
                l.length_m
            ));
            r.checks.push((
                Level::Warn,
                format!(
                    "run type {} thermocouple or compensating cable to the card: copper cores add an error",
                    tc.name()
                ),
            ));
            let card_k = if siemens { tc.card_error_k() } else { 2.0 };
            let junction_k = match s.tc_reference {
                TcReference::Internal => {
                    r.checks.push((
                        Level::Warn,
                        "the card's own cold junction sensor is coarse; a Pt100 at the reference channel is better".into(),
                    ));
                    if siemens { 6.0 } else { 3.0 }
                }
                TcReference::ExternalRtd => {
                    if siemens {
                        1.5
                    } else {
                        1.0
                    }
                }
            };
            r.lines
                .push(format!("cold junction error {junction_k:.1} K"));
            parts.extend([card_k, junction_k]);
            siemens.then_some(SIEMENS_TC_M)
        }
        _ => unreachable!("temperature signals only"),
    };
    if let Some(m) = max {
        r.max_length_m = Some(m);
        r.checks.push((
            if l.length_m <= m {
                Level::Ok
            } else {
                Level::Fail
            },
            format!(
                "shielded cable {:.0} of at most {m:.0} m for this card",
                l.length_m
            ),
        ));
    }
    r.checks.push((
        Level::Ok,
        if siemens {
            "the card reports a broken wire on this input when wire break diagnostics is on".into()
        } else {
            "check that your card reports a broken sensor wire (estimate)".into()
        },
    ));
    let rss = parts.iter().map(|p| p * p).sum::<f64>().sqrt();
    let worst: f64 = parts.iter().sum();
    let span = l.high - l.low;
    r.accuracy_rss_pct = rss / span * 100.0;
    r.accuracy_worst_pct = worst / span * 100.0;
    r.lines.push(format!(
        "accuracy about {rss:.2} K, worst case {worst:.2} K over {} to {} {} (estimate)",
        l.low, l.high, l.unit
    ));
    r.lines.push(if siemens {
        "scaling: the card delivers the temperature itself, one count is 0.1 C".into()
    } else {
        "scaling: set the card to the sensor type; it delivers the temperature".into()
    });
    Ok(r)
}
