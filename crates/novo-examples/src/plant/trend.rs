//! Plant trend: the plant's own signals recorded against plant time, drawn next to the PLC trend.
//!
//! The PLC trend records the scan's view of the program's variables; this one records what the
//! plant did, so a late valve, a slow axis or a level that creeps shows against the PLC's
//! outputs. A sample is kept every `every_s` seconds of plant time in a ring of `capacity`.

use std::collections::VecDeque;

use super::demo::SignalRow;
use super::io::IoImage;

/// One recorded channel: a plant address with its label.
#[derive(Clone, Debug, PartialEq)]
pub struct Channel {
    pub name: String,
    pub address: String,
    /// A word (counts or an engineering value) rather than a bit; bits are drawn as steps.
    pub analog: bool,
    pub output: bool,
}

#[derive(Clone, Debug)]
pub struct PlantTrend {
    pub channels: Vec<Channel>,
    pub every_s: f64,
    pub capacity: usize,
    samples: VecDeque<(f64, Vec<f64>)>,
    last_t: f64,
}

fn is_analog(address: &str) -> bool {
    let a = address.trim_start_matches('%').to_ascii_uppercase();
    !a.contains('X') && !a.contains('.')
}

impl PlantTrend {
    /// A trend with the plant's analog signals and its first four digital outputs.
    pub fn for_rows(rows: &[SignalRow]) -> Self {
        let mut t = PlantTrend {
            channels: Vec::new(),
            every_s: 0.1,
            capacity: 3_000,
            samples: VecDeque::new(),
            last_t: f64::NEG_INFINITY,
        };
        let mut digital_outputs = 0;
        for r in rows {
            let analog = is_analog(r.address);
            let take = analog
                || (r.output && {
                    digital_outputs += 1;
                    digital_outputs <= 4
                });
            if take {
                t.add(r);
            }
        }
        t
    }

    pub fn add(&mut self, row: &SignalRow) {
        if self.channels.iter().any(|c| c.address == row.address) {
            return;
        }
        self.channels.push(Channel {
            name: row.name.to_string(),
            address: row.address.to_string(),
            analog: is_analog(row.address),
            output: row.output,
        });
        // Earlier samples have no value for the new channel: start the record again.
        self.samples.clear();
        self.last_t = f64::NEG_INFINITY;
    }

    pub fn remove(&mut self, address: &str) {
        if self.channels.iter().any(|c| c.address == address) {
            self.channels.retain(|c| c.address != address);
            self.samples.clear();
            self.last_t = f64::NEG_INFINITY;
        }
    }

    pub fn has(&self, address: &str) -> bool {
        self.channels.iter().any(|c| c.address == address)
    }

    pub fn clear(&mut self) {
        self.samples.clear();
        self.last_t = f64::NEG_INFINITY;
    }

    /// Called after every plant step with the plant time; samples when `every_s` has passed.
    pub fn record(&mut self, time_s: f64, inputs: &IoImage, outputs: &IoImage) {
        if self.channels.is_empty() || time_s - self.last_t < self.every_s - 1e-9 {
            return;
        }
        self.last_t = time_s;
        let values = self
            .channels
            .iter()
            .map(|c| {
                let image = if c.output { outputs } else { inputs };
                if c.analog {
                    image.real_at(&c.address)
                } else if image.bool_at(&c.address) {
                    1.0
                } else {
                    0.0
                }
            })
            .collect();
        if self.samples.len() == self.capacity {
            self.samples.pop_front();
        }
        self.samples.push_back((time_s, values));
    }

    pub fn len(&self) -> usize {
        self.samples.len()
    }

    pub fn is_empty(&self) -> bool {
        self.samples.is_empty()
    }

    /// `(time, value)` of channel `i`, oldest first.
    pub fn series(&self, i: usize) -> Vec<(f64, f64)> {
        self.samples
            .iter()
            .filter_map(|(t, v)| v.get(i).map(|x| (*t, *x)))
            .collect()
    }

    /// Latest value of channel `i`.
    pub fn latest(&self, i: usize) -> Option<f64> {
        self.samples.back().and_then(|(_, v)| v.get(i).copied())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::plant::demo::{CoSim, DemoKind};

    fn row(name: &'static str, address: &'static str, output: bool) -> SignalRow {
        SignalRow {
            name,
            address,
            output,
            on: false,
        }
    }

    #[test]
    fn words_are_analog_and_bits_are_not() {
        assert!(is_analog("%IW64"));
        assert!(is_analog("%QW64"));
        assert!(!is_analog("%IX0.1"));
        assert!(!is_analog("%QX0.0"));
    }

    #[test]
    fn a_sample_is_kept_every_tenth_of_a_second() {
        let mut t = PlantTrend::for_rows(&[row("Y", "%QX0.0", true)]);
        let mut out = IoImage::new();
        out.set_bool("%QX0.0", true);
        for step in 0..100 {
            t.record(step as f64 * 0.01, &IoImage::new(), &out);
        }
        // Times 0.00, 0.10, ... 0.90: ten samples.
        assert_eq!(t.len(), 10);
        assert!(t.series(0).iter().all(|s| s.1 == 1.0));
    }

    #[test]
    fn the_ring_drops_the_oldest_sample() {
        let mut t = PlantTrend::for_rows(&[row("Y", "%QX0.0", true)]);
        t.capacity = 5;
        for k in 0..20 {
            t.record(k as f64, &IoImage::new(), &IoImage::new());
        }
        assert_eq!(t.len(), 5);
        assert_eq!(t.series(0)[0].0, 15.0);
    }

    #[test]
    fn the_robot_arm_position_shows_the_move_to_the_bin() {
        // The arm goes from 0.1 m to the plastic bin at 0.7 m: 0.5 s of acceleration over 0.25 m,
        // 0.5 s of braking over 0.25 m and 0.1 m at 1 m/s. The position word must reach 0.7 m =
        // 0.7 / 1.2 x 27648 = 16128 counts.
        let mut sim = CoSim::new(DemoKind::Robot).unwrap();
        assert!(sim.trend.has("%IW64"));
        sim.set_operator("%IX1.0", true);
        sim.advance(0.5);
        sim.set_operator("%IX1.1", true);
        sim.advance(0.1);
        sim.set_operator("%IX1.1", false);
        sim.advance(20.0);
        let i = sim
            .trend
            .channels
            .iter()
            .position(|c| c.address == "%IW64")
            .unwrap();
        let top = sim.trend.series(i).iter().map(|s| s.1).fold(0.0, f64::max);
        assert!((top - 16128.0).abs() < 400.0, "{top}");
    }
}
