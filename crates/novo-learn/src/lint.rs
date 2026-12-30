//! The lesson lint (design §7): what CI says about every lesson before a
//! person meets it.
//!
//! The lint is static. It reads the lesson files and the sample projects
//! and compares them with what this build has (the registries). What a
//! person would see when the step opens is confirmed by the replay test in
//! the application, so a target that only appears after an earlier step is
//! a warning here, not an error.

use std::collections::{BTreeMap, BTreeSet};

use novo_core::Project;

use crate::catalog::{Catalog, Entry, Files, ProjectRef};
use crate::check::{Check, Context, Event, Facts, page_matches, pins_named, tag_matches};
use crate::demo::{DemoOp, HoldOp, PressOp};
use crate::lesson::{At, Lesson, SolveOp, Status, Step, Target};
use crate::markup::{self, Span};

/// What this build offers, supplied by the application.
#[derive(Debug, Clone, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Registry {
    /// Every command id the command palette knows.
    pub commands: BTreeSet<String>,
    /// Every anchor id the shell registers.
    pub anchors: BTreeSet<String>,
    /// Every signal name the shell raises (`wheel_opened`, ...).
    pub signals: BTreeSet<String>,
}

impl Registry {
    /// The registry as the JSON file `assets/lessons/registry.json` holds it
    /// (sorted, one entry per line, so a change is a readable diff).
    pub fn to_json(&self) -> String {
        let mut out = String::from("{\n");
        let lists = [
            ("commands", &self.commands),
            ("anchors", &self.anchors),
            ("signals", &self.signals),
        ];
        for (i, (name, set)) in lists.iter().enumerate() {
            out.push_str(&format!("  \"{name}\": [\n"));
            for (j, id) in set.iter().enumerate() {
                let comma = if j + 1 < set.len() { "," } else { "" };
                out.push_str(&format!("    {}{comma}\n", serde_json::json!(id)));
            }
            out.push_str(if i + 1 < lists.len() {
                "  ],\n"
            } else {
                "  ]\n"
            });
        }
        out.push_str("}\n");
        out
    }

    /// Reads the file [`Registry::to_json`] writes.
    pub fn from_json(text: &str) -> Result<Registry, String> {
        serde_json::from_str(text).map_err(|e| e.to_string())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Severity {
    Error,
    Warning,
}

/// One thing the lint found.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Finding {
    pub severity: Severity,
    /// The lesson id, or the file for a lesson that did not parse.
    pub lesson: String,
    pub step: Option<String>,
    pub message: String,
}

impl std::fmt::Display for Finding {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let sev = match self.severity {
            Severity::Error => "error",
            Severity::Warning => "warning",
        };
        match &self.step {
            Some(step) => write!(f, "{sev}: {} / {step}: {}", self.lesson, self.message),
            None => write!(f, "{sev}: {}: {}", self.lesson, self.message),
        }
    }
}

/// The lint's result.
#[derive(Debug, Clone, Default)]
pub struct Report {
    pub findings: Vec<Finding>,
    /// Steps that have no Dutch text yet, for the translation work. A count,
    /// never an error.
    pub missing_nl: usize,
}

impl Report {
    pub fn errors(&self) -> impl Iterator<Item = &Finding> {
        self.findings
            .iter()
            .filter(|f| f.severity == Severity::Error)
    }
}

/// Lints every lesson. `example` is the built-in motor starter, which
/// lessons with `project = "@example"` start from; without it those lessons
/// skip the checks that read the project.
pub fn lint(
    catalog: &Catalog,
    files: &Files,
    registry: &Registry,
    example: Option<&Project>,
) -> Report {
    let mut report = Report::default();
    let mut push = |severity, lesson: &str, step: Option<&str>, message: String| {
        report.findings.push(Finding {
            severity,
            lesson: lesson.to_owned(),
            step: step.map(str::to_owned),
            message,
        });
    };
    for (path, error) in &catalog.rejected {
        push(Severity::Error, path, None, error.to_string());
    }
    for note in &catalog.notes {
        push(Severity::Error, "catalog", None, note.clone());
    }
    for note in path_notes(catalog) {
        push(Severity::Error, "paths", None, note);
    }
    for note in next_loops(catalog) {
        push(Severity::Error, "next", None, note);
    }
    let mut missing_nl = 0;
    let lesson_ids: BTreeSet<&str> = catalog
        .entries
        .iter()
        .map(|e| e.lesson.id.as_str())
        .collect();
    let mut found = Vec::new();
    for entry in &catalog.entries {
        lint_lesson(
            entry,
            catalog,
            files,
            registry,
            example,
            &lesson_ids,
            &mut found,
            &mut missing_nl,
        );
    }
    report.findings.extend(found);
    report.missing_nl = missing_nl;
    report
}

/// A path is a safe reading order: every lesson a lesson `needs` comes
/// earlier in the same path or in a path listed before it, and every listed
/// lesson is in some path (so a path counter can reach "all done").
pub fn path_notes(catalog: &Catalog) -> Vec<String> {
    let mut notes = Vec::new();
    let mut before: BTreeSet<&str> = BTreeSet::new();
    for path in &catalog.paths {
        let mut earlier = before.clone();
        for id in &path.lessons {
            if let Some(entry) = catalog.get(id) {
                for need in &entry.lesson.needs {
                    if !earlier.contains(need.as_str()) {
                        notes.push(format!(
                            "path `{}`: `{id}` needs `{need}`, which the path does not teach before it",
                            path.id
                        ));
                    }
                }
            }
            earlier.insert(id.as_str());
        }
        before.extend(path.lessons.iter().map(String::as_str));
    }
    if !catalog.paths.is_empty() {
        for entry in catalog.visible(false) {
            if !before.contains(entry.lesson.id.as_str()) {
                notes.push(format!(
                    "lesson `{}` is in no learning path",
                    entry.lesson.id
                ));
            }
        }
    }
    notes
}

