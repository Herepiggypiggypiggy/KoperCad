//! The inspection report of a board: measured values per circuit next to what the program
//! calculated.
//!
//! Only comparisons that rest on the program's own calculation or on a limit the person enters are
//! judged. The limits of the installation standard for insulation resistance and for the trip of a
//! residual current device are not held, so without an entered limit those values are listed and
//! marked "not judged". A measured loop impedance is compared with the one the program calculated
//! for the farthest point: not above it, the calculated disconnection time stands; above it, the
//! disconnection check has to be redone with the measured value.

use novo_core::Project;
use novo_reports::{Cell, Column, ReportOutput, Section};

/// What was measured on one way (a missing value was not measured).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Measured {
    /// The way: the breaker number `F<n>`.
    pub way: u32,
    pub insulation_mohm: Option<f64>,
    pub zs_ohm: Option<f64>,
    pub rcd_trip_ma: Option<f64>,
    pub rcd_trip_ms: Option<f64>,
}

/// Limits the person enters; a missing limit means the value is listed but not judged.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Limits {
    pub insulation_mohm_min: Option<f64>,
    pub rcd_trip_ms_max: Option<f64>,
}

/// One way with its measured and calculated values and what follows from them.
#[derive(Debug, Clone, PartialEq)]
pub struct Line {
    pub way: u32,
    pub name: String,
    pub measured: Measured,
    pub calculated_zs_ohm: Option<f64>,
    pub calculated_limit_s: Option<f64>,
    pub verdicts: Vec<String>,
    /// A measured value is worse than calculated or beyond an entered limit.
    pub problem: bool,
}

fn way_of(tag: &str) -> Option<u32> {
    let last = tag.rsplit(['-', '+']).next()?;
    last.strip_prefix('F')?
        .parse()
        .ok()
        .filter(|n: &u32| *n < 100)
}

/// Compares the measured values with the program's calculation of the open board.
pub fn inspect(project: &Project, measured: &[Measured], limits: &Limits) -> Vec<Line> {
    let study = novo_checks::protection::earth_fault::study(project, &project.netlist());
    let mut out = Vec::new();
    for m in measured {
        let calc = study.iter().find(|s| way_of(&s.tag) == Some(m.way));
        let name = project
            .devices()
            .find(|d| way_of(&d.tag.to_string()) == Some(m.way))
            .map(|d| d.description.clone())
            .unwrap_or_default();
        let mut verdicts = Vec::new();
        let mut problem = false;
        // Both values are compared as printed, to two decimals: 0.60 against 0.60 is not a finding.
        let round2 = |v: f64| (v * 100.0).round() / 100.0;
        let calc_zs = calc.and_then(|c| c.zs_ohm).map(round2);
        match (m.zs_ohm.map(round2), calc_zs) {
            (Some(z), Some(c)) if z <= c + 1e-9 => verdicts.push(format!(
                "Loop impedance {z:.2} ohm is not above the calculated {c:.2} ohm: the calculated disconnection time stands."
            )),
            (Some(z), Some(c)) => {
                problem = true;
                verdicts.push(format!(
                    "Loop impedance {z:.2} ohm is above the calculated {c:.2} ohm: redo the disconnection check with the measured value."
                ));
            }
            (Some(z), None) => verdicts.push(format!(
                "Loop impedance {z:.2} ohm listed; the program has no calculated value for this way (cable length or supply not known)."
            )),
            (None, _) => {}
        }
        if let Some(i) = m.insulation_mohm {
            match limits.insulation_mohm_min {
                Some(min) if i >= min => {
                    verdicts.push(format!("Insulation {i:.1} Mohm, at least the entered {min:.1} Mohm."));
                }
                Some(min) => {
                    problem = true;
                    verdicts.push(format!("Insulation {i:.1} Mohm is below the entered {min:.1} Mohm."));
                }
                None => verdicts.push(format!(
                    "Insulation {i:.1} Mohm listed, not judged: no limit entered (the standard's limit is not held)."
                )),
            }
        }
        if let Some(t) = m.rcd_trip_ms {
            match limits.rcd_trip_ms_max {
                Some(max) if t <= max => {
                    verdicts.push(format!(
                        "Residual current trip {t:.0} ms, within the entered {max:.0} ms."
                    ));
                }
                Some(max) => {
                    problem = true;
                    verdicts.push(format!(
                        "Residual current trip {t:.0} ms is above the entered {max:.0} ms."
                    ));
                }
                None => verdicts.push(format!(
                    "Residual current trip {t:.0} ms listed, not judged: no limit entered."
                )),
            }
        }
        if let Some(ma) = m.rcd_trip_ma {
            verdicts.push(format!(
                "Residual current trips at {ma:.0} mA (listed, not judged)."
            ));
        }
        if verdicts.is_empty() {
            verdicts.push("Nothing measured on this way.".into());
        }
        out.push(Line {
            way: m.way,
            name,
            measured: m.clone(),
            calculated_zs_ohm: calc_zs,
            calculated_limit_s: calc.map(|c| c.limit_s),
            verdicts,
            problem,
        });
    }
    out.sort_by_key(|l| l.way);
    out
}

