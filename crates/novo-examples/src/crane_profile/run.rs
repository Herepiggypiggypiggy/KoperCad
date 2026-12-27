//! The crane generator as one call: kit files and answers in, projects out.
//!
//! The answers are plain JSON, the shape the wizard stores them in:
//!
//! ```json
//! { "name": "Crane", "plant": "=CRN", "layout": "one_project",
//!   "values": { "supply.phases": "3P" },
//!   "cranes": [ { "values": { "hoist_units": 1 },
//!                 "motors": { "bridge": { "current_fast_a": 12.0, "current_slow_a": 4.0,
//!                                         "rotor": "conical" } } } ] }
//! ```
//!
//! `layout` is `one_project` (the default: all cranes in one project) or `per_crane` (one project
//! per crane; each keeps its own crane number, so its facing and codes stay those of that crane).

use super::assemble::{Answers, CraneAnswers, CraneProject, GenerateError, generate};
use super::condition::{Context, Val};
use super::emit::{EmitInfo, SymbolMap, emit};
use super::module_set::ModuleSet;
use super::profile::StandardProfile;
use super::report::{design_markdown, list_files};
use crate::lineup::SpecTexts;
use novo_drive::sizing::drive_design::{MotorData, Rotor};
use novo_drive::sizing::rules_file::parse_rule_set;
use serde_json::Value;

/// The kit's data files as text.
#[derive(Debug, Clone)]
pub struct KitFiles<'a> {
    pub module_sets: Vec<&'a str>,
    pub profile: &'a str,
    pub rules: &'a str,
    pub symbol_map: &'a str,
    /// The kit's parts files: the maker tables the sizing picks from (see [`super::tables`]).
    pub parts: Vec<&'a str>,
}

#[derive(Debug, Clone, PartialEq)]
pub enum RunError {
    /// A kit file does not read.
    Kit(String),
    /// The answers do not read.
    Answers(String),
    Generate(GenerateError),
}

impl std::fmt::Display for RunError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Kit(m) => write!(f, "kit: {m}"),
            Self::Answers(m) => write!(f, "answers: {m}"),
            Self::Generate(e) => write!(f, "{e}"),
        }
    }
}

impl std::error::Error for RunError {}

