//! Safety zones along a conveyor line: which belts one stop device stops, how many pull cords a
//! zone needs, and how far a belt runs on after the stop.
//!
//! A line is cut into zones of neighbouring belts. A stop in a zone stops every belt of the zone
//! and every belt upstream of it (a belt that keeps feeding a stopped belt piles items up), while
//! belts downstream may run on and empty. The run-on distance of a belt after the stop command is
//! the distance it covers while the stop is being detected and the brake takes hold, plus the
//! distance to stand still at the braking deceleration:
//!
//! ```text
//! s_run = v * t_react + v^2 / (2 * a_stop)
//! ```
//!
//! Zone length limits, the reaction time and the braking deceleration are planning values
//! (estimate) to confirm against the standards and the data sheets that apply to the machine.
//! This is a planning aid, not a risk assessment or a certification.

/// One belt of the line, discharge end last.
#[derive(Debug, Clone, PartialEq)]
pub struct BeltInfo {
    pub name: String,
    pub length_m: f64,
    pub speed_m_s: f64,
    /// Walkway or access along this belt (a person can reach it); a belt behind fixed guards
    /// needs no pull cord.
    pub accessible: bool,
}

/// Limits the zoning follows.
#[derive(Debug, Clone, PartialEq)]
pub struct ZoneRules {
    /// Longest stretch of accessible belt one pull cord covers, m (planning value).
    pub cord_span_m: f64,
    /// Most belts in one zone.
    pub max_belts_per_zone: usize,
    /// Stop detection and contactor time, s (planning value).
    pub react_s: f64,
    /// Deceleration after the stop, m/s2: how fast the belt stops by friction or brake.
    pub stop_decel_m_s2: f64,
    /// A run-on distance above this is flagged, m (planning value).
    pub max_run_on_m: f64,
}

impl Default for ZoneRules {
    fn default() -> Self {
        ZoneRules {
            cord_span_m: 25.0,
            max_belts_per_zone: 3,
            react_s: 0.10,
            stop_decel_m_s2: 2.0,
            max_run_on_m: 0.30,
        }
    }
}

/// One zone of the plan.
#[derive(Debug, Clone, PartialEq)]
pub struct Zone {
    pub number: usize,
    /// Indices of the belts in the zone.
    pub belts: Vec<usize>,
    /// Pull-cord switches needed (one per started span of accessible belt).
    pub cords: usize,
    /// Indices of the belts a stop in this zone stops: the zone and everything upstream.
    pub stops: Vec<usize>,
}

/// A finding on a belt.
#[derive(Debug, Clone, PartialEq)]
pub struct Finding {
    pub belt: usize,
    pub text: String,
}

/// The plan.
#[derive(Debug, Clone, PartialEq)]
pub struct Plan {
    pub zones: Vec<Zone>,
    pub findings: Vec<Finding>,
}

/// Run-on distance of a belt after the stop command, m.
pub fn run_on_m(speed_m_s: f64, rules: &ZoneRules) -> f64 {
    speed_m_s * rules.react_s + speed_m_s * speed_m_s / (2.0 * rules.stop_decel_m_s2)
}

/// The name a belt is shown under: its own name, or "Belt N" (its place in the flow, from 1) when
/// the name was left empty, so a report line never reads as empty. When two belts would be shown
/// under the same name (two unnamed ones cannot clash, but a belt really called "Belt 2" can, and
/// so can two belts given the same name), each of them gets " (row N)" so a zone line always says
/// which belt it means.
pub fn shown_name(belts: &[BeltInfo], k: usize) -> String {
    let base = |i: usize| {
        let name = belts[i].name.trim();
        if name.is_empty() {
            format!("Belt {}", i + 1)
        } else {
            name.to_owned()
        }
    };
    let mine = base(k);
    if (0..belts.len()).filter(|i| base(*i) == mine).count() > 1 {
        format!("{mine} (row {})", k + 1)
    } else {
        mine
    }
}