/// Following `next` from any lesson must end, never come back round: one note
/// per loop, naming its lessons in order.
pub fn next_loops(catalog: &Catalog) -> Vec<String> {
    fn visit<'a>(
        catalog: &'a Catalog,
        id: &'a str,
        trail: &mut Vec<&'a str>,
        done: &mut BTreeSet<&'a str>,
        notes: &mut Vec<String>,
    ) {
        if let Some(at) = trail.iter().position(|seen| *seen == id) {
            let mut round = trail[at..].to_vec();
            round.push(id);
            notes.push(format!(
                "`next` goes round in a loop: {}",
                round.join(" -> ")
            ));
            return;
        }
        if done.contains(id) {
            return;
        }
        trail.push(id);
        if let Some(entry) = catalog.get(id) {
            for next in &entry.lesson.next {
                visit(catalog, next, trail, done, notes);
            }
        }
        trail.pop();
        done.insert(id);
    }
    let mut notes = Vec::new();
    let mut done = BTreeSet::new();
    let mut ids: Vec<&str> = catalog
        .entries
        .iter()
        .map(|e| e.lesson.id.as_str())
        .collect();
    ids.sort_unstable();
    for id in ids {
        visit(catalog, id, &mut Vec::new(), &mut done, &mut notes);
    }
    notes
}

struct Sink<'a> {
    lesson: &'a Lesson,
    out: &'a mut Vec<Finding>,
}

impl Sink<'_> {
    /// An error in a ready lesson; a draft may be ahead of the build.
    fn ahead(&mut self, step: Option<&Step>, message: String) {
        let severity = if self.lesson.status == Status::Ready {
            Severity::Error
        } else {
            Severity::Warning
        };
        self.add(severity, step, message);
    }

    fn error(&mut self, step: Option<&Step>, message: String) {
        self.add(Severity::Error, step, message);
    }

    fn warn(&mut self, step: Option<&Step>, message: String) {
        self.add(Severity::Warning, step, message);
    }

    fn add(&mut self, severity: Severity, step: Option<&Step>, message: String) {
        self.out.push(Finding {
            severity,
            lesson: self.lesson.id.clone(),
            step: step.map(|s| s.id.clone()),
            message,
        });
    }
}

/// What every step of one lesson reads.
struct Cx<'a> {
    catalog: &'a Catalog,
    registry: &'a Registry,
    project: Option<&'a Project>,
    netlist: Option<std::sync::Arc<novo_core::Netlist>>,
    facts: Facts,
}

impl Cx<'_> {
    fn pages_ok(&self, name: &str) -> bool {
        self.project.is_none_or(|p| has_page(p, name))
    }
}

/// A lesson graded on the design checks must show them: the learner cannot fix
/// a warning that the problem list hides (the Tin capstone read "No issues"
/// while its checks gate stayed open).
fn lint_graded_checks(sink: &mut Sink<'_>) {
    if sink.lesson.grade.iter().any(|g| g == "checks") && !sink.lesson.show_problems {
        sink.error(
            None,
            "the lesson grades `checks` but has no `show_problems = true`, so the learner cannot see what to fix".into(),
        );
    }
}

#[allow(clippy::too_many_arguments)]
fn lint_lesson(
    entry: &Entry,
    catalog: &Catalog,
    files: &Files,
    registry: &Registry,
    example: Option<&Project>,
    lesson_ids: &BTreeSet<&str>,
    out: &mut Vec<Finding>,
    missing_nl: &mut usize,
) {
    let lesson = &*entry.lesson;
    let mut sink = Sink { lesson, out };
    if lesson.status != Status::Retired {
        lint_graded_checks(&mut sink);
    }
    if lesson.status == Status::Retired {
        match lesson.replaced_by.as_deref() {
            Some(id) if !lesson_ids.contains(id) => {
                sink.error(None, format!("replaced_by `{id}` is not a lesson"));
            }
            Some(id)
                if catalog
                    .get(id)
                    .is_some_and(|e| e.lesson.status == Status::Retired) =>
            {
                sink.error(None, format!("replaced_by `{id}` is retired too"));
            }
            None => sink.warn(None, "retired without `replaced_by`".to_owned()),
            _ => {}
        }
        if lesson.retired_reason.is_none() {
            sink.warn(None, "retired without `retired_reason`".to_owned());
        }
        return;
    }
    if lesson.replaced_by.is_some() {
        sink.error(
            None,
            "`replaced_by` is only for a retired lesson".to_owned(),
        );
    }
    let project = lint_links(entry, (catalog, files), example, lesson_ids, &mut sink);
    let project = project.as_ref();
    if let (Some(page), Some(project)) = (&lesson.page, project)
        && !has_page(project, page)
    {
        sink.warn(None, format!("page `{page}` is not in the sample project"));
    }

    let facts = Facts {
        tool: "select".into(),
        zoom: 1.0,
        ..Facts::default()
    };
    let netlist = project.map(Project::netlist);
    let cx = Cx {
        catalog,
        registry,
        project,
        netlist,
        facts,
    };
    lint_logs(lesson, project, &mut sink, missing_nl);
    for (i, step) in lesson.steps.iter().enumerate() {
        if step.text_nl.is_none() || step.title_nl.is_none() {
            *missing_nl += 1;
        }
        lint_step(&cx, &mut sink, i, step);
    }
}

