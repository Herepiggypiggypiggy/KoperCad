//! Outlet sizing: the protection and the cable of a socket at the hook or on the crab, fed through a
//! spring cable reel (the "external device" of the crane kit), and the socket groups on a cabinet.
//!
//! Three kinds, as in the kit: a 16 A five-pole socket, a 32 A five-pole socket with residual-current
//! protection, and a 230 V socket through an own transformer. Everything follows from the power of the
//! device. The arithmetic is plain electrical engineering (`I = P / (sqrt3 x 400 V x k)`), the rating
//! ladders are the IEC 60898 preferred ratings and the transformer series is the usual R10-style
//! series; the efficiency-and-power-factor product `k` is an assumption of the rule set and is shown.
//! A calculation aid: the design is the engineer's to confirm.

use super::drive_design::{Basis, Catalogue, Decision, DesignError, Item, RuleSet, push_breaker};

/// Preferred rated currents of miniature circuit breakers (IEC 60898-1).
pub const MCB_RATINGS_A: [f64; 8] = [6.0, 10.0, 13.0, 16.0, 20.0, 25.0, 32.0, 40.0];
/// Transformer ratings in VA used for the 400 V to 230 V transformer of a 230 V outlet.
pub const TRANSFORMER_VA: [f64; 10] = [
    100.0, 160.0, 250.0, 400.0, 630.0, 1000.0, 1600.0, 2500.0, 4000.0, 6300.0,
];

/// The three outlet kinds.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OutletKind {
    /// 16 A five-pole socket, motor protection switch in the cabinet.
    Cee16,
    /// 32 A five-pole socket, breaker at the socket box and a residual-current breaker in the cabinet.
    Cee32,
    /// 230 V socket through an own 400/230 V transformer.
    Ac230,
}

impl OutletKind {
    /// Reads the wizard value (`16a`, `32a`, `230v`).
    pub fn parse(text: &str) -> Option<Self> {
        match text {
            "16a" => Some(Self::Cee16),
            "32a" => Some(Self::Cee32),
            "230v" => Some(Self::Ac230),
            _ => None,
        }
    }
    /// Rated current of the socket itself.
    pub fn socket_a(self) -> f64 {
        match self {
            Self::Cee16 | Self::Ac230 => 16.0,
            Self::Cee32 => 32.0,
        }
    }
}

/// Residual-current protection asked for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Rcd {
    /// `none` for a 16 A socket, 30 mA for the other two.
    Auto,
    None,
    Ma30,
}

impl Rcd {
    pub fn parse(text: &str) -> Self {
        match text {
            "none" => Self::None,
            "30ma" => Self::Ma30,
            _ => Self::Auto,
        }
    }
}

/// What an outlet needs.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Outlet {
    pub kind: OutletKind,
    pub power_kw: f64,
    pub rcd: Rcd,
}

fn item(d: &mut Decision, key: &'static str, text: String, n: Option<f64>, b: Basis, why: String) {
    d.items.push(Item {
        key,
        text,
        number: n,
        basis: b,
        reason: why,
    });
}

/// Smallest rating of the ladder that is at least `amps` and not above `max`.
fn pick(amps: f64, max: f64) -> Option<f64> {
    MCB_RATINGS_A
        .iter()
        .copied()
        .filter(|r| *r <= max)
        .find(|r| *r >= amps)
}

fn wire(d: &mut Decision, breaker: f64, rules: &RuleSet) {
    match rules.wire_by_breaker.iter().find(|(up, _)| breaker <= *up) {
        Some((_, mm2)) => item(
            d,
            "wire_mm2",
            format!("{mm2} mm2"),
            Some(*mm2),
            Basis::Derived,
            format!("wire size from the {breaker} A breaker"),
        ),
        None => item(
            d,
            "wire_mm2",
            "choose outside the table".into(),
            None,
            Basis::ToCheck,
            "breaker above the wire table".into(),
        ),
    }
}

