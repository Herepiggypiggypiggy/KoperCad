//! Lesson drift: what a lesson's solve steps name that the project it opens no longer has.
//!
//! A lesson that starts from a spec-built example (`@example`, `@example:<id>`) or from a
//! `project.json` names devices, pins and pages by their text. When the example changes, a step
//! such as `wire = ["-K1:A1", "-X1:3"]` stops finding its target and the replay only says
//! "no pin `-K1:A1` in the project". This module lists every such name per step
//! ([`references`]) and checks them against a project ([`drift`]), so the report can say which
//! step names which device, and which devices the project has instead ([`Drift::nearby`]).
//!
//! Pure: it reads a [`Lesson`] and a [`Project`]; the app and `kopercad-cli lesson drift` supply
//! the project. Targets the lesson creates itself are not reported: after the first step that
//! may add devices or pages (a `place`, a `feed_row`, a command that is not a view or tool
//! change) only names the lesson does not introduce could be checked, and a name there is
//! indistinguishable from one the lesson is about to draw, so the check stops at that step.

use std::collections::BTreeSet;

use novo_core::Project;

use crate::check::{pins_named, tag_matches};
use crate::lesson::{Lesson, SolveOp};

/// What kind of thing a step names.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Kind {
    /// A device tag such as `-K1` or `=A1+CAB-Q1`.
    Device,
    /// A pin written `tag:pin` such as `-K1:13`.
    Pin,
    /// A page, by name or title.
    Page,
}

impl Kind {
    fn word(self) -> &'static str {
        match self {
            Kind::Device => "device",
            Kind::Pin => "pin",
            Kind::Page => "page",
        }
    }
}

/// One name a step's solve uses.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Reference {
    pub step: String,
    /// The solve op that names it (`wire`, `rename`, `cabinet_place`, ...).
    pub op: &'static str,
    pub kind: Kind,
    pub text: String,
}

/// A name that the project does not have.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Drift {
    pub reference: Reference,
    /// Devices or pages of the project that look like what was meant, best first.
    pub nearby: Vec<String>,
}

impl Drift {
    /// One plain sentence: which step names what, and what the project has instead.
    pub fn sentence(&self, lesson: &str) -> String {
        let r = &self.reference;
        let mut s = format!(
            "lesson `{lesson}`, step `{}`: its `{}` names the {} `{}`, which the project no longer has",
            r.step,
            r.op,
            r.kind.word(),
            r.text
        );
        if !self.nearby.is_empty() {
            s.push_str(&format!(" (it has {})", self.nearby.join(", ")));
        }
        s
    }
}

fn device_of(pin: &str) -> &str {
    pin.rsplit_once(':').map_or(pin, |(tag, _)| tag)
}

/// Whether the op may add devices or pages, so later names cannot be told from ones it adds.
fn may_create(op: &SolveOp) -> bool {
    match op {
        SolveOp::Place(_) | SolveOp::FeedRow(_) | SolveOp::Tee(_) | SolveOp::Cable(_) => true,
        SolveOp::Command(c) => !["view.", "tool.", "nav.", "select."]
            .iter()
            .any(|p| c.command.starts_with(p)),
        _ => false,
    }
}

/// Every device, pin and page the solve ops of `lesson` name, in step order, each up to the first
/// step that may create devices or pages (see the module text).
pub fn references(lesson: &Lesson) -> Vec<Reference> {
    let mut out = Vec::new();
    let mut introduced: BTreeSet<String> = BTreeSet::new();
    for step in &lesson.steps {
        let mut add = |op: &'static str, kind: Kind, text: &str| {
            if !introduced.contains(text) && !introduced.contains(device_of(text)) {
                out.push(Reference {
                    step: step.id.clone(),
                    op,
                    kind,
                    text: text.to_owned(),
                });
            }
        };
        let mut stop = false;
        let mut new_names = Vec::new();
        for op in &step.solve {
            match op {
                SolveOp::Wire(w) => {
                    for p in &w.wire {
                        add("wire", Kind::Pin, p);
                    }
                }
                SolveOp::Tee(t) => {
                    add("tee", Kind::Pin, &t.tee.from);
                    if let Some(onto) = &t.tee.onto {
                        add("tee", Kind::Pin, onto);
                    }
                }
                SolveOp::Cable(c) => {
                    for pair in &c.cable.wires {
                        for p in pair {
                            add("cable", Kind::Pin, p);
                        }
                    }
                }
                SolveOp::Page(p) => add("page", Kind::Page, &p.page),
                SolveOp::Place(p) => add("place", Kind::Page, &p.place.page),
                SolveOp::FeedRow(f) => add("feed_row", Kind::Page, &f.feed_row.page),
                SolveOp::SetPotential(s) => {
                    if let Some(page) = &s.set_potential.page {
                        add("set_potential", Kind::Page, page);
                    }
                }
                SolveOp::SetSafety(_) => {}
                SolveOp::Rename(r) => {
                    // `-X1:7` is one terminal of a strip, not a device.
                    match r.rename.target.rsplit_once(':') {
                        Some((strip, _)) => {
                            add("rename", Kind::Pin, &r.rename.target);
                            new_names.push(format!("{strip}:{}", r.rename.to));
                        }
                        None => add("rename", Kind::Device, &r.rename.target),
                    }
                    new_names.push(r.rename.to.clone());
                }
                SolveOp::Options(o) => {
                    if let Some(tie) = &o.options.tie {
                        add("options.tie", Kind::Device, &tie.device);
                    }
                }
                SolveOp::SetProperty(p) => {
                    add("set_property", Kind::Device, &p.set_property.device);
                }
                SolveOp::SetProjectField(_) => {}
                SolveOp::SetWire(w) => add("set_wire", Kind::Pin, &w.set_wire.at),
                SolveOp::AssignPart(a) => add("assign_part", Kind::Device, &a.assign_part.device),
                SolveOp::LivePole(l) => add("live_pole", Kind::Device, &l.live_pole.device),
                SolveOp::LiveCoil(l) => add("live_coil", Kind::Device, &l.live_coil.device),
                SolveOp::CabinetPlace(c) => {
                    add("cabinet_place", Kind::Device, &c.cabinet_place.device);
                }
                SolveOp::CabinetRotate(c) => add("cabinet_rotate", Kind::Device, &c.cabinet_rotate),
                SolveOp::CabinetRemove(c) => add("cabinet_remove", Kind::Device, &c.cabinet_remove),
                // A device (`-K1`), a pin (`-K1:A1`) or a wire by its ends (`-K1:A1~-X1:3`).
                SolveOp::Select(s) if s.select.starts_with(['-', '=', '+']) => {
                    for part in s.select.split('~') {
                        let kind = if part.contains(':') {
                            Kind::Pin
                        } else {
                            Kind::Device
                        };
                        add("select", kind, part);
                    }
                }
                _ => {}
            }
            if may_create(op) {
                stop = true;
            }
        }
        introduced.extend(new_names);
        if stop {
            break;
        }
    }
    out
}

