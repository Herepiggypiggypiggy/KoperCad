//! The stored heat-rise result of the assembly (design verification 10.10).
//!
//! The heat lane (`novo-thermal::assembly`) computes; the app keeps its
//! verdict here as the project property `assembly.heat`, so the sheet and
//! the verification list show it without recalculating. The result is a
//! calculated estimate and is marked stale when the device losses of the
//! project no longer match the ones it was computed from.

use novo_core::{Project, Value};

/// Property that holds the result.
pub const KEY: &str = "assembly.heat";

/// What the calculation said.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Verdict {
    Within,
    Fails,
    Incomplete,
}

impl Verdict {
    fn code(self) -> &'static str {
        match self {
            Verdict::Within => "within",
            Verdict::Fails => "fails",
            Verdict::Incomplete => "incomplete",
        }
    }
    fn from_code(c: &str) -> Option<Verdict> {
        Some(match c {
            "within" => Verdict::Within,
            "fails" => Verdict::Fails,
            "incomplete" => Verdict::Incomplete,
            _ => return None,
        })
    }
}

/// One stored result.
#[derive(Debug, Clone, PartialEq)]
pub struct HeatResult {
    pub verdict: Verdict,
    /// Total heat at the verified load, W.
    pub total_w: f64,
    /// Rise of the air at the top of the enclosure, K.
    pub rise_top_k: f64,
    /// Rise of the outer shell, K.
    pub surface_rise_k: f64,
    /// Device losses of the project when it was computed, W.
    pub device_loss_w: f64,
    /// Enclosure it was computed for (free text).
    pub enclosure: String,
}

impl HeatResult {
    pub fn to_text(&self) -> String {
        format!(
            "{}|{}|{}|{}|{}|{}",
            self.verdict.code(),
            self.total_w,
            self.rise_top_k,
            self.surface_rise_k,
            self.device_loss_w,
            self.enclosure.replace('|', "/")
        )
    }

    pub fn from_text(t: &str) -> Option<HeatResult> {
        let p: Vec<&str> = t.splitn(6, '|').collect();
        if p.len() < 5 {
            return None;
        }
        let n = |i: usize| p[i].trim().parse::<f64>().ok().filter(|v| v.is_finite());
        Some(HeatResult {
            verdict: Verdict::from_code(p[0].trim())?,
            total_w: n(1)?,
            rise_top_k: n(2)?,
            surface_rise_k: n(3)?,
            device_loss_w: n(4)?,
            enclosure: p.get(5).map(|s| s.trim().to_string()).unwrap_or_default(),
        })
    }

    /// True when the project's device losses moved since the calculation.
    pub fn stale(&self, device_loss_w: f64) -> bool {
        (device_loss_w - self.device_loss_w).abs() > 0.01 * self.device_loss_w.abs().max(1.0)
    }
}

/// The result stored in the project, if any.
pub fn read(project: &Project) -> Option<HeatResult> {
    match project.info().properties.get(KEY)? {
        Value::Text(t) => HeatResult::from_text(t),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn r() -> HeatResult {
        HeatResult {
            verdict: Verdict::Within,
            total_w: 412.5,
            rise_top_k: 18.2,
            surface_rise_k: 9.1,
            device_loss_w: 300.0,
            enclosure: "=A+K1 | main".into(),
        }
    }

    #[test]
    fn text_round_trips_and_garbage_is_ignored() {
        let back = HeatResult::from_text(&r().to_text()).unwrap();
        assert_eq!(back.verdict, Verdict::Within);
        assert_eq!(back.total_w, 412.5);
        assert_eq!(back.enclosure, "=A+K1 / main");
        assert!(HeatResult::from_text("nonsense").is_none());
        assert!(HeatResult::from_text("within|x|1|1|1").is_none());
    }

    #[test]
    fn stale_when_losses_move() {
        assert!(!r().stale(301.0));
        assert!(r().stale(350.0));
    }
}
