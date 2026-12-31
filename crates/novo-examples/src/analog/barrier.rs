//! A 2-wire transmitter behind a zener barrier: the voltage left at the transmitter and the
//! comparison of the entity figures of barrier, cable and transmitter.
//!
//! The two barriers are neutral ones with our own estimated figures, not read from a maker. The
//! entity comparison uses the figures the user takes from the certificates; it is a calculation aid and not an assessment of
//! an intrinsically safe circuit, and it says what it leaves out.

use super::{Level, ohm_per_km};
use crate::lineup::LineupError;

/// Voltage lost in the diode return channel (estimate).
pub const DIODE_RETURN_V: f64 = 0.9;
/// Cable capacitance and inductance per metre when the data sheet is not at hand (estimate).
pub const CABLE_PF_PER_M: f64 = 200.0;
pub const CABLE_UH_PER_M: f64 = 1.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Barrier {
    HigherOhm,
    LowerOhm,
}

/// Estimated figures, chosen by us. 28 V is the usual class of a 24 V barrier.
struct BarrierData {
    name: &'static str,
    series_ohm: f64,
    /// Highest supply voltage of the supply loop.
    max_supply_v: f64,
    uo_v: f64,
    io_ma: f64,
    po_mw: f64,
}

impl Barrier {
    fn data(self) -> BarrierData {
        match self {
            Barrier::HigherOhm => BarrierData {
                name: "Zener barrier, higher resistance",
                series_ohm: 350.0,
                max_supply_v: 26.0,
                uo_v: 28.0,
                io_ma: 100.0,
                po_mw: 700.0,
            },
            Barrier::LowerOhm => BarrierData {
                name: "Zener barrier, lower resistance",
                series_ohm: 260.0,
                max_supply_v: 26.0,
                uo_v: 28.0,
                io_ma: 130.0,
                po_mw: 910.0,
            },
        }
    }

    pub fn from_word(word: &str) -> Option<Barrier> {
        match word {
            "higher_ohm" => Some(Barrier::HigherOhm),
            "lower_ohm" => Some(Barrier::LowerOhm),
            _ => None,
        }
    }
}

/// The entity figures of the field device, from its certificate. `None` is not known.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Entity {
    pub ui_v: Option<f64>,
    pub ii_ma: Option<f64>,
    pub pi_mw: Option<f64>,
    pub ci_nf: Option<f64>,
    pub li_uh: Option<f64>,
}

/// One barrier loop.
#[derive(Debug, Clone, PartialEq)]
pub struct BarrierLoop {
    pub tag: String,
    pub barrier: Barrier,
    pub supply_v: f64,
    pub tolerance_pct: f64,
    pub loop_max_ma: f64,
    pub tx_min_v: f64,
    pub length_m: f64,
    pub mm2: f64,
    /// The card input resistance.
    pub card_ohm: f64,
    pub cable_pf_per_m: f64,
    pub cable_uh_per_m: f64,
    /// Allowed external capacitance and inductance from the barrier certificate, for its group.
    pub co_nf: Option<f64>,
    pub lo_uh: Option<f64>,
    pub tx: Entity,
}

/// What the check says.
#[derive(Debug, Clone, PartialEq)]
pub struct BarrierResult {
    pub device_v: f64,
    pub lines: Vec<String>,
    pub checks: Vec<(Level, String)>,
}

impl BarrierResult {
    pub fn worst(&self) -> Level {
        self.checks.iter().map(|c| c.0).max().unwrap_or(Level::Ok)
    }
}

/// `ok` when the barrier's figure is within the device's limit, or a warning that it is not known.
fn within(name: &str, have: f64, limit: Option<f64>, unit: &str) -> (Level, String) {
    match limit {
        Some(l) if have <= l => (
            Level::Ok,
            format!("{name}: {have} {unit} within {l} {unit}"),
        ),
        Some(l) => (
            Level::Fail,
            format!("{name}: {have} {unit} exceeds {l} {unit}"),
        ),
        None => (
            Level::Warn,
            format!("{name} not checked: the certificate figure was not entered"),
        ),
    }
}

