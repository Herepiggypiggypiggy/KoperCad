//! Safety function sets from add-ons (add-on API 3, kind `safety-function-set`): a file
//! `*.safety-set.toml` with a list of ready-made safety functions for one kind of machine, for
//! example the functions of a crane. "Add from set" in Check > Safety functions puts one into
//! the project as a new [`SafetyFunction`] the person then binds to the devices of the drawing.
//!
//! **Calculation aid, not a certification.** A set carries the structure of a function (its
//! kind, stop category, risk graph start values, blocks and categories) and a requirement
//! sentence in the author's own words. It carries no part data: B10d and MTTFd come from the
//! devices the function is bound to, as for every function. The risk graph values are starting
//! points the person confirms.
//!
//! ```toml
//! [set]
//! id = "crane"
//! title = "Crane safety functions"
//!
//! [[function]]
//! name = "Hoist upper ultimate limit"
//! kind = "protective"        # estop | protective | other
//! severity = "S2"            # S1 | S2, default S2
//! frequency = "F1"           # F1 | F2, default F1
//! avoidance = "P2"           # P1 | P2, default P1
//! stop_category = 0
//! reset = "manual"           # manual | auto
//! requirement = "Cuts the hoist when the hook passes the upper working limit."
//!
//! [[function.block]]
//! role = "sensor"            # sensor | logic | actuator
//! name = "Ultimate limit switch"
//! category = "3"             # B | 1 | 2 | 3 | 4
//! dc_percent = 60
//! channels = 2               # 1 or 2 parts
//! ```

use serde::Deserialize;

use crate::safety::{Block, PartRef, Role, SafetyFunction};