/// The logs a lesson attaches, the steps that show them, and the measurements it asks for.
fn lint_logs(
    lesson: &Lesson,
    project: Option<&Project>,
    sink: &mut Sink<'_>,
    missing_nl: &mut usize,
) {
    let mut ids = BTreeSet::new();
    for log in &lesson.logs {
        if log.id.trim().is_empty() || !ids.insert(log.id.as_str()) {
            sink.error(None, format!("log id `{}` is empty or used twice", log.id));
        }
        if !crate::lesson::LOG_KINDS.contains(&log.kind.as_str()) {
            sink.error(
                None,
                format!(
                    "log `{}`: kind `{}` is not one of {}",
                    log.id,
                    log.kind,
                    crate::lesson::LOG_KINDS.join(", ")
                ),
            );
        }
        if log.rows.is_empty() {
            sink.error(None, format!("log `{}` has no rows", log.id));
        }
        if log.title_nl.is_none() {
            *missing_nl += 1;
        }
        let mut keys = BTreeSet::new();
        for (n, row) in log.rows.iter().enumerate() {
            if !keys.insert(row.key(n)) {
                sink.error(
                    None,
                    format!("log `{}`: row id `{}` is used twice", log.id, row.key(n)),
                );
            }
            if !crate::lesson::LOG_LEVELS.contains(&row.level.as_str()) {
                sink.error(
                    None,
                    format!(
                        "log `{}` row {}: level `{}` is not info, warning or fault",
                        log.id,
                        row.key(n),
                        row.level
                    ),
                );
            }
            if row.text_nl.is_none() {
                *missing_nl += 1;
            }
        }
    }
    let log_exists = |id: &str| lesson.logs.iter().find(|l| l.id == id);
    for step in &lesson.steps {
        if let Some(id) = &step.show_log
            && log_exists(id).is_none()
        {
            sink.error(
                Some(step),
                format!("show_log `{id}` is not a [[log]] of this lesson"),
            );
        }
        for u in &step.untidy {
            if !u.dx.is_finite() || !u.dy.is_finite() || (u.dx == 0.0 && u.dy == 0.0) {
                sink.error(
                    Some(step),
                    format!("untidy `{}` needs a finite, non-zero dx or dy", u.device),
                );
            }
        }
        let mut checks = Vec::new();
        if let Some(check) = &step.expect {
            collect_checks(check, &mut checks);
        }
        for check in checks {
            match check {
                Check::LogOpen(id) if log_exists(id).is_none() => sink.error(
                    Some(step),
                    format!("log_open `{id}` is not a [[log]] of this lesson"),
                ),
                Check::LogMarked(m) => match log_exists(&m.log) {
                    None => sink.error(
                        Some(step),
                        format!("log_marked: `{}` is not a [[log]] of this lesson", m.log),
                    ),
                    Some(log) if !log.rows.iter().enumerate().any(|(n, r)| r.key(n) == m.row) => {
                        sink.error(
                            Some(step),
                            format!("log_marked: log `{}` has no row `{}`", m.log, m.row),
                        );
                    }
                    Some(_) => {}
                },
                Check::Measured(m) => {
                    for pin in m.between.iter().chain(m.at.iter()) {
                        if project.is_some_and(|p| pins_named(p, pin).is_empty()) {
                            sink.warn(
                                Some(step),
                                format!("pin `{pin}` is not in the sample project"),
                            );
                        }
                    }
                }
                _ => {}
            }
        }
        for op in &step.solve {
            match op {
                SolveOp::Measure(m) => {
                    if let Some(why) = m.measure.problem() {
                        sink.error(Some(step), why);
                    }
                    for pin in m.measure.between.iter().chain(m.measure.at.iter()) {
                        if project.is_some_and(|p| pins_named(p, pin).is_empty()) {
                            sink.warn(
                                Some(step),
                                format!("pin `{pin}` is not in the sample project"),
                            );
                        }
                    }
                }
                SolveOp::MarkLogRow(m) => {
                    let a = &m.mark_log_row;
                    match log_exists(&a.log) {
                        None => sink.error(
                            Some(step),
                            format!("mark_log_row: `{}` is not a [[log]] of this lesson", a.log),
                        ),
                        Some(log)
                            if !log.rows.iter().enumerate().any(|(n, r)| r.key(n) == a.row) =>
                        {
                            sink.error(
                                Some(step),
                                format!("mark_log_row: log `{}` has no row `{}`", a.log, a.row),
                            );
                        }
                        Some(_) => {}
                    }
                }
                _ => {}
            }
        }
    }
}

/// A check and every check inside an `all`, `any` or `not`.
fn collect_checks<'a>(check: &'a Check, out: &mut Vec<&'a Check>) {
    out.push(check);
    match check {
        Check::All(v) | Check::Any(v) => v.iter().for_each(|c| collect_checks(c, out)),
        Check::Not(c) => collect_checks(c, out),
        _ => {}
    }
}

/// The lesson's track, links and projects; gives back the sample project.
fn lint_links(
    entry: &Entry,
    (catalog, files): (&Catalog, &Files),
    example: Option<&Project>,
    lesson_ids: &BTreeSet<&str>,
    sink: &mut Sink<'_>,
) -> Option<Project> {
    let lesson = &*entry.lesson;
    if !catalog.tracks.iter().any(|t| t.id == lesson.track) {
        sink.error(
            None,
            format!("track `{}` is not in tracks.toml", lesson.track),
        );
    }
    for (what, ids) in [("needs", &lesson.needs), ("next", &lesson.next)] {
        for id in ids {
            if !lesson_ids.contains(id.as_str()) {
                sink.error(None, format!("{what} names `{id}`, which is not a lesson"));
            }
        }
    }
    let project = match &entry.project {
        None => {
            sink.error(
                None,
                format!("project `{}` is not among the files", lesson.project),
            );
            None
        }
        Some(ProjectRef::Example) => example.cloned(),
        // Built by the program from its spec; the replay gate plays it for real.
        Some(ProjectRef::Gallery(_)) => None,
        Some(ProjectRef::Blank) => Some(Project::new("Blank")),
        Some(ProjectRef::File(path)) => match Project::from_json(&files[path]) {
            Ok(p) => Some(p),
            Err(e) => {
                sink.error(None, format!("{path} does not load: {e}"));
                None
            }
        },
    };
    if let Some(finished) = &lesson.finished {
        match &entry.finished {
            None => sink.error(
                None,
                format!("finished `{finished}` is not among the files"),
            ),
            Some(path) => {
                if let Err(e) = Project::from_json(&files[path]) {
                    sink.error(None, format!("{path} does not load: {e}"));
                }
            }
        }
    }
    project
}

/// One step: its texts, targets, check, prediction and replay script.
fn lint_step(cx: &Cx<'_>, sink: &mut Sink<'_>, i: usize, step: &Step) {
    lint_texts(cx, sink, step);
    lint_targets(cx, sink, step);
    lint_expect(cx, sink, i, step);
    lint_predict(sink, step);
    lint_solve(cx, sink, step);
}

fn lint_texts(cx: &Cx<'_>, sink: &mut Sink<'_>, step: &Step) {
    let (catalog, registry) = (cx.catalog, cx.registry);
    let mut texts = vec![step.title.as_str(), step.text.as_str()];
    texts.extend(step.note.iter().map(|n| n.text.as_str()));
    texts.extend(step.how.iter().map(String::as_str));
    texts.extend(step.how_nl.iter().map(String::as_str));
    for text in texts {
        let Ok(spans) = markup::parse_markup(text) else {
            continue;
        };
        lint_spans(&spans, catalog, registry, sink, step);
    }
}

