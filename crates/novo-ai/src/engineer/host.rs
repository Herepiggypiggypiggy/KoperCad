//! The tool host of a co-engineer turn, and committing its change set.

use super::actions::{self, Env};
use super::verify::{self, CheckDelta, Diff, Line};
use crate::consent::DataScope;
use crate::tools::{EditAction, Proposal, Snapshot, SnapshotHost, ToolHost, ToolReply};
use novo_core::{ChangeSet, Document, ModelError, Project};
use novo_parts::MacroFile;
use novo_symbols::Library;
use serde_json::{Value, json};
use std::sync::OnceLock;

/// Most edits in one change set, so a confused loop cannot rewrite a project.
pub const MAX_STEPS: usize = 120;
/// Edits one `propose_batch` call may carry.
const BATCH_MAX: usize = 12;

/// One edit in a change set.
#[derive(Clone, Debug, PartialEq)]
pub struct Step {
    pub action: String,
    pub args: Value,
    /// One line the person reads, written by the program.
    pub summary: String,
    /// What the step replaces, for the card only (never sent to the model).
    pub note: Option<String>,
}

/// An item of the plan Claude shows while it works.
#[derive(Clone, Debug, PartialEq)]
pub struct PlanItem {
    pub title: String,
    /// `todo`, `doing`, `done` or `skipped`.
    pub status: String,
}

/// A question for the person; Claude stops until they answer.
#[derive(Clone, Debug, PartialEq)]
pub struct Question {
    pub text: String,
    pub options: Vec<String>,
}

/// What the program can place: the symbol library and the macros.
pub struct Resources {
    pub library: &'static Library,
    pub macros: Vec<MacroFile>,
    /// The part picker's catalog (starter parts plus the person's own).
    pub catalog: novo_parts::Catalog,
}

pub fn library() -> &'static Library {
    static LIBRARY: OnceLock<Library> = OnceLock::new();
    LIBRARY.get_or_init(|| Library::builtin().expect("the built-in symbol library loads"))
}

/// The macros that ship with the program.
pub fn starter_macros() -> Vec<MacroFile> {
    static MACROS: OnceLock<Vec<MacroFile>> = OnceLock::new();
    MACROS
        .get_or_init(|| {
            novo_parts::starter_macros()
                .into_iter()
                .map(|(_, f)| f)
                .collect()
        })
        .clone()
}

impl Resources {
    /// The built-in symbols and the starter macros, plus `extra` macros
    /// (the person's own, read by the app).
    pub fn new(extra: Vec<MacroFile>) -> Self {
        let mut macros = starter_macros();
        for m in extra {
            if !macros.iter().any(|x| x.name.eq_ignore_ascii_case(&m.name)) {
                macros.push(m);
            }
        }
        let catalog =
            novo_parts::Catalog::load_default().unwrap_or_else(|_| novo_parts::Catalog::starter());
        Resources {
            library: library(),
            macros,
            catalog,
        }
    }

    /// Uses `catalog` instead of the default one (the app's open catalog, tests).
    pub fn with_catalog(mut self, catalog: novo_parts::Catalog) -> Self {
        self.catalog = catalog;
        self
    }

    pub fn env(&self) -> Env<'_> {
        Env {
            library: self.library,
            macros: &self.macros,
            catalog: &self.catalog,
        }
    }
}

/// How a turn's change set ended up, for the card and for evaluation.
#[derive(Clone, Debug, PartialEq)]
pub struct ChangeSetOutcome {
    /// Every step, carried-over ones first.
    pub steps: Vec<Step>,
    pub diff: Diff,
    pub checks: CheckDelta,
    /// Carried-over steps that no longer fit the project and were dropped.
    pub dropped: Vec<String>,
    pub plan: Vec<PlanItem>,
    pub question: Option<Question>,
    /// Whether `run_checks` was called after the last edit.
    pub verified: bool,
    pub tool_calls: Vec<String>,
}

type SnapshotFn = Box<dyn Fn(&Project) -> Snapshot + Send>;

pub struct EngineerHost {
    reads: SnapshotHost,
    snapshot_of: SnapshotFn,
    scope: DataScope,
    resources: Resources,
    base: Project,
    draft: Project,
    before: Vec<Line>,
    /// The design checks as of the last step (what the next step's answer compares with).
    last_checks: Vec<Line>,
    steps: Vec<Step>,
    carried: usize,
    dropped: Vec<String>,
    plan: Vec<PlanItem>,
    question: Option<Question>,
    verified: bool,
    images: Vec<crate::image::Image>,
    calls: Vec<String>,
    log: Vec<LogEntry>,
}

