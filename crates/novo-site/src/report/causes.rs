//! The cause-and-effect matrix of the site: what each safety function and interlock does to each
//! machine, and where the matrix has holes.
//!
//! The matrix shows what the site model says. It is a review aid and not a validation of any
//! safety function.

use std::collections::{BTreeMap, BTreeSet};

use super::{csv_field, tag};
use crate::model::{
    FunctionKind, InstanceId, LinkKind, ResetKind, SafeAction, SafetyFunction, Site, StopCategory,
};

#[derive(Debug, Clone, PartialEq)]
pub struct Cause {
    pub name: String,
    /// `Emergency stop`, `Guard interlock`, ..., or `Interlock` for a link between machines.
    pub kind: String,
    /// The machines whose devices detect the cause, by tag.
    pub detected_by: Vec<String>,
    pub reset: String,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Matrix {
    pub causes: Vec<Cause>,
    /// The machines, in the order of the columns.
    pub effects: Vec<(InstanceId, String, String)>,
    /// What a cause does to a machine, keyed by (cause index, effect index).
    pub cells: BTreeMap<(usize, usize), String>,
    /// Holes and oddities to look at, in words.
    pub findings: Vec<String>,
}

impl Matrix {
    pub fn cell(&self, cause: usize, effect: usize) -> &str {
        self.cells.get(&(cause, effect)).map_or("", String::as_str)
    }
}

pub fn kind_label(k: FunctionKind) -> &'static str {
    match k {
        FunctionKind::EmergencyStop => "Emergency stop",
        FunctionKind::PullCord => "Pull cord",
        FunctionKind::GuardInterlock => "Guard interlock",
        FunctionKind::GuardLocking => "Guard locking",
        FunctionKind::LightCurtain => "Light curtain",
        FunctionKind::TwoHand => "Two-hand control",
        FunctionKind::EnablingDevice => "Enabling device",
        FunctionKind::SafeSpeed => "Safe speed",
        FunctionKind::SafeTorqueOff => "Safe torque off",
        FunctionKind::ZoneInterlock => "Zone interlock",
        FunctionKind::Other => "Other",
    }
}

fn reset_label(r: ResetKind) -> &'static str {
    match r {
        ResetKind::Manual => "Manual",
        ResetKind::Monitored => "Monitored",
        ResetKind::Automatic => "Automatic",
    }
}

fn action_label(a: SafeAction) -> String {
    match a {
        SafeAction::PowerOff => "Power off".into(),
        SafeAction::Sto => "STO".into(),
        SafeAction::Ss1 => "SS1".into(),
        SafeAction::Ss2 => "SS2".into(),
        SafeAction::Sls { percent } => format!("SLS {percent:.0} %"),
        SafeAction::Brake => "Brake".into(),
        SafeAction::SafePosition => "Safe position".into(),
    }
}

fn category(c: StopCategory) -> u8 {
    match c {
        StopCategory::Cat0 => 0,
        StopCategory::Cat1 => 1,
        StopCategory::Cat2 => 2,
    }
}

fn detectors(site: &Site, f: &SafetyFunction) -> Vec<String> {
    let set: BTreeSet<String> = f.sensors.iter().map(|p| tag(site, p.instance)).collect();
    set.into_iter().collect()
}

