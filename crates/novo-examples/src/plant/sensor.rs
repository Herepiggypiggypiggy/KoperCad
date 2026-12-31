//! Sensors: a digital sensor with faults and a 4-20 mA transmitter with card scaling.

use super::fault::{FieldFault, Rng};

/// A digital sensor (limit switch, proximity, photo-eye). It turns the true state of the process
/// into what the PLC input sees, through the injected fault if there is one.
#[derive(Clone, Debug, Default)]
pub struct DigitalSensor {
    fault: Option<FieldFault>,
    t_ms: f64,
}

impl DigitalSensor {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn inject(&mut self, fault: FieldFault) {
        self.fault = Some(fault);
    }

    pub fn clear_fault(&mut self) {
        self.fault = None;
    }

    pub fn fault(&self) -> Option<FieldFault> {
        self.fault
    }

    /// `truth` is the real state; the result is what the input channel reads.
    pub fn read(&mut self, dt_s: f64, truth: bool) -> bool {
        self.t_ms += dt_s * 1000.0;
        match self.fault {
            None | Some(FieldFault::Noise { .. }) => truth,
            Some(FieldFault::Stuck(v)) => v,
            Some(FieldFault::WireBreak) => false,
            Some(FieldFault::Bounce { period_ms, ms }) => {
                let phase = (self.t_ms.round() as u64) % u64::from(period_ms.max(1));
                if phase < u64::from(ms) { !truth } else { truth }
            }
        }
    }
}

/// A two-wire 4-20 mA transmitter over `lo..=hi` engineering units.
#[derive(Clone, Debug)]
pub struct Transmitter {
    pub lo: f64,
    pub hi: f64,
    fault: Option<FieldFault>,
    rng: Rng,
}

impl Transmitter {
    pub fn new(lo: f64, hi: f64, seed: u64) -> Self {
        Self {
            lo,
            hi,
            fault: None,
            rng: Rng::new(seed),
        }
    }

    pub fn inject(&mut self, fault: FieldFault) {
        self.fault = Some(fault);
    }

    pub fn clear_fault(&mut self) {
        self.fault = None;
    }

    pub fn fault(&self) -> Option<FieldFault> {
        self.fault
    }

    /// Loop current in mA for a true process value. Out of range values saturate at the NAMUR
    /// limits 3.8 and 20.5 mA; a broken wire gives 0 mA; a stuck loop stays at its stuck value
    /// (`true` = 20 mA, `false` = 4 mA).
    pub fn current_ma(&mut self, value: f64) -> f64 {
        match self.fault {
            Some(FieldFault::WireBreak) => 0.0,
            Some(FieldFault::Stuck(v)) => {
                if v {
                    20.0
                } else {
                    4.0
                }
            }
            Some(FieldFault::Noise { amplitude }) => {
                let noisy = value + amplitude * self.rng.signed_unit();
                self.ideal_ma(noisy)
            }
            _ => self.ideal_ma(value),
        }
    }

    fn ideal_ma(&self, value: f64) -> f64 {
        let span = self.hi - self.lo;
        let ma = 4.0 + 16.0 * (value - self.lo) / span;
        ma.clamp(3.8, 20.5)
    }
}

/// Raw count of a 4-20 mA input card, S7-style: 4 mA = 0, 20 mA = 27648, linear in between;
/// down to 1.185 mA reads as a negative count, below that the card reports underflow
/// (-32768, what a broken wire gives), above 22.96 mA overflow (32767).
///
/// Estimate: this is the usual convention of Siemens analog input modules, not read from a
/// datasheet for a specific module (the module rows carry the sourced figures).
pub fn counts_from_ma(ma: f64) -> i64 {
    if ma < 1.185 {
        return -32768;
    }
    let counts = (ma - 4.0) / 16.0 * 27648.0;
    if counts > 32511.0 {
        32767
    } else {
        counts.round() as i64
    }
}

/// Engineering value from a raw count (the scaling a program does), over `lo..=hi`.
pub fn value_from_counts(counts: i64, lo: f64, hi: f64) -> f64 {
    lo + (hi - lo) * counts as f64 / 27648.0
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn digital_sensor_passes_the_truth_without_a_fault() {
        let mut s = DigitalSensor::new();
        assert!(s.read(0.01, true));
        assert!(!s.read(0.01, false));
    }

    #[test]
    fn stuck_and_wire_break_ignore_the_process() {
        let mut s = DigitalSensor::new();
        s.inject(FieldFault::Stuck(true));
        assert!(s.read(0.01, false));
        s.inject(FieldFault::WireBreak);
        assert!(!s.read(0.01, true));
        s.clear_fault();
        assert!(s.read(0.01, true));
    }

    #[test]
    fn bounce_inverts_the_signal_for_the_first_part_of_each_period() {
        // Period 100 ms, 30 ms bad: with 10 ms steps the 1st..2nd... reads are inverted for the
        // samples at t = 10, 20 ms (phase < 30) and fine from t = 30 ms.
        let mut s = DigitalSensor::new();
        s.inject(FieldFault::Bounce {
            period_ms: 100,
            ms: 30,
        });
        let reads: Vec<bool> = (0..10).map(|_| s.read(0.01, true)).collect();
        // phases: 10,20,30,...,90, 0(=100)
        assert_eq!(
            reads,
            vec![
                false, false, true, true, true, true, true, true, true, false
            ]
        );
    }

    #[test]
    fn transmitter_maps_the_range_to_4_20_ma() {
        let mut t = Transmitter::new(0.0, 5.0, 1);
        assert!((t.current_ma(0.0) - 4.0).abs() < 1e-12);
        assert!((t.current_ma(2.5) - 12.0).abs() < 1e-12);
        assert!((t.current_ma(5.0) - 20.0).abs() < 1e-12);
        assert_eq!(t.current_ma(-10.0), 3.8);
        assert_eq!(t.current_ma(50.0), 20.5);
    }

    #[test]
    fn card_scaling_matches_the_27648_convention() {
        assert_eq!(counts_from_ma(4.0), 0);
        assert_eq!(counts_from_ma(12.0), 13824);
        assert_eq!(counts_from_ma(20.0), 27648);
        assert_eq!(counts_from_ma(0.0), -32768, "wire break reads as underflow");
        assert_eq!(counts_from_ma(23.5), 32767);
    }

    #[test]
    fn wire_break_through_the_whole_chain_is_detectable() {
        let mut t = Transmitter::new(0.0, 5.0, 1);
        t.inject(FieldFault::WireBreak);
        let counts = counts_from_ma(t.current_ma(2.5));
        assert!(
            counts < 0,
            "a program can test for counts below 0 as a wire break"
        );
    }

    #[test]
    fn counts_round_trip_to_the_value() {
        let v = value_from_counts(counts_from_ma(12.0), 0.0, 5.0);
        assert!((v - 2.5).abs() < 1e-3);
    }

    #[test]
    fn noise_stays_inside_its_amplitude_and_replays_with_the_same_seed() {
        let run = |seed| {
            let mut t = Transmitter::new(0.0, 10.0, seed);
            t.inject(FieldFault::Noise { amplitude: 0.1 });
            (0..50).map(|_| t.current_ma(5.0)).collect::<Vec<f64>>()
        };
        let a = run(9);
        assert_eq!(a, run(9));
        // 0.1 units of 10 = 1 % of 16 mA = 0.16 mA around 12 mA.
        assert!(a.iter().all(|m| (m - 12.0).abs() <= 0.16 + 1e-9));
        assert!(a.iter().any(|m| (m - 12.0).abs() > 1e-6));
    }
}