fn lint_targets(cx: &Cx<'_>, sink: &mut Sink<'_>, step: &Step) {
    let (registry, project) = (cx.registry, cx.project);
    let pages_ok = |name: &str| cx.pages_ok(name);
    let mut targets: Vec<&Target> = step.point.iter().collect();
    targets.extend(step.note.iter().map(|n| &n.target));
    for op in &step.demo {
        match op {
            DemoOp::Move(m) => targets.push(&m.to),
            DemoOp::Drag(d) => {
                targets.push(&d.drag.from);
                targets.push(&d.drag.to);
            }
            DemoOp::Press(PressOp { press: id }) | DemoOp::Hold(HoldOp { hold: id, .. })
                if !registry.commands.contains(id) =>
            {
                sink.ahead(Some(step), format!("command `{id}` is not in this build"));
            }
            _ => {}
        }
    }
    for target in targets {
        if let Some(ui) = &target.ui {
            for id in ui.ids() {
                if !registry.anchors.contains(id) {
                    sink.ahead(Some(step), format!("anchor `{id}` is not in this build"));
                }
            }
        }
        if let (Some(at), Some(project)) = (&target.at, project) {
            lint_at(at, project, &pages_ok, sink, step);
        }
        if let Some(area) = &target.area
            && !pages_ok(&area.page)
        {
            sink.warn(
                Some(step),
                format!("page `{}` is not in the sample project", area.page),
            );
        }
    }
}

fn lint_expect(cx: &Cx<'_>, sink: &mut Sink<'_>, i: usize, step: &Step) {
    let (registry, project, netlist, facts) = (cx.registry, cx.project, &cx.netlist, &cx.facts);
    let pages_ok = |name: &str| cx.pages_ok(name);
    if let Some(check) = &step.expect {
        let mut commands = Vec::new();
        check.commands(&mut commands);
        for id in commands {
            if !registry.commands.contains(id) {
                sink.ahead(Some(step), format!("command `{id}` is not in this build"));
            }
            // A lesson that is not about the design checks runs with the problem list
            // silenced (F23-1: the list read "No issues" with a loose breaker placed).
            if matches!(
                id,
                "check.problems" | "check.next_problem" | "check.prev_problem"
            ) && !sink.lesson.show_problems
            {
                sink.error(
                    Some(step),
                    format!("the step waits for `{id}` but the lesson has no `show_problems = true`, so the problem list stays empty"),
                );
            }
        }
        let mut signals = Vec::new();
        check.signals(&mut signals);
        for id in signals {
            if !registry.signals.contains(id) {
                sink.ahead(Some(step), format!("signal `{id}` is not in this build"));
            }
        }
        let mut anchors = Vec::new();
        check.anchors(&mut anchors);
        for id in anchors {
            if !registry.anchors.contains(id) {
                sink.ahead(Some(step), format!("anchor `{id}` is not in this build"));
            }
        }
        if let (Some(project), Some(netlist)) = (project, &netlist) {
            lint_check_targets(check, project, &pages_ok, sink, step);
            let events = BTreeSet::<Event>::new();
            if !check.reads_events()
                && check.eval(&Context {
                    project,
                    netlist,
                    facts,
                    events: &events,
                })
            {
                let message =
                    "the check already holds when the lesson opens, so the step would tick at once"
                        .to_owned();
                if i == 0 {
                    sink.error(Some(step), message);
                } else {
                    sink.warn(Some(step), message);
                }
            }
        }
    } else if step.pause {
        sink.warn(Some(step), "`pause` on a reading step does nothing".into());
    }
}

fn lint_predict(sink: &mut Sink<'_>, step: &Step) {
    if let Some(predict) = &step.predict {
        if predict.options.len() < 2 || predict.answer >= predict.options.len() {
            sink.error(
                Some(step),
                "`predict` needs two or more options and an `answer` that is one of them".into(),
            );
        }
        if !predict.options_nl.is_empty() && predict.options_nl.len() != predict.options.len() {
            sink.warn(
                Some(step),
                "`options_nl` has a different count from `options`".into(),
            );
        }
        if !matches!(
            step.expect,
            Some(Check::Predicted(true) | Check::PredictedRight(true))
        ) {
            sink.error(
                Some(step),
                "a `predict` step is ticked by `expect = { predicted = true }`".into(),
            );
        }
    }
    for op in &step.solve {
        if let SolveOp::Choose(c) = op
            && step
                .predict
                .as_ref()
                .is_none_or(|p| c.choose >= p.options.len())
        {
            sink.error(
                Some(step),
                "`choose` needs a `predict` step and one of its options".into(),
            );
        }
    }
    if step.manual.is_some() && !step.solve.is_empty() {
        sink.error(
            Some(step),
            "`manual` and `solve` together: a step is scripted or marked manual, not both".into(),
        );
    } else if step.expect.is_some() && step.solve.is_empty() && step.manual.is_none() {
        sink.warn(
            Some(step),
            "no `solve` and no `manual = \"why\"`: the replay cannot check this step".into(),
        );
    }
}

