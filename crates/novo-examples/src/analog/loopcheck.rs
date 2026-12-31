//! Loop check sheets for commissioning: per instrument the signals to apply, what the card and the
//! program should then read, the wire break test and a test of every setpoint.

use super::{
    AnalogCard, InjectLoop, Level, Setpoint, SetpointList, SetpointRange, TextPage, signal_at,
};
use crate::lineup::LineupError;

/// Steps of the up test, in percent of the range.
const STEPS: [f64; 5] = [0.0, 25.0, 50.0, 75.0, 100.0];
/// Longest list of setpoint steps that fits one sheet.
const MAX_SETPOINTS: usize = 8;

/// What the wire break test applies, in mA or V.
fn broken(range: &SetpointRange) -> f64 {
    signal_at(range.signal, -25.0).map_or(0.0, |s| s.max(0.0))
}

/// One line of a sheet.
#[derive(Debug, Clone, PartialEq)]
pub struct CheckStep {
    pub action: String,
    pub expect: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct CheckSheet {
    pub tag: String,
    pub range: String,
    pub steps: Vec<CheckStep>,
}

/// The sheets of every instrument in `ranges`, with the setpoints that belong to it.
pub fn check_sheets(
    ranges: &[SetpointRange],
    setpoints: &[Setpoint],
    card: AnalogCard,
) -> Result<Vec<CheckSheet>, LineupError> {
    if ranges.is_empty() {
        return Err(LineupError("there are no instruments".into()));
    }
    for (i, r) in ranges.iter().enumerate() {
        if ranges[..i].iter().any(|o| o.tag == r.tag) {
            return Err(LineupError(format!("{}: the tag is used twice", r.tag)));
        }
    }
    // the setpoint list checks the ranges, the limits and that every setpoint has a range
    let rows = if setpoints.is_empty() {
        Vec::new()
    } else {
        SetpointList {
            ranges: ranges.to_vec(),
            setpoints: setpoints.to_vec(),
        }
        .rows()?
    };
    ranges
        .iter()
        .map(|r| {
            let ordered = r.high.partial_cmp(&r.low) == Some(std::cmp::Ordering::Greater);
            if !ordered || signal_at(r.signal, 0.0).is_none() {
                return Err(LineupError(format!(
                    "{}: a loop check needs a 4-20 mA or 0-10 V range from low to high",
                    r.tag
                )));
            }
            let mine: Vec<_> = rows.iter().filter(|x| x.setpoint.tag == r.tag).collect();
            if mine.len() > MAX_SETPOINTS {
                return Err(LineupError(format!(
                    "{}: more than {MAX_SETPOINTS} setpoints",
                    r.tag
                )));
            }
            let loop_ = InjectLoop {
                signal: r.signal,
                card,
                low: r.low,
                high: r.high,
                unit: r.unit.clone(),
                alarm_low: None,
                alarm_high: None,
            };
            let unit = loop_.signal_unit();
            let span = r.high - r.low;
            let mut steps: Vec<CheckStep> = STEPS
                .iter()
                .map(|p| {
                    let signal = loop_.signal_at(*p);
                    let seen = loop_.inject(signal);
                    CheckStep {
                        action: format!("apply {signal:.2} {unit}"),
                        expect: format!(
                            "raw {}, {:.3} {}",
                            seen.counts,
                            r.low + span * p / 100.0,
                            r.unit
                        ),
                    }
                })
                .collect();
            for x in &mine {
                let s = &x.setpoint;
                let percent = (s.value - r.low) / span * 100.0;
                let at = signal_at(r.signal, percent).unwrap_or(0.0);
                let way = if s.limit.is_low() {
                    "falling"
                } else {
                    "rising"
                };
                steps.push(CheckStep {
                    action: format!("{way} past {at:.2} {unit}"),
                    expect: format!(
                        "{} {} at {} {} after {} s",
                        s.limit.word(),
                        if s.trip { "trips" } else { "alarms" },
                        s.value,
                        r.unit,
                        s.delay_s
                    ),
                });
            }
            let seen = loop_.inject(broken(r));
            steps.push(CheckStep {
                action: "disconnect one wire".into(),
                expect: if seen.level == Level::Fail {
                    "wire break diagnostics on: raw 32767, high limits act. Off: -32768, low limits act".into()
                } else {
                    format!(
                        "reads raw {}: the card does not report this; note what the program does",
                        seen.counts
                    )
                },
            });
            Ok(CheckSheet {
                tag: r.tag.clone(),
                range: format!("{} to {} {}", r.low, r.high, r.unit),
                steps,
            })
        })
        .collect()
}

pub fn sheets_report(sheets: &[CheckSheet]) -> String {
    let mut out = format!("{} loop check sheets\n\n", sheets.len());
    for s in sheets {
        out.push_str(&format!("{} ({})\n", s.tag, s.range));
        for (n, step) in s.steps.iter().enumerate() {
            out.push_str(&format!("  {}. {}: {}\n", n + 1, step.action, step.expect));
        }
    }
    out
}

/// One page per instrument, with room to write what was seen.
pub fn sheet_pages(sheets: &[CheckSheet]) -> Vec<TextPage> {
    sheets
        .iter()
        .map(|s| {
            let mut texts = vec![
                (
                    20.0,
                    20.0,
                    format!("Loop check {}, range {}", s.tag, s.range),
                ),
                (20.0, 32.0, "Step".into()),
                (34.0, 32.0, "Do".into()),
                (110.0, 32.0, "Expect".into()),
                (250.0, 32.0, "Seen / OK".into()),
            ];
            for (n, step) in s.steps.iter().enumerate() {
                let y = 42.0 + 8.0 * n as f64;
                texts.push((20.0, y, (n + 1).to_string()));
                texts.push((34.0, y, step.action.clone()));
                texts.push((110.0, y, step.expect.clone()));
                texts.push((250.0, y, "........".into()));
            }
            let end = 54.0 + 8.0 * s.steps.len() as f64;
            texts.push((
                20.0,
                end,
                "Tester: ....................   Date: ............".into(),
            ));
            TextPage {
                title: format!("Loop check {}", s.tag),
                texts,
            }
        })
        .collect()
}