/// One tool call and what came back, for evaluation reports.
#[derive(Clone, Debug, PartialEq)]
pub struct LogEntry {
    pub tool: String,
    pub input: Value,
    pub reply: String,
    pub is_error: bool,
}

impl EngineerHost {
    /// `base` is the real project when the turn starts. `carried` are the
    /// steps of a change set the person has not decided yet: they are
    /// replayed first, so Claude builds on them. `snapshot_of` makes the
    /// data the read tools see from any copy of the project, cut to the
    /// agreed scope.
    pub fn new(
        base: Project,
        carried: Vec<Step>,
        scope: DataScope,
        resources: Resources,
        snapshot_of: SnapshotFn,
    ) -> Self {
        let before = verify::problems_with_layout(&base);
        let mut host = EngineerHost {
            reads: SnapshotHost::new(
                snapshot_of(&base),
                scope,
                Vec::new(),
                Box::new(|_, _| Ok(String::new())),
            ),
            snapshot_of,
            scope,
            resources,
            draft: base.clone(),
            base,
            last_checks: before.clone(),
            before,
            steps: Vec::new(),
            carried: 0,
            dropped: Vec::new(),
            plan: Vec::new(),
            question: None,
            verified: false,
            images: Vec::new(),
            calls: Vec::new(),
            log: Vec::new(),
        };
        for step in carried {
            match host.apply(&step.action, &step.args) {
                Ok(_) => {}
                Err(why) => host.dropped.push(format!("{} ({why})", step.summary)),
            }
        }
        host.carried = host.steps.len();
        host.refresh();
        host
    }

    fn refresh(&mut self) {
        self.reads.set_snapshot((self.snapshot_of)(&self.draft));
    }

    /// Applies one action to the draft and records it as a step.
    pub fn apply(&mut self, action: &str, args: &Value) -> Result<String, String> {
        if self.steps.len() >= MAX_STEPS {
            return Err(format!(
                "this change set already has {MAX_STEPS} steps; stop and let the person apply it"
            ));
        }
        // A device the person already had is not moved on Claude's own initiative.
        if action == "move_device"
            && args["existing_ok"].as_bool() != Some(true)
            && let Ok(id) = super::resolve::device_arg(&self.draft, args)
            && self.base.device(id).is_some()
        {
            return Err(format!(
                "{} was already in the project and the person did not ask to move it. Leave it \
                 where it is: place new parts in a free region, or call make_room. Only when they \
                 asked to rearrange, repeat with existing_ok: true.",
                self.base
                    .device(id)
                    .map(|d| d.tag.to_string())
                    .unwrap_or_default()
            ));
        }
        // The program, not the model, picks what to clean: only bare things this draft made.
        let args = if action == "clean_leftovers" {
            let (picked, n) = super::leftovers::plan_args(&self.draft, &self.base);
            if n == 0 {
                return Ok(format!(
                    "Nothing bare to remove.{}",
                    super::leftovers::wired_note(&self.draft)
                ));
            }
            picked
        } else {
            args.clone()
        };
        let args = &args;
        let note = actions::note_before(&self.draft, action, args);
        let mut summary = actions::run_on(&mut self.draft, &self.resources.env(), action, args)?;
        if action == "clean_leftovers" {
            summary.push_str(&super::leftovers::wired_note(&self.draft));
        }
        self.steps.push(Step {
            action: action.to_string(),
            args: args.clone(),
            summary: summary.clone(),
            note,
        });
        self.verified = false;
        Ok(summary)
    }

    /// Every tool call of the turn with its answer.
    pub fn log(&self) -> &[LogEntry] {
        &self.log
    }

    pub fn draft(&self) -> &Project {
        &self.draft
    }

    pub fn steps(&self) -> &[Step] {
        &self.steps
    }

    /// The change set as it stands.
    pub fn outcome(&self) -> ChangeSetOutcome {
        ChangeSetOutcome {
            steps: self.steps.clone(),
            diff: verify::diff(&self.base, &self.draft),
            checks: verify::delta(&self.before, &verify::problems_with_layout(&self.draft)),
            dropped: self.dropped.clone(),
            plan: self.plan.clone(),
            question: self.question.clone(),
            verified: self.verified,
            tool_calls: self.calls.clone(),
        }
    }

