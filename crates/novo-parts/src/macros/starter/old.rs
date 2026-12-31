//! The autotransformer starter as earlier builds installed it: no star-point contactor, so
//! the winding ends were never joined and the motor got no reduced voltage. It is kept only so
//! that an untouched installed copy can be told from the user's own and brought up to date.

use novo_core::{Endpoint, Result, Value};

use super::{MacroFile, capture, parameter, start_stop};

#[doc(hidden)]
pub fn autotransformer_two_winding_drawing() -> Result<MacroFile> {
    capture(
        "Autotransformer starter",
        "Autotransformer starter: line contactor, autotransformer contactor, run contactor, overload relay, on-delay timer and the interlock between start and run",
        vec![
            parameter("power", Value::Float(37.0), "Motor power in kW"),
            parameter("time", Value::Float(8.0), "Start time in seconds"),
        ],
        &[
            "autotransformer",
            "starter",
            "reduced voltage",
            "motor",
            "transformer",
            "korndorfer",
        ],
        |s| {
            let f1 = s.device("-F1", "Main circuit fuses")?;
            let k3 = s.device("-K3", "Line contactor")?;
            let k2 = s.device("-K2", "Autotransformer contactor")?;
            let t1 = s.device("-T1", "Autotransformer, tap 65 %")?;
            let k1 = s.device("-K1", "Run contactor")?;
            let f2 = s.device("-F2", "Overload relay")?;
            let k4 = s.device("-K4", "Start time relay {time} s")?;
            let m1 = s.device("-M1", "Motor {power} kW")?;
            let f3 = s.device("-F3", "Control circuit breaker")?;
            let s0 = s.device("-S0", "Stop")?;
            let s1 = s.device("-S1", "Start")?;
            s.describe(m1, "power_kw", "{power}")?;
            s.describe(k4, "delay_s", "{time}")?;
            s.describe(m1, "start_method", "autotransformer")?;
            s.describe(m1, "start_tap", "0.65")?;
            let f1s = s.put("iec/protection/fuse_3p", 40.0, 40.0, f1, true)?;
            let k3m = s.put("iec/contactors/main_3p", 40.0, 72.0, k3, false)?;
            let k2m = s.put("iec/contactors/main_3p", 40.0, 104.0, k2, false)?;
            let t1s = s.put(
                "iec/transformers/autotransformer_3ph",
                40.0,
                136.0,
                t1,
                true,
            )?;
            let k1m = s.put("iec/contactors/main_3p", 88.0, 136.0, k1, false)?;
            let f2s = s.put("iec/protection/overload_relay", 40.0, 208.0, f2, true)?;
            let m1s = s.put("iec/motors/motor_3ph", 40.0, 248.0, m1, true)?;
            s.pe_entry(64.0, 40.0, (m1s, 3))?;
            let x = |p: u16| 40.0 + 8.0 * f64::from(p);
            for p in 0..3u16 {
                let i = usize::from(p);
                s.wire((f1s, 2 * p + 1), (k3m, 2 * p))?;
                // Line contactor out: a tap per phase to the start and the run contactor.
                let up = s.junction(x(p), [100.0, 96.0, 92.0][i])?;
                s.tx.connect(Endpoint::pin(k3m, 2 * p + 1), Endpoint::junction(up))?;
                s.tx.connect(Endpoint::junction(up), Endpoint::pin(k2m, 2 * p))?;
                s.wire_via(
                    Endpoint::junction(up),
                    Endpoint::pin(k1m, 2 * p),
                    &[(88.0 + 8.0 * f64::from(p), [100.0, 96.0, 92.0][i])],
                )?;
                s.wire((k2m, 2 * p + 1), (t1s, p))?;
                // The tap and the run contactor meet in front of the overload relay.
                let down = s.junction(x(p), [200.0, 196.0, 192.0][i])?;
                s.tx.connect(Endpoint::pin(t1s, 3 + p), Endpoint::junction(down))?;
                s.tx.connect(Endpoint::junction(down), Endpoint::pin(f2s, 2 * p))?;
                s.wire_via(
                    Endpoint::pin(k1m, 2 * p + 1),
                    Endpoint::junction(down),
                    &[(88.0 + 8.0 * f64::from(p), [200.0, 196.0, 192.0][i])],
                )?;
                s.wire((f2s, 2 * p + 1), (m1s, p))?;
            }
            // Control as for the star-delta starter: the line contactor and the timer start
            // together, the transformer contactor first, the run contactor after the delay.
            let thermal = start_stop(s, 140.0, [f3, s0, s1, k3, f2])?;
            let k3c = s.put("iec/coils/contactor", 140.0, 168.0, k3, true)?;
            let k4c = s.put("iec/coils/timer_on_delay", 164.0, 168.0, k4, true)?;
            let k4n = s.put("iec/contacts/nc_delay_on", 188.0, 168.0, k4, false)?;
            let k4o = s.put("iec/contacts/no_delay_on", 212.0, 168.0, k4, false)?;
            let k1i = s.put("iec/contacts/nc", 188.0, 192.0, k1, false)?;
            let k2i = s.put("iec/contacts/nc", 212.0, 192.0, k2, false)?;
            let k2c = s.put("iec/coils/contactor", 188.0, 216.0, k2, true)?;
            let k1c = s.put("iec/coils/contactor", 212.0, 216.0, k1, true)?;
            s.bus(
                160.0,
                &[(thermal, 1), (k3c, 0), (k4c, 0), (k4n, 0), (k4o, 0)],
            )?;
            s.wire((k4n, 1), (k1i, 0))?;
            s.wire((k1i, 1), (k2c, 0))?;
            s.wire((k4o, 1), (k2i, 0))?;
            s.wire((k2i, 1), (k1c, 0))?;
            s.bus(248.0, &[(k3c, 1), (k4c, 1), (k2c, 1), (k1c, 1)])?;
            Ok(())
        },
    )
}
