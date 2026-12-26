//! Analog signal loops (4-20 mA, 0-10 V, resistance thermometers and thermocouples): the loop resistance, burden and voltage budget, the
//! cable error, the accuracy budget and, in [`draw`], the drawn cabinet. The PLC kit's analog loop
//! wizard (T8) runs this; it writes no PLC program.
//!
//! Planning calculation, not a proof: every figure that is not read from a maker data sheet is an
//! estimate the user can change. Copper is flexible conductor (planning resistances per
//! km at 20 C), corrected for temperature.

mod barrier;
mod calibration;
mod draw;
mod hart;
mod index;
mod inject;
mod instruments;
mod iolink;
mod junction;
mod loopcheck;
mod output;
mod scaling;
mod setpoints;
mod supply;
mod temperature;

pub use barrier::{
    Barrier, BarrierLoop, BarrierResult, CABLE_PF_PER_M, CABLE_UH_PER_M, DIODE_RETURN_V, Entity,
    Z787F_SOURCE, Z787H_SOURCE,
};
pub use calibration::{Assessment, Calibration, Expected, POINTS, Reading, Row};
pub use draw::{AnalogProject, TextPage};
pub use hart::{HART_MAX_OHM, HART_MIN_OHM, HART_RESISTOR_OHM, HART_SOURCE};
pub use index::{
    Finding, INDEX_KEY, IndexBox, IndexEntry, IndexSetpoint, IndexSignal, InstrumentIndex,
};
pub use inject::{InjectLoop, Injection};
pub use instruments::{Instrument, InstrumentList, Measured, ranges_from_csv};
pub use iolink::{IOLINK_MIN_V, IOLINK_SOURCE, IoLinkPort, PortResult, check_ports, ports_report};
pub use junction::{
    Allocation, CableFill, FieldDevice, FieldSignal, JunctionBox, JunctionPlan, JunctionResult,
};
pub use loopcheck::{CheckSheet, CheckStep, check_sheets, sheet_pages, sheets_report};
pub use output::{
    OnStop, OutputCard, Position, Valve, ValveRow, valve_pages, valve_rows, valves_report,
};
pub use scaling::{Chain, Point, Scaling, chain, counts, signal_at};
pub use setpoints::{Limit, Setpoint, SetpointList, SetpointRange, SetpointRow};
pub use supply::{BRANCH_A, LoopSupply};
pub use temperature::{Rtd, Tc, TcReference};

use crate::lineup::LineupError;

/// What the signal is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Signal {
    /// 4 to 20 mA.
    Current,
    /// 0 to 10 V.
    Voltage,
    /// A resistance thermometer wired straight to the card.
    Rtd(Rtd),
    /// A thermocouple wired straight to the card.
    Thermocouple(Tc),
}

/// How many cores the field device uses.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Wiring {
    /// Loop powered.
    Two,
    /// Supply, common 0 V and signal.
    Three,
    /// Separate supply and signal pairs.
    Four,
}

impl Wiring {
    fn words(self) -> &'static str {
        match self {
            Wiring::Two => "2-wire",
            Wiring::Three => "3-wire",
            Wiring::Four => "4-wire",
        }
    }

    pub(crate) fn cores(self) -> usize {
        match self {
            Wiring::Two => 2,
            Wiring::Three => 3,
            Wiring::Four => 4,
        }
    }
}

/// The analog input card the loops end on.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AnalogCard {
    /// Planning values (estimate), 4 channels.
    Generic,
    /// Siemens S7-1500 AI 8xU/I HF, 6ES7531-7NF00-0AB0 (data sheet values).
    SiemensAi8UiHf,
    /// Siemens S7-1500 AI 8xU/I/RTD/TC ST, 6ES7531-7KF00-0AB0 (manual values).
    SiemensAi8RtdTc,
}

/// Where the Siemens card figures are read.
pub const SIEMENS_AI_SOURCE: &str =
    "https://automatyka24.pl/file/134017,6ES75317NF000AB0_datasheet_en.pdf";
