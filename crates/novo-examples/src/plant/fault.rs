//! Field-side faults and a small deterministic random generator.

/// A fault injected on a field device. PLC-side channel faults stay in `novo-plc`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum FieldFault {
    /// The signal is frozen at this value, whatever the process does.
    Stuck(bool),
    /// Cable broken: a digital input reads `false`, a 4-20 mA loop reads 0 mA.
    WireBreak,
    /// The contact chatters: the true value is inverted for `ms` out of every `period_ms`.
    Bounce { period_ms: u32, ms: u32 },
    /// Analog noise, amplitude in engineering units (uniform, +/-).
    Noise { amplitude: f64 },
}

/// xorshift64*: tiny, seedable and identical on every platform, so runs replay exactly.
#[derive(Clone, Debug)]
pub struct Rng(u64);

impl Rng {
    pub fn new(seed: u64) -> Self {
        Self(seed.max(1))
    }

    pub fn next_u64(&mut self) -> u64 {
        let mut x = self.0;
        x ^= x >> 12;
        x ^= x << 25;
        x ^= x >> 27;
        self.0 = x;
        x.wrapping_mul(0x2545_F491_4F6C_DD1D)
    }

    /// Uniform in `[-1, 1)`.
    pub fn signed_unit(&mut self) -> f64 {
        let u = (self.next_u64() >> 11) as f64 / (1u64 << 53) as f64;
        u * 2.0 - 1.0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn same_seed_same_sequence() {
        let mut a = Rng::new(7);
        let mut b = Rng::new(7);
        for _ in 0..100 {
            assert_eq!(a.next_u64(), b.next_u64());
        }
    }

    #[test]
    fn signed_unit_stays_in_range_and_is_centred() {
        let mut r = Rng::new(42);
        let mut sum = 0.0;
        for _ in 0..10_000 {
            let v = r.signed_unit();
            assert!((-1.0..1.0).contains(&v));
            sum += v;
        }
        assert!((sum / 10_000.0).abs() < 0.03);
    }
}
