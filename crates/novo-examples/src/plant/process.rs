//! Analog process models: first-order lag with dead time (FOPDT) and a tank.

use std::collections::VecDeque;

/// First-order lag with dead time: `tau * y' + y = gain * u(t - dead_time)`.
///
/// Solved exactly per step (zero-order hold on the delayed input), so the result does not depend
/// on the step size. This is the usual model for a temperature, flow or pressure loop.
#[derive(Clone, Debug)]
pub struct Lag {
    pub gain: f64,
    pub tau_s: f64,
    pub dead_time_s: f64,
    y: f64,
    t: f64,
    history: VecDeque<(f64, f64)>,
}

impl Lag {
    pub fn new(gain: f64, tau_s: f64, dead_time_s: f64) -> Self {
        Self {
            gain,
            tau_s,
            dead_time_s: dead_time_s.max(0.0),
            y: 0.0,
            t: 0.0,
            history: VecDeque::new(),
        }
    }

    /// Start from a given output (an already warm process).
    pub fn with_initial(mut self, y0: f64) -> Self {
        self.y = y0;
        self
    }

    pub fn output(&self) -> f64 {
        self.y
    }

    pub fn reset(&mut self, y0: f64) {
        self.y = y0;
        self.t = 0.0;
        self.history.clear();
    }

    /// Advance `dt_s` with input `u` applied during this step.
    pub fn step(&mut self, dt_s: f64, u: f64) -> f64 {
        let start = self.t;
        self.t += dt_s;
        self.history.push_back((start, u));
        // The delayed input is the newest sample that started at or before `t - dead_time`.
        let due = self.t - self.dead_time_s;
        while self.history.len() > 1 && self.history[1].0 <= due {
            self.history.pop_front();
        }
        let ud = match self.history.front() {
            Some(&(ts, v)) if ts <= due => v,
            _ => 0.0,
        };
        if self.tau_s <= 0.0 {
            self.y = self.gain * ud;
        } else {
            let target = self.gain * ud;
            self.y = target + (self.y - target) * (-dt_s / self.tau_s).exp();
        }
        self.y
    }
}

/// An open tank with a free outlet through a valve: `A * dh/dt = q_in - k * opening * sqrt(h)`.
///
/// Level in metres, flows in m3/s. `k` is the outlet coefficient in m^2.5/s. Integrated with
/// sub-steps of at most 20 ms (explicit Euler); the level is clamped to `0..=height_m` and the
/// volume that would not fit is counted in `overflowed_m3`.
#[derive(Clone, Debug)]
pub struct Tank {
    pub area_m2: f64,
    pub height_m: f64,
    pub outlet_k: f64,
    level_m: f64,
    overflowed_m3: f64,
}

impl Tank {
    pub fn new(area_m2: f64, height_m: f64, outlet_k: f64) -> Self {
        Self {
            area_m2,
            height_m,
            outlet_k,
            level_m: 0.0,
            overflowed_m3: 0.0,
        }
    }

    pub fn with_level(mut self, level_m: f64) -> Self {
        self.level_m = level_m.clamp(0.0, self.height_m);
        self
    }

    pub fn level_m(&self) -> f64 {
        self.level_m
    }

    pub fn overflowed_m3(&self) -> f64 {
        self.overflowed_m3
    }

    /// Outlet flow at the present level, m3/s.
    pub fn outflow_m3s(&self, opening: f64) -> f64 {
        self.outlet_k * opening.clamp(0.0, 1.0) * self.level_m.max(0.0).sqrt()
    }

    pub fn step(&mut self, dt_s: f64, q_in_m3s: f64, outlet_opening: f64) {
        let n = (dt_s / 0.02).ceil().max(1.0) as usize;
        let h = dt_s / n as f64;
        for _ in 0..n {
            let q_out = self.outflow_m3s(outlet_opening);
            let mut level = self.level_m + (q_in_m3s - q_out) * h / self.area_m2;
            if level > self.height_m {
                self.overflowed_m3 += (level - self.height_m) * self.area_m2;
                level = self.height_m;
            }
            self.level_m = level.max(0.0);
        }
    }