/// The Siemens card's manual (A5E36649087-AB): the wire break current limit is set to
/// 1.185 mA (default) or 3.6 mA.
pub const SIEMENS_AI_MANUAL: &str = "https://cache.industry.siemens.com/dl/files/587/109483587/att_896036/v1/s71500_ai_8xu_i_hf_manual_en-US_en-US.pdf";
/// The Siemens U/I/RTD/TC card's manual (A5E03484864-AC).
pub const SIEMENS_RTD_SOURCE: &str = "https://cache.industry.siemens.com/dl/files/205/59193205/att_112065/v1/s71500_ai_8xu_i_rtd_tc_st_manual_en-US_en-US.pdf";
/// Where the Phoenix Contact isolator figures are read.
pub const PHOENIX_RPSS_SOURCE: &str =
    "https://assets.rs-online.com/v1699884506/Datasheets/008cd4e63d392d1b5c8d079a228521b6.pdf";

/// The figures of an input card.
pub(crate) struct CardData {
    pub name: &'static str,
    pub order: &'static str,
    pub channels: usize,
    pub current_ohm: f64,
    pub voltage_ohm: f64,
    pub accuracy_pct: f64,
    /// Loop current below which the card reports a broken wire.
    pub wire_break_ma: f64,
    pub source: Option<&'static str>,
}

impl AnalogCard {
    pub(crate) fn data(self) -> CardData {
        match self {
            AnalogCard::Generic => CardData {
                name: "planning card",
                order: "PLC-AI4-UI",
                channels: 4,
                current_ohm: 250.0,
                voltage_ohm: 100_000.0,
                accuracy_pct: 0.3,
                wire_break_ma: 3.6,
                source: None,
            },
            AnalogCard::SiemensAi8UiHf => CardData {
                name: "Siemens AI 8xU/I HF",
                order: "6ES7531-7NF00-0AB0",
                channels: 8,
                current_ohm: 67.0,
                voltage_ohm: 100_000.0,
                accuracy_pct: 0.1,
                wire_break_ma: 1.185,
                source: Some(SIEMENS_AI_SOURCE),
            },
            AnalogCard::SiemensAi8RtdTc => CardData {
                name: "Siemens AI 8xU/I/RTD/TC ST",
                order: "6ES7531-7KF00-0AB0",
                channels: 8,
                current_ohm: 67.0,
                voltage_ohm: 100_000.0,
                accuracy_pct: 0.3,
                wire_break_ma: 1.185,
                source: Some(SIEMENS_RTD_SOURCE),
            },
        }
    }
}

/// The isolator (repeater power supply) used by the loops that have one.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Isolator {
    /// Planning values (estimate).
    Generic,
    /// Phoenix Contact MINI MCR-2-RPSS-I-I, 2902014 (data sheet values, current signals only).
    PhoenixRpss,
}

pub(crate) struct IsolatorData {
    pub name: &'static str,
    /// Voltage it gives a loop powered transmitter, at full current.
    pub feed_v: f64,
    pub current_in_ohm: f64,
    pub current_in_diode_v: f64,
    pub voltage_in_ohm: f64,
    pub max_load_ohm: f64,
    pub min_voltage_load_ohm: f64,
    pub accuracy_pct: f64,
    pub source: Option<&'static str>,
}

impl Isolator {
    pub(crate) fn data(self, signal: Signal) -> IsolatorData {
        // The maker isolator takes current only; a voltage loop uses the planning isolator.
        if self == Isolator::PhoenixRpss && signal == Signal::Current {
            return IsolatorData {
                name: "Phoenix Contact MINI MCR-2-RPSS-I-I",
                feed_v: 19.5,
                current_in_ohm: 68.0,
                current_in_diode_v: 0.7,
                voltage_in_ohm: 0.0,
                max_load_ohm: 600.0,
                min_voltage_load_ohm: 0.0,
                accuracy_pct: 0.05,
                source: Some(PHOENIX_RPSS_SOURCE),
            };
        }
        IsolatorData {
            name: "planning isolator",
            feed_v: 17.0,
            current_in_ohm: 100.0,
            current_in_diode_v: 0.0,
            voltage_in_ohm: 200_000.0,
            max_load_ohm: 500.0,
            min_voltage_load_ohm: 2_000.0,
            accuracy_pct: 0.2,
            source: None,
        }
    }
}

