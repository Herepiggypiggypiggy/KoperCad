//! Group D: electrical sizing.

use std::collections::BTreeMap;

use super::{
    Breaker, Contactor, ContactorFunction, Model, Motor, Protects, Role, Settings, Severity, Sink,
};

const EPS: f64 = 1e-9;
/// Tolerance for numbers printed rounded (a setting of 10.91 A against 1.2 x 9.09 A).
const ROUNDED: f64 = 1e-3;

fn within(x: f64, (lo, hi): (f64, f64)) -> bool {
    x >= lo * (1.0 - EPS) && x <= hi * (1.0 + EPS)
}

fn amps(x: f64) -> String {
    let s = format!("{x:.2}");
    s.trim_end_matches('0').trim_end_matches('.').to_owned()
}

pub(super) fn check(model: &Model, sink: &mut Sink<'_>) {
    let s = sink.settings;
    breaker_settings(model, s, sink);
    selectivity_and_main(model, s, sink);
    contactors(model, s, sink);
    drives(model, s, sink);
    cables(model, s, sink);
    transformers(model, s, sink);
    motors(model, s, sink);
}

fn unit_motors<'a>(model: &'a Model, unit: &str) -> Vec<&'a Motor> {
    model.motors.iter().filter(|m| m.unit == unit).collect()
}

/// Sum of rated currents of the motors of a unit; `None` if any motor current is unknown or the
/// unit has no motors.
fn unit_rated_sum(model: &Model, unit: &str) -> Option<f64> {
    let motors = unit_motors(model, unit);
    if motors.is_empty() {
        return None;
    }
    motors.iter().map(|m| m.rated_a()).sum()
}

/// What the breaker has to be compared with, and where that value comes from.
fn reference_current(model: &Model, b: &Breaker) -> Option<(f64, String)> {
    match &b.protects {
        Protects::Unit(unit) => {
            if let Some(inv) = model.inverters.iter().find(|i| &i.unit == unit) {
                Some((
                    inv.input_a,
                    format!("input current of inverter {}", inv.tag),
                ))
            } else {
                unit_rated_sum(model, unit)
                    .map(|a| (a, format!("rated current of the motors of unit {unit}")))
            }
        }
        Protects::Load(a) => Some((*a, "load current".to_owned())),
        Protects::Transformer(_) | Protects::Unspecified => None,
    }
}

fn breaker_settings(model: &Model, s: &Settings, sink: &mut Sink<'_>) {
    let d = &s.d;
    for b in &model.breakers {
        // D11 first: an adjustable breaker whose setting is not shown.
        if b.range_a.is_some() && !b.shows_setting {
            sink.add(
                "D11",
                &b.tag,
                "adjustable breaker does not show its setting on the sheet",
            );
        }
        if let (Some(set), Some(range)) = (b.setting_a, b.range_a) {
            if !within(set, range) {
                sink.add(
                    "D02",
                    &b.tag,
                    format!(
                        "setting {} A is outside the setting range {}-{} A of the {} A breaker",
                        amps(set),
                        amps(range.0),
                        amps(range.1),
                        amps(b.rated_a)
                    ),
                );
            }
        } else if let Some(set) = b.setting_a
            && set > b.rated_a * (1.0 + EPS)
        {
            sink.add(
                "D02",
                &b.tag,
                format!(
                    "setting {} A is above the rated current {} A",
                    amps(set),
                    amps(b.rated_a)
                ),
            );
        }
        if matches!(b.protects, Protects::Unit(_) | Protects::Load(_)) {
            match (
                reference_current(model, b),
                b.setting_a.or(b.range_a.is_none().then_some(b.rated_a)),
            ) {
                (Some((reference, what)), Some(set)) if reference > 0.0 => {
                    let ratio = set / reference;
                    let sev = if within(ratio, d.setting_ok) {
                        None
                    } else if within(ratio, d.setting_warning) {
                        Some(s.severity("D01"))
                    } else {
                        Some(Severity::Error)
                    };
                    if let Some(sev) = sev {
                        sink.add_as(
                            "D01",
                            sev,
                            &b.tag,
                            format!(
                                "setting {} A is {:.2} x the {} ({} A); expected {:.2}-{:.2}",
                                amps(set),
                                ratio,
                                what,
                                amps(reference),
                                d.setting_ok.0,
                                d.setting_ok.1
                            ),
                        );
                    }
                }
                (None, _) if matches!(b.protects, Protects::Unit(_)) => sink.add_as(
                    "D01",
                    Severity::Info,
                    &b.tag,
                    "cannot compare the setting: a motor current of its unit is missing",
                ),
                _ => {}
            }
        }
    }
}

