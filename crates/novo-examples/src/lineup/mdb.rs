//! Main distribution board: incomer, bus coupler, busbar and outgoing feeders sized from the
//! transformer and the list of outgoing loads, with a short-circuit and selectivity note.
//!
//! Design aid, estimate. The transformer fault level is the textbook `Ik = S / (sqrt3 * U * uk)`
//! with an infinite supply behind it; the frames, busbar ratings and discrimination rules are
//! planning values we chose (no standard of switchgear selectivity or of IEC 60909 is held, the
//! maker's tables decide). Not a compliance statement.

use std::fmt::Write as _;

use super::LineupError;

/// Planning frame ratings of moulded-case and air circuit breakers, A.
pub const FRAMES_A: [f64; 14] = [
    63.0, 100.0, 160.0, 250.0, 400.0, 630.0, 800.0, 1000.0, 1250.0, 1600.0, 2000.0, 2500.0, 3200.0,
    4000.0,
];

/// Planning busbar ratings of a distribution board, A.
pub const BUSBAR_A: [f64; 8] = [630.0, 800.0, 1000.0, 1250.0, 1600.0, 2000.0, 3200.0, 4000.0];

#[derive(Debug, Clone, PartialEq)]
pub struct MdbInput {
    pub transformer_kva: f64,
    pub volts: f64,
    /// Short-circuit voltage of the transformer, percent.
    pub uk_pct: f64,
    /// Number of transformers (or supplies) that can feed the board.
    pub supplies: usize,
    /// Rated currents of the outgoing feeders, A.
    pub outgoing_a: Vec<f64>,
    /// Share of the outgoing load that runs at the same time, 0.1 to 1.
    pub diversity: f64,
}

