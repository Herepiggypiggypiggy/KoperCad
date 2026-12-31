//! Typical curves of centrifugal pumps, calculated from a duty point, for a station whose pump is
//! not chosen yet; and reading the table of a data sheet that is pasted in.
//!
//! The shape follows the specific speed `nq = n sqrt(Q) / H^0.75` (n in 1/min, Q in m3/s, H in m a
//! stage): the higher it is, the steeper the curve, from a radial wheel to an axial one. The head
//! without flow as a share of the duty head is a rule of thumb, so every curve here is an
//! estimate and belongs to no maker's pump.

/// Head without flow over the head at the duty point, by specific speed (rule of thumb).
const SHUTOFF: [(f64, f64); 7] = [
    (10.0, 1.15),
    (20.0, 1.2),
    (40.0, 1.3),
    (60.0, 1.45),
    (90.0, 1.65),
    (150.0, 2.0),
    (200.0, 2.4),
];
/// The speeds of a 4 and a 2 pole motor at 50 Hz under load, 1/min.
pub const SPEEDS: [f64; 2] = [1450.0, 2900.0];
/// Below this specific speed a wheel gets narrow and poor: more stages share the head.
const LEAST_NQ: f64 = 10.0;
const MOST_STAGES: u32 = 12;

/// One typical pump for a duty point.
#[derive(Debug, Clone, PartialEq)]
pub struct Typical {
    pub rpm: f64,
    pub stages: u32,
    /// Specific speed of one stage.
    pub nq: f64,
    /// Head without flow, m.
    pub shutoff_m: f64,
    /// Flow in m3/h and head in m, from no flow to a quarter past the duty point.
    pub points: Vec<(f64, f64)>,
}

impl Typical {
    /// The shape of the wheel at this specific speed.
    pub fn wheel(&self) -> &'static str {
        match self.nq {
            n if n < 50.0 => "radial",
            n if n < 130.0 => "mixed flow",
            _ => "axial",
        }
    }
}

/// `nq` of one stage.
pub fn specific_speed(rpm: f64, flow_m3h: f64, head_m: f64) -> f64 {
    rpm * (flow_m3h / 3600.0).sqrt() / head_m.powf(0.75)
}

fn shutoff_ratio(nq: f64) -> f64 {
    let (first, last) = (SHUTOFF[0], SHUTOFF[SHUTOFF.len() - 1]);
    if nq <= first.0 {
        return first.1;
    }
    SHUTOFF
        .windows(2)
        .find(|w| nq <= w[1].0)
        .map_or(last.1, |w| {
            w[0].1 + (w[1].1 - w[0].1) * (nq - w[0].0) / (w[1].0 - w[0].0)
        })
}

/// The typical pumps of a 4 and a 2 pole motor for one duty point. A speed that would need more
/// than twelve stages, or a wheel faster than an axial one, gives none.
pub fn typical(flow_m3h: f64, head_m: f64) -> Vec<Typical> {
    if !(flow_m3h > 0.0 && head_m > 0.0 && flow_m3h.is_finite() && head_m.is_finite()) {
        return Vec::new();
    }
    SPEEDS
        .iter()
        .filter_map(|&rpm| {
            let stages = (1..=MOST_STAGES)
                .find(|&s| specific_speed(rpm, flow_m3h, head_m / f64::from(s)) >= LEAST_NQ)?;
            let nq = specific_speed(rpm, flow_m3h, head_m / f64::from(stages));
            (nq <= SHUTOFF[SHUTOFF.len() - 1].0).then(|| {
                let h0 = shutoff_ratio(nq) * head_m;
                let k = (h0 - head_m) / (flow_m3h * flow_m3h);
                let round = |x: f64| (x * 100.0).round() / 100.0;
                let points = [0.0, 0.5, 0.75, 1.0, 1.25]
                    .map(|share| {
                        let q = share * flow_m3h;
                        (round(q), round(h0 - k * q * q))
                    })
                    .to_vec();
                Typical {
                    rpm,
                    stages,
                    nq,
                    shutoff_m: h0,
                    points,
                }
            })
        })
        .collect()
}

/// Reads a pasted table: a flow in m3/h and a head in m on every line, apart by a space, a tab or a
/// semicolon, so a decimal comma stays a decimal comma; `flow,head` is read too.
/// The first line is skipped when it is words, also after empty lines.
pub fn read_table(text: &str) -> Result<Vec<(f64, f64)>, String> {
    let mut out = Vec::new();
    let mut first = true;
    for (i, line) in text.lines().enumerate() {
        let line = line.trim();
        if line.is_empty() {
            continue;
        }
        let heading_allowed = std::mem::take(&mut first);
        let mut parts: Vec<&str> = line
            .split([';', '\t', ' '])
            .filter(|p| !p.is_empty())
            .collect();
        if parts.len() == 1 {
            parts = line.split(',').collect();
        }
        let number = |p: &str| p.trim().replace(',', ".").parse::<f64>().ok();
        let values: Vec<Option<f64>> = parts.iter().map(|p| number(p)).collect();
        match values.as_slice() {
            [Some(q), Some(h)] => out.push((*q, *h)),
            [None, ..] if heading_allowed => {}
            _ => {
                return Err(format!("line {} is not a flow and a head: {line}", i + 1));
            }
        }
    }
    if out.len() < 2 {
        return Err("a curve needs at least two lines".into());
    }
    out.sort_by(|a, b| a.0.total_cmp(&b.0));
    super::pump_set::fit(&out)?;
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_curve_runs_through_the_duty_point_and_steepens_with_the_specific_speed() {
        // 36 m3/h at 14.6 m: n sqrt(0.01) / 14.6^0.75 = 38.8 at 2900.
        assert!((specific_speed(2900.0, 36.0, 14.6) - 38.8).abs() < 0.2);
        let found = typical(36.0, 14.6);
        assert_eq!(found.len(), 2);
        for t in &found {
            assert_eq!(t.stages, 1);
            assert_eq!(t.points[3], (36.0, 14.6));
            assert!((t.points[0].1 - t.shutoff_m).abs() < 0.01);
            assert!(super::super::pump_set::fit(&t.points).unwrap().1 < 0.05);
        }
        assert!(found[0].shutoff_m < found[1].shutoff_m);
        assert_eq!(found[1].wheel(), "radial");
    }

    #[test]
    fn a_high_head_at_a_small_flow_takes_stages() {
        let found = typical(12.0, 47.5);
        assert!(
            found.iter().all(|t| t.stages > 1 && t.nq >= LEAST_NQ),
            "{found:?}"
        );
        assert!(typical(1e7, 1.0).is_empty());
        assert!(typical(0.0, 10.0).is_empty());
    }

    #[test]
    fn a_pasted_table_reads_with_commas_or_points() {
        let want = vec![(0.0, 20.5), (10.0, 18.0), (20.0, 12.0)];
        for text in [
            "Q;H\n0;20,5\n10;18\n20;12",
            "0\t20.5\n20\t12\n10\t18\n",
            "0 20,5\n10 18\n20 12",
            "0,20.5\n10,18\n20,12",
        ] {
            assert_eq!(read_table(text).as_ref(), Ok(&want), "{text}");
        }
        // A heading below empty lines is still a heading.
        assert_eq!(
            read_table("\n\nQ;H\n0;20,5\n10;18\n20;12").as_ref(),
            Ok(&want)
        );
        assert!(read_table("0;10").unwrap_err().contains("two lines"));
        assert!(read_table("0;10\nten;5").unwrap_err().contains("line 2"));
        assert!(read_table("0;5\n10;9").is_err(), "a rising curve");
    }
}
