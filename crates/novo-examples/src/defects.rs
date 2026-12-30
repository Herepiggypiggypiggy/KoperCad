//! Planted-defect projects for design reviews (`docs/learning/CURRICULUM.md` KOP-401).
//!
//! `examples/<id>/defects.toml` lists defects planted into a clean example: each has a kind, the
//! edits that plant it (data, applied through the document's commands, so undo and the checks see a
//! normal edit) and the finding the learner should report. [`plant`] builds the flawed project
//! from the clean one. [`grade`] scores a learner's findings against the list: found, missed and
//! false. The clean example, its golden files and its gates are never touched: a defect project
//! is built on demand and never shipped as a second example.

use std::collections::BTreeSet;
use std::fmt;

use novo_core::{
    AnyId, CabinetPlacement, Command, DeviceTag, Document, Endpoint, Project, Record, Value, WireId,
};
use serde::Deserialize;

/// The schema version of `defects.toml`.
pub const SCHEMA: u32 = 1;

/// What kind of mistake a defect is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum DefectKind {
    Calculation,
    Safety,
    Naming,
    Layout,
    Heat,
    Emc,
    Documentation,
}

impl DefectKind {
    pub const ALL: [DefectKind; 7] = [
        DefectKind::Calculation,
        DefectKind::Safety,
        DefectKind::Naming,
        DefectKind::Layout,
        DefectKind::Heat,
        DefectKind::Emc,
        DefectKind::Documentation,
    ];

    pub fn word(self) -> &'static str {
        match self {
            DefectKind::Calculation => "calculation",
            DefectKind::Safety => "safety",
            DefectKind::Naming => "naming",
            DefectKind::Layout => "layout",
            DefectKind::Heat => "heat",
            DefectKind::Emc => "emc",
            DefectKind::Documentation => "documentation",
        }
    }

    pub fn parse(word: &str) -> Option<DefectKind> {
        DefectKind::ALL
            .into_iter()
            .find(|k| k.word().eq_ignore_ascii_case(word.trim()))
    }
}

/// One edit that plants a defect.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(tag = "op", rename_all = "snake_case", deny_unknown_fields)]
pub enum Edit {
    /// Sets the cross-section of every core of a cable.
    CoreMm2 { cable: String, mm2: f64 },
    /// Deletes the wire between two pins, written `<tag>:<pin or terminal>`.
    RemoveWire { from: String, to: String },
    /// Renames a device.
    SetTag { device: String, tag: String },
    /// Sets the description of a device (empty text clears it).
    SetDescription { device: String, text: String },
    /// Sets a property on a device or a cable.
    SetProperty {
        target: String,
        key: String,
        value: toml::Value,
    },
    /// Takes a device off the mounting plate.
    Unplace { device: String },
    /// Draws a wire between two pins, written `<tag>:<pin>` (a jumper across a contact, a
    /// bypass); both pins must be on the same page.
    AddWire { from: String, to: String },
}

/// One planted defect.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Defect {
    /// Short id, unique in the file (`D1`).
    pub id: String,
    pub kind: DefectKind,
    /// The object the learner must name, as it is tagged in the flawed project.
    pub subject: String,
    /// Other objects that are a right answer too (both ends of a missing wire).
    #[serde(default)]
    pub also: Vec<String>,
    /// What is wrong, in a sentence: the finding the learner should report.
    pub finding: String,
    #[serde(default, rename = "edit")]
    pub edits: Vec<Edit>,
}

/// A parsed `defects.toml`.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Defects {
    pub schema: u32,
    /// The registry id of the clean example.
    pub example: String,
    #[serde(default, rename = "defect")]
    pub defects: Vec<Defect>,
}

/// Why a defects file or a planting failed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DefectError(pub String);

impl fmt::Display for DefectError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for DefectError {}

fn err<T>(msg: impl Into<String>) -> Result<T, DefectError> {
    Err(DefectError(msg.into()))
}

impl Defects {
    /// Parses and checks a file: schema, unique ids, a subject and finding on each defect and at
    /// least one edit.
    pub fn parse(text: &str) -> Result<Defects, DefectError> {
        let d: Defects = toml::from_str(text).map_err(|e| DefectError(e.to_string()))?;
        if d.schema != SCHEMA {
            return err(format!("defects schema {} is not readable here", d.schema));
        }
        let mut seen = BTreeSet::new();
        for x in &d.defects {
            if !seen.insert(x.id.as_str()) {
                return err(format!("defect id {} is used twice", x.id));
            }
            if x.subject.trim().is_empty() || x.finding.trim().is_empty() || x.edits.is_empty() {
                return err(format!(
                    "defect {} needs a subject, a finding and an edit",
                    x.id
                ));
            }
        }
        Ok(d)
    }

