//! The wet well and the duty and standby scheme.

use super::Basis;

/// Smallest useful wet-well volume in m3 between the start and the stop level of a fixed-speed
/// pump: `V = Q / (4 N)` with `Q` the pump flow in m3/h and `N` the allowed starts per hour. The
/// worst case is an inflow of half the pump flow (the longest start-stop cycle is then shortest
/// time-wise per volume), which is where the factor 4 comes from. Estimate (a rule for the sizing,
/// not for the actual cycle: see [`starts_per_hour`]).
pub fn wet_well_volume_m3(q_pump_m3h: f64, max_starts_per_hour: f64) -> (f64, Basis) {
    (q_pump_m3h / (4.0 * max_starts_per_hour), Basis::Estimate)
}

/// Starts per hour of a fixed-speed pump with inflow `q_in` and pump flow `q_pump` (m3/h) in a well
/// holding `volume_m3` between the start and the stop level: one cycle is the fill time
/// `V/q_in` plus the pump-down time `V/(q_pump - q_in)`. Formula on the inputs; `None` when the
/// pump cannot out-run the inflow (no stop) or there is no inflow (no start).
pub fn starts_per_hour(q_in: f64, q_pump: f64, volume_m3: f64) -> Option<f64> {
    if q_in <= 0.0 || q_pump <= q_in || volume_m3 <= 0.0 {
        return None;
    }
    let cycle_h = volume_m3 / q_in + volume_m3 / (q_pump - q_in);
    Some(1.0 / cycle_h)
}

/// The inflow at which a fixed-speed pump starts most often: half its flow.
pub fn worst_case_inflow(q_pump: f64) -> f64 {
    q_pump / 2.0
}

/// Pumps that run when needed and pumps that wait.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Scheme {
    /// Pumps that share the design flow.
    pub duty: usize,
    /// Pumps that take over when a duty pump is faulted.
    pub standby: usize,
}

impl Scheme {
    pub fn total(&self) -> usize {
        self.duty + self.standby
    }

    /// `1+1`, `2+1`.
    pub fn label(&self) -> String {
        format!("{}+{}", self.duty, self.standby)
    }

    /// Parses `1+1`, `2+1`, `1+0`.
    pub fn parse(s: &str) -> Option<Scheme> {
        let (a, b) = s.split_once('+')?;
        let scheme = Scheme {
            duty: a.trim().parse().ok()?,
            standby: b.trim().parse().ok()?,
        };
        (scheme.duty >= 1 && scheme.total() <= 6).then_some(scheme)
    }
}

/// What the alternation compares to choose the next lead pump.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Alternation {
    /// Fewest running hours first (equalises wear).
    Hours,
    /// Fewest starts first (equalises switching wear).
    Starts,
}

/// One pump's history and health.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PumpState {
    pub run_hours: f64,
    pub starts: u32,
    pub faulted: bool,
}