/// What all loops of a project share.
#[derive(Debug, Clone, PartialEq)]
pub struct Setup {
    pub supply_v: f64,
    /// The supply may be this much low.
    pub tolerance_pct: f64,
    pub ambient_c: f64,
    /// Highest loop current that must still be driven (the transmitter's fault-high current).
    pub loop_max_ma: f64,
    /// Wire break limit of the card input, or 0 for the card's own figure.
    pub wire_break_ma: f64,
    /// Lowest terminal voltage the field device works on.
    pub tx_min_v: f64,
    /// Largest load an active (3 or 4-wire) current output drives.
    pub tx_max_load_ohm: f64,
    /// Own supply current of a 3 or 4-wire field device.
    pub tx_supply_ma: f64,
    /// Smallest load a voltage output takes.
    pub tx_min_load_ohm: f64,
    pub tx_accuracy_pct: f64,
    /// Wiring inside the cabinet, one way.
    pub panel_m: f64,
    pub panel_mm2: f64,
    pub card: AnalogCard,
    pub isolator: Isolator,
    pub shield_both_ends: bool,
    /// Tolerance of a temperature sensor itself, in kelvin (estimate).
    pub sensor_error_k: f64,
    /// How much the cores of a 3-wire RTD differ, in percent of one core (estimate).
    pub rtd_mismatch_pct: f64,
    /// Where a thermocouple's reference junction is measured.
    pub tc_reference: TcReference,
}

impl Default for Setup {
    fn default() -> Self {
        Setup {
            supply_v: 24.0,
            tolerance_pct: 10.0,
            ambient_c: 35.0,
            loop_max_ma: 22.0,
            wire_break_ma: 0.0,
            tx_min_v: 12.0,
            tx_max_load_ohm: 750.0,
            tx_supply_ma: 30.0,
            tx_min_load_ohm: 10_000.0,
            tx_accuracy_pct: 0.25,
            panel_m: 3.0,
            panel_mm2: 0.75,
            card: AnalogCard::Generic,
            isolator: Isolator::Generic,
            shield_both_ends: false,
            sensor_error_k: 1.5,
            rtd_mismatch_pct: 2.0,
            tc_reference: TcReference::Internal,
        }
    }
}

/// One signal loop.
#[derive(Debug, Clone, PartialEq)]
pub struct LoopSpec {
    pub name: String,
    pub signal: Signal,
    pub wiring: Wiring,
    pub isolated: bool,
    /// Field cable, one way.
    pub length_m: f64,
    pub mm2: f64,
    /// Engineering range: the value at 4 mA or 0 V, and at 20 mA or 10 V.
    pub low: f64,
    pub high: f64,
    pub unit: String,
}

/// How bad a finding is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Level {
    Ok,
    Warn,
    Fail,
}

/// The budget of one loop.
#[derive(Debug, Clone, PartialEq)]
pub struct LoopResult {
    pub name: String,
    /// Field cable resistance, out and back.
    pub wire_ohm: f64,
    /// Everything the signal source has to drive.
    pub burden_ohm: f64,
    /// The isolator output's own load, when there is an isolator.
    pub output_ohm: Option<f64>,
    /// Voltage left at the field device at full current, when the loop or cable powers it.
    pub device_v: Option<f64>,
    /// Voltage error the cable adds to a 0-10 V signal.
    pub cable_error_v: Option<f64>,
    /// Longest field cable the budget allows, one way.
    pub max_length_m: Option<f64>,
    pub accuracy_rss_pct: f64,
    pub accuracy_worst_pct: f64,
    /// The text of the budget, one line each.
    pub lines: Vec<String>,
    pub checks: Vec<(Level, String)>,
}

impl LoopResult {
    pub fn worst(&self) -> Level {
        self.checks.iter().map(|c| c.0).max().unwrap_or(Level::Ok)
    }