fn lint_solve(cx: &Cx<'_>, sink: &mut Sink<'_>, step: &Step) {
    for fault in &step.plant {
        if let Some(why) = fault.problem() {
            sink.error(Some(step), why);
        } else if let Some(device) = &fault.device
            && cx
                .project
                .is_some_and(|p| !p.devices().any(|d| tag_matches(&d.tag, device)))
        {
            sink.warn(
                Some(step),
                format!("device `{device}` is not in the sample project"),
            );
        }
    }
    let (registry, project) = (cx.registry, cx.project);
    let pages_ok = |name: &str| cx.pages_ok(name);
    for op in &step.solve {
        match op {
            SolveOp::Command(c) if !registry.commands.contains(&c.command) => {
                sink.ahead(
                    Some(step),
                    format!("command `{}` is not in this build", c.command),
                );
            }
            SolveOp::UiClick(u) if !registry.anchors.contains(&u.ui_click) => {
                sink.ahead(
                    Some(step),
                    format!("anchor `{}` is not in this build", u.ui_click),
                );
            }
            SolveOp::ListRow(l) if !registry.anchors.contains(&l.list_row.list) => {
                sink.ahead(
                    Some(step),
                    format!("anchor `{}` is not in this build", l.list_row.list),
                );
            }
            SolveOp::Tee(t) => {
                for pin in std::iter::once(&t.tee.from).chain(&t.tee.onto) {
                    if project.is_some_and(|p| pins_named(p, pin).is_empty()) {
                        sink.warn(
                            Some(step),
                            format!("pin `{pin}` is not in the sample project"),
                        );
                    }
                }
            }
            SolveOp::Place(pl) => {
                if let Some(parent) = &pl.place.parent
                    && project.is_some_and(|p| !p.devices().any(|d| tag_matches(&d.tag, parent)))
                {
                    sink.warn(
                        Some(step),
                        format!("device `{parent}` is not in the sample project at the start"),
                    );
                }
                if !pages_ok(&pl.place.page) {
                    sink.warn(
                        Some(step),
                        format!("page `{}` is not in the sample project", pl.place.page),
                    );
                }
            }
            SolveOp::FeedRow(f) if !pages_ok(&f.feed_row.page) => {
                sink.warn(
                    Some(step),
                    format!("page `{}` is not in the sample project", f.feed_row.page),
                );
            }
            SolveOp::Wire(w) => {
                for pin in &w.wire {
                    if project.is_some_and(|p| pins_named(p, pin).is_empty()) {
                        sink.warn(
                            Some(step),
                            format!("pin `{pin}` is not in the sample project"),
                        );
                    }
                }
            }
            SolveOp::Select(s) if s.select.contains('~') || s.select.starts_with("feed:") => {
                for pin in s.select.split('~') {
                    if project.is_some_and(|p| pins_named(p, pin.trim()).is_empty()) {
                        sink.warn(
                            Some(step),
                            format!("pin `{}` is not in the sample project", pin.trim()),
                        );
                    }
                }
            }
            SolveOp::Select(s) => {
                if project.is_some_and(|p| !p.devices().any(|d| tag_matches(&d.tag, &s.select))) {
                    sink.warn(
                        Some(step),
                        format!("device `{}` is not in the sample project", s.select),
                    );
                }
            }
            SolveOp::SetProperty(p) => {
                let a = &p.set_property;
                if a.name.trim().is_empty() {
                    sink.error(Some(step), "set_property needs a property name".to_owned());
                }
                if project.is_some_and(|p| !p.devices().any(|d| tag_matches(&d.tag, &a.device))) {
                    sink.warn(
                        Some(step),
                        format!("device `{}` is not in the sample project", a.device),
                    );
                }
            }
            SolveOp::SetProjectField(f) => {
                let a = &f.set_project_field;
                let readable_only =
                    crate::lesson::READ_ONLY_PROJECT_FIELDS.contains(&a.name.as_str());
                if !crate::lesson::PROJECT_FIELDS.contains(&a.name.as_str()) || readable_only {
                    let settable = crate::lesson::PROJECT_FIELDS
                        .iter()
                        .filter(|f| !crate::lesson::READ_ONLY_PROJECT_FIELDS.contains(f))
                        .copied()
                        .collect::<Vec<_>>()
                        .join(", ");
                    let why = if readable_only {
                        "a project_field check can read it but a solve op cannot set it"
                    } else {
                        "it is not a project field"
                    };
                    sink.error(
                        Some(step),
                        format!(
                            "`{}` is not a project field a solve can set ({why}); the fields it can set are {settable}",
                            a.name
                        ),
                    );
                }
            }
            SolveOp::SetWire(w) => {
                let a = &w.set_wire;
                if a.fields().is_empty() {
                    sink.error(
                        Some(step),
                        "set_wire needs at least one of length, section, load, method, insulation, grouped"
                            .to_owned(),
                    );
                }
                if project.is_some_and(|p| pins_named(p, &a.at).is_empty()) {
                    sink.warn(
                        Some(step),
                        format!("pin `{}` is not in the sample project", a.at),
                    );
                }
            }
            SolveOp::Fault(f) => {
                if let Some(why) = f.fault.problem() {
                    sink.error(Some(step), why);
                }
            }
            SolveOp::Page(p) if !pages_ok(&p.page) => {
                sink.warn(
                    Some(step),
                    format!("page `{}` is not in the sample project", p.page),
                );
            }
            _ => {}
        }
    }
}

fn lint_spans(
    spans: &[Span],
    catalog: &Catalog,
    registry: &Registry,
    sink: &mut Sink<'_>,
    step: &Step,
) {
    for (kind, value) in markup::references(spans) {
        match kind {
            "key" if !registry.commands.contains(value) => {
                sink.ahead(
                    Some(step),
                    format!("{{key:{value}}}: command is not in this build"),
                );
            }
            "ui" if !registry.anchors.contains(value) => {
                sink.ahead(
                    Some(step),
                    format!("{{ui:{value}}}: anchor is not in this build"),
                );
            }
            "tip" if !catalog.glossary.contains_key(value) => {
                sink.error(
                    Some(step),
                    format!("{{tip:{value}}}: no such term in glossary.toml"),
                );
            }
            _ => {}
        }
    }
}

fn has_page(project: &Project, name: &str) -> bool {
    project.pages().any(|p| page_matches(project, p.id, name))
}

fn lint_at(
    at: &At,
    project: &Project,
    pages_ok: &dyn Fn(&str) -> bool,
    sink: &mut Sink<'_>,
    step: &Step,
) {
    if let Some(device) = &at.device {
        let exists = project.devices().any(|d| tag_matches(&d.tag, device));
        if !exists {
            sink.warn(
                Some(step),
                format!("device `{device}` is not in the sample project at the start"),
            );
        } else if let Some(pin) = &at.pin
            && pins_named(project, &format!("{device}:{pin}")).is_empty()
        {
            sink.warn(
                Some(step),
                format!("pin `{device}:{pin}` is not in the sample project"),
            );
        }
    }
    if let Some(page) = &at.page
        && !pages_ok(page)
    {
        sink.warn(
            Some(step),
            format!("page `{page}` is not in the sample project"),
        );
    }
    if let Some(wire) = &at.wire {
        for pin in wire {
            if pins_named(project, pin).is_empty() {
                sink.warn(
                    Some(step),
                    format!("pin `{pin}` is not in the sample project"),
                );
            }
        }
    }
}