    /// The defects planted per kind, in the order of [`DefectKind::ALL`], kinds with none left out.
    pub fn count_by_kind(&self) -> Vec<(DefectKind, usize)> {
        DefectKind::ALL
            .into_iter()
            .filter_map(|k| {
                let n = self.defects.iter().filter(|d| d.kind == k).count();
                (n > 0).then_some((k, n))
            })
            .collect()
    }
}

/// The embedded defects of the shipped examples, by example id.
pub fn embedded(id: &str) -> Option<Defects> {
    let text = match id {
        "motor-starter" => include_str!("../../../examples/motor-starter/defects.toml"),
        "pump-station" => include_str!("../../../examples/pump-station/defects.toml"),
        "conveyor-line" => include_str!("../../../examples/conveyor-line/defects.toml"),
        "ventilation-unit" => include_str!("../../../examples/ventilation-unit/defects.toml"),
        _ => return None,
    };
    Some(Defects::parse(text).expect("the embedded defects parse (checked by a test)"))
}

/// The defects file of an example folder (`<dir>/defects.toml`), when it has one. Used for the
/// examples that live outside the program, such as the crane kit's.
pub fn from_folder(dir: &std::path::Path) -> Option<Result<Defects, DefectError>> {
    let text = std::fs::read_to_string(dir.join("defects.toml")).ok()?;
    Some(Defects::parse(&text))
}

/// The ids of the examples that have a defect project.
pub const IDS: [&str; 4] = [
    "motor-starter",
    "pump-station",
    "conveyor-line",
    "ventilation-unit",
];

fn tag_of(text: &str) -> Result<DeviceTag, DefectError> {
    DeviceTag::parse(text).map_err(|e| DefectError(format!("tag {text}: {e}")))
}

fn device_id(p: &Project, text: &str) -> Result<novo_core::DeviceId, DefectError> {
    match p.devices_by_tag(&tag_of(text)?).as_slice() {
        [one] => Ok(*one),
        [] => err(format!("no device {text}")),
        _ => err(format!("more than one device {text}")),
    }
}

/// `<tag>:<pin>` for a wire end: a device pin by its name, a terminal by its name on the strip.
fn end_label(p: &Project, end: &Endpoint) -> Option<String> {
    let Endpoint::Pin { symbol, pin } = end else {
        return None;
    };
    let s = p.symbol(*symbol)?;
    if let Some(t) = s.terminal_of_pin(*pin).and_then(|t| p.terminal(t)) {
        return Some(format!("{}:{}", p.device(t.strip)?.tag, t.name));
    }
    let device = s.device()?;
    Some(format!(
        "{}:{}",
        p.device(device)?.tag,
        s.pins.get(usize::from(*pin))?.name
    ))
}

/// The pin `<tag>:<pin name>` names: the first symbol of the device that has such a pin.
fn pin_of(p: &Project, text: &str) -> Result<Endpoint, DefectError> {
    let Some((tag, pin)) = text.rsplit_once(':') else {
        return err(format!("{text} is not <tag>:<pin>"));
    };
    let device = device_id(p, tag)?;
    for s in p.symbols().filter(|s| s.device() == Some(device)) {
        if let Some(i) = s.pin_index(pin) {
            return Ok(Endpoint::Pin {
                symbol: s.id,
                pin: i,
            });
        }
    }
    err(format!("{tag} has no pin {pin}"))
}

fn norm(s: &str) -> String {
    s.split_whitespace().collect::<String>().to_uppercase()
}

fn wire_between(p: &Project, a: &str, b: &str) -> Result<WireId, DefectError> {
    let (a, b) = (norm(a), norm(b));
    let hits: Vec<WireId> = p
        .wires()
        .filter(|w| {
            let (x, y) = (end_label(p, &w.from), end_label(p, &w.to));
            let (Some(x), Some(y)) = (x, y) else {
                return false;
            };
            let (x, y) = (norm(&x), norm(&y));
            (x == a && y == b) || (x == b && y == a)
        })
        .map(|w| w.id)
        .collect();
    match hits.as_slice() {
        [one] => Ok(*one),
        [] => err(format!("no wire between {a} and {b}")),
        _ => err(format!("more than one wire between {a} and {b}")),
    }
}

fn value(v: &toml::Value) -> Result<Value, DefectError> {
    Ok(match v {
        toml::Value::Boolean(b) => Value::Bool(*b),
        toml::Value::Integer(i) => Value::Int(*i),
        toml::Value::Float(f) => Value::Float(*f),
        toml::Value::String(s) => Value::Text(s.clone()),
        other => return err(format!("a property value cannot be {other}")),
    })
}

