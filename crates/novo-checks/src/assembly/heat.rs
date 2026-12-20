//! The stored heat-rise result of the assembly (design verification 10.10).
//!
//! The heat lane (`novo-thermal::assembly`) computes; the app keeps its
//! verdict here as the project property `assembly.heat`, so the sheet and
//! the verification list show it without recalculating. The result is a
//! calculated estimate and is marked stale when any input of the heat
//! calculation (enclosure size, ambient, devices and their losses, wiring,
//! busbars, statements, ...) differs from the one it was computed from: the
//! result keeps a fingerprint of the full input, and the caller compares it
//! with the fingerprint of the input as it stands now.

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
    /// Fingerprint of the complete calculation input it was computed from.
    pub input_hash: String,
    /// Enclosure it was computed for (free text).
    pub enclosure: String,
    /// The form values behind it, as the app wrote them (opaque here).
    pub form: String,
}

impl HeatResult {
    pub fn to_text(&self) -> String {
        format!(
            "{}|{}|{}|{}|{}|{}|{}",
            self.verdict.code(),
            self.total_w,
            self.rise_top_k,
            self.surface_rise_k,
            self.input_hash.replace('|', "/"),
            self.enclosure.replace('|', "/"),
            self.form.replace('|', "/")
        )
    }

    pub fn from_text(t: &str) -> Option<HeatResult> {
        let p: Vec<&str> = t.splitn(7, '|').collect();
        if p.len() < 5 {
            return None;
        }
        let n = |i: usize| p[i].trim().parse::<f64>().ok().filter(|v| v.is_finite());
        Some(HeatResult {
            verdict: Verdict::from_code(p[0].trim())?,
            total_w: n(1)?,
            rise_top_k: n(2)?,
            surface_rise_k: n(3)?,
            input_hash: p[4].trim().to_string(),
            enclosure: p.get(5).map(|s| s.trim().to_string()).unwrap_or_default(),
            form: p.get(6).map(|s| s.trim().to_string()).unwrap_or_default(),
        })
    }

    /// True unless the input as it stands now (`now`, its fingerprint; `None`
    /// when no input can be built, e.g. the enclosure is gone) is the input
    /// the result was computed from.
    pub fn stale(&self, now: Option<&str>) -> bool {
        now != Some(self.input_hash.as_str())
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
            input_hash: "abc123".into(),
            enclosure: "=A+K1 | main".into(),
            form: "ambient=35".into(),
        }
    }

    #[test]
    fn text_round_trips_and_garbage_is_ignored() {
        let back = HeatResult::from_text(&r().to_text()).unwrap();
        assert_eq!(back.verdict, Verdict::Within);
        assert_eq!(back.total_w, 412.5);
        assert_eq!(back.enclosure, "=A+K1 / main");
        assert!(HeatResult::from_text("nonsense").is_none());
        assert!(HeatResult::from_text("within|x|1|1|h").is_none());
        assert_eq!(back.input_hash, "abc123");
        assert_eq!(back.form, "ambient=35");
    }

    #[test]
    fn stale_unless_the_input_fingerprint_is_the_same() {
        assert!(!r().stale(Some("abc123")));
        assert!(r().stale(Some("abc124")));
        assert!(r().stale(None));
    }
}