    fn denied(&self, needed: DataScope) -> ToolReply {
        ToolReply {
            text: format!(
                "Not allowed: this needs the \"{}\" data scope and the person has allowed \"{}\". \
                 Tell them what you would need and why; do not guess.",
                needed.label(),
                self.scope.label()
            ),
            is_error: true,
        }
    }

    fn propose(&mut self, input: &Value) -> ToolReply {
        if !self.scope.allows(DataScope::Outline) {
            return self.denied(DataScope::Outline);
        }
        let action = input["action"].as_str().unwrap_or_default();
        // Part names and wire lists are above the outline: the answer to these
        // two goes back to the model, so they need the whole project.
        if matches!(action, "assign_part" | "set_wire_number")
            && !self.scope.allows(DataScope::Project)
        {
            return ToolReply {
                text: format!("{action} is not allowed above the agreed scope"),
                is_error: true,
            };
        }
        let args = if input["args"].is_null() {
            json!({})
        } else {
            input["args"].clone()
        };
        match self.apply(action, &args) {
            Err(why) => ToolReply {
                text: format!("Cannot do that: {why}. The draft is unchanged."),
                is_error: true,
            },
            Ok(summary) => {
                self.refresh();
                let checks = self.step_checks();
                ToolReply {
                    text: format!(
                        "Done in the draft (step {}): {summary}. Nothing is applied to the real \
                         project: the person applies the whole change set.{checks}",
                        self.steps.len()
                    ),
                    is_error: false,
                }
            }
        }
    }

    /// The program's design checks after a step, as a short sentence for the
    /// answer: the counts and what is new since the last step. Running them
    /// here means a change set never ends unchecked, and the model sees at
    /// once what its edit broke. Empty when the agreed scope does not allow
    /// the whole project (the checks read all of it).
    fn step_checks(&mut self) -> String {
        if !self.scope.allows(DataScope::Project) {
            return " Call run_checks when you have finished a part, and fix what it reports."
                .to_string();
        }
        let now = verify::problems_with_layout(&self.draft);
        let d = verify::delta(&self.last_checks, &now);
        self.last_checks = now;
        self.verified = true;
        let mut out = format!(" Design checks after this step: {}.", d.after.text());
        for l in d.new.iter().take(4) {
            out.push_str(&format!(" New: {} {}.", l.severity, l.message));
        }
        if d.new.len() > 4 {
            out.push_str(&format!(" And {} more new.", d.new.len() - 4));
        }
        if !d.new.is_empty() {
            out.push_str(
                " Problems in a part you have not finished are expected; call run_checks for \
                 the whole list before you finish and fix what remains (open pins included).",
            );
        }
        out
    }

    fn run_checks(&mut self) -> ToolReply {
        if !self.scope.allows(DataScope::Project) {
            return self.denied(DataScope::Project);
        }
        self.verified = true;
        let now = verify::problems_with_layout(&self.draft);
        let text = super::super::tools::clip_for_tools(
            &verify::checks_json(&self.before, &now).to_string(),
        );
        self.last_checks = now;
        ToolReply {
            text,
            is_error: false,
        }
    }

    fn page_map(&mut self, input: &Value) -> ToolReply {
        if !self.scope.allows(DataScope::Project) {
            return self.denied(DataScope::Project);
        }
        let found = super::resolve::page_arg(&self.draft, input).and_then(|id| {
            self.draft
                .page(id)
                .ok_or_else(|| "no such page".to_string())
        });
        match found {
            Ok(page) => ToolReply {
                text: super::super::tools::clip_for_tools(
                    &super::pagemap::page_map(&self.draft, library(), page).to_string(),
                ),
                is_error: false,
            },
            Err(e) => ToolReply {
                text: e,
                is_error: true,
            },
        }
    }

    fn view_page(&mut self, input: &Value) -> ToolReply {
        if !self.scope.allows(DataScope::Project) {
            return self.denied(DataScope::Project);
        }
        let page = match super::resolve::page_arg(&self.draft, input) {
            Ok(p) => p,
            Err(e) => {
                return ToolReply {
                    text: e,
                    is_error: true,
                };
            }
        };
        let Some(page) = self.draft.page(page) else {
            return ToolReply {
                text: "no such page".into(),
                is_error: true,
            };
        };
        let name = page.name.clone();
        let Some((png, scale)) = super::render::page_png(&self.draft, library(), page) else {
            return ToolReply {
                text: "could not draw the page".into(),
                is_error: true,
            };
        };
        self.images.push(crate::image::Image::png(&png));
        let findings: Vec<String> = super::layout::audit(&self.draft, library())
            .into_iter()
            .filter(|l| l.page.as_deref() == Some(name.as_str()))
            .map(|l| l.message)
            .collect();
        let (w, h) = page.format.size_mm();
        ToolReply {
            text: format!(
                "Page {name}, {w:.0} x {h:.0} mm, drawn at {scale:.2} pixels per mm (x to the right, y down; grey lines every 50 mm). Layout findings: {}",
                if findings.is_empty() {
                    "none".to_string()
                } else {
                    findings.join("; ")
                }
            ),
            is_error: false,
        }
    }