/// Designs the protection of one outlet. Never refuses a positive power: a value that does not fit
/// the socket comes back marked `ToCheck` with the reason.
pub fn outlet_design(
    o: &Outlet,
    rules: &RuleSet,
    cat: &Catalogue,
) -> Result<Decision, DesignError> {
    if !o.power_kw.is_finite() || o.power_kw <= 0.0 {
        return Err(DesignError::UnknownMotorCurrent);
    }
    let p = o.power_kw * 1000.0;
    let mut d = Decision::default();
    let socket = o.kind.socket_a();
    let (amps, formula) = match o.kind {
        OutletKind::Ac230 => (
            p / (230.0 * rules.transformer_k),
            format!("P / (230 V x {})", rules.transformer_k),
        ),
        _ => (
            p / (3f64.sqrt() * 400.0 * rules.external_k),
            format!("P / (sqrt3 x 400 V x {})", rules.external_k),
        ),
    };
    item(
        &mut d,
        "load_current_a",
        format!("{amps:.2} A"),
        Some(amps),
        Basis::Calculated,
        formula,
    );
    if amps > socket {
        item(
            &mut d,
            "socket_overload",
            format!("{amps:.1} A on a {socket} A socket"),
            Some(amps),
            Basis::ToCheck,
            "the load is above the socket rating: lower the power or choose the next socket".into(),
        );
    }
    match o.kind {
        OutletKind::Cee16 => {
            push_breaker(&mut d, "breaker", amps, false, rules, cat);
            if let Some(b) = d.get("breaker").and_then(|b| b.number) {
                wire(&mut d, b, rules);
            }
        }
        OutletKind::Cee32 => {
            let down = pick(amps, socket).unwrap_or(socket);
            let up = MCB_RATINGS_A
                .iter()
                .copied()
                .filter(|r| *r <= socket)
                .find(|r| *r > down)
                .unwrap_or(down);
            item(
                &mut d,
                "breaker",
                format!("C{down} A at the socket box"),
                Some(down),
                Basis::Derived,
                "smallest standard rating at or above the load current, not above the socket"
                    .into(),
            );
            item(
                &mut d,
                "cabinet_breaker",
                format!("C{up} A residual-current breaker 30 mA in the cabinet"),
                Some(up),
                Basis::Derived,
                "one rating above the breaker at the socket box, so the box breaker trips first"
                    .into(),
            );
            if up <= down {
                item(
                    &mut d,
                    "selectivity",
                    "both breakers have the same rating".into(),
                    Some(down),
                    Basis::ToCheck,
                    "no step left below the socket rating: check selectivity with the maker curves"
                        .into(),
                );
            }
            wire(&mut d, up, rules);
        }
        OutletKind::Ac230 => {
            let secondary = pick(amps, 40.0);
            match secondary {
                Some(s) => item(
                    &mut d,
                    "secondary_breaker",
                    format!("2-pole C{s} A"),
                    Some(s),
                    Basis::Derived,
                    "smallest standard rating at or above the 230 V load current".into(),
                ),
                None => item(
                    &mut d,
                    "secondary_breaker",
                    "none".into(),
                    None,
                    Basis::ToCheck,
                    "load current above the ladder".into(),
                ),
            }
            let need = p / rules.transformer_k;
            item(
                &mut d,
                "transformer_va_min",
                format!("{need:.0} VA"),
                Some(need),
                Basis::Calculated,
                format!("P / {}", rules.transformer_k),
            );
            match TRANSFORMER_VA.iter().copied().find(|v| *v >= need) {
                Some(va) => {
                    item(
                        &mut d,
                        "transformer_va",
                        format!("{va:.0} VA"),
                        Some(va),
                        Basis::Derived,
                        "next standard transformer rating at or above the need".into(),
                    );
                    let primary = va / 400.0;
                    let setting = rules.transformer_primary_factor * primary;
                    item(
                        &mut d,
                        "primary_current_a",
                        format!("{primary:.2} A"),
                        Some(primary),
                        Basis::Calculated,
                        "transformer rating / 400 V (two phases)".into(),
                    );
                    item(
                        &mut d,
                        "primary_setting_a",
                        format!("{setting:.2} A"),
                        Some(setting),
                        Basis::Calculated,
                        format!(
                            "{} x primary rated current",
                            rules.transformer_primary_factor
                        ),
                    );
                    push_breaker(&mut d, "primary_breaker", setting, false, rules, cat);
                }
                None => item(
                    &mut d,
                    "transformer_va",
                    "choose a larger transformer".into(),
                    None,
                    Basis::ToCheck,
                    "the need is above the standard series".into(),
                ),
            }
            if let Some(s) = secondary {
                wire(&mut d, s, rules);
            }
        }
    }
    let wants_rcd = match o.rcd {
        Rcd::Auto => o.kind != OutletKind::Cee16,
        Rcd::Ma30 => true,
        Rcd::None => false,
    };
    item(
        &mut d,
        "rcd",
        if wants_rcd { "30 mA" } else { "none" }.into(),
        None,
        Basis::Derived,
        "a socket that ordinary persons may use gets a 30 mA device".into(),
    );
    if !wants_rcd && o.kind != OutletKind::Cee16 {
        item(
            &mut d,
            "rcd_missing",
            "no residual-current protection".into(),
            None,
            Basis::ToCheck,
            "a 32 A or 230 V socket without a 30 mA device: confirm it is for skilled users only"
                .into(),
        );
    }
    Ok(d)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn cat() -> Catalogue {
        Catalogue::from_ladders(&RuleSet::default())
    }
    fn run(kind: OutletKind, kw: f64, rcd: Rcd) -> Decision {
        outlet_design(
            &Outlet {
                kind,
                power_kw: kw,
                rcd,
            },
            &RuleSet::default(),
            &cat(),
        )
        .unwrap()
    }
    fn num(d: &Decision, k: &str) -> f64 {
        d.get(k).unwrap_or_else(|| panic!("{k}")).number.unwrap()
    }

    #[test]
    fn sixteen_amp_follows_the_load() {
        // I = 3000 / (sqrt3 x 400 x 0.55) = 7.87 A
        let d = run(OutletKind::Cee16, 3.0, Rcd::Auto);
        assert!((num(&d, "load_current_a") - 7.87).abs() < 0.005);
        assert_eq!(num(&d, "breaker"), 10.0);
        assert_eq!(num(&d, "wire_mm2"), 1.5);
        assert_eq!(d.get("rcd").unwrap().text, "none");
        assert_eq!(d.to_check().count(), 0);
    }

    #[test]
    fn thirty_two_amp_steps_the_cabinet_breaker_up() {
        // 7.5 kW: I = 19.7 A -> C20 at the box, C25 RCBO in the cabinet, 4 mm2
        let d = run(OutletKind::Cee32, 7.5, Rcd::Auto);
        assert!((num(&d, "load_current_a") - 19.68).abs() < 0.01);
        assert_eq!(num(&d, "breaker"), 20.0);
        assert_eq!(num(&d, "cabinet_breaker"), 25.0);
        assert_eq!(num(&d, "wire_mm2"), 4.0);
        assert_eq!(d.get("rcd").unwrap().text, "30 mA");
        assert!(d.get("selectivity").is_none());
    }

    #[test]
    fn thirty_two_amp_at_the_top_of_the_ladder_flags_selectivity() {
        // 12 kW: I = 31.5 A -> C32 at the box, nothing above it under the socket rating
        let d = run(OutletKind::Cee32, 12.0, Rcd::Auto);
        assert_eq!(num(&d, "breaker"), 32.0);
        assert_eq!(num(&d, "cabinet_breaker"), 32.0);
        assert_eq!(d.get("selectivity").unwrap().basis, Basis::ToCheck);
    }

    #[test]
    fn load_above_the_socket_is_flagged_not_refused() {
        let d = run(OutletKind::Cee32, 15.0, Rcd::Auto);
        assert!((num(&d, "load_current_a") - 39.4).abs() < 0.05);
        assert_eq!(d.get("socket_overload").unwrap().basis, Basis::ToCheck);
        let d16 = run(OutletKind::Cee16, 8.0, Rcd::Auto);
        assert_eq!(d16.get("socket_overload").unwrap().basis, Basis::ToCheck);
    }

    #[test]
    fn two_hundred_thirty_volt_uses_a_standard_transformer() {
        // 2 kW: I = 15.81 A -> 2-pole C16; need 3636 VA -> 4000 VA; primary 10 A; setting 12 A
        let d = run(OutletKind::Ac230, 2.0, Rcd::Auto);
        assert!((num(&d, "load_current_a") - 15.81).abs() < 0.005);
        assert_eq!(num(&d, "secondary_breaker"), 16.0);
        assert!((num(&d, "transformer_va_min") - 3636.36).abs() < 0.01);
        assert_eq!(num(&d, "transformer_va"), 4000.0);
        assert!((num(&d, "primary_current_a") - 10.0).abs() < 1e-9);
        assert!((num(&d, "primary_setting_a") - 12.0).abs() < 1e-9);
        assert_eq!(num(&d, "wire_mm2"), 2.5);
        assert_eq!(d.get("rcd").unwrap().text, "30 mA");
    }

    #[test]
    fn rcd_choice_and_warning() {
        let d = run(OutletKind::Ac230, 1.0, Rcd::None);
        assert_eq!(d.get("rcd_missing").unwrap().basis, Basis::ToCheck);
        let d = run(OutletKind::Cee16, 1.0, Rcd::Ma30);
        assert_eq!(d.get("rcd").unwrap().text, "30 mA");
        assert!(d.get("rcd_missing").is_none());
    }

    #[test]
    fn transformer_above_the_series_is_flagged() {
        let d = run(OutletKind::Ac230, 5.0, Rcd::Auto);
        assert_eq!(d.get("transformer_va").unwrap().basis, Basis::ToCheck);
        assert_eq!(d.get("socket_overload").unwrap().basis, Basis::ToCheck);
    }

    #[test]
    fn zero_power_is_an_error() {
        let o = Outlet {
            kind: OutletKind::Cee16,
            power_kw: 0.0,
            rcd: Rcd::Auto,
        };
        assert!(outlet_design(&o, &RuleSet::default(), &cat()).is_err());
    }
}