/// One generated project.
#[derive(Debug, Clone)]
pub struct RunProject {
    pub id: String,
    pub name: String,
    pub project: CraneProject,
    pub texts: SpecTexts,
    /// The design report as Markdown and the exported lists (`design.csv`, ...).
    pub report: String,
    pub lists: Vec<(&'static str, String)>,
    /// Wires and pins the symbol map could not draw.
    pub undrawn: Vec<String>,
}

#[derive(Debug, Clone)]
pub struct RunOutput {
    pub projects: Vec<RunProject>,
}

fn val(v: &Value, key: &str) -> Result<Val, RunError> {
    match v {
        Value::Bool(b) => Ok(Val::Bool(*b)),
        Value::String(s) => Ok(Val::Text(s.clone())),
        // A whole number is an integer; a decimal (0.75 kW) is kept as its text.
        Value::Number(n) => match n.as_i64() {
            Some(i) => Ok(Val::Int(i)),
            None => match n.as_f64().filter(|f| f.is_finite()) {
                Some(f) if f.fract() == 0.0 => Ok(Val::Int(f as i64)),
                Some(_) => Ok(Val::Text(n.to_string())),
                None => Err(RunError::Answers(format!("`{key}` is not a number"))),
            },
        },
        _ => Err(RunError::Answers(format!("`{key}` is not a value"))),
    }
}

fn context(v: Option<&Value>) -> Result<Context, RunError> {
    let mut out = Context::new();
    if let Some(map) = v.and_then(Value::as_object) {
        for (k, x) in map {
            out.insert(k.clone(), val(x, k)?);
        }
    }
    Ok(out)
}

fn motors(v: Option<&Value>) -> Result<std::collections::BTreeMap<String, MotorData>, RunError> {
    let mut out = std::collections::BTreeMap::new();
    let Some(map) = v.and_then(Value::as_object) else {
        return Ok(out);
    };
    for (motion, m) in map {
        let fast = m
            .get("current_fast_a")
            .and_then(Value::as_f64)
            .ok_or_else(|| RunError::Answers(format!("motor `{motion}` has no current_fast_a")))?;
        let rotor = match m.get("rotor").and_then(Value::as_str) {
            Some("conical") | None => Rotor::Conical,
            Some("cylindrical") => Rotor::Cylindrical,
            Some(o) => return Err(RunError::Answers(format!("motor `{motion}`: rotor `{o}`"))),
        };
        out.insert(
            motion.clone(),
            MotorData {
                current_fast_a: fast,
                current_slow_a: m.get("current_slow_a").and_then(Value::as_f64),
                rotor,
            },
        );
    }
    Ok(out)
}

/// Generates the project or projects the answers describe.
pub fn run(
    kit: &KitFiles<'_>,
    library: &novo_symbols::Library,
    answers: &Value,
) -> Result<RunOutput, RunError> {
    let first = run_once(kit, library, answers)?;
    // When the planner refuses a crane panel for lack of room, the status lamp relays and the
    // flasher go to a section of their own and the project is generated again. Only a refused
    // project pays for the extra section; every project that fits keeps the enclosures it has.
    if !first.projects.iter().any(refused_for_room) {
        return Ok(first);
    }
    let mut retry = answers.clone();
    if let Some(root) = retry.as_object_mut() {
        let values = root
            .entry("values")
            .or_insert_with(|| Value::Object(Default::default()));
        if let Some(map) = values.as_object_mut() {
            map.insert("panel.lamps_section".into(), Value::Bool(true));
        }
    }
    match run_once(kit, library, &retry) {
        Ok(mut second) if !second.projects.iter().any(refused_for_room) => {
            for p in &mut second.projects {
                p.report.push_str(
                    "\n## Extra section for the status lamps\n\nThe status lamp relays and the flasher sit in a section of their own (the `LP1` panel of each crane): the crane panel had no room left for them in any standard enclosure, so the planner would have refused it.\n",
                );
            }
            Ok(second)
        }
        _ => Ok(first),
    }
}

/// Whether the planner would refuse a section of the project for lack of room (the build
/// error the person would otherwise meet when the project is made).
fn refused_for_room(p: &RunProject) -> bool {
    let Ok(spec) = p.texts.parse() else {
        return false;
    };
    let mut doc = novo_core::Document::new(novo_core::Project::new(""));
    matches!(
        crate::build::build_spec(&mut doc, &spec),
        Err(crate::build::BuildError::Model(novo_core::ModelError::Refused { what, .. }))
            if what == "Enclosure"
    )
}

fn run_once(
    kit: &KitFiles<'_>,
    library: &novo_symbols::Library,
    answers: &Value,
) -> Result<RunOutput, RunError> {
    let set = ModuleSet::parse_many(&kit.module_sets).map_err(|e| RunError::Kit(e.to_string()))?;
    let profile =
        StandardProfile::parse(kit.profile).map_err(|e| RunError::Kit(format!("{e:?}")))?;
    let rules = parse_rule_set(kit.rules).map_err(|e| RunError::Kit(format!("{e:?}")))?;
    let mut map = SymbolMap::parse(kit.symbol_map).map_err(RunError::Kit)?;
    let missing = map.check_library(library);
    if !missing.is_empty() {
        return Err(RunError::Kit(format!(
            "symbol map names symbols the library does not have: {}",
            missing.join(", ")
        )));
    }
    let mut part_rows = Vec::new();
    for text in &kit.parts {
        part_rows.extend(
            novo_parts::parse_parts_file(text).map_err(|e| RunError::Kit(format!("parts: {e}")))?,
        );
    }
    let tables = super::tables::catalogue_with_tables(&rules, &part_rows);
    let cat = tables.catalogue.clone();
    let values = context(answers.get("values"))?;
    let cranes: Vec<CraneAnswers> = answers
        .get("cranes")
        .and_then(Value::as_array)
        .ok_or_else(|| RunError::Answers("no cranes".into()))?
        .iter()
        .map(|c| {
            Ok(CraneAnswers {
                values: context(c.get("values"))?,
                motors: motors(c.get("motors"))?,
            })
        })
        .collect::<Result<_, RunError>>()?;
    if cranes.is_empty() {
        return Err(RunError::Answers("no cranes".into()));
    }
    let text = |k: &str, d: &str| {
        answers
            .get(k)
            .and_then(Value::as_str)
            .unwrap_or(d)
            .to_owned()
    };
    let name = text("name", "Crane");
    let plant = text("plant", "=CRN");
    let per_crane = match text("layout", "one_project").as_str() {
        "one_project" => false,
        "per_crane" => true,
        o => return Err(RunError::Answers(format!("layout `{o}`"))),
    };
    let supply_v = answers
        .get("supply_v")
        .and_then(Value::as_f64)
        .unwrap_or(400.0);
    // The groups of cranes that make one project each.
    let groups: Vec<(u32, Vec<CraneAnswers>)> = if per_crane {
        cranes
            .into_iter()
            .enumerate()
            .map(|(i, c)| (i as u32 + 1, vec![c]))
            .collect()
    } else {
        vec![(1, cranes)]
    };
    let own_cabinet = answers
        .get("cabinet_size")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|n| !n.is_empty() && *n != "auto")
        .map(str::to_owned);
    let allow_small = own_cabinet.is_some()
        && answers
            .get("cabinet_allow_small")
            .and_then(Value::as_bool)
            .unwrap_or(false);
    let many = groups.len() > 1;
    let mut projects = Vec::new();
    for (first, group) in groups {
        let a = Answers {
            values: values.clone(),
            cranes: group,
            first_crane: first,
        };
        let mut project = generate(&set, &profile, &rules, &cat, &a).map_err(RunError::Generate)?;
        for (article, why) in &tables.skipped {
            project
                .problems
                .push(format!("parts table row {article} not used: {why}"));
        }
        let suffix = if many {
            format!(" (crane {first})")
        } else {
            String::new()
        };
        let id = format!(
            "{}{}",
            name.to_lowercase().replace(' ', "-"),
            if many {
                format!("-crane-{first}")
            } else {
                String::new()
            }
        );
        let report = design_markdown(&project, &format!("{name}{suffix}"));
        let mut properties = std::collections::BTreeMap::new();
        properties.insert("crane.design_report".to_owned(), report.clone());
        properties.insert("crane.open_points".to_owned(), project.problems.join("\n"));
        let info = EmitInfo {
            id: id.clone(),
            name: format!("{name}{suffix}"),
            description: format!("{name}{suffix}, generated from the crane generator answers."),
            plant: plant.clone(),
            cabinet: "+A1".into(),
            supply_v,
            properties,
        };
        let mut e = emit(&project, &profile, &map, &info);
        // An own choice of standard cabinet is part of the cabinet intent the project is built from.
        if let (Some(size), Some(texts)) = (own_cabinet.as_ref(), e.texts.as_mut()) {
            // Ahead of any `[[section]]` table of the file.
            let mut head = format!("size = {size:?}\n");
            if allow_small {
                head.push_str("allow_small = true\n");
            }
            texts.cabinet.insert_str(0, &head);
        }
        let mut undrawn = e.skipped_wires.clone();
        undrawn.extend(e.bad_pins.iter().cloned());
        undrawn.extend(e.unmapped.iter().map(|k| format!("no symbol for {k}")));
        let lists = list_files(&project);
        projects.push(RunProject {
            id,
            name: format!("{name}{suffix}"),
            texts: e.texts.expect("texts"),
            project,
            report,
            lists,
            undrawn,
        });
    }
    Ok(RunOutput { projects })
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    const PROFILE: &str = include_str!("data/neutral-crane-basic.standard.toml");
    const FIXTURE: &str = include_str!("data/fixture.module-set.toml");
    const MAP: &str = r#"
[switch]
symbol = "iec/switches/switch_disconnector_3p"
[breaker]
symbol = "iec/protection/motor_protection_breaker"
[contactor]
symbol = "iec/contactors/main_3p"
[motor]
symbol = "iec/motors/motor_3ph"
[limit]
symbol = "iec/contacts/nc"
[button]
symbol = "iec/operators/pushbutton_no"
"#;

