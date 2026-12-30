//! Merging lanes: two or more feeder belts join one belt at a merge point.
//!
//! A merge lets one item at a time through. This model takes the arrival times of the items on each
//! lane at the merge point and decides the order with a rule (alternate between the lanes, or one
//! lane has priority), holding the others back by stopping their last belt. It reports the time
//! every item leaves, the waiting each lane suffers, and the highest rate the merge can pass.
//!
//! The clearance time (the time one item needs to pass the merge point before the next may follow)
//! is a planning value (estimate): it follows from the item length, the belt speed and the reaction
//! of the sensor that releases the next item.
//!
//! ```text
//! t_clear = (L_item + gap_min) / v + t_sensor      time between two releases
//! n_max   = 60 / t_clear                           items per minute through the merge
//! ```

/// The rule that picks the next lane when several have an item waiting.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Rule {
    /// The lanes take turns; an empty lane is skipped.
    Alternate,
    /// This lane (index) goes first whenever it has an item waiting.
    Priority(usize),
    /// The lane whose item has waited longest goes first (first come, first served).
    FirstCome,
}

/// The merge.
#[derive(Debug, Clone, PartialEq)]
pub struct Merge {
    pub lanes: usize,
    pub speed_m_s: f64,
    pub item_mm: f64,
    /// The smallest gap the merge may leave between two items, mm.
    pub gap_mm: f64,
    /// Sensor and controller reaction before the next item is released, s.
    pub sensor_s: f64,
    pub rule: Rule,
}

/// One item that left the merge.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Released {
    pub lane: usize,
    pub arrived_s: f64,
    pub left_s: f64,
}

impl Released {
    pub fn waited_s(&self) -> f64 {
        self.left_s - self.arrived_s
    }
}

impl Merge {
    /// Seconds between two releases.
    pub fn clearance_s(&self) -> f64 {
        (self.item_mm + self.gap_mm) / 1000.0 / self.speed_m_s + self.sensor_s
    }

    /// The most items per minute the merge can pass.
    pub fn max_items_per_min(&self) -> f64 {
        60.0 / self.clearance_s()
    }

    /// Whether the lanes together offer more than the merge can pass (items per minute per lane).
    pub fn overloaded(&self, lane_rates_per_min: &[f64]) -> bool {
        lane_rates_per_min.iter().sum::<f64>() > self.max_items_per_min() + 1e-9
    }

    /// Run the arrival times of every lane (each sorted) through the merge.
    pub fn run(&self, arrivals: &[Vec<f64>]) -> Vec<Released> {
        let clear = self.clearance_s();
        let mut next = vec![0usize; arrivals.len()];
        let mut out = Vec::new();
        let mut free_at = f64::NEG_INFINITY;
        let mut last_lane: Option<usize> = None;
        loop {
            // the time something can go: the merge is free and an item is waiting
            let earliest = arrivals
                .iter()
                .enumerate()
                .filter_map(|(l, a)| a.get(next[l]).copied())
                .fold(f64::INFINITY, f64::min);
            if !earliest.is_finite() {
                break;
            }
            let now = free_at.max(earliest);
            let waiting: Vec<usize> = (0..arrivals.len())
                .filter(|l| {
                    arrivals[*l]
                        .get(next[*l])
                        .is_some_and(|t| *t <= now + 1e-12)
                })
                .collect();
            let lane = match self.rule {
                Rule::Priority(p) if waiting.contains(&p) => p,
                Rule::Alternate => {
                    let start = last_lane.map_or(0, |l| l + 1);
                    (0..arrivals.len())
                        .map(|k| (start + k) % arrivals.len())
                        .find(|l| waiting.contains(l))
                        .unwrap_or(waiting[0])
                }
                _ => *waiting
                    .iter()
                    .min_by(|a, b| {
                        arrivals[**a][next[**a]]
                            .partial_cmp(&arrivals[**b][next[**b]])
                            .unwrap()
                    })
                    .unwrap(),
            };
            out.push(Released {
                lane,
                arrived_s: arrivals[lane][next[lane]],
                left_s: now,
            });
            next[lane] += 1;
            last_lane = Some(lane);
            free_at = now + clear;
        }
        out
    }
}