fn apply(doc: &mut Document, edit: &Edit) -> Result<(), DefectError> {
    let run = |doc: &mut Document, c: Command| {
        doc.execute(c)
            .map(|_| ())
            .map_err(|e| DefectError(e.to_string()))
    };
    match edit {
        Edit::CoreMm2 { cable, mm2 } => {
            let tag = tag_of(cable)?;
            let Some(mut c) = doc.project().cables().find(|c| c.tag == tag).cloned() else {
                return err(format!("no cable {cable}"));
            };
            for core in c.cores.iter_mut().filter(|core| !core.shield) {
                core.cross_section_mm2 = Some(*mm2);
            }
            // A core's wire states its own size: the wire list shows it, and the app raises a
            // core that is thinner than its wire when it opens the project. Thin both.
            let wires: Vec<_> = c
                .cores
                .iter()
                .filter(|core| !core.shield)
                .filter_map(|core| core.wire.and_then(|w| doc.project().wire(w)).cloned())
                .collect();
            run(
                doc,
                Command::Replace {
                    record: Record::Cable(c),
                },
            )?;
            for mut w in wires {
                w.cross_section_mm2 = Some(*mm2);
                run(
                    doc,
                    Command::Replace {
                        record: Record::Wire(w),
                    },
                )?;
            }
            Ok(())
        }
        Edit::RemoveWire { from, to } => {
            let id = wire_between(doc.project(), from, to)?;
            run(
                doc,
                Command::Remove {
                    id: AnyId::Wire(id),
                },
            )
        }
        Edit::SetTag { device, tag } => {
            let id = device_id(doc.project(), device)?;
            run(
                doc,
                Command::SetTag {
                    device: id,
                    tag: tag_of(tag)?,
                },
            )
        }
        Edit::SetDescription { device, text } => {
            let id = device_id(doc.project(), device)?;
            let mut d = doc.project().device(id).cloned().expect("just found");
            d.description = text.clone();
            run(
                doc,
                Command::Replace {
                    record: Record::Device(d),
                },
            )
        }
        Edit::SetProperty {
            target,
            key,
            value: v,
        } => {
            let tag = tag_of(target)?;
            let id: AnyId = match doc.project().devices_by_tag(&tag).first() {
                Some(d) => AnyId::Device(*d),
                None => match doc.project().cables().find(|c| c.tag == tag) {
                    Some(c) => AnyId::Cable(c.id),
                    None => return err(format!("no device or cable {target}")),
                },
            };
            run(
                doc,
                Command::SetProperty {
                    target: id,
                    key: key.clone(),
                    value: Some(value(v)?),
                },
            )
        }
        Edit::AddWire { from, to } => {
            let a = pin_of(doc.project(), from)?;
            let b = pin_of(doc.project(), to)?;
            doc.transact("Add wire", |tx| tx.connect(a, b).map(|_| ()))
                .map(|_| ())
                .map_err(|e| DefectError(format!("wire {from} to {to}: {e}")))
        }
        Edit::Unplace { device } => {
            let id = device_id(doc.project(), device)?;
            let Some(p) = doc
                .project()
                .all::<CabinetPlacement>()
                .find(|p| p.device == id)
                .map(|p| p.id)
            else {
                return err(format!("{device} is not on a plate, nothing to take off"));
            };
            run(doc, Command::RemovePlacement { placement: p })
        }
    }
}

/// Project property that marks a project with planted defects; [`crate::calc_inputs`] leaves
/// such a project's sizes alone.
pub const PLANTED_PROPERTY: &str = "review_defects_planted";

/// Plants every defect of the file into a project built from the clean example. Stops at the
/// first edit that does not apply, so a defects file that drifted from its example fails loudly.
pub fn plant(doc: &mut Document, defects: &Defects) -> Result<(), DefectError> {
    // The planning values come first, so that no later completion undoes a fault. A build of the
    // shipped examples already ends with them; an add-on example's build does not.
    crate::calc_inputs::complete(doc).map_err(DefectError)?;
    for d in &defects.defects {
        for e in &d.edits {
            apply(doc, e).map_err(|x| DefectError(format!("defect {}: {x}", d.id)))?;
        }
    }
    doc.transact("Mark the planted project", |tx| {
        tx.set_info(|info| {
            info.properties
                .insert(PLANTED_PROPERTY.to_owned(), Value::Bool(true));
        })
    })
    .map_err(|e| DefectError(e.to_string()))?;
    Ok(())
}

