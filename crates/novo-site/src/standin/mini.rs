//! The core `mini-site`: a pump fills a tank, a belt takes product, a PLC runs both and an
//! E-stop chain stops everything. Built only from stand-ins, so it needs no add-on.
//!
//! Machines (instance names are the signal prefixes):
//! - `OP`: the operator and the outside world. Nobody writes its ports; set them with
//!   `world.set("OP.draw", ..)`: `draw` m³/h taken from the tank, `offer` (an item waits at the
//!   belt inlet), `blocked` (the belt discharge is blocked), `button` (E-stop pressed), `reset`,
//!   `trip` (pump protection trips), `pump_reset`.
//! - `ES`: E-stop chain, one button.
//! - `PLC`: level control of the pump (on at 30 percent, off at 70) and the belt run command.
//! - `PUMP`: 2.2 kW pump, 20 m³/h at full speed.
//! - `TANK`: 2 m² by 2 m.
//! - `BELT`: 4 m at 0.5 m/s, item pitch 0.4 m.
//!
//! Planning model: values are typical, not a design.

use super::{
    Belt, BeltParams, EStopChain, MotorLoad, MotorParams, PlcStandin, Rule, SiteWorld, Source,
    Tank, TankParams,
};

/// The fixed step of the mini-site in seconds.
pub const MINI_DT_S: f64 = 0.01;

/// Builds the mini-site world. The E-stop chain starts open: set `OP.reset` for one step to start.
pub fn build_mini_site() -> SiteWorld {
    let mut w = SiteWorld::new(MINI_DT_S);
    w.add(Source::new("OP", &[]));
    w.add(EStopChain::new("ES", 1));
    w.add(PlcStandin::new(
        "PLC",
        0.01,
        vec![
            Rule::Hysteresis {
                input: "level".into(),
                on_at_or_below: 30.0,
                off_at_or_above: 70.0,
                output: "fill".into(),
            },
            Rule::And {
                inputs: vec!["fill".into(), "chain_ok".into()],
                output: "pump_run".into(),
            },
            Rule::And {
                inputs: vec!["chain_ok".into(), "!lo".into()],
                output: "belt_run".into(),
            },
        ],
    ));
    w.add(MotorLoad::new(
        "PUMP",
        MotorParams {
            flow_rated_m3h: 20.0,
            ..MotorParams::default()
        },
    ));
    w.add(Tank::new("TANK", TankParams::default()));
    w.add(Belt::new("BELT", BeltParams::default()));
    for (from, to) in [
        ("OP.button", "ES.button_1"),
        ("OP.reset", "ES.reset"),
        ("ES.chain_ok", "PLC.chain_ok"),
        ("TANK.level_pct", "PLC.level"),
        ("TANK.level_lo", "PLC.lo"),
        ("PLC.pump_run", "PUMP.run_cmd"),
        ("OP.trip", "PUMP.trip_cmd"),
        ("OP.pump_reset", "PUMP.reset"),
        ("PUMP.flow_out", "TANK.flow_in"),
        ("OP.draw", "TANK.draw"),
        ("PLC.belt_run", "BELT.run_cmd"),
        ("OP.offer", "BELT.product_in"),
        ("OP.blocked", "BELT.blocked_downstream"),
    ] {
        w.link(from, to).expect("the mini-site links are fixed");
    }
    w.set("OP.draw", 6.0);
    w.set("OP.offer", 1.0);
    w
}

#[cfg(test)]
mod tests {
    use super::*;

    fn started() -> SiteWorld {
        let mut w = build_mini_site();
        w.set("OP.reset", 1.0);
        w.run_for(0.1);
        w.set("OP.reset", 0.0);
        w
    }

    #[test]
    fn nothing_runs_until_the_estop_chain_is_reset() {
        let mut w = build_mini_site();
        w.run_for(5.0);
        assert!(!w.get_bool("ES.chain_ok"));
        assert!(!w.get_bool("PUMP.run_fb"));
        assert!(!w.get_bool("BELT.run_fb"));
    }

    #[test]
    fn the_tank_level_stays_in_its_band_and_never_spills() {
        let mut w = started();
        let (mut lo, mut hi) = (f64::MAX, f64::MIN);
        let mut starts = 0;
        let mut was_on = false;
        for _ in 0..(2.0 * 3600.0 / MINI_DT_S) as u64 / 20 {
            // 20 steps at a time keeps the test quick; the world still steps at 10 ms.
            for _ in 0..20 {
                w.step();
            }
            let l = w.get("TANK.level_pct");
            lo = lo.min(l);
            hi = hi.max(l);
            let on = w.get_bool("PUMP.run_fb");
            if on && !was_on {
                starts += 1;
            }
            was_on = on;
        }
        assert!((29.0..=31.0).contains(&lo), "low point {lo}");
        assert!((69.0..=72.0).contains(&hi), "high point {hi}");
        assert!(!w.get_bool("TANK.overflow"));
        assert!(starts >= 4, "the pump cycles: {starts} starts");
    }