impl BarrierLoop {
    pub fn evaluate(&self) -> Result<BarrierResult, LineupError> {
        if !(12.0..=30.0).contains(&self.supply_v)
            || !(0.0..=30.0).contains(&self.tolerance_pct)
            || !(0.0..=5000.0).contains(&self.length_m)
        {
            return Err(LineupError(
                "supply 12 to 30 V, tolerance 0 to 30 %, cable 0 to 5000 m".into(),
            ));
        }
        let ohm = ohm_per_km(self.mm2)
            .ok_or_else(|| LineupError("use 0.5, 0.75, 1, 1.5 or 2.5 mm2".into()))?;
        let d = self.barrier.data();
        let wire = 2.0 * ohm / 1000.0 * self.length_m;
        let total = d.series_ohm + wire + self.card_ohm;
        let i = self.loop_max_ma / 1000.0;
        let low = self.supply_v * (1.0 - self.tolerance_pct / 100.0);
        let high = self.supply_v * (1.0 + self.tolerance_pct / 100.0);
        let device_v = low - DIODE_RETURN_V - i * total;
        let mut lines = vec![
            format!(
                "{}: series resistance {} ohm (estimate), diode return {DIODE_RETURN_V} V (estimate)",
                d.name, d.series_ohm
            ),
            format!(
                "{total:.0} ohm in the loop, {device_v:.2} V left at the transmitter at {:.1} mA",
                self.loop_max_ma
            ),
            "barrier figures are estimates: compare them with your barrier's certificate"
                .to_owned(),
        ];
        let mut checks = vec![(
            if device_v < self.tx_min_v {
                Level::Fail
            } else if device_v - self.tx_min_v < 1.0 {
                Level::Warn
            } else {
                Level::Ok
            },
            format!(
                "voltage margin {:+.2} V over the {} V the transmitter needs",
                device_v - self.tx_min_v,
                self.tx_min_v
            ),
        )];
        checks.push((
            if high > d.max_supply_v {
                Level::Fail
            } else {
                Level::Ok
            },
            format!(
                "supply up to {high:.2} V, the barrier takes {} V",
                d.max_supply_v
            ),
        ));
        checks.push(within("voltage Uo <= Ui", d.uo_v, self.tx.ui_v, "V"));
        checks.push(within("current Io <= Ii", d.io_ma, self.tx.ii_ma, "mA"));
        checks.push(within("power Po <= Pi", d.po_mw, self.tx.pi_mw, "mW"));
        let cable_nf = self.cable_pf_per_m * self.length_m / 1000.0;
        let cable_uh = self.cable_uh_per_m * self.length_m;
        lines.push(format!(
            "cable {cable_nf:.1} nF and {cable_uh:.0} uH ({} pF/m, {} uH/m)",
            self.cable_pf_per_m, self.cable_uh_per_m
        ));
        for (name, total, limit, unit) in [
            (
                "capacitance Ci + cable <= Co",
                self.tx.ci_nf.map(|c| c + cable_nf),
                self.co_nf,
                "nF",
            ),
            (
                "inductance Li + cable <= Lo",
                self.tx.li_uh.map(|l| l + cable_uh),
                self.lo_uh,
                "uH",
            ),
        ] {
            checks.push(match total {
                Some(t) => within(name, (t * 10.0).round() / 10.0, limit, unit),
                None => (
                    Level::Warn,
                    format!("{name} not checked: the device figure was not entered"),
                ),
            });
        }
        // Some certificates allow only half of Co and Lo when the device has both Ci and Li.
        if let (Some(ci), Some(li), Some(co), Some(lo)) =
            (self.tx.ci_nf, self.tx.li_uh, self.co_nf, self.lo_uh)
            && (ci + cable_nf > co / 2.0 || li + cable_uh > lo / 2.0)
        {
            checks.push((
                Level::Warn,
                "both Ci and Li are given and a total is over half of Co or Lo: read whether the certificate then allows only half".into(),
            ));
        }
        Ok(BarrierResult {
            device_v,
            lines,
            checks,
        })
    }

    /// The check as text.
    pub fn report(&self) -> Result<String, LineupError> {
        let r = self.evaluate()?;
        let verdict = match r.worst() {
            Level::Ok => "figures agree",
            Level::Warn => "CHECK",
            Level::Fail => "NOT OK",
        };
        let mut out = format!(
            "Barrier loop{}{}: {verdict}\n",
            if self.tag.is_empty() { "" } else { " " },
            self.tag
        );
        for l in &r.lines {
            out.push_str(&format!("  {l}\n"));
        }
        for (level, text) in &r.checks {
            let word = match level {
                Level::Ok => "ok",
                Level::Warn => "check",
                Level::Fail => "NOT OK",
            };
            out.push_str(&format!("  [{word}] {text}\n"));
        }
        out.push_str(
            "Not checked: the zone, the certificates' special conditions, the barrier's earthing, \
             cable separation, simple apparatus, the protection level and any reduction of Co and Lo the \
             certificate asks for when the device has both Ci and Li. A competent person \
             assesses the circuit; this is not that assessment.\n",
        );
        Ok(out)
    }
}
