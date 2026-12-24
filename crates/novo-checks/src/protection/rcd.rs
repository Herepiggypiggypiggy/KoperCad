//! Residual current devices as the drawing states them: which devices are
//! RCDs or RCBOs, their rated residual current, type and delay.
//!
//! | Key (device, else its part) | Meaning |
//! | --- | --- |
//! | `rcd_ma` | rated residual operating current `IΔn`, mA |
//! | `rcd_type` | `AC`, `A`, `F` or `B` |
//! | `rcd_selective` | `yes` or `S`: selective (time-delayed) type |
//! | `leakage_ma` | on a load: standing earth leakage in normal operation, mA |
//!
//! A device is an RCD when its symbol is one (`iec/protection/rcd_*`,
//! `rcbo_*`) or it states `rcd_ma`. Trip times are the typical data-sheet
//! values of [`live::Rcd`](super::live::Rcd): IEC 61008-1 and 61009-1 are not
//! held, so they are estimates.

use novo_core::{DeviceId, Project, SymbolInstance};

use super::live::{Rcd, RcdType, is_protection_symbol};
use super::model::{lookup, number, text};

/// Device property: rated residual operating current, mA.
pub const RCD_MA: &str = "rcd_ma";
/// Device property: `AC`, `A`, `F` or `B`.
pub const RCD_TYPE: &str = "rcd_type";
/// Device property: selective (S) type.
pub const RCD_SELECTIVE: &str = "rcd_selective";
/// Load property: standing earth leakage, mA.
pub const LEAKAGE_MA: &str = "leakage_ma";

/// The rated residual current up to which an RCD counts as additional
/// protection (NEN 1010 415.1), mA.
pub const ADDITIONAL_PROTECTION_MA: f64 = 30.0;

/// What the drawing says about one residual current device.
#[derive(Debug, Clone, PartialEq)]
pub struct RcdSpec {
    pub device: DeviceId,
    pub tag: String,
    /// Rated residual operating current, mA.
    pub idn_ma: f64,
    pub kind: RcdType,
    pub selective: bool,
    /// What was taken for granted.
    pub assumed: Vec<String>,
}

impl RcdSpec {
    /// The longest break time at a residual current, s (estimate).
    pub fn max_break_s(&self, residual_a: f64) -> f64 {
        Rcd::new(self.idn_ma / 1000.0, self.kind, self.selective).max_break_s(residual_a)
    }
}

/// Reads the RCD a symbol's device is, if it is one.
pub fn read(project: &Project, symbol: &SymbolInstance, device: DeviceId) -> Option<RcdSpec> {
    let by_symbol =
        is_protection_symbol(symbol).is_some_and(|n| n.starts_with("rcd") || n.starts_with("rcbo"));
    let stated = lookup(project, device, |p| number(p, RCD_MA)).filter(|m| *m > 0.0);
    if !by_symbol && stated.is_none() {
        return None;
    }
    let mut assumed = Vec::new();
    let idn_ma = stated.unwrap_or_else(|| {
        assumed.push("rated residual current not entered, 30 mA assumed".to_owned());
        ADDITIONAL_PROTECTION_MA
    });
    let kind = lookup(project, device, |p| text(p, RCD_TYPE))
        .and_then(|t| RcdType::parse(&t))
        .unwrap_or_else(|| {
            assumed.push("RCD type not entered, type A assumed".to_owned());
            RcdType::A
        });
    let selective = lookup(project, device, |p| text(p, RCD_SELECTIVE)).is_some_and(|t| {
        matches!(
            t.to_ascii_lowercase().as_str(),
            "s" | "yes" | "true" | "1" | "ja"
        )
    });
    Some(RcdSpec {
        device,
        tag: project
            .device(device)
            .map_or_else(String::new, |d| d.tag.to_string()),
        idn_ma,
        kind,
        selective,
        assumed,
    })
}