/// Largest set file read.
pub const MAX_SET_BYTES: usize = 256 * 1024;
/// Most functions in one set.
pub const MAX_FUNCTIONS: usize = 100;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct SetFile {
    set: SetInfo,
    #[serde(default, rename = "function")]
    functions: Vec<FunctionTemplate>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct SetInfo {
    id: String,
    title: String,
    #[serde(default)]
    summary: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct FunctionTemplate {
    name: String,
    #[serde(default = "d_kind")]
    kind: String,
    #[serde(default = "d_s")]
    severity: String,
    #[serde(default = "d_f")]
    frequency: String,
    #[serde(default = "d_p")]
    avoidance: String,
    #[serde(default)]
    stop_category: Option<u8>,
    #[serde(default)]
    stop_delay_s: Option<f64>,
    #[serde(default = "d_reset")]
    reset: String,
    #[serde(default)]
    latching: Option<bool>,
    #[serde(default)]
    feedback: Option<bool>,
    #[serde(default)]
    series_devices: u32,
    #[serde(default)]
    test_interval_days: Option<f64>,
    #[serde(default)]
    requirement: String,
    #[serde(default, rename = "block")]
    blocks: Vec<BlockTemplate>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct BlockTemplate {
    role: Role,
    name: String,
    #[serde(default = "d_cat")]
    category: String,
    #[serde(default = "d_dc")]
    dc_percent: f64,
    #[serde(default = "d_ccf")]
    ccf: u32,
    #[serde(default = "d_channels")]
    channels: u8,
}

fn d_kind() -> String {
    "other".into()
}
fn d_s() -> String {
    "S2".into()
}
fn d_f() -> String {
    "F1".into()
}
fn d_p() -> String {
    "P1".into()
}
fn d_reset() -> String {
    "manual".into()
}
fn d_cat() -> String {
    "3".into()
}
fn d_dc() -> f64 {
    90.0
}
fn d_ccf() -> u32 {
    65
}
fn d_channels() -> u8 {
    1
}

/// One function of a set, ready to add to the project.
#[derive(Debug, Clone, PartialEq)]
pub struct SetFunction {
    pub function: SafetyFunction,
    /// What the function has to do, in the set author's words; may be empty.
    pub requirement: String,
}

/// A parsed set, with the add-on it came from.
#[derive(Debug, Clone, PartialEq)]
pub struct SafetySet {
    pub id: String,
    pub title: String,
    pub summary: String,
    pub addon_id: String,
    pub addon_name: String,
    pub functions: Vec<SetFunction>,
}

/// Parses one set file. The error says what is wrong in one sentence.
pub fn parse(text: &str, addon_id: &str, addon_name: &str) -> Result<SafetySet, String> {
    if text.len() > MAX_SET_BYTES {
        return Err(format!("larger than {MAX_SET_BYTES} bytes"));
    }
    let file: SetFile = toml::from_str(text).map_err(|e| e.to_string())?;
    if file.functions.len() > MAX_FUNCTIONS {
        return Err(format!("more than {MAX_FUNCTIONS} functions"));
    }
    let mut seen = std::collections::BTreeSet::new();
    let mut functions = Vec::new();
    for t in file.functions {
        let at = |why: &str| format!("function `{}`: {why}", t.name);
        if t.name.trim().is_empty() {
            return Err("a function has no name".into());
        }
        if !seen.insert(t.name.clone()) {
            return Err(at("the name is used twice"));
        }
        if !["estop", "protective", "other"].contains(&t.kind.as_str()) {
            return Err(at("kind must be estop, protective or other"));
        }
        for (what, value, allowed) in [
            ("severity", &t.severity, ["S1", "S2"]),
            ("frequency", &t.frequency, ["F1", "F2"]),
            ("avoidance", &t.avoidance, ["P1", "P2"]),
        ] {
            if !allowed.contains(&value.as_str()) {
                return Err(at(&format!(
                    "{what} must be {} or {}",
                    allowed[0], allowed[1]
                )));
            }
        }
        if !["manual", "auto"].contains(&t.reset.as_str()) {
            return Err(at("reset must be manual or auto"));
        }
        if t.stop_category.is_some_and(|c| c > 2) {
            return Err(at("stop category must be 0, 1 or 2"));
        }
        let mut function = SafetyFunction::new(t.name.clone());
        function.kind = t.kind;
        function.severity = t.severity;
        function.frequency = t.frequency;
        function.avoidance = t.avoidance;
        function.stop_category = t.stop_category;
        function.stop_delay_s = t.stop_delay_s;
        function.reset = t.reset;
        if let Some(l) = t.latching {
            function.latching = l;
        }
        function.feedback = t.feedback;
        function.series_devices = t.series_devices;
        function.test_interval_days = t.test_interval_days;
        if !t.blocks.is_empty() {
            let mut blocks = Vec::new();
            for b in t.blocks {
                if !["B", "1", "2", "3", "4"].contains(&b.category.as_str()) {
                    return Err(at("block category must be B, 1, 2, 3 or 4"));
                }
                if !(1..=2).contains(&b.channels) {
                    return Err(at("block channels must be 1 or 2"));
                }
                if !(0.0..=99.9).contains(&b.dc_percent) {
                    return Err(at("block dc_percent must be between 0 and 99.9"));
                }
                let mut block = Block::new(b.role, b.name.clone());
                block.category = b.category;
                block.dc_percent = b.dc_percent;
                block.ccf = b.ccf;
                block.channel1 = vec![PartRef::new(b.name.clone())];
                if b.channels == 2 {
                    block.channel2 = vec![PartRef::new(b.name)];
                }
                blocks.push(block);
            }
            function.blocks = blocks;
        }
        functions.push(SetFunction {
            function,
            requirement: t.requirement,
        });
    }
    Ok(SafetySet {
        id: file.set.id,
        title: file.set.title,
        summary: file.set.summary,
        addon_id: addon_id.to_owned(),
        addon_name: addon_name.to_owned(),
        functions,
    })
}

/// The name for a function added to a list that may already hold one by that name.
pub fn unique_name(list: &[SafetyFunction], name: &str) -> String {
    let taken = |n: &str| list.iter().any(|f| f.name == n);
    if !taken(name) {
        return name.to_owned();
    }
    (2..)
        .map(|n| format!("{name} ({n})"))
        .find(|n| !taken(n))
        .unwrap_or_else(|| name.to_owned())
}

/// Where one function of a set stands in a project.
#[derive(Debug, Clone, PartialEq)]
pub enum Standing {
    /// No function of the project carries the set function's name.
    NotAdded,
    /// Added; `unbound` parts have no device of the drawing yet, `met` is the rating result
    /// (`None` while it cannot be rated).
    Added { unbound: usize, met: Option<bool> },
}

/// One row of the set coverage.
#[derive(Debug, Clone, PartialEq)]
pub struct CoverageRow {
    pub name: String,
    pub standing: Standing,
}

impl CoverageRow {
    /// True when the function is added, fully bound and its level is met.
    pub fn done(&self) -> bool {
        matches!(
            self.standing,
            Standing::Added {
                unbound: 0,
                met: Some(true)
            }
        )
    }

    /// One sentence for the person.
    pub fn text(&self) -> String {
        match &self.standing {
            Standing::NotAdded => "not added yet".into(),
            Standing::Added { unbound, .. } if *unbound > 0 => {
                format!("{unbound} part(s) not bound to a device")
            }
            Standing::Added { met: None, .. } => "level cannot be rated yet".into(),
            Standing::Added {
                met: Some(false), ..
            } => "required level not met".into(),
            Standing::Added { .. } => "bound, required level met".into(),
        }
    }
}

fn is_copy_of(name: &str, base: &str) -> bool {
    name == base
        || name
            .strip_prefix(base)
            .and_then(|r| r.strip_prefix(" ("))
            .and_then(|r| r.strip_suffix(')'))
            .is_some_and(|n| !n.is_empty() && n.chars().all(|c| c.is_ascii_digit()))
}

/// Compares a set with the project's safety functions. `None` when no function of the set has
/// been added yet, so a project that does not use the set is not nagged. A set function counts
/// as covered by the best of the project functions made from it (`name` or `name (2)`).
/// A calculation aid: the levels come from [`crate::safety::rate`].
pub fn coverage(
    project: &novo_core::Project,
    set: &SafetySet,
    list: &[SafetyFunction],
) -> Option<Vec<CoverageRow>> {
    let rows: Vec<CoverageRow> = set
        .functions
        .iter()
        .map(|sf| {
            let name = sf.function.name.clone();
            let best = list
                .iter()
                .filter(|f| is_copy_of(&f.name, &name))
                .map(|f| {
                    let unbound = f
                        .blocks
                        .iter()
                        .flat_map(|b| b.channel1.iter().chain(b.channel2.iter()))
                        .filter(|p| p.device.as_deref().is_none_or(|t| t.trim().is_empty()))
                        .count();
                    let met = crate::safety::rate(project, f).met();
                    Standing::Added { unbound, met }
                })
                .max_by_key(|s| match s {
                    Standing::Added { unbound, met } => (*met == Some(true), usize::MAX - unbound),
                    Standing::NotAdded => (false, 0),
                });
            CoverageRow {
                name,
                standing: best.unwrap_or(Standing::NotAdded),
            }
        })
        .collect();
    rows.iter()
        .any(|r| r.standing != Standing::NotAdded)
        .then_some(rows)
}

#[cfg(test)]
mod tests {
    use super::*;

    const GOOD: &str = r#"
[set]
id = "crane"
title = "Crane"

[[function]]
name = "Hoist upper ultimate limit"
kind = "protective"
avoidance = "P2"
stop_category = 0
requirement = "Cuts the hoist at the upper limit."

[[function.block]]
role = "sensor"
name = "Ultimate limit switch"
channels = 2
dc_percent = 60

[[function.block]]
role = "logic"
name = "Safety relay"
category = "4"

[[function.block]]
role = "actuator"
name = "Hoist contactors"
channels = 2

[[function]]
name = "E-stop"
kind = "estop"
"#;

    #[test]
    fn a_set_gives_functions_with_their_blocks() {
        let set = parse(GOOD, "crane-kit", "Crane kit").unwrap();
        assert_eq!(set.functions.len(), 2);
        let f = &set.functions[0].function;
        assert_eq!(f.kind, "protective");
        assert_eq!(f.avoidance, "P2");
        assert_eq!(f.stop_category, Some(0));
        assert_eq!(f.blocks.len(), 3);
        assert_eq!(f.blocks[0].channel2.len(), 1);
        assert_eq!(f.blocks[0].dc_percent, 60.0);
        assert_eq!(f.blocks[1].category, "4");
        assert!(f.blocks[1].channel2.is_empty());
        // No blocks stated: the standard E-stop chain.
        assert_eq!(set.functions[1].function.blocks.len(), 3);
        assert_eq!(
            set.functions[0].requirement,
            "Cuts the hoist at the upper limit."
        );
    }

    #[test]
    fn mistakes_are_named() {
        for (bad, want) in [
            (
                "[set]\nid=\"a\"\ntitle=\"A\"\n[[function]]\nname=\"x\"\nkind=\"stop\"",
                "kind must be",
            ),
            (
                "[set]\nid=\"a\"\ntitle=\"A\"\n[[function]]\nname=\"x\"\nseverity=\"S3\"",
                "severity must be",
            ),
            (
                "[set]\nid=\"a\"\ntitle=\"A\"\n[[function]]\nname=\"x\"\n[[function]]\nname=\"x\"",
                "used twice",
            ),
            (
                "[set]\nid=\"a\"\ntitle=\"A\"\n[[function]]\nname=\"x\"\n[[function.block]]\nrole=\"sensor\"\nname=\"s\"\nchannels=3",
                "channels",
            ),
            (
                "[set]\nid=\"a\"\ntitle=\"A\"\n[[function]]\nname=\"x\"\ncolour=\"red\"",
                "colour",
            ),
        ] {
            let why = parse(bad, "a", "A").unwrap_err();
            assert!(why.contains(want), "{bad}: {why}");
        }
    }

    #[test]
    fn a_name_is_made_unique() {
        let list = vec![
            SafetyFunction::new("E-stop"),
            SafetyFunction::new("E-stop (2)"),
        ];
        assert_eq!(unique_name(&list, "E-stop"), "E-stop (3)");
        assert_eq!(unique_name(&list, "Guard"), "Guard");
    }

    #[test]
    fn coverage_follows_the_added_functions() {
        let set = parse(GOOD, "crane-kit", "Crane kit").unwrap();
        let project = novo_core::Project::default();
        // Nothing added: not shown at all.
        assert!(coverage(&project, &set, &[]).is_none());
        let mut list = vec![set.functions[1].function.clone()];
        list.push({
            let mut f = set.functions[0].function.clone();
            f.name = "Hoist upper ultimate limit (2)".into();
            f
        });
        let rows = coverage(&project, &set, &list).unwrap();
        assert_eq!(rows.len(), 2);
        // Set parts carry no device: all unbound.
        let Standing::Added { unbound, .. } = rows[0].standing else {
            panic!("{rows:?}")
        };
        assert_eq!(unbound, 5);
        assert!(!rows[0].done());
        assert!(rows[0].text().contains("not bound"));
        let none = coverage(&project, &set, &list[..1]).unwrap();
        assert_eq!(none[0].standing, Standing::NotAdded);
        assert_eq!(none[0].text(), "not added yet");
    }
}
