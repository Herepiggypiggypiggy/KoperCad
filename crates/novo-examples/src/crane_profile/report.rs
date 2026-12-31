//! The design report and the exported lists of a generated crane.
//!
//! Text only: a Markdown report and CSV files that any spreadsheet opens. Nothing here knows a
//! company; the words come from the engine's items and the profile's names.

use super::assemble::CraneProject;
use super::module_set::ModuleSet;
use novo_drive::sizing::drive_design::Basis;

/// The kit module that asks for the commissioning checklist.
const CHECKLIST_MODULE: &str = "doc.commissioning";

/// How a basis is written in the report.
pub fn basis_label(b: Basis) -> &'static str {
    match b {
        Basis::Chosen => "chosen",
        Basis::Catalogue => "catalogue",
        Basis::Derived => "derived",
        Basis::Calculated => "calculated",
        Basis::Fixed => "fixed rule",
        Basis::ToCheck => "to check",
    }
}

/// One CSV field: quoted when it holds a comma, a quote or a line break.
fn field(s: &str) -> String {
    if s.contains([',', '"', '\n', '\r']) {
        format!("\"{}\"", s.replace('"', "\"\""))
    } else {
        s.to_owned()
    }
}

fn row(cells: &[&str]) -> String {
    let mut s = cells.iter().map(|c| field(c)).collect::<Vec<_>>().join(",");
    s.push('\n');
    s
}

fn number(n: Option<f64>) -> String {
    n.map(|v| format!("{v}")).unwrap_or_default()
}

/// Every designed value with its basis: `crane,motion,key,value,number,basis,reason,source`.
pub fn design_csv(p: &CraneProject) -> String {
    let mut out = row(&[
        "crane", "motion", "key", "value", "number", "basis", "reason", "source",
    ]);
    for d in &p.decisions {
        for i in &d.decision.items {
            out += &row(&[
                &d.crane.to_string(),
                &d.motion,
                i.key,
                &i.text,
                &number(i.number),
                basis_label(i.basis),
                &i.reason,
                i.source.as_deref().unwrap_or(""),
            ]);
        }
    }
    out
}

/// `crane,strip,number,function,page,proposed`.
pub fn terminals_csv(p: &CraneProject) -> String {
    let mut out = row(&["crane", "strip", "number", "function", "page", "proposed"]);
    for t in &p.terminals {
        out += &row(&[
            &t.crane.to_string(),
            &t.strip,
            &t.number.to_string(),
            &t.func,
            &t.page.to_string(),
            if t.proposed { "yes" } else { "no" },
        ]);
    }
    out
}

/// `crane,cable,class,cores,from,to,screened,page`.
pub fn cables_csv(p: &CraneProject) -> String {
    let mut out = row(&[
        "crane", "cable", "class", "cores", "from", "to", "screened", "page",
    ]);
    for c in &p.cables {
        out += &row(&[
            &c.crane.to_string(),
            &c.name,
            &c.class,
            &c.cores,
            &c.from,
            &c.to,
            if c.screened { "yes" } else { "no" },
            &c.page.to_string(),
        ]);
    }
    out
}

/// `page,function,location,title,module,crane`.
pub fn pages_csv(p: &CraneProject) -> String {
    let mut out = row(&["page", "function", "location", "title", "module", "crane"]);
    for g in &p.pages {
        out += &row(&[
            &g.number.to_string(),
            &g.function,
            &g.location,
            &g.title,
            &g.module,
            &g.crane.to_string(),
        ]);
    }
    out
}

/// `page,tag,letters,symbol,slot,description`: the device list that feeds the parts list.
pub fn devices_csv(p: &CraneProject) -> String {
    let mut out = row(&["page", "tag", "letters", "symbol", "slot", "note"]);
    for g in &p.pages {
        for d in &g.devices {
            out += &row(&[
                &g.number.to_string(),
                &d.tag,
                &d.letters,
                &d.symbol,
                &d.slot,
                &d.note,
            ]);
        }
    }
    out
}

/// The whole set of lists as `(file name, text)`.
pub fn list_files(p: &CraneProject) -> Vec<(&'static str, String)> {
    vec![
        ("design.csv", design_csv(p)),
        ("pages.csv", pages_csv(p)),
        ("terminals.csv", terminals_csv(p)),
        ("cables.csv", cables_csv(p)),
        ("devices.csv", devices_csv(p)),
    ]
}