/// A finding a learner reports.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Reported {
    /// The device or cable the finding is about: `=A1+CAB-K1`, or just `-K1`.
    pub subject: String,
    /// The kind, when the learner names one; a wrong kind makes the finding false.
    #[serde(default)]
    pub kind: Option<String>,
    #[serde(default)]
    pub text: String,
}

/// A learner's findings file.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Findings {
    #[serde(default, rename = "finding")]
    pub findings: Vec<Reported>,
}

impl Findings {
    pub fn parse(text: &str) -> Result<Findings, DefectError> {
        toml::from_str(text).map_err(|e| DefectError(e.to_string()))
    }
}

/// How a findings list scored against the planted list.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Grade {
    /// Defects found, by id.
    pub found: Vec<String>,
    /// Defects missed, by id, with their kind.
    pub missed: Vec<(String, DefectKind)>,
    /// Positions (from 1) of the findings that match no defect: wrong object, wrong kind or a
    /// repeat of one already counted.
    pub false_findings: Vec<usize>,
}

impl Grade {
    /// Found over planted, in percent, rounded down; 100 when nothing was planted.
    pub fn percent_found(&self) -> u32 {
        let total = self.found.len() + self.missed.len();
        if total == 0 {
            return 100;
        }
        u32::try_from(self.found.len() * 100 / total).unwrap_or(100)
    }

    /// Found percent less 10 for each false finding, never below 0.
    pub fn score(&self) -> u32 {
        let penalty = u32::try_from(self.false_findings.len() * 10).unwrap_or(u32::MAX);
        self.percent_found().saturating_sub(penalty)
    }

    /// Every defect found and nothing false.
    pub fn clean_sweep(&self) -> bool {
        self.missed.is_empty() && self.false_findings.is_empty()
    }
}

/// Whether the learner's name for an object is the planted subject: a full tag matches exactly,
/// a short one (`-K1`, `K1`) matches the product level at the end.
fn same_subject(planted: &str, said: &str) -> bool {
    let (planted, said) = (norm(planted), norm(said));
    if said.is_empty() {
        return false;
    }
    if planted == said {
        return true;
    }
    let short = if said.starts_with(['=', '+', '-']) {
        said
    } else {
        format!("-{said}")
    };
    !short.starts_with(['=', '+']) && planted.ends_with(&short)
}

impl Defect {
    fn accepts(&self, said: &str) -> bool {
        same_subject(&self.subject, said) || self.also.iter().any(|s| same_subject(s, said))
    }
}

/// Scores findings against the planted defects. A finding counts for the first unfound defect
/// whose subject it names (and whose kind it gives, if it gives one), and failing that for the
/// first that lists it under `also`. A further object of a defect already found (not named
/// before) is let through: it neither counts nor costs. Anything else is false.
pub fn grade(defects: &Defects, findings: &Findings) -> Grade {
    let mut found: Vec<&Defect> = Vec::new();
    let mut false_findings = Vec::new();
    // The objects that counted or were let through, to tell a repeat from a knock-on.
    let mut named: Vec<String> = Vec::new();
    for (i, f) in findings.findings.iter().enumerate() {
        let kind = f.kind.as_deref().map(DefectKind::parse);
        let open = |d: &&Defect| {
            !found.iter().any(|x| x.id == d.id)
                && match kind {
                    None => true,
                    Some(Some(k)) => k == d.kind,
                    Some(None) => false,
                }
        };
        let hit = defects
            .defects
            .iter()
            .filter(open)
            .find(|d| same_subject(&d.subject, &f.subject))
            .or_else(|| {
                defects
                    .defects
                    .iter()
                    .filter(open)
                    .find(|d| d.accepts(&f.subject))
            });
        let subject = norm(&f.subject);
        // Another object of a defect already found (the cable and the fuse that protects it)
        // is the same right answer seen from elsewhere: it neither counts nor costs.
        let knock_on = !named.contains(&subject)
            && found
                .iter()
                .any(|d| d.accepts(&f.subject) && kind.is_none_or(|k| k == Some(d.kind)));
        match hit {
            Some(d) => found.push(d),
            None if knock_on => {}
            None => {
                false_findings.push(i + 1);
                continue;
            }
        }
        named.push(subject);
    }
    Grade {
        found: found.iter().map(|d| d.id.clone()).collect(),
        missed: defects
            .defects
            .iter()
            .filter(|d| !found.iter().any(|x| x.id == d.id))
            .map(|d| (d.id.clone(), d.kind))
            .collect(),
        false_findings,
    }
}

#[cfg(test)]
mod tests;