/// Plan the zones of a line. Belts are in flow order, discharge end last.
pub fn plan(belts: &[BeltInfo], rules: &ZoneRules) -> Result<Plan, String> {
    if belts.is_empty() {
        return Err("the line has no belts".into());
    }
    if !(rules.cord_span_m > 0.0 && rules.stop_decel_m_s2 > 0.0 && rules.max_belts_per_zone > 0) {
        return Err("the rules need a cord span, a deceleration and a zone size above 0".into());
    }
    let mut zones: Vec<Zone> = Vec::new();
    let mut current: Vec<usize> = Vec::new();
    let mut accessible_m = 0.0;
    let close = |current: &mut Vec<usize>, zones: &mut Vec<Zone>, accessible_m: &mut f64| {
        if current.is_empty() {
            return;
        }
        let number = zones.len() + 1;
        let last = *current.last().unwrap_or(&0);
        let cords = if *accessible_m > 0.0 {
            (*accessible_m / rules.cord_span_m).ceil() as usize
        } else {
            0
        };
        zones.push(Zone {
            number,
            belts: std::mem::take(current),
            cords,
            stops: (0..=last).collect(),
        });
        *accessible_m = 0.0;
    };
    for (k, b) in belts.iter().enumerate() {
        if !(b.length_m > 0.0 && b.speed_m_s > 0.0) {
            return Err(format!(
                "belt {} needs a length and a speed above 0",
                b.name
            ));
        }
        if current.len() >= rules.max_belts_per_zone {
            close(&mut current, &mut zones, &mut accessible_m);
        }
        current.push(k);
        if b.accessible {
            accessible_m += b.length_m;
        }
    }
    close(&mut current, &mut zones, &mut accessible_m);
    let mut findings = Vec::new();
    for (k, b) in belts.iter().enumerate() {
        let s = run_on_m(b.speed_m_s, rules);
        if s > rules.max_run_on_m {
            findings.push(Finding {
                belt: k,
                text: format!(
                    "{} runs on {:.2} m after the stop at {:.2} m/s, above the {:.2} m planning limit (estimate); slow the belt or fit a brake",
                    shown_name(belts, k), s, b.speed_m_s, rules.max_run_on_m
                ),
            });
        }
        if b.accessible {
            let zone = zones.iter().find(|z| z.belts.contains(&k)).unwrap();
            if zone.cords == 0 {
                findings.push(Finding {
                    belt: k,
                    text: format!(
                        "{} is accessible but its zone has no pull cord",
                        shown_name(belts, k)
                    ),
                });
            }
        }
    }
    Ok(Plan { zones, findings })
}