impl Default for MdbInput {
    fn default() -> Self {
        MdbInput {
            transformer_kva: 1000.0,
            volts: 400.0,
            uk_pct: 6.0,
            supplies: 1,
            outgoing_a: vec![400.0, 250.0, 250.0, 160.0, 160.0, 63.0],
            diversity: 0.8,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Outgoing {
    pub rated_a: f64,
    /// Frame of the breaker, A.
    pub frame_a: f64,
    /// True when the breaker is not at least two frames below the incomer (selectivity doubtful).
    pub close_to_incomer: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct MdbResult {
    pub transformer_a: f64,
    pub demand_a: f64,
    pub incomer_a: f64,
    pub busbar_a: f64,
    pub coupler: bool,
    pub coupler_a: f64,
    /// Prospective short-circuit current at the board, kA (estimate, infinite supply).
    pub ik_ka: f64,
    pub outgoing: Vec<Outgoing>,
    pub notes: Vec<String>,
}

fn next_up(table: &[f64], a: f64) -> Option<f64> {
    table.iter().copied().find(|v| *v >= a)
}

fn check(i: &MdbInput) -> Result<(), LineupError> {
    let err = |s: &str| Err(LineupError(s.to_owned()));
    if !(i.transformer_kva.is_finite() && i.transformer_kva > 0.0 && i.volts >= 100.0) {
        return err("the transformer power and the voltage need sensible values");
    }
    if !(1.0..=15.0).contains(&i.uk_pct) {
        return err("the short-circuit voltage of a distribution transformer is 1 to 15 percent");
    }
    if !(1..=2).contains(&i.supplies) {
        return err("a board has one or two supplies");
    }
    if i.outgoing_a.is_empty() || i.outgoing_a.iter().any(|a| !(a.is_finite() && *a > 0.0)) {
        return err("list at least one outgoing feeder, each with a current above 0");
    }
    if !(0.1..=1.0).contains(&i.diversity) {
        return err("the diversity is between 0.1 and 1");
    }
    if let Some(a) = i.outgoing_a.iter().find(|a| **a > 4000.0) {
        return Err(LineupError(format!(
            "a feeder of {a:.0} A is above the largest planning breaker frame (4000 A); split it into two feeders"
        )));
    }
    Ok(())
}

/// Parses `400, 250 160` into currents.
pub fn parse_outgoing(text: &str) -> Result<Vec<f64>, LineupError> {
    // `12,5` could be twelve and five or twelve and a half: say so instead of guessing.
    let b = text.as_bytes();
    for k in 1..b.len().saturating_sub(1) {
        if b[k] == b',' && b[k - 1].is_ascii_digit() && b[k + 1].is_ascii_digit() {
            return Err(LineupError(
                "a comma between digits is unclear (12,5 could be two currents): separate the currents with a space or ';' and write decimals with a point".into(),
            ));
        }
    }
    text.split(|c: char| c == ',' || c == ';' || c.is_whitespace())
        .filter(|t| !t.is_empty())
        .map(|t| {
            t.parse::<f64>()
                .map_err(|_| LineupError(format!("'{t}' is not a current in A")))
        })
        .collect()
}

pub fn size(i: &MdbInput) -> Result<MdbResult, LineupError> {
    check(i)?;
    let transformer_a = i.transformer_kva * 1000.0 / (3f64.sqrt() * i.volts);
    let sum: f64 = i.outgoing_a.iter().sum();
    let largest = i.outgoing_a.iter().copied().fold(0.0, f64::max);
    // Demand: the diversity share of the total, never below the largest feeder.
    let demand_a = (sum * i.diversity).max(largest);
    let mut notes = Vec::new();
    // The incomer carries the transformer rating when a transformer feeds one board alone, and
    // is limited to the demand otherwise (bound by the larger of demand and 1.0 x transformer
    // when the demand is within it).
    let need = demand_a.min(transformer_a);
    let incomer_a = next_up(&FRAMES_A, need).ok_or_else(|| {
        LineupError("the demand is above the largest planning breaker (4000 A)".into())
    })?;
    if demand_a > transformer_a {
        notes.push(format!(
            "the demand {demand_a:.0} A is above the transformer current {transformer_a:.0} A: the transformer limits the board, shed load or add a transformer"
        ));
    }
    if incomer_a < transformer_a && demand_a <= transformer_a {
        notes.push(format!(
            "the {incomer_a:.0} A incomer is below the transformer current {transformer_a:.0} A: the incomer limits the board to {incomer_a:.0} A, which covers the demand of {demand_a:.0} A"
        ));
    }
    let busbar_a = next_up(&BUSBAR_A, incomer_a.max(demand_a.min(transformer_a)))
        .ok_or_else(|| LineupError("no planning busbar carries that current".into()))?;
    let coupler = i.supplies == 2;
    let coupler_a = if coupler { incomer_a } else { 0.0 };
    if coupler {
        notes.push(
            "two supplies with a bus coupler: interlock the two incomers and the coupler so that only two of the three are closed (mechanical or by the transfer logic); the busbar and coupler are rated for one incomer carrying the whole board".into(),
        );
    }
    let ik_ka = i.transformer_kva / (3f64.sqrt() * i.volts * i.uk_pct / 100.0);
    let ik_ka = if coupler { ik_ka * 2.0 } else { ik_ka };
    if coupler {
        notes.push(format!(
            "with all three breakers closed (parallel, which the interlock above forbids; only for a transfer) the fault level would be about {ik_ka:.0} kA; in service it stays at {:.0} kA",
            ik_ka / 2.0
        ));
    }
    let outgoing: Vec<Outgoing> = i
        .outgoing_a
        .iter()
        .map(|a| {
            let frame = next_up(&FRAMES_A, *a).unwrap_or(4000.0);
            let pos = |v: f64| FRAMES_A.iter().position(|f| *f >= v).unwrap_or(0);
            Outgoing {
                rated_a: *a,
                frame_a: frame,
                close_to_incomer: pos(frame) + 2 > pos(incomer_a),
            }
        })
        .collect();
    let close: Vec<String> = outgoing
        .iter()
        .filter(|o| o.close_to_incomer)
        .map(|o| format!("{:.0} A", o.rated_a))
        .collect();
    if !close.is_empty() {
        notes.push(format!(
            "outgoing {} within one frame of the {incomer_a:.0} A incomer: selectivity needs a time-delayed incomer (short-time withstand) or a maker's discrimination table",
            close.join(", ")
        ));
    }
    if ik_ka > 50.0 {
        notes.push(format!(
            "the fault level {ik_ka:.0} kA is above 50 kA: check the breaking capacity of every outgoing breaker and the busbar withstand"
        ));
    }
    if sum > busbar_a * 1.0 && i.diversity >= 0.99 {
        notes.push(
            "the outgoing feeders add up to more than the busbar rating with no diversity".into(),
        );
    }
    Ok(MdbResult {
        transformer_a,
        demand_a,
        incomer_a,
        busbar_a,
        coupler,
        coupler_a,
        ik_ka,
        outgoing,
        notes,
    })
}

pub fn report_text(i: &MdbInput, r: &MdbResult) -> String {
    let mut out = String::new();
    out.push_str("Main distribution board (estimate, planning values)\n");
    let _ = writeln!(
        out,
        "{} x {:.0} kVA, {:.0} V, uk {:.1} %: transformer current {:.0} A, fault level about {:.1} kA (infinite supply behind the transformer){}",
        i.supplies,
        i.transformer_kva,
        i.volts,
        i.uk_pct,
        r.transformer_a,
        if r.coupler { r.ik_ka / 2.0 } else { r.ik_ka },
        if r.coupler {
            format!(
                "; {:.1} kA if all three breakers were closed in parallel",
                r.ik_ka
            )
        } else {
            String::new()
        }
    );
    let _ = writeln!(
        out,
        "Outgoing feeders {}, total {:.0} A, with diversity {:.2} the demand is {:.0} A",
        i.outgoing_a.len(),
        i.outgoing_a.iter().sum::<f64>(),
        i.diversity,
        r.demand_a
    );
    let _ = writeln!(
        out,
        "Incomer {:.0} A, busbar {:.0} A{}",
        r.incomer_a,
        r.busbar_a,
        if r.coupler {
            format!(", bus coupler {:.0} A", r.coupler_a)
        } else {
            String::new()
        }
    );
    for (n, o) in r.outgoing.iter().enumerate() {
        let _ = writeln!(
            out,
            "  Outgoing {}: {:.0} A, breaker frame {:.0} A{}",
            n + 1,
            o.rated_a,
            o.frame_a,
            if o.close_to_incomer {
                " (selectivity doubtful)"
            } else {
                ""
            }
        );
    }
    for n in &r.notes {
        let _ = writeln!(out, "- {n}");
    }
    out.push_str("The fault level is the transformer's alone: motors on the board add to it in the first cycles (about 4.5 times their rated current, the fault check of a lineup counts them), so compare the breaking capacities with a little more. Design aid with planning frames; the maker's selectivity and short-circuit tables decide, this is no compliance statement.\n");
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_decimal_comma_is_refused_not_split() {
        assert!(parse_outgoing("12,5").is_err());
        assert_eq!(
            parse_outgoing("400, 250 160").unwrap(),
            vec![400.0, 250.0, 160.0]
        );
        assert_eq!(parse_outgoing("12.5;16").unwrap(), vec![12.5, 16.0]);
    }

    #[test]
    fn a_feeder_above_the_largest_frame_is_refused() {
        let i = MdbInput {
            outgoing_a: vec![5000.0, 400.0],
            ..MdbInput::default()
        };
        let e = size(&i).unwrap_err();
        assert!(e.0.contains("5000 A") && e.0.contains("4000 A"), "{}", e.0);
    }

    #[test]
    fn thousand_kva_board() {
        let r = size(&MdbInput::default()).unwrap();
        // 1000 kVA at 400 V = 1443.4 A.
        assert!((r.transformer_a - 1443.4).abs() < 0.1);
        // Sum 1283 A, diversity 0.8 = 1026.4 A, so a 1250 A incomer.
        assert!((r.demand_a - 1026.4).abs() < 0.1);
        assert_eq!(r.incomer_a, 1250.0);
        assert_eq!(r.busbar_a, 1250.0);
        // 1000 / (sqrt3 x 400 x 0.06) = 24.05 kA.
        assert!((r.ik_ka - 24.06).abs() < 0.05, "{}", r.ik_ka);
        assert!(!r.coupler);
        assert_eq!(r.outgoing[0].frame_a, 400.0);
        assert!(!r.outgoing[0].close_to_incomer);
    }

    #[test]
    fn coupler_doubles_fault_level_and_warns() {
        let r = size(&MdbInput {
            supplies: 2,
            ..MdbInput::default()
        })
        .unwrap();
        assert!(r.coupler);
        assert_eq!(r.coupler_a, r.incomer_a);
        assert!((r.ik_ka - 48.1).abs() < 0.1);
        assert!(r.notes.iter().any(|n| n.contains("interlock")));
    }

    #[test]
    fn near_frame_outgoing_is_flagged() {
        let r = size(&MdbInput {
            outgoing_a: vec![1000.0, 160.0],
            diversity: 1.0,
            ..MdbInput::default()
        })
        .unwrap();
        assert_eq!(r.incomer_a, 1250.0);
        assert!(r.outgoing[0].close_to_incomer);
        assert!(!r.outgoing[1].close_to_incomer);
        assert!(r.notes.iter().any(|n| n.contains("selectivity")));
    }

    #[test]
    fn transformer_limits_the_board() {
        let r = size(&MdbInput {
            transformer_kva: 400.0,
            outgoing_a: vec![630.0, 630.0],
            diversity: 1.0,
            ..MdbInput::default()
        })
        .unwrap();
        assert_eq!(r.incomer_a, 630.0);
        assert!(r.notes.iter().any(|n| n.contains("limits the board")));
    }

    #[test]
    fn parse_and_reject() {
        assert_eq!(parse_outgoing("400, 250;63 16").unwrap().len(), 4);
        assert!(parse_outgoing("400, x").is_err());
        assert!(
            size(&MdbInput {
                outgoing_a: vec![],
                ..MdbInput::default()
            })
            .is_err()
        );
        assert!(
            size(&MdbInput {
                uk_pct: 0.5,
                ..MdbInput::default()
            })
            .is_err()
        );
    }

    #[test]
    fn the_report_leads_with_the_split_fault_level_and_says_when_the_incomer_limits() {
        // 1000 kVA at 400 V is 1443 A; the demand below needs a smaller incomer.
        let one = MdbInput::default();
        let r = size(&one).unwrap();
        assert!(r.incomer_a < r.transformer_a);
        assert!(
            r.notes
                .iter()
                .any(|n| n.contains("incomer limits the board")),
            "{:?}",
            r.notes
        );
        let two = MdbInput {
            supplies: 2,
            ..MdbInput::default()
        };
        let r2 = size(&two).unwrap();
        let text = report_text(&two, &r2);
        let split = format!("fault level about {:.1} kA", r2.ik_ka / 2.0);
        assert!(text.contains(&split), "{text}");
        assert!(text.contains("in parallel"), "{text}");
    }
}
