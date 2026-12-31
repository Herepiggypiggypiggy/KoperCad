//! Automatic transfer between two supplies: sizing of the two incoming devices and a step-by-step
//! simulation of the transfer sequence over a list of supply events.
//!
//! Design aid, estimate: the timers and thresholds are planning values we chose (no standard of
//! transfer equipment is held), the simulation is a state machine at a fixed step. The result
//! tells the interruption time of the load and the order of the switching, nothing about the
//! switching devices' own ratings, which come from the maker.

use std::fmt::Write as _;

use super::LineupError;

/// What source 2 is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Second {
    /// A second transformer or feeder: available at once.
    Feeder,
    /// A generator: start command, run-up and warm-up before it takes load.
    Generator,
}

/// What happens when the preferred supply returns.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Return {
    /// Back to the preferred supply after the retransfer delay.
    Auto,
    /// Stay on the second supply until an operator returns.
    Manual,
}

/// A supply event: `(time s, source, available)`; source 1 is the preferred supply.
pub type Event = (f64, u8, bool);

#[derive(Debug, Clone, PartialEq)]
pub struct TransferInput {
    /// Largest load current on the bus, A.
    pub demand_a: f64,
    pub second: Second,
    pub on_return: Return,
    /// Time the voltage must stay low before the preferred supply counts as lost, s.
    pub loss_delay_s: f64,
    /// Time the preferred supply must stay good before it counts as back, s.
    pub return_delay_s: f64,
    /// Dead time with both devices open while changing over, s.
    pub dead_time_s: f64,
    /// Generator: from the start command to voltage and frequency in range, s.
    pub gen_start_s: f64,
    /// Generator: cool-down run after the load is taken off, s.
    pub gen_cooldown_s: f64,
    pub events: Vec<Event>,
    /// Length of the simulated time, s.
    pub horizon_s: f64,
}

impl Default for TransferInput {
    fn default() -> Self {
        TransferInput {
            demand_a: 400.0,
            second: Second::Generator,
            on_return: Return::Auto,
            loss_delay_s: 3.0,
            return_delay_s: 60.0,
            dead_time_s: 1.0,
            gen_start_s: 10.0,
            gen_cooldown_s: 120.0,
            events: vec![(10.0, 1, false), (200.0, 1, true)],
            horizon_s: 600.0,
        }
    }
}

/// Standard device ratings the planning table offers, A.
pub const DEVICE_A: [f64; 12] = [
    100.0, 160.0, 250.0, 400.0, 630.0, 800.0, 1000.0, 1250.0, 1600.0, 2000.0, 2500.0, 3200.0,
];

/// The smallest rating of the series with a quarter margin over the demand.
pub fn device_for(demand_a: f64) -> Option<f64> {
    DEVICE_A.into_iter().find(|a| *a >= demand_a * 1.25)
}

/// What the load sees.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Load {
    OnSource1,
    OnSource2,
    Dead,
}

impl Load {
    fn text(self) -> &'static str {
        match self {
            Load::OnSource1 => "supply 1",
            Load::OnSource2 => "supply 2",
            Load::Dead => "no supply",
        }
    }
}