/// Pins and pages a check names must exist at the start; a device or cable
/// the check asks the person to create is of course not there yet.
fn lint_check_targets(
    check: &Check,
    project: &Project,
    pages_ok: &dyn Fn(&str) -> bool,
    sink: &mut Sink<'_>,
    step: &Step,
) {
    match check {
        Check::Wire(w) => {
            for pin in [&w.from, &w.to] {
                if pins_named(project, pin).is_empty() {
                    sink.warn(
                        Some(step),
                        format!("pin `{pin}` is not in the sample project at the start"),
                    );
                }
            }
        }
        Check::WireField(f) if pins_named(project, &f.at).is_empty() => {
            sink.warn(
                Some(step),
                format!("pin `{}` is not in the sample project at the start", f.at),
            );
        }
        Check::Page(name) if !pages_ok(name) => {
            sink.warn(
                Some(step),
                format!("page `{name}` is not in the sample project"),
            );
        }
        Check::All(v) | Check::Any(v) => {
            v.iter()
                .for_each(|c| lint_check_targets(c, project, pages_ok, sink, step));
        }
        Check::Not(c) => lint_check_targets(c, project, pages_ok, sink, step),
        _ => {}
    }
}

/// A bold phrase in step text that looks like the name of a control
/// (a button, a menu, a panel) written as plain text.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct UiName {
    pub lesson: String,
    pub step: String,
    pub phrase: String,
    /// The anchor whose name this is, when the phrase is a registered one.
    pub anchor: Option<String>,
}

/// Names a step writes as plain bold text that the program should supply:
/// the phrase is the name of a registered anchor (`labels`), a menu path
/// (`File > Export`), or sits next to a word that makes it a control
/// ("click **Apply**", "the **Reports** tab"). Typed values, tags and key
/// names are not control names. A step shows a control with `{ui:id}`, so its
/// name is always the one on screen and the highlight can point at it.
pub fn ui_names(lesson: &Lesson, labels: &[(&str, &str)]) -> Vec<UiName> {
    let mut found = Vec::new();
    for step in &lesson.steps {
        let mut texts = vec![step.title.as_str(), step.text.as_str()];
        texts.extend(step.note.iter().map(|n| n.text.as_str()));
        texts.extend(step.how.iter().map(String::as_str));
        for text in texts {
            let Ok(spans) = markup::parse_markup(text) else {
                continue;
            };
            for (i, span) in spans.iter().enumerate() {
                let Span::Bold(phrase) = span else { continue };
                let before = match i.checked_sub(1).and_then(|j| spans.get(j)) {
                    Some(Span::Text(t)) => t.to_lowercase(),
                    _ => String::new(),
                };
                let after = match spans.get(i + 1) {
                    Some(Span::Text(t)) => t.to_lowercase(),
                    _ => String::new(),
                };
                let anchor = labels
                    .iter()
                    .find(|(_, label)| label.eq_ignore_ascii_case(phrase))
                    .map(|(id, _)| (*id).to_owned());
                if anchor.is_some() || looks_like_control(phrase, &before, &after) {
                    found.push(UiName {
                        lesson: lesson.id.clone(),
                        step: step.id.clone(),
                        phrase: phrase.clone(),
                        anchor,
                    });
                }
            }
        }
    }
    found.sort();
    found.dedup();
    found
}

fn looks_like_control(phrase: &str, before: &str, after: &str) -> bool {
    const KEYS: [&str; 14] = [
        "enter",
        "esc",
        "escape",
        "shift",
        "ctrl",
        "alt",
        "tab",
        "space",
        "delete",
        "backspace",
        "home",
        "end",
        "f2",
        "f1",
    ];
    const VERBS: [&str; 8] = [
        "click", "choose", "press", "tap", "open", "use", "pick", "select",
    ];
    const NOUNS: [&str; 14] = [
        "button", "menu", "tab", "window", "panel", "dialog", "drawer", "card", "badge", "list",
        "pill", "chip", "field", "box",
    ];
    let first = phrase.chars().next();
    if !first.is_some_and(|c| c.is_uppercase()) {
        return false;
    }
    if phrase.contains('>') {
        return true;
    }
    let lower = phrase.to_lowercase();
    let tag_like = phrase.chars().count() <= 3 && phrase.chars().all(|c| !c.is_lowercase());
    if KEYS.contains(&lower.as_str()) || tag_like {
        return false;
    }
    let last_word = |t: &str, n: usize| -> Vec<String> {
        t.split(|c: char| !c.is_alphanumeric() && c != '-')
            .filter(|w| !w.is_empty())
            .rev()
            .take(n)
            .map(str::to_owned)
            .collect()
    };
    let words_before = last_word(before, 2);
    let verb_before = words_before.iter().any(|w| {
        VERBS.contains(&w.as_str()) || w == "on" && words_before.iter().any(|v| v == "click")
    }) && before.trim_end().len()
        == before.trim_end().trim_end_matches(['.', ',']).len();
    let noun_after = after
        .split_whitespace()
        .next()
        .is_some_and(|w| NOUNS.contains(&w.trim_matches(|c: char| !c.is_alphabetic())));
    let noun_before = words_before
        .first()
        .is_some_and(|w| NOUNS.contains(&w.as_str()));
    verb_before || noun_after || noun_before
}

/// A one-line summary per severity, for a test's failure message.
pub fn summary(report: &Report) -> String {
    let mut by: BTreeMap<&str, usize> = BTreeMap::new();
    for f in &report.findings {
        *by.entry(match f.severity {
            Severity::Error => "errors",
            Severity::Warning => "warnings",
        })
        .or_default() += 1;
    }
    format!(
        "{} errors, {} warnings, {} steps without Dutch text",
        by.get("errors").unwrap_or(&0),
        by.get("warnings").unwrap_or(&0),
        report.missing_nl
    )
}

#[cfg(test)]
mod tests {
    use novo_core::Document;

    use super::*;

    fn registry() -> Registry {
        Registry {
            commands: ["tool.connect", "edit.duplicate", "wire.mode", "edit.escape"]
                .map(String::from)
                .into(),
            anchors: ["dock.connect", "dock.wire_mode"].map(String::from).into(),
            signals: ["wheel_opened", "proposal_next"].map(String::from).into(),
        }
    }

    fn example() -> Project {
        let mut doc = Document::new(Project::new("T"));
        novo_tests::motor_starter(&mut doc).unwrap();
        doc.project().clone()
    }

    fn lesson_toml(extra_top: &str, steps: &str) -> String {
        format!(
            "format = 1\nid = \"demo\"\nversion = 1\ntitle = \"Demo\"\nsummary = \"s\"\ntrack = \"draw\"\nproject = \"@example\"\n{extra_top}\n{steps}"
        )
    }