    pub fn report(&self) -> String {
        let verdict = match self.worst() {
            Level::Ok => "OK",
            Level::Warn => "CHECK",
            Level::Fail => "NOT OK",
        };
        let mut out = format!("{}: {verdict}\n", self.name);
        for l in &self.lines {
            out.push_str(&format!("  {l}\n"));
        }
        for (level, text) in &self.checks {
            let word = match level {
                Level::Ok => "ok",
                Level::Warn => "check",
                Level::Fail => "NOT OK",
            };
            out.push_str(&format!("  [{word}] {text}\n"));
        }
        out
    }
}

/// IEC 60228 class 5 conductor resistance at 20 C in ohm per km.
pub(crate) fn ohm_per_km(mm2: f64) -> Option<f64> {
    [
        (0.5, 39.0),
        (0.75, 26.0),
        (1.0, 19.5),
        (1.5, 13.3),
        (2.5, 7.98),
    ]
    .into_iter()
    .find(|(a, _)| (a - mm2).abs() < 1e-9)
    .map(|(_, r)| r)
}

/// Resistance of one core per metre at `ambient_c`.
fn ohm_per_m(mm2: f64, ambient_c: f64) -> Result<f64, LineupError> {
    let r20 = ohm_per_km(mm2).ok_or_else(|| {
        LineupError(format!(
            "no cross section of {mm2} mm2: use 0.5, 0.75, 1, 1.5 or 2.5"
        ))
    })?;
    Ok(r20 / 1000.0 * (1.0 + 0.003_93 * (ambient_c - 20.0)))
}

fn check_loop(l: &LoopSpec, s: &Setup) -> Result<(), LineupError> {
    let n = &l.name;
    if matches!(l.signal, Signal::Rtd(_) | Signal::Thermocouple(_)) && l.isolated {
        return Err(LineupError(format!(
            "{n}: a temperature sensor goes straight to the card; for an isolated or transmitter loop choose 4-20 mA"
        )));
    }
    if matches!(l.signal, Signal::Thermocouple(_)) && l.wiring != Wiring::Two {
        return Err(LineupError(format!("{n}: a thermocouple has 2 wires")));
    }
    if n.trim().is_empty() {
        return Err(LineupError("every loop needs a name".into()));
    }
    if l.signal == Signal::Voltage && l.wiring == Wiring::Two {
        return Err(LineupError(format!(
            "{n}: a 2-wire transmitter gives a current, not 0-10 V; choose 3 or 4 wires"
        )));
    }
    if !(0.0..=5000.0).contains(&l.length_m) {
        return Err(LineupError(format!("{n}: cable length is 0 to 5000 m")));
    }
    if l.high.partial_cmp(&l.low) != Some(std::cmp::Ordering::Greater) {
        return Err(LineupError(format!(
            "{n}: the range needs a high value above the low value"
        )));
    }
    ohm_per_m(l.mm2, s.ambient_c)?;
    Ok(())
}

