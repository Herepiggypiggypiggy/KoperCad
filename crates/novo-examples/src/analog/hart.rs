//! HART over a 4-20 mA loop: the modem needs a certain resistance in the loop, and too little of it
//! or adding it at the cost of the transmitter's voltage are the usual mistakes.

use super::{Level, LoopResult, LoopSpec, Setup, Wiring};

/// The loop resistance HART communication needs, read from the Siemens SITRANS P320/P420 data
/// sheet (230 to 1100 ohm). Another transmitter may state other limits.
pub const HART_MIN_OHM: f64 = 230.0;
pub const HART_MAX_OHM: f64 = 1100.0;
pub const HART_SOURCE: &str = "https://cache.industry.siemens.com/dl/files/052/109765052/att_1159019/v1/sitransp_p320_p420_fi01_en.pdf";
/// The resistor usually added when the loop has too little.
pub const HART_RESISTOR_OHM: f64 = 250.0;

/// Adds the HART checks of `l` to its loop budget `r`.
pub(super) fn check(l: &LoopSpec, s: &Setup, r: &mut LoopResult) {
    if l.isolated {
        r.checks.push((
            Level::Warn,
            "HART through an isolator only works if the isolator passes it on: check its data sheet"
                .into(),
        ));
        return;
    }
    let ohm = r.burden_ohm;
    r.lines.push(format!(
        "HART: {ohm:.0} ohm in the loop, needs {HART_MIN_OHM:.0} to {HART_MAX_OHM:.0} ohm ({HART_SOURCE})"
    ));
    if ohm > HART_MAX_OHM {
        r.checks.push((
            Level::Fail,
            format!("{ohm:.0} ohm is too much for HART, more than {HART_MAX_OHM:.0} ohm"),
        ));
        return;
    }
    if ohm >= HART_MIN_OHM {
        r.checks
            .push((Level::Ok, "enough loop resistance for HART".into()));
        return;
    }
    // A 2-wire transmitter pays for the resistor with its voltage.
    let left = match (l.wiring, r.device_v) {
        (Wiring::Two, Some(u)) => Some(u - HART_RESISTOR_OHM * s.loop_max_ma / 1000.0),
        _ => None,
    };
    let text =
        format!("only {ohm:.0} ohm: HART needs a {HART_RESISTOR_OHM:.0} ohm resistor in the loop");
    match left {
        Some(u) if u < s.tx_min_v => r.checks.push((
            Level::Fail,
            format!("{text}, but then only {u:.2} V is left at the transmitter"),
        )),
        Some(u) => r.checks.push((
            Level::Warn,
            format!("{text}; then {u:.2} V is left at the transmitter"),
        )),
        None => r.checks.push((Level::Warn, text)),
    }
}