    fn run(toml: &str, example: &Project) -> Report {
        let mut files = Files::new();
        files.insert(
            "tracks.toml".into(),
            "[[track]]\nid = \"draw\"\ntitle = \"Drawing\"\n".into(),
        );
        files.insert(
            "glossary.toml".into(),
            "[term.pin]\ntext = \"A connection point.\"\n".into(),
        );
        files.insert("demo/lesson.toml".into(), toml.to_owned());
        let catalog = Catalog::from_files(&files);
        lint(&catalog, &files, &registry(), Some(example))
    }

    const GOOD_STEPS: &str = r#"
[[step]]
id = "tool"
title = "Tool"
text = "Press {key:tool.connect}, a {tip:pin} awaits. Or {ui:dock.connect}."
point = { ui = "dock.connect" }
expect = { command = "tool.connect" }
solve = [ { command = "tool.connect" } ]

[[step]]
id = "dup"
title = "Duplicate"
text = "Select **-K1**."
point = { at = { device = "-K1", pin = "A1" } }
expect = { count = { kind = "device", at_least = 99 } }
manual = "the fixture has no such device"
"#;

    #[test]
    fn a_good_lesson_is_clean() {
        let report = run(&lesson_toml("", GOOD_STEPS), &example());
        assert!(report.findings.is_empty(), "{:#?}", report.findings);
        assert_eq!(report.missing_nl, 2);
    }

    #[test]
    fn a_next_that_comes_back_round_is_an_error() {
        let report = run(&lesson_toml("next = [\"demo\"]", GOOD_STEPS), &example());
        let found = messages(&report);
        assert!(
            found
                .iter()
                .any(|m| m.starts_with("error") && m.contains("demo -> demo")),
            "{found:?}"
        );
    }

    fn messages(report: &Report) -> Vec<String> {
        report.findings.iter().map(Finding::to_string).collect()
    }

    #[test]
    fn a_lesson_graded_on_checks_needs_show_problems() {
        let graded = "kind = \"capstone\"\ngrade = [\"checks\"]";
        let shut = messages(&run(&lesson_toml(graded, GOOD_STEPS), &example()));
        assert!(
            shut.iter()
                .any(|m| m.starts_with("error") && m.contains("grades `checks`")),
            "{shut:?}"
        );
        let open = messages(&run(
            &lesson_toml(&format!("{graded}\nshow_problems = true"), GOOD_STEPS),
            &example(),
        ));
        assert!(
            !open.iter().any(|m| m.contains("grades `checks`")),
            "{open:?}"
        );
    }

    #[test]
    fn a_step_that_waits_for_the_problem_list_needs_show_problems() {
        let steps = GOOD_STEPS.replace(
            "command = \"tool.connect\" }\nsolve",
            "command = \"check.problems\" }\nsolve",
        );
        let shut = messages(&run(&lesson_toml("", &steps), &example()));
        assert!(
            shut.iter()
                .any(|m| m.starts_with("error") && m.contains("show_problems")),
            "{shut:?}"
        );
        let open = messages(&run(
            &lesson_toml("show_problems = true", &steps),
            &example(),
        ));
        assert!(
            !open.iter().any(|m| m.contains("show_problems")),
            "{open:?}"
        );
    }

    #[test]
    fn an_untidy_nudge_needs_an_offset() {
        let with = |u: &str| {
            let steps = GOOD_STEPS.replace(
                "command = \"tool.connect\" }\nsolve",
                &format!("command = \"tool.connect\" }}\nuntidy = [ {u} ]\nsolve"),
            );
            messages(&run(&lesson_toml("", &steps), &example()))
        };
        assert!(
            with("{ device = \"-K1\" }")
                .iter()
                .any(|m| m.starts_with("error") && m.contains("untidy")),
        );
        assert!(
            !with("{ device = \"-K1\", dx = 1.3 }")
                .iter()
                .any(|m| m.contains("untidy")),
        );
    }

    #[test]
    fn unknown_things_are_errors_in_a_ready_lesson_and_warnings_in_a_draft() {
        let steps = GOOD_STEPS
            .replace("{key:tool.connect}", "{key:tool.nope}")
            .replace("dock.connect\" }", "dock.gone\" }")
            .replace("{tip:pin}", "{tip:nothing}");
        let ready = run(&lesson_toml("", &steps), &example());
        let m = messages(&ready);
        assert!(
            m.iter()
                .any(|s| s.starts_with("error") && s.contains("tool.nope")),
            "{m:?}"
        );
        assert!(
            m.iter()
                .any(|s| s.starts_with("error") && s.contains("dock.gone")),
            "{m:?}"
        );
        assert!(
            m.iter()
                .any(|s| s.starts_with("error") && s.contains("nothing")),
            "{m:?}"
        );
        let draft = run(&lesson_toml("status = \"draft\"", &steps), &example());
        let m = messages(&draft);
        assert!(
            m.iter()
                .any(|s| s.starts_with("warning") && s.contains("tool.nope")),
            "{m:?}"
        );
        // A missing glossary term is a mistake whatever the status.
        assert!(
            m.iter()
                .any(|s| s.starts_with("error") && s.contains("nothing")),
            "{m:?}"
        );
    }

    #[test]
    fn a_first_step_that_already_holds_is_an_error() {
        let steps = r#"
[[step]]
id = "tool"
title = "Tool"
text = "Pick the select tool."
expect = { tool = "select" }
"#;
        let report = run(&lesson_toml("", steps), &example());
        assert_eq!(report.errors().count(), 1, "{:?}", messages(&report));
        // An event check never holds at the start.
        let steps = steps.replace("{ tool = \"select\" }", "{ command = \"edit.escape\" }");
        let steps = format!("{steps}solve = [ {{ command = \"edit.escape\" }} ]\n");
        assert!(
            run(&lesson_toml("", &steps), &example())
                .findings
                .is_empty()
        );
    }

    #[test]
    fn a_state_check_the_sample_project_already_satisfies_is_caught() {
        let steps = r#"
[[step]]
id = "wire"
title = "Wire"
text = "Join them."
expect = { wire = { from = "-F1:2", to = "-K1:1" } }
"#;
        let report = run(&lesson_toml("", steps), &example());
        assert!(
            messages(&report)
                .iter()
                .any(|s| s.starts_with("error") && s.contains("tick at once")),
            "{:?}",
            messages(&report)
        );
    }