/// One line of the log.
#[derive(Debug, Clone, PartialEq)]
pub struct Entry {
    pub t: f64,
    pub text: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct TransferResult {
    pub device_a: f64,
    pub log: Vec<Entry>,
    /// Intervals (start, end) in which the bus had no supply, s.
    pub dead: Vec<(f64, f64)>,
    pub final_load: Load,
}

fn check(i: &TransferInput) -> Result<(), LineupError> {
    let bad = |what: &str| Err(LineupError(format!("{what} must be above 0")));
    if !(i.demand_a.is_finite() && i.demand_a > 0.0) {
        return bad("the demand");
    }
    if i.horizon_s <= 0.0 {
        return bad("the simulated time");
    }
    for (name, v) in [
        ("the loss delay", i.loss_delay_s),
        ("the return delay", i.return_delay_s),
        ("the dead time", i.dead_time_s),
        ("the generator start time", i.gen_start_s),
        ("the cool-down", i.gen_cooldown_s),
    ] {
        if v < 0.0 || !v.is_finite() {
            return Err(LineupError(format!("{name} cannot be negative")));
        }
    }
    if device_for(i.demand_a).is_none() {
        return Err(LineupError(format!(
            "a demand of {:.0} A is above the largest planning device ({:.0} A with margin)",
            i.demand_a,
            DEVICE_A[DEVICE_A.len() - 1] / 1.25
        )));
    }
    Ok(())
}

const STEP: f64 = 0.1;

/// Runs the sequence.
pub fn simulate(i: &TransferInput) -> Result<TransferResult, LineupError> {
    check(i)?;
    let device_a = device_for(i.demand_a).expect("checked");
    let mut avail = [true, i.second == Second::Feeder];
    // The generator is off until started; a feeder is simply there.
    let mut gen_running_since: Option<f64> = None;
    let mut gen_started_at: Option<f64> = None;
    let mut gen_stop_at: Option<f64> = None;
    let mut load = Load::OnSource1;
    let mut log: Vec<Entry> = vec![Entry {
        t: 0.0,
        text: "Start: load on supply 1".into(),
    }];
    let mut dead: Vec<(f64, f64)> = Vec::new();
    let mut dead_from: Option<f64> = None;
    let mut s1_low_since: Option<f64> = None;
    let mut s1_good_since: Option<f64> = Some(0.0);
    let mut switching_to: Option<(Load, f64)> = None;
    let mut s1 = true;
    let mut events = i.events.clone();
    events.sort_by(|a, b| a.0.total_cmp(&b.0));
    let mut next_event = 0;
    let mut k = 0u64;
    loop {
        let t = k as f64 * STEP;
        if t > i.horizon_s {
            break;
        }
        while next_event < events.len() && events[next_event].0 <= t + 1e-9 {
            let (_, src, up) = events[next_event];
            next_event += 1;
            let idx = usize::from(src == 2);
            if src == 1 {
                s1 = up;
                if up {
                    s1_good_since = Some(t);
                    s1_low_since = None;
                } else {
                    s1_low_since = Some(t);
                    s1_good_since = None;
                }
            } else if i.second == Second::Feeder {
                avail[idx] = up;
            }
            log.push(Entry {
                t,
                text: format!("Supply {src} {}", if up { "returns" } else { "is lost" }),
            });
        }
        // Source 2 availability for a generator.
        if i.second == Second::Generator {
            avail[1] = gen_running_since.is_some_and(|t0| t + 1e-9 >= t0);
        }
        avail[0] = s1;
        // The load follows its source: a lost source drops the load at once.
        if (load == Load::OnSource1 && !avail[0]) || (load == Load::OnSource2 && !avail[1]) {
            load = Load::Dead;
            dead_from = Some(t);
            switching_to = None;
            log.push(Entry {
                t,
                text: "The supply of the load is gone: bus dead".into(),
            });
        }
        // Detect a lost preferred supply.
        let lost = s1_low_since.is_some_and(|t0| t - t0 >= i.loss_delay_s - 1e-9);
        if lost && i.second == Second::Generator && gen_started_at.is_none() {
            gen_started_at = Some(t);
            gen_stop_at = None;
            gen_running_since = Some(t + i.gen_start_s);
            log.push(Entry {
                t,
                text: format!(
                    "Loss confirmed after {:.1} s: generator start command",
                    i.loss_delay_s
                ),
            });
        }
        // A second loss while the generator runs without load cancels the cool-down: it is needed.
        if !s1 && gen_started_at.is_some() {
            gen_stop_at = None;
        }
        // Wanted source.
        let good1 = s1 && s1_good_since.is_some_and(|t0| t - t0 >= i.return_delay_s - 1e-9);
        let want = if load == Load::OnSource2 {
            (i.on_return == Return::Auto && good1).then_some(Load::OnSource1)
        } else if lost && avail[1] && load != Load::OnSource2 {
            Some(Load::OnSource2)
        } else if load == Load::Dead && !lost && avail[0] {
            Some(Load::OnSource1)
        } else {
            None
        };
        if let (Some(w), None) = (want, switching_to) {
            // A bus that went dead keeps the dead time from the moment it went dead (motors that run
            // down still carry voltage); a live one opens first.
            let wait = if load == Load::Dead {
                (dead_from.unwrap_or(t) + i.dead_time_s - t).max(0.0)
            } else {
                dead_from = Some(t);
                log.push(Entry {
                    t,
                    text: format!("Opens the device of {}", load.text()),
                });
                load = Load::Dead;
                i.dead_time_s
            };
            switching_to = Some((w, t + wait));
        }
        if let Some((w, at)) = switching_to
            && t + 1e-9 >= at
        {
            // The target must still be there when the dead time is over.
            let ok = match w {
                Load::OnSource1 => avail[0],
                Load::OnSource2 => avail[1],
                Load::Dead => false,
            };
            switching_to = None;
            if ok {
                load = w;
                if let Some(d0) = dead_from.take() {
                    dead.push((d0, t));
                }
                log.push(Entry {
                    t,
                    text: format!(
                        "The device of the other supply is open; closes the device of {}: load on {}",
                        w.text(),
                        w.text()
                    ),
                });
                if w == Load::OnSource1 && i.second == Second::Generator && gen_started_at.is_some()
                {
                    gen_stop_at = Some(t + i.gen_cooldown_s);
                    log.push(Entry {
                        t,
                        text: format!(
                            "Generator runs {:.0} s without load, then stops",
                            i.gen_cooldown_s
                        ),
                    });
                }
            }
        }
        if let Some(stop) = gen_stop_at
            && t + 1e-9 >= stop
            && load != Load::OnSource2
        {
            gen_stop_at = None;
            gen_started_at = None;
            gen_running_since = None;
            log.push(Entry {
                t,
                text: "Generator stopped".into(),
            });
        }
        k += 1;
    }
    if let Some(d0) = dead_from {
        dead.push((d0, i.horizon_s));
    }
    if gen_running_since.is_some_and(|t0| t0 > i.horizon_s) {
        log.push(Entry {
            t: i.horizon_s,
            text: "The simulated time ends before the generator takes over: shorten the delays or move the events earlier".into(),
        });
    }
    Ok(TransferResult {
        device_a,
        log,
        dead,
        final_load: load,
    })
}

/// The report as plain text.
pub fn report_text(i: &TransferInput, r: &TransferResult) -> String {
    let mut out = String::new();
    out.push_str("Automatic transfer between two supplies (estimate, planning values)\n");
    let _ = writeln!(
        out,
        "Load {:.0} A: two incoming devices of {:.0} A each (a quarter margin, estimate), mechanically and electrically interlocked so that only one can be closed",
        i.demand_a, r.device_a
    );
    let _ = writeln!(
        out,
        "Supply 2: {}; return {}; loss delay {:.1} s, return delay {:.0} s, dead time {:.1} s{}",
        match i.second {
            Second::Feeder => "second feeder",
            Second::Generator => "generator",
        },
        match i.on_return {
            Return::Auto => "automatic",
            Return::Manual => "by hand",
        },
        i.loss_delay_s,
        i.return_delay_s,
        i.dead_time_s,
        if i.second == Second::Generator {
            format!(", generator start {:.0} s", i.gen_start_s)
        } else {
            String::new()
        }
    );
    out.push_str("\nSequence:\n");
    for e in &r.log {
        let _ = writeln!(out, "{:7.1} s  {}", e.t, e.text);
    }
    out.push_str("\nBus without supply:\n");
    if r.dead.is_empty() {
        out.push_str("- never\n");
    }
    for (a, b) in &r.dead {
        let _ = writeln!(out, "- {a:.1} s to {b:.1} s: {:.1} s", b - a);
    }
    let _ = writeln!(out, "At the end the load is on {}", r.final_load.text());
    if i.dead_time_s < 0.5 {
        out.push_str("Attention: a dead time under 0.5 s can close the second device onto motors that still carry voltage (estimate, our planning rule); motor feeders may need a longer dead time or a residual-voltage check.\n");
    }
    // Every event starts a changeover that needs its own time: after a loss the loss delay, the
    // generator start and the dead time; after a return, when it is automatic, the return delay and
    // the dead time.
    let need = i
        .events
        .iter()
        .map(|(t, _, up)| {
            t + if *up {
                if i.on_return == Return::Auto {
                    i.return_delay_s + i.dead_time_s
                } else {
                    0.0
                }
            } else {
                i.loss_delay_s
                    + if i.second == Second::Generator {
                        i.gen_start_s
                    } else {
                        0.0
                    }
                    + i.dead_time_s
            }
        })
        .reduce(f64::max);
    if let Some(need) = need.filter(|n| *n > i.horizon_s) {
        let _ = writeln!(
            out,
            "Attention: the simulated time ({:.0} s) ends before the changeover after the last event can finish (about {need:.0} s: the event, the loss or return delay, the generator start and the dead time); shorten the delays or move the events earlier.",
            i.horizon_s
        );
    }
    out.push_str("\nThe timers and the dead-time rule are planning values. Ratings, interlock and transfer times of the switching devices come from the maker's data.\n");
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn feeder() -> TransferInput {
        TransferInput {
            second: Second::Feeder,
            ..TransferInput::default()
        }
    }

    #[test]
    fn device_rating_has_a_quarter_margin() {
        assert_eq!(device_for(400.0), Some(630.0));
        assert_eq!(device_for(500.0), Some(630.0));
        assert_eq!(device_for(520.0), Some(800.0));
        assert_eq!(device_for(5000.0), None);
    }

    #[test]
    fn a_feeder_takes_over_after_the_loss_delay() {
        let r = simulate(&feeder()).unwrap();
        // Supply 1 lost at 10 s (the bus is dead at once), loss confirmed at 13 s, supply 2
        // device closes: the bus was dead for the loss delay.
        let (a, b) = r.dead[0];
        assert!((a - 10.0).abs() < 0.11, "{a}");
        assert!((b - a - 3.0).abs() < 0.25, "interruption {}", b - a);
        assert!(r.log.iter().any(|e| e.text.contains("load on supply 2")));
    }

    #[test]
    fn returns_to_the_preferred_supply_after_the_return_delay() {
        let r = simulate(&feeder()).unwrap();
        assert_eq!(r.final_load, Load::OnSource1);
        // Back at 200 s, good for 60 s, then a dead time of 1 s: closed near 261 s.
        let close = r
            .log
            .iter()
            .rev()
            .find(|e| e.text.contains("load on supply 1"))
            .unwrap();
        assert!((close.t - 261.0).abs() < 0.25, "{}", close.t);
    }

    #[test]
    fn manual_return_stays_on_supply_two() {
        let r = simulate(&TransferInput {
            on_return: Return::Manual,
            ..feeder()
        })
        .unwrap();
        assert_eq!(r.final_load, Load::OnSource2);
    }

    #[test]
    fn a_generator_adds_its_start_time_to_the_interruption() {
        let r = simulate(&TransferInput::default()).unwrap();
        let (a, b) = r.dead[0];
        // 3 s loss delay + 10 s start; the bus is dead meanwhile.
        assert!((b - a - 13.0).abs() < 0.5, "interruption {}", b - a);
        assert!(r.log.iter().any(|e| e.text.contains("generator start")));
        assert!(r.log.iter().any(|e| e.text.contains("Generator stopped")));
    }

    #[test]
    fn the_dead_time_is_kept_after_a_loss_even_without_a_loss_delay() {
        let r = simulate(&TransferInput {
            loss_delay_s: 0.0,
            dead_time_s: 2.0,
            ..feeder()
        })
        .unwrap();
        let (a, b) = r.dead[0];
        assert!(b - a >= 2.0 - 0.11, "interruption {}", b - a);
    }

    #[test]
    fn a_horizon_that_ends_before_the_generator_takes_over_is_said() {
        let r = simulate(&TransferInput {
            horizon_s: 20.0,
            events: vec![(10.0, 1, false)],
            ..TransferInput::default()
        })
        .unwrap();
        assert!(
            r.log
                .iter()
                .any(|e| e.text.contains("ends before the generator")),
            "{:?}",
            r.log
        );
    }

    #[test]
    fn a_short_blip_with_a_generator_never_starts_it() {
        // The loss delay is 3 s and the supply is back after 2 s: nothing starts, nothing is stopped.
        let r = simulate(&TransferInput {
            second: Second::Generator,
            loss_delay_s: 3.0,
            events: vec![(10.0, 1, false), (12.0, 1, true)],
            ..TransferInput::default()
        })
        .unwrap();
        let said = |w: &str| r.log.iter().any(|e| e.text.contains(w));
        assert!(!said("start command"), "{:?}", r.log);
        assert!(!said("Generator runs"), "{:?}", r.log);
        assert!(!said("Generator stopped"), "{:?}", r.log);
    }

    #[test]
    fn a_short_blip_is_not_a_loss() {
        let r = simulate(&TransferInput {
            events: vec![(10.0, 1, false), (11.0, 1, true)],
            ..feeder()
        })
        .unwrap();
        // Supply 1 is the load's source, so the load drops with it, but no transfer happens.
        assert!(!r.log.iter().any(|e| e.text.contains("load on supply 2")));
    }

    #[test]
    fn a_horizon_shorter_than_the_changeover_is_said_in_the_report() {
        let i = TransferInput {
            events: vec![(10.0, 1, false)],
            horizon_s: 20.0,
            ..TransferInput::default()
        };
        let r = simulate(&i).unwrap();
        assert!(report_text(&i, &r).contains("ends before the changeover"));
        let long = TransferInput {
            horizon_s: 100.0,
            ..i
        };
        let r = simulate(&long).unwrap();
        assert!(!report_text(&long, &r).contains("ends before the changeover"));
    }

    #[test]
    fn a_horizon_shorter_than_the_return_delay_is_said_too() {
        let i = TransferInput {
            events: vec![(10.0, 1, false), (50.0, 1, true)],
            return_delay_s: 60.0,
            horizon_s: 100.0,
            ..TransferInput::default()
        };
        let r = simulate(&i).unwrap();
        assert!(report_text(&i, &r).contains("ends before the changeover"));
        let by_hand = TransferInput {
            on_return: Return::Manual,
            ..i
        };
        let r = simulate(&by_hand).unwrap();
        assert!(!report_text(&by_hand, &r).contains("ends before the changeover"));
    }

    #[test]
    fn report_warns_on_a_short_dead_time_and_nonsense_is_refused() {
        let t = TransferInput {
            dead_time_s: 0.2,
            ..feeder()
        };
        let r = simulate(&t).unwrap();
        assert!(report_text(&t, &r).contains("under 0.5 s"));
        assert!(
            simulate(&TransferInput {
                demand_a: 0.0,
                ..feeder()
            })
            .is_err()
        );
        assert!(
            simulate(&TransferInput {
                demand_a: 4000.0,
                ..feeder()
            })
            .is_err()
        );
    }

    #[test]
    fn a_second_loss_during_the_cool_down_keeps_the_generator_running() {
        // Supply 1 returns at 200 s and is taken back 60 s later; the generator would stop after its
        // 120 s cool-down. A second loss at 379 s comes just before that end (it is confirmed only after the 3 s loss delay, 382 s) and must cancel the stop,
        // so the load is back on the generator a few seconds later, not after a new start.
        let i = TransferInput {
            events: vec![(10.0, 1, false), (200.0, 1, true), (379.0, 1, false)],
            horizon_s: 600.0,
            ..TransferInput::default()
        };
        let r = simulate(&i).unwrap();
        let stops: Vec<f64> = r
            .log
            .iter()
            .filter(|e| e.text == "Generator stopped")
            .map(|e| e.t)
            .collect();
        assert!(stops.is_empty(), "{stops:?}");
        let (a, b) = *r.dead.last().unwrap();
        assert!(a >= 379.0 && b - a < 10.0, "{:?}", r.dead);
        assert_eq!(r.final_load, Load::OnSource2);
    }
}