/// The tags and page names of `project` closest to `text`: the same product letters first, then
/// the same number.
fn nearby(project: &Project, reference: &Reference) -> Vec<String> {
    match reference.kind {
        Kind::Page => project
            .pages_in_order()
            .iter()
            .map(|p| p.name.clone())
            .take(6)
            .collect(),
        Kind::Device | Kind::Pin => {
            let tag = device_of(&reference.text);
            let product = tag.rsplit(['-', '=', '+']).next().unwrap_or(tag);
            let letters: String = product
                .chars()
                .take_while(|c| !c.is_ascii_digit())
                .collect();
            let digits: String = product.chars().filter(char::is_ascii_digit).collect();
            let mut found: Vec<(bool, String)> = project
                .devices()
                .filter_map(|d| {
                    let have = d.tag.to_string();
                    let name = d.tag.product.last()?;
                    let same_letters = !letters.is_empty() && name.starts_with(&letters);
                    let same_digits = !digits.is_empty() && name.ends_with(&digits);
                    (same_letters || same_digits).then_some((same_letters, have))
                })
                .collect();
            found.sort_by(|a, b| b.0.cmp(&a.0).then(a.1.cmp(&b.1)));
            found.dedup();
            found.into_iter().map(|(_, t)| t).take(5).collect()
        }
    }
}

fn exists(project: &Project, reference: &Reference) -> bool {
    match reference.kind {
        Kind::Pin => !pins_named(project, &reference.text).is_empty(),
        Kind::Device => project
            .devices()
            .any(|d| tag_matches(&d.tag, &reference.text)),
        Kind::Page => project
            .pages_in_order()
            .iter()
            .any(|p| p.name == reference.text || p.title == reference.text),
    }
}

/// The names of `lesson` that `project` does not have.
pub fn drift(lesson: &Lesson, project: &Project) -> Vec<Drift> {
    references(lesson)
        .into_iter()
        .filter(|r| !exists(project, r))
        .map(|r| Drift {
            nearby: nearby(project, &r),
            reference: r,
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn lesson(steps: &str) -> Lesson {
        Lesson::parse(&format!(
            "format = 1\nid = \"t\"\nversion = 1\ntitle = \"T\"\nsummary = \"S\"\ntrack = \"start\"\nproject = \"@blank\"\n{steps}"
        ))
        .unwrap()
    }

    #[test]
    fn names_are_listed_per_step_until_the_lesson_starts_drawing() {
        let l = lesson(
            r#"
[[step]]
id = "a"
title = "A"
text = "A"
expect = { command = "x" }
solve = [ { wire = ["-K1:A1", "-X1:3"] }, { page = "Main" } ]

[[step]]
id = "b"
title = "B"
text = "B"
expect = { command = "x" }
solve = [ { place = { symbol = "contactor", page = "Main", x = 1.0, y = 2.0 } } ]

[[step]]
id = "c"
title = "C"
text = "C"
expect = { command = "x" }
solve = [ { rename = { target = "-K9", to = "-K10" } } ]
"#,
        );
        let r = references(&l);
        let texts: Vec<_> = r
            .iter()
            .map(|r| (r.step.as_str(), r.text.as_str()))
            .collect();
        assert_eq!(
            texts,
            [
                ("a", "-K1:A1"),
                ("a", "-X1:3"),
                ("a", "Main"),
                ("b", "Main")
            ]
        );
    }

    #[test]
    fn a_missing_device_is_named_with_its_step_and_what_the_project_has() {
        let l = lesson(
            r#"
[[step]]
id = "wire-it"
title = "A"
text = "A"
expect = { command = "x" }
solve = [ { rename = { target = "-K7", to = "-K8" } } ]
"#,
        );
        let mut doc = novo_core::Document::new(Project::new(""));
        novo_tests::motor_starter(&mut doc).unwrap();
        let found = drift(&l, doc.project());
        assert_eq!(found.len(), 1, "{found:?}");
        let s = found[0].sentence("t");
        assert!(s.contains("step `wire-it`") && s.contains("`-K7`"), "{s}");
        assert!(found[0].nearby.iter().any(|t| t.contains("K")), "{s}");
    }
}