/// The Markdown design report: choices, every value with its basis, open points.
pub fn design_markdown(p: &CraneProject, title: &str) -> String {
    let mut out = format!("# {title}\n\n");
    out += &format!(
        "{} pages, {} terminals, {} cables, {} cranes.\n\n",
        p.pages.len(),
        p.terminals.len(),
        p.cables.len(),
        p.instances.iter().map(|i| i.crane).max().unwrap_or(0)
    );
    out += "## Design values\n\n";
    for d in &p.decisions {
        out += &format!("### Crane {}, {}\n\n", d.crane, d.motion);
        out += "| Item | Value | Basis | Reason | Table row |\n| --- | --- | --- | --- | --- |\n";
        for i in &d.decision.items {
            out += &format!(
                "| {} | {} | {} | {} | {} |\n",
                i.key,
                i.text.replace('|', "/"),
                basis_label(i.basis),
                i.reason.replace('|', "/"),
                i.source.as_deref().unwrap_or("").replace('|', "/")
            );
        }
        out.push('\n');
    }
    out += "## Open points\n\n";
    if p.problems.is_empty() {
        out += "None.\n";
    } else {
        for t in &p.problems {
            out += &format!("- {t}\n");
        }
    }
    out
}

/// The commissioning checklist of a generated project: the desk checks of the whole project,
/// then one `###` section per crane and module with the tests on the machine. Empty when the
/// kit's checklist module is not active.
pub fn checklist_markdown(set: &ModuleSet, p: &CraneProject) -> String {
    if !p.instances.iter().any(|i| i.module == CHECKLIST_MODULE) {
        return String::new();
    }
    let mut out = String::new();
    if !set.checklist.is_empty() {
        out += "### Drawings and design, before power is applied\n\n";
        for text in &set.checklist {
            out += &format!("- {text}\n");
        }
        out.push('\n');
    }
    let mut done: Vec<(u32, &str)> = Vec::new();
    let mut instances: Vec<_> = p.instances.iter().collect();
    instances.sort_by_key(|i| i.crane);
    for instance in instances {
        let key = (instance.crane, instance.module.as_str());
        let Some(module) = set.modules.iter().find(|m| m.id == instance.module) else {
            continue;
        };
        if done.contains(&key) {
            continue;
        }
        done.push(key);
        let checks: Vec<&str> = module
            .tests
            .iter()
            .filter(|c| {
                c.variants.is_empty()
                    || instance
                        .variant
                        .as_ref()
                        .is_some_and(|v| c.variants.contains(v))
            })
            .map(|c| c.text.as_str())
            .collect();
        if checks.is_empty() {
            continue;
        }
        out += &format!("### Crane {}, {}\n\n", instance.crane, module.title);
        for text in checks {
            out += &format!("- {text}\n");
        }
        out.push('\n');
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::crane_profile::assemble::{CableEntry, MotionDecision, TerminalEntry};
    use novo_drive::sizing::drive_design::{
        Catalogue, DriveInput, DriveKind, MotorData, Role, Rotor, RuleSet, drive_design,
    };

    fn project() -> CraneProject {
        let rules = RuleSet::default();
        let input = DriveInput {
            role: Role::Hoist,
            kind: DriveKind::OneSpeed,
            motor: MotorData {
                current_fast_a: 12.0,
                current_slow_a: None,
                rotor: Rotor::Conical,
            },
            count: 1,
            prefer_large_frame: true,
            own_controller: false,
            brake_module: None,
            fixed: Vec::new(),
        };
        let decision = drive_design(&input, &rules, &Catalogue::from_ladders(&rules)).unwrap();
        CraneProject {
            checklist: String::new(),
            decisions: vec![MotionDecision {
                crane: 1,
                motion: "hoist".into(),
                decision,
            }],
            terminals: vec![TerminalEntry {
                crane: 1,
                strip: "-T3".into(),
                number: 1,
                func: "U1".into(),
                page: 4,
                proposed: false,
            }],
            cables: vec![CableEntry {
                crane: 1,
                name: "-WM01".into(),
                class: "M".into(),
                cores: "4G, screened".into(),
                from: "Xm".into(),
                to: "hoist \"motor\"".into(),
                page: 4,
                screened: true,
            }],
            problems: vec!["crane 1 crab: motor data missing, not designed".into()],
            ..CraneProject::default()
        }
    }

    #[test]
    fn csv_fields_with_commas_and_quotes_are_quoted() {
        let c = cables_csv(&project());
        assert!(c.contains("\"4G, screened\""));
        assert!(c.contains("\"hoist \"\"motor\"\"\""));
        assert_eq!(c.lines().count(), 2);
    }

    #[test]
    fn every_design_item_is_listed_with_its_basis() {
        let p = project();
        let d = design_csv(&p);
        assert_eq!(d.lines().count(), 1 + p.decisions[0].decision.items.len());
        assert!(d.contains(",calculated,") || d.contains(",catalogue,"));
        let md = design_markdown(&p, "Test crane");
        assert!(md.starts_with("# Test crane"));
        assert!(md.contains("### Crane 1, hoist"));
        assert!(md.contains("- crane 1 crab: motor data missing"));
        assert_eq!(list_files(&p).len(), 5);
    }
}