fn selectivity_and_main(model: &Model, s: &Settings, sink: &mut Sink<'_>) {
    let by_tag: BTreeMap<&str, &Breaker> =
        model.breakers.iter().map(|b| (b.tag.as_str(), b)).collect();
    let mut branches: BTreeMap<&str, Vec<&Breaker>> = BTreeMap::new();
    for b in &model.breakers {
        let Some(up) = b.upstream.as_deref() else {
            continue;
        };
        let Some(upstream) = by_tag.get(up) else {
            continue;
        };
        branches.entry(up).or_default().push(b);
        if upstream.rated_a < b.rated_a * s.d.selectivity_min_ratio * (1.0 - EPS) {
            sink.add(
                "D03",
                &b.tag,
                format!(
                    "{} A breaker sits downstream of the smaller {} A breaker {}",
                    amps(b.rated_a),
                    amps(upstream.rated_a),
                    upstream.tag
                ),
            );
        }
    }
    for (up, list) in branches {
        let main = by_tag[up];
        let sum: f64 = list.iter().map(|b| b.effective_a()).sum();
        if main.effective_a() < s.d.main_min_ratio * sum * (1.0 - EPS) {
            sink.add(
                "D04",
                up,
                format!(
                    "main protection {} A is below {:.2} x the sum {} A of its {} branches",
                    amps(main.effective_a()),
                    s.d.main_min_ratio,
                    amps(sum),
                    list.len()
                ),
            );
        }
    }
}

fn factor(role: Role, s: &Settings) -> Option<f64> {
    match role {
        Role::Bridge => Some(s.d.contactor_bridge),
        Role::Crab => Some(s.d.contactor_crab),
        Role::Hoist => Some(s.d.contactor_hoist),
        Role::Other => None,
    }
}

/// Current a contactor must carry (D05) and the rule-table requirement (D06).
fn contactor_need(model: &Model, c: &Contactor, s: &Settings) -> Option<(f64, Option<f64>)> {
    if c.function == ContactorFunction::Line {
        let inv = model.inverters.iter().find(|i| i.unit == c.unit)?;
        return Some((inv.input_a, None));
    }
    let motors = unit_motors(model, &c.unit);
    let role = motors.first()?.role;
    let sum = |pick: &dyn Fn(&Motor) -> Option<f64>| -> Option<f64> {
        motors.iter().map(|m| pick(m)).sum()
    };
    let fast = |m: &Motor| m.fast_a.or(m.slow_a);
    let slow = |m: &Motor| m.slow_a.or(m.fast_a);
    let (carry, rule) = match c.function {
        ContactorFunction::Direction => (
            sum(&|m| m.rated_a())?,
            factor(role, s).map(|f| f * sum(&fast).unwrap_or(0.0)),
        ),
        ContactorFunction::Fast | ContactorFunction::Large => (
            sum(&fast)?,
            factor(role, s).map(|f| f * sum(&fast).unwrap_or(0.0)),
        ),
        ContactorFunction::Slow => (
            sum(&slow)?,
            factor(role, s).map(|f| f * sum(&fast).unwrap_or(0.0)),
        ),
        ContactorFunction::Small => (
            sum(&slow)?,
            Some(s.d.contactor_hoist_small * sum(&slow).unwrap_or(0.0)),
        ),
        ContactorFunction::Line => unreachable!("handled above"),
    };
    Some((carry, rule.map(|r| r.max(s.d.contactor_minimum_a))))
}

fn contactors(model: &Model, s: &Settings, sink: &mut Sink<'_>) {
    for c in &model.contactors {
        let Some((carry, rule)) = contactor_need(model, c, s) else {
            sink.add_as(
                "D05",
                Severity::Info,
                &c.tag,
                "cannot check the contactor: a motor current of its unit is missing",
            );
            continue;
        };
        if c.ac3_a < carry * (1.0 - EPS) {
            sink.add(
                "D05",
                &c.tag,
                format!(
                    "AC-3 rating {} A is below the {} A it switches",
                    amps(c.ac3_a),
                    amps(carry)
                ),
            );
        }
        if let Some(rule) = rule
            && c.ac3_a < rule * (1.0 - EPS)
        {
            sink.add(
                "D06",
                &c.tag,
                format!(
                    "AC-3 rating {} A is below {} A required by the rule table",
                    amps(c.ac3_a),
                    amps(rule)
                ),
            );
        }
    }
}

