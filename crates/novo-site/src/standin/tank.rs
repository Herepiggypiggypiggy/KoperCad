//! Generic tank: a vertical vessel with an inflow, a demanded draw, level switches and overflow.
//!
//! Mass balance only: `A * dh/dt = Q_in - Q_out`, flows in m³/h. No sloshing, no temperature.

use super::Standin;
use super::signals::{Dir, PortMap, Signals, hysteresis, key, map};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct TankParams {
    /// Cross-section in m².
    pub area_m2: f64,
    /// Height to the overflow edge in m.
    pub height_m: f64,
    /// Starting level in percent of the height.
    pub start_level_pct: f64,
    /// High switch picks up at or above this percent, drops 2 points lower.
    pub hi_pct: f64,
    /// Low switch picks up (reports "low") at or below this percent, drops 2 points higher.
    pub lo_pct: f64,
}

impl Default for TankParams {
    fn default() -> Self {
        Self {
            area_m2: 2.0,
            height_m: 2.0,
            start_level_pct: 50.0,
            hi_pct: 90.0,
            lo_pct: 10.0,
        }
    }
}

/// Signals: in `flow_in` (m³/h), `draw` (m³/h demanded by whatever sits downstream; no descriptor port, see lane M3); out `level_pct`, `level_hi`, `level_lo`,
/// `flow_out` (m³/h actually delivered), `overflow` (true while the tank spills).
#[derive(Debug, Clone)]
pub struct Tank {
    name: String,
    p: TankParams,
    level_m: f64,
    hi: bool,
    lo: bool,
    spilled_m3: f64,
}

const SWITCH_BAND_PCT: f64 = 2.0;

impl Tank {
    pub fn new(name: &str, p: TankParams) -> Self {
        let level_m = p.height_m * p.start_level_pct.clamp(0.0, 100.0) / 100.0;
        let pct = level_m / p.height_m * 100.0;
        Self {
            name: name.to_string(),
            hi: pct >= p.hi_pct,
            lo: pct <= p.lo_pct,
            p,
            level_m,
            spilled_m3: 0.0,
        }
    }

    pub fn level_pct(&self) -> f64 {
        self.level_m / self.p.height_m * 100.0
    }

    pub fn volume_m3(&self) -> f64 {
        self.level_m * self.p.area_m2
    }

    /// Volume lost over the edge so far.
    pub fn spilled_m3(&self) -> f64 {
        self.spilled_m3
    }
}

impl Standin for Tank {
    fn name(&self) -> &str {
        &self.name
    }

    fn kind(&self) -> &'static str {
        "tank"
    }

    fn port_map(&self) -> Vec<PortMap> {
        vec![
            map("inlet", "flow_in", Dir::In),
            map("outlet", "flow_out", Dir::Out),
            map("level", "level_pct", Dir::Out),
            map("level_hi", "level_hi", Dir::Out),
            map("level_lo", "level_lo", Dir::Out),
        ]
    }

    fn step(&mut self, dt_s: f64, sig: &mut Signals) {
        let n = &self.name;
        let q_in = sig.get(&key(n, "flow_in")).max(0.0);
        let q_draw = sig.get(&key(n, "draw")).max(0.0);
        let h = dt_s / 3600.0; // hours
        // Cannot give more than is in the tank plus what arrives this step.
        let available = self.volume_m3() + q_in * h;
        let out_m3 = (q_draw * h).min(available);
        let q_out = if h > 0.0 { out_m3 / h } else { 0.0 };
        let mut vol = available - out_m3;
        let cap = self.p.height_m * self.p.area_m2;
        let mut overflow = false;
        if vol > cap {
            self.spilled_m3 += vol - cap;
            vol = cap;
            overflow = true;
        }
        self.level_m = vol / self.p.area_m2;
        let pct = self.level_pct();
        self.hi = hysteresis(
            self.hi,
            -pct,
            -self.p.hi_pct,
            -(self.p.hi_pct - SWITCH_BAND_PCT),
        );
        self.lo = hysteresis(self.lo, pct, self.p.lo_pct, self.p.lo_pct + SWITCH_BAND_PCT);
        sig.set(&key(n, "level_pct"), pct);
        sig.set_bool(&key(n, "level_hi"), self.hi);
        sig.set_bool(&key(n, "level_lo"), self.lo);
        sig.set(&key(n, "flow_out"), q_out);
        sig.set_bool(&key(n, "overflow"), overflow);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn filling_takes_volume_over_flow() {
        // 2 m² x 2 m = 4 m³; from 0 to full at 8 m³/h takes 0.5 h = 1800 s.
        let mut t = Tank::new(
            "T1",
            TankParams {
                start_level_pct: 0.0,
                ..TankParams::default()
            },
        );
        let mut s = Signals::new();
        s.set("T1.flow_in", 8.0);
        for _ in 0..900 {
            t.step(1.0, &mut s);
        }
        assert!((t.level_pct() - 50.0).abs() < 1e-9, "{}", t.level_pct());
        for _ in 0..900 {
            t.step(1.0, &mut s);
        }
        assert!((t.volume_m3() - 4.0).abs() < 1e-9);
        assert!(t.spilled_m3() < 1e-9);
    }

    #[test]
    fn overflow_is_counted_not_hidden() {
        let mut t = Tank::new("T1", TankParams::default());
        let mut s = Signals::new();
        s.set("T1.flow_in", 36.0);
        for _ in 0..720 {
            t.step(1.0, &mut s);
        }
        assert!(s.get_bool("T1.overflow"));
        // 36 m³/h for 720 s = 7.2 m³ in, 2 m³ free: 5.2 m³ spilled.
        assert!((t.spilled_m3() - 5.2).abs() < 1e-9, "{}", t.spilled_m3());
    }

    #[test]
    fn the_draw_cannot_exceed_what_is_there_and_switches_have_hysteresis() {
        let mut t = Tank::new(
            "T1",
            TankParams {
                start_level_pct: 20.0,
                ..TankParams::default()
            },
        );
        let mut s = Signals::new();
        s.set("T1.draw", 4.0);
        let mut saw_lo = false;
        for _ in 0..3600 {
            t.step(1.0, &mut s);
            saw_lo |= s.get_bool("T1.level_lo");
        }
        assert!(saw_lo);
        assert!(t.volume_m3() < 1e-9 && t.volume_m3() >= 0.0);
        assert!(s.get("T1.flow_out") < 1e-6, "empty tank delivers nothing");
        // Filling again: low stays on until 12 percent.
        s.set("T1.draw", 0.0);
        s.set("T1.flow_in", 4.0);
        let mut at_release = None;
        for _ in 0..3600 {
            t.step(1.0, &mut s);
            if !s.get_bool("T1.level_lo") && at_release.is_none() {
                at_release = Some(t.level_pct());
            }
        }
        let r = at_release.expect("low switch released");
        assert!((12.0..12.2).contains(&r), "{r}");
    }
}