    fn view_cabinet(&mut self, input: &Value) -> ToolReply {
        if !self.scope.allows(DataScope::Project) {
            return self.denied(DataScope::Project);
        }
        let id = match super::cabinet::enclosure_arg(&self.draft, input) {
            Ok(id) => id,
            Err(e) => {
                return ToolReply {
                    text: e,
                    is_error: true,
                };
            }
        };
        let Some((png, scale)) = super::cabinet_picture::cabinet_png(&self.draft, id) else {
            return ToolReply {
                text: "the enclosure has no mounting plate yet; call build_cabinet".into(),
                is_error: true,
            };
        };
        self.images.push(crate::image::Image::png(&png));
        let section = super::cabinet::section(&self.draft);
        let mine = section
            .as_array()
            .and_then(|l| {
                let tag = self
                    .draft
                    .get::<novo_core::Structure>(id)
                    .map(|s| s.tag.to_string())?;
                l.iter().find(|e| e["enclosure"] == tag.as_str())
            })
            .cloned()
            .unwrap_or(Value::Null);
        ToolReply {
            text: super::super::tools::clip_for_tools(
                &json!({
                    "picture": format!("the plate drawn at {scale:.2} pixels per mm, millimetres from the top left, x right, y down; grey rails, tan ducts, devices shaded white to red by power loss (planning value) with their tags, orange outline = size is a guess, red outline = overlap or off the plate, blue = routed wires"),
                    "layout_problems": mine["layout_problems"],
                    "not_placed_yet": mine["not_placed_yet"],
                    "door_problems": mine["door_problems"],
                    "wire_runs": super::cabinet_build::runs_text(&self.draft, id),
                    "next": "fix what is listed with move/turn/unplace actions or build_cabinet again; heat_estimate gives the temperatures",
                })
                .to_string(),
            ),
            is_error: false,
        }
    }

    fn standards(&self) -> ToolReply {
        if !self.scope.allows(DataScope::Project) {
            return self.denied(DataScope::Project);
        }
        ToolReply {
            text: super::super::tools::clip_for_tools(
                &verify::standards_json(&self.draft).to_string(),
            ),
            is_error: false,
        }
    }

    fn read_report(&self, input: &Value) -> ToolReply {
        if !self.scope.allows(DataScope::Project) {
            return self.denied(DataScope::Project);
        }
        let reports = novo_reports::standard_reports();
        let Some(id) = input["id"].as_str() else {
            let ids: Vec<&str> = reports.iter().map(|r| r.id()).collect();
            return ToolReply {
                text: json!({"reports": ids, "tip": "call again with id"}).to_string(),
                is_error: false,
            };
        };
        let Some(report) = reports.iter().find(|r| r.id() == id) else {
            let ids: Vec<&str> = reports.iter().map(|r| r.id()).collect();
            return ToolReply {
                text: format!("No report {id:?}. Reports: {ids:?}"),
                is_error: true,
            };
        };
        let out = report.generate(&self.draft);
        let sections: Vec<Value> = out
            .sections
            .iter()
            .map(|s| {
                json!({
                    "title": s.title,
                    "columns": s.columns.iter().map(|c| c.header.as_str()).collect::<Vec<_>>(),
                    "rows": s.rows.iter().take(60)
                        .map(|r| r.cells.iter().map(|c| c.to_string()).collect::<Vec<_>>())
                        .collect::<Vec<_>>(),
                    "rows_total": s.rows.len(),
                })
            })
            .collect();
        ToolReply {
            text: super::super::tools::clip_for_tools(
                &json!({"id": out.report, "title": out.title, "sections": sections}).to_string(),
            ),
            is_error: false,
        }
    }