    fn kit() -> KitFiles<'static> {
        KitFiles {
            module_sets: vec![FIXTURE],
            profile: PROFILE,
            rules: "[rule_set]\nid = \"crane-drive\"\nversion = 1\n",
            symbol_map: MAP,
            parts: vec![],
        }
    }

    fn crane(drive: &str) -> Value {
        json!({ "values": { "bridge_drive": drive, "motors.bridge.count": 2,
                            "hoist_units": 1, "reel": false } })
    }

    fn lib() -> novo_symbols::Library {
        novo_symbols::Library::builtin().unwrap()
    }

    #[test]
    fn two_cranes_in_one_project_by_default() {
        let a = json!({ "cranes": [crane("two_speed"), crane("two_speed")] });
        let out = run(&kit(), &lib(), &a).unwrap();
        assert_eq!(out.projects.len(), 1);
        let p = &out.projects[0].project;
        assert!(p.pages.iter().any(|g| g.crane == 1));
        assert!(p.pages.iter().any(|g| g.crane == 2));
        assert!(out.projects[0].texts.parse().is_ok());
    }

    #[test]
    fn the_design_report_and_open_points_stay_in_the_project() {
        let a = json!({ "cranes": [crane("two_speed")] });
        let out = run(&kit(), &lib(), &a).unwrap();
        let spec = out.projects[0].texts.parse().unwrap();
        let text = |k: &str| match spec.example.properties.get(k) {
            Some(novo_core::Value::Text(t)) => t.clone(),
            other => panic!("{k}: {other:?}"),
        };
        assert!(text("crane.design_report").starts_with("# Crane"));
        assert!(text("crane.design_report").contains("## Open points"));
        let _ = text("crane.open_points");
    }

    #[test]
    fn one_project_per_crane_keeps_each_crane_number() {
        let a = json!({ "layout": "per_crane", "name": "Tandem",
                        "cranes": [crane("two_speed"), crane("two_speed")] });
        let out = run(&kit(), &lib(), &a).unwrap();
        assert_eq!(out.projects.len(), 2);
        assert_eq!(out.projects[0].id, "tandem-crane-1");
        assert_eq!(out.projects[1].id, "tandem-crane-2");
        assert!(out.projects[1].project.pages.iter().all(|g| g.crane == 2));
        // The second crane's pages are filed under its own location code.
        assert!(
            out.projects[1]
                .project
                .pages
                .iter()
                .all(|g| g.location.contains("A2"))
        );
        // The facing of crane 2 is the opposite of crane 1.
        let side = |i: usize| {
            out.projects[i]
                .project
                .instances
                .iter()
                .find_map(|x| x.ctx.get("collision_side").cloned())
        };
        assert_ne!(side(0), side(1));
        for p in &out.projects {
            assert!(p.texts.parse().is_ok());
        }
    }

    #[test]
    fn bad_answers_are_named() {
        let kit = kit();
        let l = lib();
        for (a, word) in [
            (json!({}), "no cranes"),
            (json!({ "cranes": [] }), "no cranes"),
            (
                json!({ "cranes": [crane("two_speed")], "layout": "x" }),
                "layout",
            ),
            (
                json!({ "cranes": [{ "values": { "hoist_units": 1.5 } }] }),
                "hoist_units",
            ),
            (
                json!({ "cranes": [{ "motors": { "hoist": { "rotor": "conical" } } }] }),
                "current_fast_a",
            ),
        ] {
            let e = run(&kit, &l, &a).unwrap_err().to_string();
            assert!(e.contains(word), "{e}");
        }
    }
}