/// Builds the matrix from the safety functions and the interlock links of the site.
pub fn matrix(site: &Site) -> Matrix {
    let mut m = Matrix {
        effects: site
            .instances
            .values()
            .map(|i| (i.id, tag(site, i.id), i.name.clone()))
            .collect(),
        ..Matrix::default()
    };
    let column: BTreeMap<InstanceId, usize> = m
        .effects
        .iter()
        .enumerate()
        .map(|(n, e)| (e.0, n))
        .collect();
    let mut stopped = BTreeSet::new();
    for f in site.safety.functions.values() {
        let row = m.causes.len();
        m.causes.push(Cause {
            name: f.name.clone(),
            kind: kind_label(f.kind).into(),
            detected_by: detectors(site, f),
            reset: reset_label(f.reset).into(),
        });
        for a in &f.actuations {
            let Some(&col) = column.get(&a.instance) else {
                continue;
            };
            let mut text = format!("{}, cat {}", action_label(a.action), category(a.stop));
            if let Some(t) = &a.stop_time_s {
                text.push_str(&format!(", {:.1} s", t.value));
            }
            m.cells.insert((row, col), text);
            if f.kind == FunctionKind::EmergencyStop {
                stopped.insert(a.instance);
            }
            if let (Some(limit), Some(response)) = (&f.response_limit_ms, &a.response_ms)
                && response.value > limit.value
            {
                m.findings.push(format!(
                    "{}: {} answers in {:.0} ms, the limit is {:.0} ms.",
                    f.name, m.effects[col].1, response.value, limit.value
                ));
            }
        }
        if f.sensors.is_empty() {
            m.findings
                .push(format!("{}: nothing detects the cause.", f.name));
        }
        if f.actuations.is_empty() {
            m.findings
                .push(format!("{}: no machine is acted on.", f.name));
        }
        if f.reset == ResetKind::Automatic && f.kind == FunctionKind::EmergencyStop {
            m.findings.push(format!(
                "{}: an emergency stop must not restart by itself.",
                f.name
            ));
        }
    }
    // An interlock link: the machine it comes from holds the machine it goes to.
    for l in site
        .links
        .values()
        .filter(|l| l.kind == LinkKind::Interlock)
    {
        let row = m.causes.len();
        let from = tag(site, l.from.instance);
        m.causes.push(Cause {
            name: format!("{from} not ready"),
            kind: "Interlock".into(),
            detected_by: vec![from],
            reset: "Automatic".into(),
        });
        if let Some(&col) = column.get(&l.to.instance) {
            m.cells.insert((row, col), "Hold".into());
        }
    }
    for i in site.instances.values() {
        if i.needs_estop && !stopped.contains(&i.id) {
            m.findings.push(format!(
                "{} needs an emergency stop and none reaches it.",
                tag(site, i.id)
            ));
        }
    }
    m
}

/// The matrix as CSV: one row for each cause, one column for each machine.
pub fn to_csv(m: &Matrix) -> String {
    let mut head = vec![
        "cause".to_string(),
        "kind".into(),
        "detected_by".into(),
        "reset".into(),
    ];
    head.extend(m.effects.iter().map(|e| e.1.clone()));
    let line = |f: &[String]| f.iter().map(|s| csv_field(s)).collect::<Vec<_>>().join(",");
    let mut out = line(&head);
    out.push('\n');
    for (r, c) in m.causes.iter().enumerate() {
        let mut row = vec![
            c.name.clone(),
            c.kind.clone(),
            c.detected_by.join(" "),
            c.reset.clone(),
        ];
        row.extend((0..m.effects.len()).map(|e| m.cell(r, e).to_string()));
        out.push_str(&line(&row));
        out.push('\n');
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{Actuation, PortRef};
    use crate::report::testing::add;

    fn stop(site: &mut Site) -> (InstanceId, InstanceId) {
        let es = add(site, "core.e-stop", "ES", 0.0);
        let pump = add(site, "core.pump", "P1", 3000.0);
        let f = site
            .safety
            .add_function("Site emergency stop", FunctionKind::EmergencyStop);
        let f = site.safety.functions.get_mut(&f).expect("function");
        f.sensors.push(PortRef::new(es, "chain"));
        f.actuations.push(Actuation::new(
            pump,
            SafeAction::PowerOff,
            StopCategory::Cat0,
        ));
        (es, pump)
    }

    #[test]
    fn an_emergency_stop_shows_what_it_does_to_each_machine() {
        let mut site = Site::new("m");
        let (es, pump) = stop(&mut site);
        site.instances.get_mut(&es).expect("es").needs_estop = false;
        let m = matrix(&site);
        assert_eq!(m.causes.len(), 1);
        let col = m.effects.iter().position(|e| e.0 == pump).expect("column");
        assert_eq!(m.cell(0, col), "Power off, cat 0");
        assert!(m.findings.is_empty(), "{:?}", m.findings);
        assert!(to_csv(&m).starts_with("cause,kind,detected_by,reset,-ES,-P1\n"));
    }

    #[test]
    fn holes_are_listed() {
        let mut site = Site::new("m");
        stop(&mut site);
        add(&mut site, "core.belt", "B1", 6000.0);
        site.safety
            .add_function("Guard", FunctionKind::GuardInterlock);
        let m = matrix(&site);
        let all = m.findings.join("\n");
        assert!(all.contains("Guard: nothing detects"), "{all}");
        assert!(all.contains("Guard: no machine"), "{all}");
        assert!(all.contains("-B1 needs an emergency stop"), "{all}");
    }
}