/// The report sheet.
pub fn report(lines: &[Line], limits: &Limits) -> ReportOutput {
    let number = |v: Option<f64>| v.map_or(Cell::Empty, Cell::Number);
    let mut s = Section::new(
        "inspection",
        "Inspection report",
        vec![
            Column::new("way", "Way", 7.0),
            Column::new("name", "Room or purpose", 28.0),
            Column::new("ins", "Insulation Mohm", 14.0).right(),
            Column::new("zs", "Zs measured ohm", 14.0).right(),
            Column::new("zc", "Zs calculated ohm", 16.0).right(),
            Column::new("ma", "Trip mA", 9.0).right(),
            Column::new("ms", "Trip ms", 9.0).right(),
            Column::new("result", "Result", 70.0),
        ],
    );
    for l in lines {
        s.push(
            vec![
                Cell::text(format!("F{}", l.way)),
                Cell::text(l.name.clone()),
                number(l.measured.insulation_mohm),
                number(l.measured.zs_ohm),
                number(l.calculated_zs_ohm),
                number(l.measured.rcd_trip_ma),
                number(l.measured.rcd_trip_ms),
                Cell::text(l.verdicts.join(" ")),
            ],
            vec![],
        );
    }
    let mut out = ReportOutput {
        report: "inspection-report".into(),
        title: "Inspection report".into(),
        revision: 0,
        sections: vec![s],
    };
    let mut basis = Section::new(
        "basis",
        "Basis",
        vec![Column::new("text", "What this report rests on", 110.0)],
    );
    for t in [
        "Loop impedance is compared with the value the program calculated for the farthest point of the way (its planning supply impedance and the cable lengths of the drawing).".to_owned(),
        match limits.insulation_mohm_min {
            Some(m) => format!("Insulation limit entered: at least {m:.1} Mohm."),
            None => "No insulation limit entered: values are listed, not judged.".into(),
        },
        match limits.rcd_trip_ms_max {
            Some(m) => format!("Residual current trip time limit entered: at most {m:.0} ms."),
            None => "No trip time limit entered: values are listed, not judged.".into(),
        },
        "The limits of the installation standard are not held by the program; enter the limits of the standard you work to.".into(),
    ] {
        basis.push(vec![Cell::text(t)], vec![]);
    }
    out.sections.push(basis);
    out
}

/// The measured values kept in the project as text, one way per line:
/// `way;insulation;zs;trip_ma;trip_ms` with a blank for a value not measured.
pub fn encode(measured: &[Measured]) -> String {
    let f = |v: Option<f64>| v.map_or(String::new(), |x| x.to_string());
    measured
        .iter()
        .map(|m| {
            format!(
                "{};{};{};{};{}",
                m.way,
                f(m.insulation_mohm),
                f(m.zs_ohm),
                f(m.rcd_trip_ma),
                f(m.rcd_trip_ms)
            )
        })
        .collect::<Vec<_>>()
        .join("\n")
}

/// The inverse of [`encode`]; lines that do not read are skipped.
pub fn decode(text: &str) -> Vec<Measured> {
    text.lines()
        .filter_map(|line| {
            let p: Vec<&str> = line.split(';').collect();
            if p.len() != 5 {
                return None;
            }
            let v = |s: &str| s.trim().parse::<f64>().ok();
            Some(Measured {
                way: p[0].trim().parse().ok()?,
                insulation_mohm: v(p[1]),
                zs_ohm: v(p[2]),
                rcd_trip_ma: v(p[3]),
                rcd_trip_ms: v(p[4]),
            })
        })
        .collect()
}