/// The budget of one loop.
pub fn evaluate(l: &LoopSpec, s: &Setup) -> Result<LoopResult, LineupError> {
    check_loop(l, s)?;
    if matches!(l.signal, Signal::Rtd(_) | Signal::Thermocouple(_)) {
        return temperature::evaluate(l, s);
    }
    let core = ohm_per_m(l.mm2, s.ambient_c)? * l.length_m;
    let panel = 2.0 * ohm_per_m(s.panel_mm2, s.ambient_c)? * s.panel_m;
    let card = s.card.data();
    let iso = l.isolated.then(|| s.isolator.data(l.signal));
    let u_min = s.supply_v * (1.0 - s.tolerance_pct / 100.0);
    let mut r = LoopResult {
        name: l.name.clone(),
        wire_ohm: 2.0 * core,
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
    let signal = match l.signal {
        Signal::Current => "4-20 mA",
        _ => "0-10 V",
    };
    let via = iso
        .as_ref()
        .map_or(String::new(), |i| format!(" through {}", i.name));
    r.lines.push(format!(
        "{signal}, {}{via} to {}; {:.0} m of {} mm2 ({:.2} ohm out and back at {:.0} C)",
        l.wiring.words(),
        card.name,
        l.length_m,
        l.mm2,
        2.0 * core,
        s.ambient_c
    ));
    // The longest run for which `fixed + k x core resistance` stays within `limit`.
    let per_m = ohm_per_m(l.mm2, s.ambient_c)?;
    let reach = |fixed: f64, k: f64, limit: f64| ((limit - fixed) / (k * per_m)).max(0.0);
    let mut lengths: Vec<f64> = Vec::new();

    match l.signal {
        Signal::Current => {
            let i = s.loop_max_ma / 1000.0;
            // What the source drives: with an isolator its input, else the card.
            let (input, what) = match &iso {
                Some(d) => (
                    d.current_in_ohm + d.current_in_diode_v / i,
                    "isolator input",
                ),
                None => (card.current_ohm + panel, "card input and panel wiring"),
            };
            match l.wiring {
                Wiring::Two => {
                    // A repeater supply gives its voltage at its terminals, input included.
                    let (source_v, series) = match &iso {
                        Some(d) => (d.feed_v, 0.0),
                        None => (u_min, input),
                    };
                    r.burden_ohm = 2.0 * core + series;
                    let u = source_v - i * r.burden_ohm;
                    r.device_v = Some(u);
                    lengths.push(reach(series, 2.0, (source_v - s.tx_min_v) / i));
                    r.lines.push(format!(
                        "{source_v:.1} V source, {:.1} mA: {u:.2} V left at the transmitter (needs {:.1} V)",
                        s.loop_max_ma, s.tx_min_v
                    ));
                }
                Wiring::Three | Wiring::Four => {
                    r.burden_ohm = 2.0 * core + input;
                    lengths.push(reach(input, 2.0, s.tx_max_load_ohm));
                    r.lines.push(format!(
                        "load on the transmitter output {:.1} ohm ({what} {input:.0} ohm), limit {:.0} ohm",
                        r.burden_ohm, s.tx_max_load_ohm
                    ));
                    let ok = r.burden_ohm <= s.tx_max_load_ohm;
                    r.checks.push((
                        if ok { Level::Ok } else { Level::Fail },
                        format!(
                            "current output burden {:.0} of {:.0} ohm",
                            r.burden_ohm, s.tx_max_load_ohm
                        ),
                    ));
                }
            }
            if let Some(d) = &iso {
                let load = card.current_ohm + panel;
                r.output_ohm = Some(load);
                r.checks.push((
                    if load <= d.max_load_ohm {
                        Level::Ok
                    } else {
                        Level::Fail
                    },
                    format!(
                        "isolator output load {load:.1} of {:.0} ohm",
                        d.max_load_ohm
                    ),
                ));
            }
            let (limit, from) = if s.wire_break_ma > 0.0 {
                (s.wire_break_ma, "your figure")
            } else if card.source.is_some() {
                (
                    card.wire_break_ma,
                    "card manual default, the card can also be set to 3.6 mA",
                )
            } else {
                (
                    card.wire_break_ma,
                    "estimate, set it from your card's manual",
                )
            };
            r.checks.push((
                Level::Ok,
                format!("the card reports a broken wire below {limit} mA ({from})"),
            ));
        }
        Signal::Rtd(_) | Signal::Thermocouple(_) => unreachable!("handled above"),
        Signal::Voltage => {
            let input = iso.as_ref().map_or(card.voltage_ohm, |d| d.voltage_in_ohm);
            let i_sig = 10.0 / input;
            // Wiring between the field and whatever takes the signal.
            let one_way = core + if iso.is_none() { panel / 2.0 } else { 0.0 };
            r.burden_ohm = input + 2.0 * one_way;
            let i_q = s.tx_supply_ma / 1000.0;
            let error = match l.wiring {
                // The 0 V core carries the supply current and lifts the sensor's ground.
                Wiring::Three => (i_q - i_sig) * one_way,
                _ => -i_sig * 2.0 * one_way,
            };
            r.cable_error_v = Some(error);
            let pct = (error / 10.0 * 100.0).abs();
            r.lines.push(format!(
                "input {:.0} kohm draws {:.3} mA; the cable shifts the reading by {:+.4} V ({pct:.3} % of 10 V)",
                input / 1000.0,
                i_sig * 1000.0,
                error
            ));
            let level = if pct <= 0.5 {
                Level::Ok
            } else if pct <= 2.0 {
                Level::Warn
            } else {
                Level::Fail
            };
            r.checks.push((
                level,
                format!("cable error {pct:.2} % (planning limits: 0.5 % fine, over 2 % not)"),
            ));
            // 2 % of 10 V back to a length.
            let k = match l.wiring {
                Wiring::Three => (i_q - i_sig).abs(),
                _ => 2.0 * i_sig,
            };
            if k > 0.0 {
                lengths.push(reach(one_way - core, 1.0, 0.2 / k));
            }
            if input < s.tx_min_load_ohm {
                r.checks.push((
                    Level::Fail,
                    format!(
                        "the input loads the sensor output with {input:.0} ohm; it wants at least {:.0} ohm",
                        s.tx_min_load_ohm
                    ),
                ));
            }
            if let Some(d) = &iso {
                r.output_ohm = Some(card.voltage_ohm);
                r.checks.push((
                    if card.voltage_ohm >= d.min_voltage_load_ohm {
                        Level::Ok
                    } else {
                        Level::Fail
                    },
                    format!(
                        "isolator output load {:.0} ohm, at least {:.0} ohm",
                        card.voltage_ohm, d.min_voltage_load_ohm
                    ),
                ));
            }
            r.checks.push((
                Level::Warn,
                "0-10 V has no live zero: a broken wire reads the same as the bottom of the range"
                    .into(),
            ));
        }
    }

    // The supply at the far end of a 3-wire cable (the loop-powered case is checked above).
    if l.wiring == Wiring::Three {
        let i_q = s.tx_supply_ma / 1000.0;
        let i_sig = match l.signal {
            Signal::Current => s.loop_max_ma / 1000.0,
            _ => 0.001,
        };
        let u = u_min - (2.0 * i_q + i_sig) * core;
        r.device_v = Some(u);
        lengths.push(reach(0.0, 1.0, (u_min - s.tx_min_v) / (2.0 * i_q + i_sig)));
        r.lines.push(format!(
            "supply at the sensor {u:.2} V (needs {:.1} V)",
            s.tx_min_v
        ));
    }
    r.max_length_m = lengths.into_iter().reduce(f64::min);
    if let Some(u) = r.device_v {
        let margin = u - s.tx_min_v;
        let level = if margin < 0.0 {
            Level::Fail
        } else if margin < 1.0 {
            Level::Warn
        } else {
            Level::Ok
        };
        r.checks
            .insert(0, (level, format!("voltage margin {margin:+.2} V")));
    }
    if let Some(m) = r.max_length_m {
        r.lines
            .push(format!("longest field cable about {} m", m.floor()));
    }

    let mut parts = vec![s.tx_accuracy_pct, card.accuracy_pct];
    if let Some(d) = &iso {
        parts.push(d.accuracy_pct);
    }
    if let Some(e) = r.cable_error_v {
        parts.push((e / 10.0 * 100.0).abs());
    }
    r.accuracy_rss_pct = parts.iter().map(|p| p * p).sum::<f64>().sqrt();
    r.accuracy_worst_pct = parts.iter().sum();
    let span = l.high - l.low;
    r.lines.push(format!(
        "accuracy about {:.2} % ({:.4} {}), worst case {:.2} % (estimate)",
        r.accuracy_rss_pct,
        r.accuracy_rss_pct * span / 100.0,
        l.unit,
        r.accuracy_worst_pct
    ));
    let (bottom, top) = match l.signal {
        Signal::Current => ("4 mA", "20 mA"),
        _ => ("0 V", "10 V"),
    };
    r.lines.push(format!(
        "scaling: {bottom} = 0 counts = {} {u}, {top} = 27648 counts = {} {u}; one count = {:.5} {u}",
        l.low,
        l.high,
        span / 27648.0,
        u = l.unit
    ));
    Ok(r)
}