/// The longest wait of any item of a lane, s.
pub fn longest_wait_s(released: &[Released], lane: usize) -> f64 {
    released
        .iter()
        .filter(|r| r.lane == lane)
        .map(Released::waited_s)
        .fold(0.0, f64::max)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn merge(rule: Rule) -> Merge {
        Merge {
            lanes: 2,
            speed_m_s: 0.5,
            item_mm: 300.0,
            gap_mm: 200.0,
            sensor_s: 0.2,
            rule,
        }
    }

    fn lane(n: usize, pitch: f64) -> Vec<f64> {
        (0..n).map(|k| k as f64 * pitch).collect()
    }

    #[test]
    fn the_clearance_follows_length_gap_speed_and_sensor() {
        // (300 + 200) mm at 0.5 m/s = 1.0 s, plus 0.2 s
        assert!((merge(Rule::Alternate).clearance_s() - 1.2).abs() < 1e-9);
        assert!((merge(Rule::Alternate).max_items_per_min() - 50.0).abs() < 1e-9);
    }

    #[test]
    fn two_lanes_that_fit_never_wait_long() {
        let m = merge(Rule::Alternate);
        let r = m.run(&[lane(10, 2.4), lane(10, 2.4)]);
        assert_eq!(r.len(), 20);
        assert!(r.iter().all(|x| x.waited_s() <= 1.2 + 1e-9));
    }

    #[test]
    fn overload_is_found_from_the_rates() {
        let m = merge(Rule::Alternate);
        assert!(!m.overloaded(&[20.0, 20.0]));
        assert!(m.overloaded(&[30.0, 30.0]));
    }

    #[test]
    fn alternate_shares_the_merge_equally_when_both_lanes_are_full() {
        let m = merge(Rule::Alternate);
        let r = m.run(&[lane(8, 0.1), lane(8, 0.1)]);
        let first8: Vec<usize> = r.iter().take(8).map(|x| x.lane).collect();
        assert_eq!(first8.iter().filter(|l| **l == 0).count(), 4);
        assert_eq!(first8.iter().filter(|l| **l == 1).count(), 4);
    }

    #[test]
    fn a_priority_lane_goes_first_and_the_other_waits() {
        let m = merge(Rule::Priority(0));
        let r = m.run(&[lane(6, 0.1), lane(6, 0.1)]);
        // lane 0 is served before lane 1 gets anything once the first item has gone
        let first_lane1 = r.iter().position(|x| x.lane == 1).unwrap();
        assert!(first_lane1 >= 6, "lane 1 first at {first_lane1}");
        assert!(longest_wait_s(&r, 1) > longest_wait_s(&r, 0));
    }

    #[test]
    fn first_come_first_served_follows_the_arrival_order() {
        let m = merge(Rule::FirstCome);
        let r = m.run(&[vec![0.0, 0.4], vec![0.2, 0.6]]);
        let order: Vec<usize> = r.iter().map(|x| x.lane).collect();
        assert_eq!(order, vec![0, 1, 0, 1]);
    }

    #[test]
    fn items_leave_at_least_one_clearance_apart() {
        let m = merge(Rule::Alternate);
        let r = m.run(&[lane(12, 0.3), lane(12, 0.3)]);
        for w in r.windows(2) {
            assert!(w[1].left_s - w[0].left_s >= m.clearance_s() - 1e-9);
        }
    }

    #[test]
    fn an_empty_lane_is_skipped_and_nothing_hangs() {
        let m = merge(Rule::Alternate);
        let r = m.run(&[lane(5, 3.0), vec![]]);
        assert_eq!(r.len(), 5);
        assert!(r.iter().all(|x| x.lane == 0));
    }
}