/// The plan as plain text: the zones with what a stop in each one stops, and the findings.
pub fn report(belts: &[BeltInfo], rules: &ZoneRules) -> Result<String, String> {
    let p = plan(belts, rules)?;
    let mut out = String::from("Conveyor line safety zones\n\n");
    for z in &p.zones {
        let names = |idx: &[usize]| {
            idx.iter()
                .map(|k| shown_name(belts, *k))
                .collect::<Vec<_>>()
                .join(", ")
        };
        out.push_str(&format!(
            "Zone {}: {}\n  pull cords: {}\n  a stop here stops: {}\n",
            z.number,
            names(&z.belts),
            z.cords,
            names(&z.stops)
        ));
    }
    out.push_str("\nRun-on after a stop\n");
    for (k, b) in belts.iter().enumerate() {
        out.push_str(&format!(
            "  {}: {:.2} m at {:.2} m/s\n",
            shown_name(belts, k),
            run_on_m(b.speed_m_s, rules),
            b.speed_m_s
        ));
    }
    out.push_str("\nFindings\n");
    if p.findings.is_empty() {
        out.push_str("  none\n");
    }
    for f in &p.findings {
        out.push_str(&format!("  - {}\n", f.text));
    }
    out.push_str(
        "\nPlanning values (estimate): cord span, reaction time and braking deceleration are to confirm against the standards and data sheets that apply. A planning aid, not a risk assessment or a certification.\n",
    );
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn belt(name: &str, len: f64, v: f64, accessible: bool) -> BeltInfo {
        BeltInfo {
            name: name.into(),
            length_m: len,
            speed_m_s: v,
            accessible,
        }
    }

    #[test]
    fn a_belt_without_a_name_is_shown_as_its_place_in_the_line_never_as_empty() {
        let belts = vec![belt("", 5.0, 0.5, true), belt("  ", 5.0, 0.5, true)];
        let text = report(&belts, &ZoneRules::default()).unwrap();
        assert!(text.contains("Zone 1: Belt 1, Belt 2"), "{text}");
        assert!(text.contains("a stop here stops: Belt 1, Belt 2"), "{text}");
        assert!(!text.contains(": \n"), "{text}");
        assert!(text.contains("  Belt 2: "), "{text}");
    }

    #[test]
    fn two_belts_that_would_share_a_shown_name_say_which_row_each_is() {
        // Row 1 is really called "Belt 2"; row 2 is unnamed and would also show as "Belt 2".
        let belts = vec![belt("Belt 2", 5.0, 0.5, true), belt("", 5.0, 0.5, true)];
        let text = report(&belts, &ZoneRules::default()).unwrap();
        assert!(text.contains("Belt 2 (row 1), Belt 2 (row 2)"), "{text}");
        let same = vec![
            belt("Infeed", 5.0, 0.5, true),
            belt("Infeed", 5.0, 0.5, true),
        ];
        let text = report(&same, &ZoneRules::default()).unwrap();
        assert!(text.contains("Infeed (row 1), Infeed (row 2)"), "{text}");
    }

    #[test]
    fn run_on_is_reaction_distance_plus_braking_distance() {
        // 0.5 * 0.1 + 0.25 / 4 = 0.05 + 0.0625
        let r = ZoneRules::default();
        assert!((run_on_m(0.5, &r) - 0.1125).abs() < 1e-9);
    }

    #[test]
    fn belts_are_grouped_into_zones_of_at_most_the_set_size() {
        let belts: Vec<_> = (0..7)
            .map(|k| belt(&format!("B{}", k + 1), 5.0, 0.5, true))
            .collect();
        let p = plan(&belts, &ZoneRules::default()).unwrap();
        let sizes: Vec<usize> = p.zones.iter().map(|z| z.belts.len()).collect();
        assert_eq!(sizes, vec![3, 3, 1]);
    }

    #[test]
    fn a_stop_stops_the_zone_and_everything_upstream_but_not_downstream() {
        let belts: Vec<_> = (0..5)
            .map(|k| belt(&format!("B{}", k + 1), 5.0, 0.5, true))
            .collect();
        let p = plan(&belts, &ZoneRules::default()).unwrap();
        assert_eq!(p.zones[0].stops, vec![0, 1, 2]);
        assert_eq!(p.zones[1].stops, vec![0, 1, 2, 3, 4]);
    }

    #[test]
    fn cords_follow_the_accessible_length_in_spans() {
        let belts = vec![belt("B1", 30.0, 0.5, true), belt("B2", 10.0, 0.5, true)];
        let p = plan(&belts, &ZoneRules::default()).unwrap();
        // 40 m accessible at 25 m a cord = 2
        assert_eq!(p.zones[0].cords, 2);
    }

    #[test]
    fn a_fully_guarded_zone_needs_no_cord_and_raises_no_finding() {
        let belts = vec![belt("B1", 8.0, 0.5, false)];
        let p = plan(&belts, &ZoneRules::default()).unwrap();
        assert_eq!(p.zones[0].cords, 0);
        assert!(p.findings.is_empty());
    }

    #[test]
    fn a_fast_belt_is_flagged_for_its_run_on() {
        let belts = vec![belt("B1", 8.0, 1.5, true)];
        let p = plan(&belts, &ZoneRules::default()).unwrap();
        assert_eq!(p.findings.len(), 1);
        assert!(p.findings[0].text.contains("runs on"));
        assert!(p.findings[0].text.contains("estimate"));
    }

    #[test]
    fn empty_lines_and_nonsense_belts_are_refused() {
        assert!(plan(&[], &ZoneRules::default()).is_err());
        assert!(plan(&[belt("B1", 0.0, 0.5, true)], &ZoneRules::default()).is_err());
    }

    #[test]
    fn the_report_names_zones_stops_and_findings() {
        let belts = vec![
            belt("Infeed", 6.0, 0.5, true),
            belt("Fast", 8.0, 1.5, true),
            belt("Discharge", 4.0, 0.5, false),
        ];
        let r = report(&belts, &ZoneRules::default()).unwrap();
        assert!(r.contains("Zone 1: Infeed, Fast, Discharge"), "{r}");
        assert!(r.contains("Fast runs on"), "{r}");
        assert!(r.contains("estimate"));
    }
}