    /// Several edits in one call: the same rules as `propose`, stopping at the
    /// first step that fails (the steps before it stay, like separate calls).
    fn propose_batch(&mut self, input: &Value) -> ToolReply {
        if !self.scope.allows(DataScope::Outline) {
            return self.denied(DataScope::Outline);
        }
        let Some(steps) = input["steps"].as_array().filter(|s| !s.is_empty()) else {
            return ToolReply {
                text: "steps must be a list of {action, args}".into(),
                is_error: true,
            };
        };
        if steps.len() > BATCH_MAX {
            return ToolReply {
                text: format!("at most {BATCH_MAX} steps per call; send the rest in another call"),
                is_error: true,
            };
        }
        let mut lines = Vec::new();
        let mut failed = false;
        for (i, step) in steps.iter().enumerate() {
            let action = step["action"].as_str().unwrap_or_default();
            if matches!(action, "assign_part" | "set_wire_number")
                && !self.scope.allows(DataScope::Project)
            {
                lines.push(format!(
                    "{}. {action}: not allowed above the agreed scope; the steps after it did not run",
                    i + 1
                ));
                failed = true;
                break;
            }
            let args = if step["args"].is_null() {
                json!({})
            } else {
                step["args"].clone()
            };
            match self.apply(action, &args) {
                Ok(summary) => lines.push(format!("{}. {action}: {summary}", i + 1)),
                Err(why) => {
                    lines.push(format!(
                        "{}. {action}: CANNOT: {why}. That step and the {} after it did not run.",
                        i + 1,
                        steps.len() - i - 1
                    ));
                    failed = true;
                    break;
                }
            }
        }
        self.refresh();
        let checks = self.step_checks();
        ToolReply {
            text: format!(
                "{}\nDraft now has {} steps. Nothing is applied to the real project.{checks}",
                lines.join("\n"),
                self.steps.len()
            ),
            is_error: failed,
        }
    }

    fn list_macros(&self) -> ToolReply {
        let items: Vec<Value> = self
            .resources
            .macros
            .iter()
            .map(|m| {
                json!({
                    "name": m.name,
                    "what": m.description,
                    "parameters": m.definition.parameters.iter()
                        .map(|p| json!({"name": p.name, "default": format!("{:?}", p.default)}))
                        .collect::<Vec<_>>(),
                })
            })
            .collect();
        ToolReply {
            text: json!({"macros": items}).to_string(),
            is_error: false,
        }
    }

    fn list_symbols(&self, input: &Value) -> ToolReply {
        // Several searches in one call: `queries`, answered side by side.
        if let Some(list) = input["queries"].as_array() {
            let limit = input["limit"].as_u64().unwrap_or(6).clamp(1, 20);
            let mut results = serde_json::Map::new();
            for q in list.iter().filter_map(Value::as_str).take(10) {
                let one = self.list_symbols(&json!({"query": q, "limit": limit}));
                let v: Value = serde_json::from_str(&one.text).unwrap_or(Value::Null);
                results.insert(q.to_string(), v["symbols"].clone());
            }
            return ToolReply {
                text: json!({"results": results, "tip": "ids go to place_symbol"}).to_string(),
                is_error: false,
            };
        }
        let q = input["query"].as_str().unwrap_or_default().to_lowercase();
        let limit = input["limit"]
            .as_u64()
            .map_or(25, |l| l as usize)
            .clamp(1, 60);
        // Exact alias or id first, then names and functions, then keywords.
        let rank = |s: &novo_symbols::Symbol| -> Option<u8> {
            if q.is_empty() {
                return Some(2);
            }
            if s.aliases.iter().any(|a| a.to_lowercase() == q) || s.id.to_lowercase() == q {
                return Some(0);
            }
            let hay = [s.id.as_str(), s.name.as_str(), s.function.as_str()];
            if hay.iter().any(|f| f.to_lowercase().contains(&q)) {
                return Some(1);
            }
            (s.keywords.iter().any(|k| k.to_lowercase() == q)).then_some(2)
        };
        let mut ranked: Vec<(u8, &novo_symbols::Symbol)> = self
            .resources
            .library
            .iter()
            .filter_map(|s| rank(s).map(|r| (r, s)))
            .collect();
        ranked.sort_by(|a, b| (a.0, &a.1.id).cmp(&(b.0, &b.1.id)));
        let hits: Vec<Value> = ranked
            .into_iter()
            .take(limit)
            .map(|(_, s)| {
                json!({
                    "id": s.id, "name": s.name, "function": s.function,
                    "aliases": s.aliases,
                    "pins": s.connections.iter().map(|c| c.id.clone()).collect::<Vec<_>>(),
                })
            })
            .collect();
        ToolReply {
            text: json!({"symbols": hits, "tip": "narrow with query; ids go to place_symbol"})
                .to_string(),
            is_error: false,
        }
    }