/// The pumps to run for `demand` pumps worth of flow: healthy pumps ranked by the alternation key
/// (index breaks ties), the first `min(demand, duty)` of them. A faulted pump drops out of the
/// ranking, so a standby pump moves up automatically; with more faults than standby pumps fewer
/// than `duty` run (the caller raises an alarm).
pub fn running_set(
    states: &[PumpState],
    scheme: Scheme,
    alt: Alternation,
    demand: usize,
) -> Vec<usize> {
    let mut ranked: Vec<usize> = (0..states.len()).filter(|&i| !states[i].faulted).collect();
    ranked.sort_by(|&a, &b| {
        let key = |i: usize| match alt {
            Alternation::Hours => states[i].run_hours,
            Alternation::Starts => f64::from(states[i].starts),
        };
        key(a)
            .partial_cmp(&key(b))
            .unwrap_or(std::cmp::Ordering::Equal)
            .then(a.cmp(&b))
    });
    ranked.truncate(demand.min(scheme.duty));
    ranked
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn wet_well_volume_by_the_rule() {
        // 36 m3/h and 10 starts per hour: 36 / 40 = 0.9 m3.
        let (v, basis) = wet_well_volume_m3(36.0, 10.0);
        assert!((v - 0.9).abs() < 1e-12);
        assert_eq!(basis, Basis::Estimate);
    }

    #[test]
    fn worst_case_cycle_hits_the_allowed_starts() {
        // At half the pump flow the sized well gives exactly the allowed starts per hour.
        let q = 36.0;
        let (v, _) = wet_well_volume_m3(q, 10.0);
        let n = starts_per_hour(worst_case_inflow(q), q, v).unwrap();
        assert!((n - 10.0).abs() < 1e-9, "{n}");
        // Any other inflow starts less often.
        for q_in in [3.0, 9.0, 27.0, 33.0] {
            assert!(starts_per_hour(q_in, q, v).unwrap() < 10.0);
        }
    }

    #[test]
    fn no_cycle_without_inflow_or_with_a_small_pump() {
        assert!(starts_per_hour(0.0, 36.0, 1.0).is_none());
        assert!(starts_per_hour(40.0, 36.0, 1.0).is_none());
    }

    #[test]
    fn scheme_parse_and_label() {
        assert_eq!(
            Scheme::parse("2+1"),
            Some(Scheme {
                duty: 2,
                standby: 1
            })
        );
        assert_eq!(Scheme::parse("1+1").unwrap().label(), "1+1");
        assert!(Scheme::parse("0+1").is_none());
        assert!(Scheme::parse("x").is_none());
        assert_eq!(
            Scheme {
                duty: 2,
                standby: 1
            }
            .total(),
            3
        );
    }

    fn fresh(n: usize) -> Vec<PumpState> {
        vec![
            PumpState {
                run_hours: 0.0,
                starts: 0,
                faulted: false
            };
            n
        ]
    }

    #[test]
    fn running_hours_equalise_over_many_cycles() {
        let scheme = Scheme {
            duty: 1,
            standby: 1,
        };
        let mut st = fresh(2);
        for _ in 0..1000 {
            let pick = running_set(&st, scheme, Alternation::Hours, 1);
            assert_eq!(pick.len(), 1);
            st[pick[0]].run_hours += 0.5;
            st[pick[0]].starts += 1;
        }
        assert!((st[0].run_hours - st[1].run_hours).abs() <= 0.5);
        assert_eq!(st[0].starts + st[1].starts, 1000);
    }

    #[test]
    fn three_pumps_two_duty_share_the_wear() {
        let scheme = Scheme {
            duty: 2,
            standby: 1,
        };
        let mut st = fresh(3);
        for _ in 0..900 {
            for i in running_set(&st, scheme, Alternation::Starts, 2) {
                st[i].starts += 1;
                st[i].run_hours += 1.0;
            }
        }
        let hours: Vec<f64> = st.iter().map(|s| s.run_hours).collect();
        let max = hours.iter().cloned().fold(f64::MIN, f64::max);
        let min = hours.iter().cloned().fold(f64::MAX, f64::min);
        assert!(max - min <= 1.0, "{hours:?}");
    }

    #[test]
    fn standby_takes_over_on_a_fault() {
        let scheme = Scheme {
            duty: 1,
            standby: 1,
        };
        let mut st = fresh(2);
        st[1].run_hours = 100.0; // pump 0 would lead
        assert_eq!(running_set(&st, scheme, Alternation::Hours, 1), vec![0]);
        st[0].faulted = true;
        assert_eq!(running_set(&st, scheme, Alternation::Hours, 1), vec![1]);
        st[1].faulted = true;
        assert!(running_set(&st, scheme, Alternation::Hours, 1).is_empty());
    }

    #[test]
    fn demand_above_duty_does_not_start_the_standby() {
        let scheme = Scheme {
            duty: 1,
            standby: 1,
        };
        let st = fresh(2);
        assert_eq!(running_set(&st, scheme, Alternation::Hours, 2).len(), 1);
    }
}