    #[test]
    fn the_pump_cycle_time_matches_the_mass_balance() {
        // Band 30..70 percent of 4 m³ is 1.6 m³. Draw 6 m³/h empties it in 960 s; the pump nets
        // 14 m³/h while on and fills it in about 411 s. A cycle is about 1371 s.
        let mut w = started();
        let mut start_times = Vec::new();
        let mut was_on = false;
        for _ in 0..(2.0 * 3600.0 / MINI_DT_S) as u64 / 20 {
            for _ in 0..20 {
                w.step();
            }
            let on = w.get_bool("PUMP.run_fb");
            if on && !was_on {
                start_times.push(w.time_s());
            }
            was_on = on;
        }
        assert!(start_times.len() >= 4);
        let cycle = start_times[3] - start_times[2];
        assert!((cycle - 1371.4).abs() < 15.0, "cycle {cycle} s");
    }

    #[test]
    fn pressing_the_estop_stops_everything_within_a_scan_and_a_step() {
        let mut w = started();
        w.run_for(30.0);
        assert!(w.get_bool("BELT.run_fb"));
        w.set("OP.button", 1.0);
        w.run_for(0.05);
        assert!(!w.get_bool("PUMP.run_fb"));
        assert!(!w.get_bool("BELT.run_fb"));
        assert_eq!(w.get("PUMP.current_a"), 0.0);
        // Released and reset: it runs again, only after the reset.
        w.set("OP.button", 0.0);
        w.run_for(1.0);
        assert!(!w.get_bool("BELT.run_fb"));
        w.set("OP.reset", 1.0);
        w.run_for(0.1);
        w.set("OP.reset", 0.0);
        w.run_for(0.5);
        assert!(w.get_bool("BELT.run_fb"));
    }

    #[test]
    fn a_pump_trip_stops_filling_until_reset_and_the_tank_runs_low() {
        let mut w = started();
        w.run_for(10.0);
        assert!(w.get_bool("PUMP.run_fb"));
        w.set("OP.trip", 1.0);
        w.run_for(0.1);
        w.set("OP.trip", 0.0);
        assert!(w.get_bool("PUMP.fault"));
        // 50 % of 4 m³ = 2 m³ drains at 6 m³/h: the low switch picks up and stops the belt.
        w.run_for(3600.0);
        assert!(w.get_bool("TANK.level_lo"));
        assert!(!w.get_bool("BELT.run_fb"));
        assert!(w.get("TANK.level_pct") < 1e-6);
        w.set("OP.pump_reset", 1.0);
        w.run_for(0.05);
        // The command is still on, so the reset waits until it is off; with the tank empty the
        // PLC keeps filling and the fault stays. That is the behaviour of the real contactor too.
        assert!(w.get_bool("PUMP.fault"));
    }

    #[test]
    fn the_belt_throughput_is_speed_over_pitch_and_a_block_queues_items() {
        let mut w = started();
        w.run_for(20.0);
        let a = w.get("BELT.count_out");
        w.run_for(100.0);
        let rate = (w.get("BELT.count_out") - a) / 100.0;
        assert!((rate - 1.25).abs() < 0.03, "{rate}");
        w.set("OP.blocked", 1.0);
        w.run_for(20.0);
        assert!(w.get_bool("BELT.zone_full"));
        let held = w.get("BELT.count_out");
        w.run_for(5.0);
        assert_eq!(w.get("BELT.count_out"), held);
    }

    #[test]
    fn the_same_run_gives_the_same_state_hash() {
        let run = || {
            let mut w = started();
            w.run_for(600.0);
            w.set("OP.button", 1.0);
            w.run_for(5.0);
            w.state_hash()
        };
        assert_eq!(run(), run());
    }

    #[test]
    fn links_are_checked() {
        let mut w = build_mini_site();
        assert!(w.link("NOPE.x", "PUMP.run_cmd").is_err());
        assert!(w.link("OP.x", "PUMP.run_cmd").is_err(), "input already driven");
        assert!(w.link("OPx", "PUMP.y").is_err());
    }
}