    pub fn reset(&mut self, level_m: f64) {
        self.level_m = level_m.clamp(0.0, self.height_m);
        self.overflowed_m3 = 0.0;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lag_step_response_at_one_tau_is_63_percent() {
        // K=2, tau=10 s: y(10) = 2 * (1 - e^-1) = 1.26424.
        let mut lag = Lag::new(2.0, 10.0, 0.0);
        for _ in 0..100 {
            lag.step(0.1, 1.0);
        }
        assert!((lag.output() - 2.0 * (1.0 - (-1.0f64).exp())).abs() < 1e-9);
    }

    #[test]
    fn lag_result_does_not_depend_on_step_size() {
        let mut fine = Lag::new(1.0, 5.0, 0.0);
        let mut coarse = Lag::new(1.0, 5.0, 0.0);
        for _ in 0..100 {
            fine.step(0.1, 1.0);
        }
        for _ in 0..10 {
            coarse.step(1.0, 1.0);
        }
        assert!((fine.output() - coarse.output()).abs() < 1e-9);
    }

    #[test]
    fn lag_dead_time_holds_the_output_until_it_has_passed() {
        let mut lag = Lag::new(1.0, 2.0, 5.0);
        for _ in 0..50 {
            lag.step(0.1, 1.0); // 0..5 s
        }
        assert_eq!(lag.output(), 0.0, "nothing moves during the dead time");
        lag.step(0.1, 1.0);
        assert!(lag.output() > 0.0, "it moves right after");
        // 2 s of lag after the dead time: 1 - e^-1 at t = 7 s.
        for _ in 0..19 {
            lag.step(0.1, 1.0);
        }
        // 70 steps: t = 7.0 s.
        assert!((lag.output() - (1.0 - (-1.0f64).exp())).abs() < 1e-9);
    }

    #[test]
    fn lag_settles_to_gain_times_input() {
        let mut lag = Lag::new(3.5, 1.0, 0.5);
        for _ in 0..1000 {
            lag.step(0.05, 2.0);
        }
        assert!((lag.output() - 7.0).abs() < 1e-6);
    }

    #[test]
    fn tank_fills_linearly_without_outlet() {
        // 2 m2, 3 L/s for 100 s = 0.3 m3 -> 0.15 m.
        let mut tank = Tank::new(2.0, 3.0, 0.01);
        for _ in 0..1000 {
            tank.step(0.1, 0.003, 0.0);
        }
        assert!((tank.level_m() - 0.15).abs() < 1e-9);
    }

    #[test]
    fn tank_settles_where_outflow_equals_inflow() {
        // q = k * sqrt(h)  ->  h = (q / k)^2 = (0.004 / 0.002)^2 = 4 m (needs a tall tank).
        let mut tank = Tank::new(1.0, 10.0, 0.002);
        for _ in 0..400_000 {
            tank.step(0.1, 0.004, 1.0);
        }
        assert!((tank.level_m() - 4.0).abs() < 0.04, "{}", tank.level_m());
    }

    #[test]
    fn tank_counts_what_does_not_fit() {
        // 1 m2, 1 m high, 0.5 m3 in an empty tank: 0.5 m3 over the rim.
        let mut tank = Tank::new(1.0, 1.0, 0.0).with_level(0.5);
        tank.step(1.0, 1.0, 0.0);
        assert_eq!(tank.level_m(), 1.0);
        assert!((tank.overflowed_m3() - 0.5).abs() < 1e-9);
    }

    #[test]
    fn empty_tank_does_not_go_negative() {
        let mut tank = Tank::new(1.0, 1.0, 0.5).with_level(0.01);
        for _ in 0..1000 {
            tank.step(0.1, 0.0, 1.0);
        }
        assert!(tank.level_m() >= 0.0);
    }
}