    fn search_catalog(&self, input: &Value) -> ToolReply {
        // The catalog holds the person's own added parts, so it is project data.
        if !self.scope.allows(DataScope::Project) {
            return self.denied(DataScope::Project);
        }
        match super::cabinet::search_catalog(&self.resources.catalog, &self.draft, input) {
            Ok(v) => ToolReply {
                text: super::super::tools::clip_for_tools(&v.to_string()),
                is_error: false,
            },
            Err(why) => ToolReply {
                text: why,
                is_error: true,
            },
        }
    }

    /// A calculation on the draft: needs the whole project, answers with the model's own text.
    fn study(
        &self,
        input: &Value,
        run: impl Fn(&Project, &Value) -> Result<Value, String>,
    ) -> ToolReply {
        if !self.scope.allows(DataScope::Project) {
            return self.denied(DataScope::Project);
        }
        match run(&self.draft, input) {
            Ok(v) => ToolReply {
                text: super::super::tools::clip_for_tools(&v.to_string()),
                is_error: false,
            },
            Err(why) => ToolReply {
                text: why,
                is_error: true,
            },
        }
    }

    fn set_plan(&mut self, input: &Value) -> ToolReply {
        let Some(items) = input["steps"].as_array() else {
            return ToolReply {
                text: "steps must be a list".into(),
                is_error: true,
            };
        };
        self.plan = items
            .iter()
            .take(30)
            .filter_map(|i| {
                Some(PlanItem {
                    title: i["title"].as_str()?.chars().take(160).collect(),
                    status: match i["status"].as_str() {
                        Some(s @ ("doing" | "done" | "skipped")) => s.to_string(),
                        _ => "todo".into(),
                    },
                })
            })
            .collect();
        ToolReply {
            text: "Plan shown to the person.".into(),
            is_error: false,
        }
    }

    fn ask(&mut self, input: &Value) -> ToolReply {
        let Some(text) = input["question"].as_str().filter(|t| !t.trim().is_empty()) else {
            return ToolReply {
                text: "question is missing".into(),
                is_error: true,
            };
        };
        let options: Vec<String> = input["options"]
            .as_array()
            .map(|o| {
                o.iter()
                    .filter_map(|x| x.as_str())
                    .take(5)
                    .map(|x| x.chars().take(80).collect())
                    .collect()
            })
            .unwrap_or_default();
        self.question = Some(Question {
            text: text.chars().take(400).collect(),
            options,
        });
        ToolReply {
            text: "The question is on the person's screen. Stop now: write one short sentence \
                   and end your turn. Do not continue until they answer."
                .into(),
            is_error: false,
        }
    }
}

