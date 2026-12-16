//! Generic belt: items ride at belt speed, queue at the end when downstream blocks.
//!
//! One-dimensional product flow: items keep at least `pitch_m` between their centres, stop at
//! the discharge edge when `blocked_downstream` is set and queue behind each other.

use super::Standin;
use super::signals::{Dir, PortMap, Signals, key, map};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct BeltParams {
    pub length_m: f64,
    pub speed_m_s: f64,
    /// Smallest distance between item centres, metres.
    pub pitch_m: f64,
}

impl Default for BeltParams {
    fn default() -> Self {
        Self {
            length_m: 4.0,
            speed_m_s: 0.5,
            pitch_m: 0.4,
        }
    }
}

/// Signals: in `run_cmd`, `product_in` (an item is offered at the inlet), `blocked_downstream`;
/// out `run_fb`, `accept` (pulse for the step an item is taken), `product_out` (pulse for the step
/// an item leaves), `product_present` (eye at the discharge), `zone_full` (queue reaches the
/// inlet), `count_in`, `count_out`.
#[derive(Debug, Clone)]
pub struct Belt {
    name: String,
    p: BeltParams,
    /// Item positions from the inlet (0) to the discharge (`length_m`), nearest the discharge first.
    items: Vec<f64>,
    count_in: u64,
    count_out: u64,
}

impl Belt {
    pub fn new(name: &str, p: BeltParams) -> Self {
        Self {
            name: name.to_string(),
            p,
            items: Vec::new(),
            count_in: 0,
            count_out: 0,
        }
    }

    pub fn items_on_belt(&self) -> usize {
        self.items.len()
    }

    pub fn count_out(&self) -> u64 {
        self.count_out
    }
}

impl Standin for Belt {
    fn name(&self) -> &str {
        &self.name
    }

    fn kind(&self) -> &'static str {
        "belt"
    }

    fn port_map(&self) -> Vec<PortMap> {
        vec![
            map("run_cmd", "run_cmd", Dir::In),
            map("inlet", "product_in", Dir::In),
            map("blocked_downstream", "blocked_downstream", Dir::In),
            map("run_fb", "run_fb", Dir::Out),
            map("discharge", "product_out", Dir::Out),
            map("product_present", "product_present", Dir::Out),
            map("zone_full", "zone_full", Dir::Out),
        ]
    }

    fn step(&mut self, dt_s: f64, sig: &mut Signals) {
        let n = &self.name;
        let run = sig.get_bool(&key(n, "run_cmd"));
        let blocked = sig.get_bool(&key(n, "blocked_downstream"));
        let offered = sig.get_bool(&key(n, "product_in"));
        let mut left = false;
        if run {
            let advance = self.p.speed_m_s * dt_s;
            // Move from the discharge end backwards so the one ahead is already placed.
            let mut limit = if blocked {
                self.p.length_m
            } else {
                f64::INFINITY
            };
            let mut kept = Vec::with_capacity(self.items.len());
            for &x in &self.items {
                let nx = (x + advance).min(limit);
                if nx >= self.p.length_m && !blocked {
                    left = true;
                    self.count_out += 1;
                    continue; // leaves the belt; the one behind is free to run on
                }
                limit = (nx - self.p.pitch_m).max(0.0).min(limit);
                kept.push(nx);
            }
            self.items = kept;
        }
        // An offered item is taken when the inlet has room for it.
        let mut accepted = false;
        let inlet_free = self
            .items
            .last()
            .map(|&x| x >= self.p.pitch_m)
            .unwrap_or(true);
        if offered && run && inlet_free {
            self.items.push(0.0);
            self.count_in += 1;
            accepted = true;
        }
        let full = self
            .items
            .last()
            .map(|&x| x < self.p.pitch_m)
            .unwrap_or(false);
        let present = self
            .items
            .first()
            .map(|&x| x >= self.p.length_m - 0.05)
            .unwrap_or(false);
        sig.set_bool(&key(n, "run_fb"), run);
        sig.set_bool(&key(n, "accept"), accepted);
        sig.set_bool(&key(n, "product_out"), left);
        sig.set_bool(&key(n, "product_present"), present);
        sig.set_bool(&key(n, "zone_full"), full);
        sig.set(&key(n, "count_in"), self.count_in as f64);
        sig.set(&key(n, "count_out"), self.count_out as f64);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn continuous_feed_gives_speed_over_pitch_throughput() {
        // 0.5 m/s over 0.4 m pitch = 1.25 items/s; 120 s after the first item has crossed.
        let mut b = Belt::new("B1", BeltParams::default());
        let mut s = Signals::new();
        s.set_bool("B1.run_cmd", true);
        s.set_bool("B1.product_in", true);
        let dt = 0.01;
        for _ in 0..(8.0 / dt) as usize {
            b.step(dt, &mut s);
        }
        let start = b.count_out();
        for _ in 0..(120.0 / dt) as usize {
            b.step(dt, &mut s);
        }
        let rate = (b.count_out() - start) as f64 / 120.0;
        assert!((rate - 1.25).abs() < 0.02, "{rate}");
    }

    #[test]
    fn a_blocked_discharge_queues_items_and_reports_full() {
        let mut b = Belt::new("B1", BeltParams::default());
        let mut s = Signals::new();
        s.set_bool("B1.run_cmd", true);
        s.set_bool("B1.product_in", true);
        s.set_bool("B1.blocked_downstream", true);
        for _ in 0..3000 {
            b.step(0.01, &mut s);
        }
        assert!(s.get_bool("B1.product_present"));
        assert!(s.get_bool("B1.zone_full"));
        assert_eq!(b.count_out(), 0);
        // 4 m belt, 0.4 m pitch: items at 4.0, 3.6, ..., 0.4 and one at 0.0.
        assert!(
            (10..=11).contains(&b.items_on_belt()),
            "{}",
            b.items_on_belt()
        );
        // Release: the queue drains.
        s.set_bool("B1.blocked_downstream", false);
        s.set_bool("B1.product_in", false);
        for _ in 0..3000 {
            b.step(0.01, &mut s);
        }
        assert_eq!(b.items_on_belt(), 0);
    }

    #[test]
    fn a_stopped_belt_takes_and_moves_nothing() {
        let mut b = Belt::new("B1", BeltParams::default());
        let mut s = Signals::new();
        s.set_bool("B1.product_in", true);
        for _ in 0..100 {
            b.step(0.01, &mut s);
        }
        assert_eq!(b.items_on_belt(), 0);
        assert!(!s.get_bool("B1.run_fb"));
    }
}