fn drives(model: &Model, s: &Settings, sink: &mut Sink<'_>) {
    for inv in &model.inverters {
        let Some(sum) = unit_rated_sum(model, &inv.unit) else {
            sink.add_as(
                "D12",
                Severity::Info,
                &inv.tag,
                "cannot check the inverter: a motor current of its unit is missing",
            );
            continue;
        };
        let need = s.d.drive_output_factor * sum;
        if inv.output_a < need * (1.0 - EPS) {
            sink.add(
                "D12",
                &inv.tag,
                format!(
                    "output current {} A is below {:.2} x the motor currents {} A = {} A; split the motors over more drives or choose outside the table",
                    amps(inv.output_a),
                    s.d.drive_output_factor,
                    amps(sum),
                    amps(need)
                ),
            );
        }
    }
}

fn ampacity(s: &Settings, mm2: f64) -> Option<f64> {
    s.d.ampacity
        .iter()
        .find(|(size, _)| (size - mm2).abs() < 1e-9)
        .map(|&(_, a)| a)
}

fn cables(model: &Model, s: &Settings, sink: &mut Sink<'_>) {
    for cable in &model.cables {
        let (Some(size), Some(by)) = (cable.cross_section_mm2, cable.protected_by.as_deref())
        else {
            continue;
        };
        let Some(breaker) = model.breakers.iter().find(|b| b.tag == by) else {
            continue;
        };
        let Some(limit) = ampacity(s, size) else {
            sink.add_as(
                "D07",
                Severity::Info,
                &cable.tag,
                format!(
                    "{} mm2 is not in the ampacity table; cannot check against {by}",
                    amps(size)
                ),
            );
            continue;
        };
        if limit < breaker.effective_a() * (1.0 - EPS) {
            sink.add(
                "D07",
                &cable.tag,
                format!(
                    "{} mm2 carries about {} A (estimate), less than {by} set to {} A",
                    amps(size),
                    amps(limit),
                    amps(breaker.effective_a())
                ),
            );
        }
    }
}

fn transformers(model: &Model, s: &Settings, sink: &mut Sink<'_>) {
    for t in &model.transformers {
        let feeders: Vec<&Breaker> = model
            .breakers
            .iter()
            .filter(|b| matches!(&b.protects, Protects::Transformer(x) if x == &t.tag))
            .collect();
        if feeders.is_empty() {
            sink.add(
                "D08",
                &t.tag,
                "control transformer has no primary protection",
            );
        }
        for b in feeders {
            let limit = s.d.transformer_primary_factor * t.primary_rated_a;
            if b.effective_a() > limit * (1.0 + ROUNDED) {
                sink.add(
                    "D08",
                    &t.tag,
                    format!(
                        "primary protection {} is set to {} A, above {:.2} x the primary current {} A",
                        b.tag,
                        amps(b.effective_a()),
                        s.d.transformer_primary_factor,
                        amps(t.primary_rated_a)
                    ),
                );
            }
        }
        if let Some((i, largest)) = t
            .coils
            .iter()
            .enumerate()
            .max_by(|a, b| a.1.pull_in_va.total_cmp(&b.1.pull_in_va))
        {
            let others: f64 = t
                .coils
                .iter()
                .enumerate()
                .filter(|(j, _)| *j != i)
                .map(|(_, c)| c.hold_va)
                .sum();
            let load = largest.pull_in_va + others;
            if load > t.rated_va * (1.0 + EPS) {
                sink.add(
                    "D08",
                    &t.tag,
                    format!(
                        "coil load {} VA (largest pull-in plus the hold of the others) exceeds the rating {} VA",
                        amps(load),
                        amps(t.rated_va)
                    ),
                );
            }
        }
    }
}

fn motors(model: &Model, s: &Settings, sink: &mut Sink<'_>) {
    for m in &model.motors {
        if let Some(rpm) = m.rpm
            && rpm < s.d.min_rpm
        {
            sink.add(
                "D09",
                &m.tag,
                format!(
                    "speed {} rpm is below the plausible minimum {} rpm",
                    amps(rpm),
                    amps(s.d.min_rpm)
                ),
            );
        }
        if let Some(ed) = m.ed_percent
            && ed < s.d.min_ed_percent
        {
            sink.add(
                "D09",
                &m.tag,
                format!(
                    "duty {} % ED is below the plausible minimum {} %",
                    amps(ed),
                    amps(s.d.min_ed_percent)
                ),
            );
        }
        let (a, b) = (m.symbol_type.trim(), m.nameplate_type.trim());
        if !a.is_empty() && !b.is_empty() && !a.eq_ignore_ascii_case(b) {
            sink.add(
                "D10",
                &m.tag,
                format!("symbol type `{a}` differs from nameplate type `{b}`"),
            );
        }
    }
}