impl ToolHost for EngineerHost {
    fn specs(&self) -> Vec<Value> {
        let mut specs = self.reads.specs();
        let names: Vec<&str> = actions::catalogue().iter().map(|a| a.name).collect();
        let catalogue: Vec<Value> = actions::catalogue()
            .iter()
            .map(
                |a: &EditAction| json!({"action": a.name, "what": a.description, "args": a.schema}),
            )
            .collect();
        specs.push(json!({
            "name": "propose_edit",
            "description": format!(
                "Makes one edit in your DRAFT copy of the project. The result (tags created, open \
                 pins) comes back at once and later tools see it. Nothing touches the real \
                 project until the person applies the whole change set. Actions: {}",
                Value::Array(catalogue)),
            "input_schema": {"type": "object", "properties": {
                "action": {"type": "string", "enum": names},
                "args": {"type": "object"}}, "required": ["action", "args"]},
        }));
        specs.push(json!({
            "name": "propose_batch",
            "description": "Makes several edits in the draft in ONE call, in order (the same actions as \
                 propose_edit, at most 12). Use it for the routine part of a build: the pages, then \
                 the circuits, supply_pins, terminate_pin, describe_device, number_wires. It stops at \
                 the first step that fails and says which; the steps before it stay in the draft, \
                 the ones after it did not run. Each answer is short; read them all.",
            "input_schema": {"type": "object", "properties": {
                "steps": {"type": "array", "maxItems": BATCH_MAX, "items": {"type": "object",
                    "properties": {"action": {"type": "string", "enum": names},
                                   "args": {"type": "object"}},
                    "required": ["action", "args"]}}}, "required": ["steps"]},
        }));
        specs.push(json!({
            "name": "run_checks",
            "description": "Runs the program's design checks on your draft and reports the open \
                            problems, which are new since the start and which you resolved. Run \
                            it after building something and before you say you are done.",
            "input_schema": {"type": "object", "properties": {}, "additionalProperties": false},
        }));
        specs.push(json!({
            "name": "standards_report",
            "description": "The program's standards rules (IEC 60204-1, NFPA 79, UL 508A) on your \
                            draft, for the standards the project selected. Short statements \
                            with clause pointers; a pass is not certification.",
            "input_schema": {"type": "object", "properties": {}, "additionalProperties": false},
        }));
        specs.push(json!({
            "name": "read_report",
            "description": "Reads one of the program's generated reports on your draft (bill of \
                            materials, device list, wire list, contents). Without id it lists \
                            them. Use it to see what is still missing before an order or a \
                            build.",
            "input_schema": {"type": "object", "properties": {"id": {"type": "string"}}},
        }));
        specs.push(json!({
            "name": "list_macros",
            "description": "Ready-made circuits for place_macro, with their parameters.",
            "input_schema": {"type": "object", "properties": {}, "additionalProperties": false},
        }));
        specs.push(json!({
            "name": "list_symbols",
            "description": "Searches the symbol library by id, name, function or alias and \
                            returns pin names, for place_symbol and connect. Look up everything \
                            you need in one call with queries (up to 10 words).",
            "input_schema": {"type": "object", "properties": {
                "query": {"type": "string"},
                "queries": {"type": "array", "items": {"type": "string"}},
                "limit": {"type": "integer"}}},
        }));
        specs.push(json!({
            "name": "search_catalog",
            "description": "The part picker: searches the part catalog by words or order number \
                            and returns manufacturer, order number, size and the device letters \
                            each part suits. Give device (a tag) to get parts that suit it \
                            first. Use it before assign_catalog_part; never invent a part.",
            "input_schema": {"type": "object", "properties": {
                "query": {"type": "string"}, "device": {"type": "string"},
                "limit": {"type": "integer"}}},
        }));
        specs.push(json!({
            "name": "heat_estimate",
            "description": "Steady-state heat estimate of a cabinet on your draft (the Heat \
                            view's model): device surface and air temperatures with bands, \
                            margins to the maker's limits, hot spots, advice, and which data is \
                            missing (devices with no loss value count as 0 W). Needs plate, \
                            interior and placed devices. An estimate, not CFD.",
            "input_schema": {"type": "object", "properties": {
                "enclosure": {"type": "string"}, "ambient_c": {"type": "number"},
                "advice": {"type": "boolean", "description": "also try moves, fans and vents (slower)"}}},
        }));
        specs.push(json!({
            "name": "simulate_circuit",
            "description": "Runs the live circuit simulation on your draft without storing \
                            anything: operate or release hand devices (push buttons, switches, \
                            breakers) in order, optionally wait for timers, and read which coils \
                            pull in, which lamps light and how motors run. explain lists device \
                            tags to ask why they are on or off. A logic simulation, not a \
                            current or fault study.",
            "input_schema": {"type": "object", "properties": {
                "steps": {"type": "array", "items": {"type": "object", "properties": {
                    "operate": {"type": "array", "items": {"type": "string"}},
                    "release": {"type": "array", "items": {"type": "string"}},
                    "wait_s": {"type": "number"}}}},
                "explain": {"type": "array", "items": {"type": "string"}}}},
        }));
        specs.push(json!({
            "name": "autopilot_plan",
            "description": "What Autopilot would fill in on your draft: wire sizes and colours \
                            with the reason and how far to trust each (rule, calculated, \
                            planning value, assumed), wire numbers, cables, entry points, and \
                            what it cannot do. Apply with propose_edit run_autopilot.",
            "input_schema": {"type": "object", "properties": {}, "additionalProperties": false},
        }));
        specs.push(json!({
            "name": "view_page",
            "description": "Shows you a picture of a page of your draft: frame, title block, a \
                            ruler every 50 mm, every part's symbol, pins (green, with names), tags \
                            (red) and wires (blue). Look at it after building and before you say \
                            you are done: parts in a heap, wires through parts, an empty page and \
                            wires that miss their pin are visible. Also lists the layout findings \
                            of that page.",
            "input_schema": {"type": "object", "properties": {"page": {"type": "string"}},
                "required": ["page"]},
        }));
        specs.push(json!({
            "name": "view_cabinet",
            "description": "Shows you a picture of an enclosure's mounting plate in your draft: \
                            rails, ducts, every device with its tag shaded by its power loss, \
                            guessed sizes and overlaps outlined, and the routed wires; plus the \
                            layout problems, devices not placed and the wire run summary. Look at \
                            it after build_cabinet and before you say the cabinet is done.",
            "input_schema": {"type": "object", "properties": {"enclosure": {"type": "string"}}},
        }));
        specs.push(json!({
            "name": "page_map",
            "description": "Maps what is ALREADY on a page of your draft, in numbers: the drawing \
                            area, every part with its box and its pins (absolute x, y and whether \
                            the pin is wired), the circuits (parts wired together, with the pins \
                            still open), columns and rows the parts line up in, and the free \
                            regions where something new fits. Read it before changing a page \
                            somebody drew: add into a free region, or call make_room to open a \
                            gap, and never place on top of what is there.",
            "input_schema": {"type": "object", "properties": {"page": {"type": "string"}},
                "required": ["page"]},
        }));
        specs.push(json!({
            "name": "set_plan",
            "description": "Shows the person your plan as a checklist and keeps it current. Call \
                            it first for any job of more than two edits, and again as steps \
                            finish. Each call replaces the whole list.",
            "input_schema": {"type": "object", "properties": {"steps": {"type": "array", "items": {
                "type": "object", "properties": {
                    "title": {"type": "string"},
                    "status": {"type": "string", "enum": ["todo", "doing", "done", "skipped"]}},
                "required": ["title", "status"]}}}, "required": ["steps"]},
        }));
        specs.push(json!({
            "name": "ask_user",
            "description": "Asks the person a question when the request is ambiguous in a way \
                            that changes the design (supply voltage, motor power, which page, \
                            which standard). Offer up to 5 short options. Then end your turn. \
                            Do not ask what you can read from the project.",
            "input_schema": {"type": "object", "properties": {
                "question": {"type": "string"},
                "options": {"type": "array", "items": {"type": "string"}}},
                "required": ["question"]},
        }));
        specs
    }