    #[test]
    fn targets_that_are_not_in_the_project_are_warnings() {
        let steps = GOOD_STEPS.replace("\"-K1\"", "\"-Q9\"");
        let report = run(&lesson_toml("page = \"Nowhere\"", &steps), &example());
        let m = messages(&report);
        assert_eq!(report.errors().count(), 0, "{m:?}");
        assert!(m.iter().any(|s| s.contains("-Q9")), "{m:?}");
        assert!(m.iter().any(|s| s.contains("Nowhere")), "{m:?}");
    }

    #[test]
    fn broken_references_between_lessons_and_files() {
        let report = run(
            &lesson_toml("needs = [\"ghost\"]\nnext = [\"demo\"]", GOOD_STEPS)
                .replace("track = \"draw\"", "track = \"nope\""),
            &example(),
        );
        let m = messages(&report);
        assert!(m.iter().any(|s| s.contains("tracks.toml")), "{m:?}");
        assert!(m.iter().any(|s| s.contains("ghost")), "{m:?}");
        assert!(!m.iter().any(|s| s.contains("`demo`")), "{m:?}");
        let report = run(
            &lesson_toml("", GOOD_STEPS).replace("@example", "gone.json"),
            &example(),
        );
        assert!(messages(&report).iter().any(|s| s.contains("gone.json")));
    }

    #[test]
    fn signals_and_finished_files_are_checked() {
        let steps = r#"
[[step]]
id = "wheel"
title = "Wheel"
text = "Hold Q."
expect = { signal = "wheel_opened" }
[[step]]
id = "tab"
title = "Tab"
text = "Press Tab."
expect = { signal = "proposal_nxt" }
"#;
        let report = run(
            &lesson_toml("finished = \"finished.json\"", steps),
            &example(),
        );
        let m = messages(&report);
        assert!(m.iter().any(|s| s.contains("proposal_nxt")), "{m:?}");
        assert!(!m.iter().any(|s| s.contains("wheel_opened")), "{m:?}");
        assert!(m.iter().any(|s| s.contains("finished.json")), "{m:?}");
    }

    #[test]
    fn a_rejected_lesson_is_reported_with_its_file() {
        let report = run("format = 1\nid = \"demo\"", &example());
        assert_eq!(report.errors().count(), 1);
        assert!(messages(&report)[0].contains("demo/lesson.toml"));
        assert!(summary(&report).contains("1 errors"));
    }

    #[test]
    fn ui_names_finds_controls_written_as_bold_text() {
        let toml = lesson_toml(
            "",
            "[[step]]\nid = \"a\"\ntitle = \"Go\"\ntext = \"\"\"\nClick **Add rail**, then the **Reports** tab. Type **mcb** and press **Enter** on **-K1** or **L1**.\nOpen **File > Export > Export PDF**. The **Apply** button is next to **Place all**.\n\"\"\"\n",
        );
        let lesson = crate::Lesson::parse(&toml).expect("parses");
        let labels = [("cabinet.place_all", "Place all")];
        let found = ui_names(&lesson, &labels);
        let phrases: Vec<&str> = found.iter().map(|f| f.phrase.as_str()).collect();
        assert_eq!(
            phrases,
            [
                "Add rail",
                "Apply",
                "File > Export > Export PDF",
                "Place all",
                "Reports"
            ]
        );
        let anchored: Vec<_> = found.iter().filter_map(|f| f.anchor.as_deref()).collect();
        assert_eq!(anchored, ["cabinet.place_all"]);
    }

    #[test]
    fn a_step_is_scripted_or_marked_manual() {
        let steps = "[[step]]\nid = \"a\"\ntitle = \"A\"\ntext = \"t\"\nexpect = { command = \"tool.connect\" }\n\n\
                     [[step]]\nid = \"b\"\ntitle = \"B\"\ntext = \"t\"\nexpect = { command = \"tool.connect\" }\nmanual = \"a file dialog\"\n\n\
                     [[step]]\nid = \"c\"\ntitle = \"C\"\ntext = \"t\"\nexpect = { command = \"tool.connect\" }\nmanual = \"x\"\nsolve = [ { command = \"tool.connect\" } ]\n";
        let report = run(&lesson_toml("", steps), &example());
        let on = |step: &str, severity: Severity| {
            report
                .findings
                .iter()
                .any(|f| f.step.as_deref() == Some(step) && f.severity == severity)
        };
        assert!(on("a", Severity::Warning));
        assert!(
            !report
                .findings
                .iter()
                .any(|f| f.step.as_deref() == Some("b") && f.message.contains("manual"))
        );
        assert!(on("c", Severity::Error));
    }

    #[test]
    fn logs_and_measurements_are_checked_against_what_exists() {
        let steps = r#"
[[log]]
id = "faults"
title = "Fault history"
kind = "faults"
  [[log.row]]
  id = "r1"
  time = "10:01"
  source = "-K1"
  code = "F12"
  text = "Overload"

[[step]]
id = "look"
title = "Look"
text = "Read the log."
show_log = "faults"
expect = { log_marked = { log = "faults", row = "r1" } }
solve = [ { mark_log_row = { log = "faults", row = "r1" } } ]

[[step]]
id = "meas"
title = "Measure"
text = "Measure."
expect = { measured = { kind = "voltage", between = ["-K1:A1", "-K1:A2"] } }
solve = [ { measure = { kind = "voltage", between = ["-K1:A1", "-K1:A2"] } } ]
"#;
        let good = run(&lesson_toml("", steps), &example());
        assert_eq!(good.errors().count(), 0, "{:?}", messages(&good));
        for (from, to, word) in [
            ("show_log = \"faults\"", "show_log = \"nope\"", "nope"),
            ("row = \"r1\" } }\nsolve", "row = \"zz\" } }\nsolve", "zz"),
        ] {
            let report = run(&lesson_toml("", &steps.replace(from, to)), &example());
            let m = messages(&report);
            assert!(m.iter().any(|s| s.contains(word)), "{word}: {m:?}");
            assert!(report.errors().count() >= 1, "{m:?}");
        }
        let report = run(
            &lesson_toml("", &steps.replace("\"voltage\"", "\"volts\"")),
            &example(),
        );
        assert!(report.errors().count() >= 1, "{:?}", messages(&report));
    }
}