    fn call(&mut self, name: &str, input: &Value) -> ToolReply {
        self.calls.push(name.to_string());
        let reply = self.dispatch(name, input);
        self.log.push(LogEntry {
            tool: name.to_string(),
            input: input.clone(),
            reply: reply.text.clone(),
            is_error: reply.is_error,
        });
        reply
    }

    fn take_images(&mut self) -> Vec<crate::image::Image> {
        std::mem::take(&mut self.images)
    }

    fn take_proposals(&mut self) -> Vec<Proposal> {
        self.steps
            .iter()
            .enumerate()
            .map(|(i, s)| Proposal {
                id: i as u32 + 1,
                action: s.action.clone(),
                args: s.args.clone(),
                summary: s.summary.clone(),
            })
            .collect()
    }
}

impl EngineerHost {
    fn dispatch(&mut self, name: &str, input: &Value) -> ToolReply {
        match name {
            "propose_edit" => self.propose(input),
            "propose_batch" => self.propose_batch(input),
            "run_checks" => self.run_checks(),
            "read_report" => self.read_report(input),
            "standards_report" => self.standards(),
            "list_macros" => self.list_macros(),
            "list_symbols" => self.list_symbols(input),
            "search_catalog" => self.search_catalog(input),
            "heat_estimate" => self.study(input, super::studies::thermal),
            "simulate_circuit" => self.study(input, super::studies::simulate),
            "autopilot_plan" => self.study(input, |p, _| Ok(super::studies::autopilot_json(p))),
            "set_plan" => self.set_plan(input),
            "ask_user" => self.ask(input),
            "view_page" => self.view_page(input),
            "view_cabinet" => self.view_cabinet(input),
            "page_map" => self.page_map(input),
            other => self.reads.call(other, input),
        }
    }
}

/// Applies the steps to the real document as ONE undo step. All or nothing:
/// if any step no longer fits, nothing changes and the error names it.
pub fn commit(
    doc: &mut Document,
    resources: &Resources,
    steps: &[Step],
    label: &str,
) -> Result<ChangeSet, String> {
    let env = resources.env();
    doc.transact(label, |tx| {
        for (i, s) in steps.iter().enumerate() {
            actions::run(tx, &env, &s.action, &s.args).map_err(|why| ModelError::Refused {
                what: format!("Step {} ({})", i + 1, s.summary),
                reason: why,
            })?;
        }
        Ok(())
    })
    .map(|(_, changes)| changes)
    .map_err(|e| match e {
        ModelError::Refused { what, reason } => {
            format!("{what} no longer fits the project: {reason}")
        }
        other => other.to_string(),
    })
}
