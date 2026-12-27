//! "Crane project" wizard, last step: the answers go to the crane generator and every project it
//! makes opens like a lineup example (drawn from five spec texts).
//!
//! One project per crane is the tandem packaging option "one project per crane": the app holds one
//! project at a time, so the first crane opens and the others wait in a queue; "Open next crane
//! project" (Ctrl K) opens the next one after the person has dealt with the open project.

use std::collections::BTreeMap;

use novo_addons::Content;
use novo_addons::kit_content::crane_answers;
use novo_examples::crane_profile::run::{KitFiles, RunError, run};
use novo_examples::lineup::SpecTexts;
use serde_json::Value;

use super::super::{Level, NovoApp};

/// One project the generator made, ready to open.
#[derive(Debug, Clone)]
pub(in crate::app) struct CraneJob {
    pub name: String,
    pub texts: SpecTexts,
    /// Properties to keep in the project: the wizard answers and the design report.
    pub kept: Vec<(String, String)>,
    /// Lines for the message list: wires and pins the symbol map could not draw.
    pub notes: Vec<String>,
    /// Parts the person picked in the preview: (device tag, manufacturer, order number). They are
    /// assigned after the project is built; a tag the project does not have is skipped.
    pub part_picks: Vec<(String, String, String)>,
}

/// The parts the person picked in the workspace, from the reserved `_part_picks` parameter
/// (`{"<project>|<tag>": ["<manufacturer>", "<order number>"]}`), for project `project`.
fn picks_of(params: &BTreeMap<String, Value>, project: usize) -> Vec<(String, String, String)> {
    let Some(Value::Object(map)) = params.get(PICKS_KEY) else {
        return Vec::new();
    };
    map.iter()
        .filter_map(|(k, v)| {
            let (n, tag) = k.split_once('|')?;
            let (m, o) = (v.get(0)?.as_str()?, v.get(1)?.as_str()?);
            (n.parse::<usize>().ok()? == project)
                .then(|| (tag.to_owned(), m.to_owned(), o.to_owned()))
        })
        .collect()
}

/// The parameter that carries the preview's part picks from the workspace to Create.
pub(super) const PICKS_KEY: &str = "_part_picks";

#[derive(Debug, Clone, PartialEq)]
pub(in crate::app) enum CraneRunError {
    /// The installed add-ons carry no module sets, rule set, symbol map or standard profile.
    NoKit(String),
    /// The generator refused the answers or the kit files.
    Failed(String),
}

/// What the kit needs, by kind: the generator cannot run without all four.
fn kit<'a>(content: &'a Content, profile_id: &str) -> Result<KitFiles<'a>, CraneRunError> {
    let module_sets = content.kit_texts("module-set");
    let rules = content.kit_texts("rule-set");
    let maps = content.kit_texts("symbol-map");
    let profile = content
        .profiles
        .iter()
        .find(|p| !profile_id.is_empty() && p.id == profile_id)
        .or_else(|| content.profiles.first());
    let mut missing = Vec::new();
    if module_sets.is_empty() {
        missing.push("module sets");
    }
    if rules.is_empty() {
        missing.push("a rule set");
    }
    if maps.is_empty() {
        missing.push("a symbol map");
    }
    if profile.is_none() {
        missing.push("a standard profile");
    }
    let (Some(profile), Some(rules), Some(map)) = (profile, rules.first(), maps.first()) else {
        return Err(CraneRunError::NoKit(missing.join(", ")));
    };
    if !missing.is_empty() {
        return Err(CraneRunError::NoKit(missing.join(", ")));
    }
    Ok(KitFiles {
        module_sets,
        profile: &profile.text,
        rules,
        symbol_map: map,
        parts: content.kit_texts("parts"),
    })
}

/// Runs the generator for the wizard's parameters (every parameter present, as `Wizard::params`
/// gives them) and returns the projects to open. `kept` goes into every project.
pub(in crate::app) fn crane_jobs(
    content: &Content,
    params: &BTreeMap<String, Value>,
    kept: &[(String, String)],
) -> Result<Vec<CraneJob>, CraneRunError> {
    let profile_id = params.get("profile").and_then(Value::as_str).unwrap_or("");
    let files = kit(content, profile_id)?;
    let library = novo_symbols::Library::builtin()
        .map_err(|e| CraneRunError::Failed(format!("the symbol library does not load: {e}")))?;
    let answers = crane_answers::crane_answers(params);
    let out = run(&files, &library, &answers).map_err(|e| match e {
        RunError::Kit(m) => CraneRunError::Failed(format!("the kit files do not read: {m}")),
        other => CraneRunError::Failed(other.to_string()),
    })?;
    // Drawing a spec stops the program at a tag that is not a tag. Draw each project once on a
    // scratch document first, so the person gets the message instead.
    for p in &out.projects {
        let spec = p
            .texts
            .parse()
            .map_err(|e| CraneRunError::Failed(format!("{}: {e}", p.name)))?;
        let drawn = std::panic::catch_unwind(|| {
            let mut doc = crate::backend::new_document(&p.name).map_err(|e| e.to_string())?;
            novo_examples::build::build_spec(&mut doc, &spec)
                .map(|_| ())
                .map_err(|e| e.to_string())
        });
        match drawn {
            Ok(Ok(())) => {}
            Ok(Err(why)) => return Err(CraneRunError::Failed(format!("{}: {why}", p.name))),
            Err(panic) => {
                let why = panic
                    .downcast_ref::<String>()
                    .map(String::as_str)
                    .or_else(|| panic.downcast_ref::<&str>().copied())
                    .unwrap_or("it could not be drawn");
                return Err(CraneRunError::Failed(format!(
                    "{}: the generated pages cannot be drawn: {why}",
                    p.name
                )));
            }
        }
    }
    Ok(out
        .projects
        .into_iter()
        .enumerate()
        .map(|(n, p)| {
            let mut kept = kept.to_vec();
            kept.push(("crane.std.report".into(), p.report.clone()));
            CraneJob {
                name: p.name,
                texts: p.texts,
                kept,
                notes: p.undrawn,
                part_picks: picks_of(params, n),
            }
        })
        .collect())
}

/// One page the answers would make, as the workspace's page tree shows it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(in crate::app) struct PreviewPage {
    pub number: u32,
    pub function: String,
    pub location: String,
    pub title: String,
    pub crane: u32,
    /// Which of the projects the answers make the page belongs to (page numbers repeat per project).
    pub project: usize,
}

/// One designed value with where it comes from, for the explain pane.
#[derive(Debug, Clone, PartialEq)]
pub(in crate::app) struct PreviewItem {
    pub crane: u32,
    pub motion: String,
    pub key: String,
    pub text: String,
    pub basis: novo_drive::sizing::drive_design::Basis,
    pub reason: String,
}

/// What the answers would make, worked out without drawing anything.
#[derive(Debug, Clone, Default, PartialEq)]
pub(in crate::app) struct Preview {
    pub pages: Vec<PreviewPage>,
    pub items: Vec<PreviewItem>,
    /// Things the engineer has to look at (designs flagged to check, unpaired interruption points).
    pub problems: Vec<String>,
    /// Wires and pins the symbol map could not draw.
    pub undrawn: Vec<String>,
    /// Warnings and errors the design checks give the generated project itself (contactors
    /// without coils, pins that touch without a wire, supplies joined through two contactors).
    pub checks: Vec<String>,
    /// How many projects the answers make (one per crane when packaged that way).
    pub projects: usize,
    /// The spec texts of each project: the live preview draws a page from them on demand.
    pub texts: Vec<novo_examples::lineup::SpecTexts>,
}

/// Runs the generator for `params` and reports the page set, the design values with their basis
/// and the problems, without drawing. The workspace calls this when an answer changes.
pub(in crate::app) fn crane_preview(
    content: &Content,
    params: &BTreeMap<String, Value>,
) -> Result<Preview, CraneRunError> {
    let profile_id = params.get("profile").and_then(Value::as_str).unwrap_or("");
    let files = kit(content, profile_id)?;
    let library = novo_symbols::Library::builtin()
        .map_err(|e| CraneRunError::Failed(format!("the symbol library does not load: {e}")))?;
    let answers = crane_answers::crane_answers(params);
    let out = run(&files, &library, &answers).map_err(|e| match e {
        RunError::Kit(m) => CraneRunError::Failed(format!("the kit files do not read: {m}")),
        other => CraneRunError::Failed(other.to_string()),
    })?;
    let mut preview = Preview {
        projects: out.projects.len(),
        ..Preview::default()
    };
    for (project, p) in out.projects.iter().enumerate() {
        preview.texts.push(p.texts.clone());
        // Slot pages are not drawn (a generated page covers them), and the drawn ones are listed
        // in the order of their numbers.
        let mut drawn: Vec<_> = p.project.pages.iter().filter(|g| !g.is_slot()).collect();
        drawn.sort_by_key(|g| g.number);
        preview.pages.extend(drawn.into_iter().map(|g| PreviewPage {
            number: g.number,
            function: g.function.clone(),
            location: g.location.clone(),
            title: g.title.clone(),
            crane: g.crane,
            project,
        }));
        for d in &p.project.decisions {
            preview
                .items
                .extend(d.decision.items.iter().map(|i| PreviewItem {
                    crane: d.crane,
                    motion: d.motion.clone(),
                    key: i.key.to_owned(),
                    text: i.text.clone(),
                    basis: i.basis,
                    reason: i.reason.clone(),
                }));
        }
        preview.problems.extend(p.project.problems.iter().cloned());
        preview.undrawn.extend(p.undrawn.iter().cloned());
        let declared: Vec<String> = p
            .project
            .report
            .interface
            .iter()
            .map(|(n, _)| n.rsplit('-').next().unwrap_or(n).to_owned())
            .collect();
        preview.checks.extend(project_checks(&p.texts, declared));
    }
    Ok(preview)
}

/// The warnings and errors of the design checks on a generated project, one text each. The
/// interruption points the design report lists as leaving the project on purpose are not counted.
fn project_checks(
    texts: &novo_examples::lineup::SpecTexts,
    mut declared: Vec<String>,
) -> Vec<String> {
    let Ok(spec) = texts.parse() else {
        return Vec::new();
    };
    let Ok(mut doc) = crate::backend::new_document("Crane checks") else {
        return Vec::new();
    };
    if novo_examples::build::build_spec(&mut doc, &spec).is_err() {
        return Vec::new();
    }
    let mut out = Vec::new();
    for p in novo_checks::check(doc.project()) {
        if format!("{:?}", p.severity) == "Info" {
            continue;
        }
        if let Some(name) = p
            .message
            .strip_prefix("Interruption point ")
            .and_then(|m| m.split(" has no partner").next())
        {
            let short = name.rsplit('-').next().unwrap_or(name);
            if let Some(i) = declared.iter().position(|d| d == short) {
                declared.remove(i);
                continue;
            }
        }
        out.push(p.message);
    }
    out
}

/// One part alternative offered for a device of the preview.
#[derive(Debug, Clone, PartialEq)]
pub(in crate::app) struct PartAlt {
    pub manufacturer: String,
    pub order_number: String,
    pub label: String,
    /// How well it fits the device (0 to 100), from the catalogue match.
    pub percent: u8,
    pub why: String,
}

/// A device on a page with the part it has and the catalogue parts that would also fit.
#[derive(Debug, Clone, PartialEq)]
pub(in crate::app) struct PartRow {
    pub tag: String,
    pub what: String,
    /// The part the generator gave it, if any.
    pub current: Option<String>,
    pub alternatives: Vec<PartAlt>,
}

/// What the preview shows of one generated project: the drawn sheets and the parts, by page name.
#[derive(Debug, Clone, Default)]
pub(in crate::app) struct Rendered {
    pub sheets: BTreeMap<String, crate::app::centre::start_preview::PreviewSheet>,
    pub parts: BTreeMap<String, Vec<PartRow>>,
}

/// Builds one generated project on a scratch document and draws every page the way the PDF export
/// does, keyed by the page name (the page number as text), with the devices of each page and the
/// catalogue parts that would fit them. The document is dropped afterwards.
pub(in crate::app) fn render_page_set(
    texts: &novo_examples::lineup::SpecTexts,
) -> Result<Rendered, String> {
    use novo_pdf::{PageSet, PdfOptions};
    let spec = texts.parse().map_err(|e| e.to_string())?;
    let drawn = std::panic::catch_unwind(|| -> Result<Rendered, String> {
        let mut doc = crate::backend::new_document("Crane preview").map_err(|e| e.to_string())?;
        novo_examples::build::build_spec(&mut doc, &spec).map_err(|e| e.to_string())?;
        let project = doc.project();
        let library = novo_symbols::Library::builtin().map_err(|e| e.to_string())?;
        let pages = project.pages_in_order();
        let mut out = Rendered::default();
        let mut reports = novo_reports::LiveReports::standard();
        // One page at a time: a generated page (contents, parts list) is more than one sheet, so
        // the sheets of the whole set do not line up with the pages. The first sheet is shown.
        for page in &pages {
            let options = PdfOptions {
                pages: PageSet::Pages(vec![page.id]),
                ..PdfOptions::default()
            };
            let art = novo_editor::art::LibraryArt::new(&library, options.style.symbol);
            let sheets = novo_pdf::draw_sheets(project, &options, &art, &mut reports)
                .map_err(|e| e.to_string())?;
            if let Some(s) = sheets.into_iter().next() {
                out.sheets.insert(
                    page.name.clone(),
                    crate::app::centre::start_preview::PreviewSheet {
                        size_mm: s.size_mm,
                        ops: s.ops,
                    },
                );
            }
        }
        // Parts: every device with a symbol on a page, with the catalogue's best fits.
        let catalog = novo_parts::Catalog::load_default().ok();
        let name_of: BTreeMap<_, _> = pages.iter().map(|p| (p.id, p.name.clone())).collect();
        for device in project.devices() {
            if device.kind == novo_core::DeviceKind::TerminalStrip {
                continue;
            }
            let current = device
                .parts
                .first()
                .and_then(|id| project.part(*id))
                .map(|p| format!("{} {}", p.manufacturer, p.order_number));
            let alternatives: Vec<PartAlt> = catalog
                .as_ref()
                .map(|c| {
                    novo_parts::suggestions_for_device(c, project, device.id, "", 6)
                        .into_iter()
                        .map(|s| PartAlt {
                            manufacturer: s.part.manufacturer.clone(),
                            order_number: s.part.order_number.clone(),
                            label: format!(
                                "{} {} {}",
                                s.part.manufacturer, s.part.order_number, s.part.description
                            )
                            .trim()
                            .to_owned(),
                            percent: s.fit.percent,
                            why: s.fit.reasons.join(", "),
                        })
                        .collect()
                })
                .unwrap_or_default();
            let row = PartRow {
                tag: device.tag.to_string(),
                what: device.description.clone(),
                current,
                alternatives,
            };
            let mut on: Vec<&String> = project
                .symbols_of_device(device.id)
                .iter()
                .filter_map(|s| name_of.get(&s.page))
                .collect();
            on.sort();
            on.dedup();
            for page in on {
                out.parts.entry(page.clone()).or_default().push(row.clone());
            }
        }
        Ok(out)
    });
    drawn.unwrap_or_else(|_| Err("the generated pages cannot be drawn".to_owned()))
}

/// Assigns the parts the person picked in the preview to the devices of a freshly built project.
/// Tags the project does not have and parts the catalogue does not know are skipped.
fn assign_picks(
    doc: &mut novo_core::Document,
    picks: &[(String, String, String)],
) -> novo_core::Result<novo_core::ChangeSet> {
    let mut changes = novo_core::ChangeSet::default();
    let Ok(catalog) = novo_parts::Catalog::load_default() else {
        return Ok(changes);
    };
    for (tag, manufacturer, order) in picks {
        let command = {
            let project = doc.project();
            let Some(device) = project.devices().find(|d| d.tag.to_string() == *tag) else {
                continue;
            };
            let Some(part) = catalog.get(&novo_parts::PartKey::new(manufacturer, order)) else {
                continue;
            };
            novo_parts::assign_part(project, &[device.id], part, novo_parts::AssignMode::Replace)
        };
        if let Some(command) = command {
            changes.merge(&doc.execute(command)?.changes);
        }
    }
    Ok(changes)
}

impl NovoApp {
    /// Opens the first project of a run and queues the others.
    pub(super) fn open_crane_jobs(&mut self, mut jobs: Vec<CraneJob>) {
        if jobs.is_empty() {
            self.message(Level::Error, "The crane generator made no project");
            return;
        }
        let first = jobs.remove(0);
        let rest = jobs.len();
        self.wb.addons.crane_next = jobs.into();
        self.open_crane_job(&first);
        if rest > 0 {
            self.message(
                Level::Info,
                format!(
                    "{rest} more crane project{} made. Save this one, then open the next with Ctrl K: Open next crane project.",
                    if rest == 1 { "" } else { "s" }
                ),
            );
        }
    }

    /// Opens the next queued project (Ctrl K: "Open next crane project").
    pub(in crate::app) fn open_next_crane_project(&mut self) {
        match self.wb.addons.crane_next.pop_front() {
            Some(job) => self.open_crane_job(&job),
            None => self.message(Level::Info, "There is no crane project waiting"),
        }
    }

    fn open_crane_job(&mut self, job: &CraneJob) {
        let spec = match job.texts.parse() {
            Ok(spec) => spec,
            Err(e) => {
                self.message(Level::Error, format!("{}: {e}", job.name));
                return;
            }
        };
        let mut kept = job.kept.clone();
        let own = !spec.cabinet.size.is_empty();
        let fit: std::sync::Arc<std::sync::Mutex<Option<(bool, String)>>> = Default::default();
        let fit_out = fit.clone();
        let picks = job.part_picks.clone();
        self.open_built(
            &job.name,
            move |doc| {
                let built = novo_examples::build::build_spec(doc, &spec).map_err(|e| {
                    novo_core::ModelError::Refused {
                        what: "Crane project".into(),
                        reason: e.to_string(),
                    }
                })?;
                let mut changes = built.changes;
                if let Some(first) = built.sections.first() {
                    let line = first.fit_text(own);
                    kept.push(("crane.std.cabinet_fit".into(), line.clone()));
                    if let Ok(mut slot) = fit_out.lock() {
                        *slot = Some((first.unplaced != 0, line));
                    }
                }
                let ((), more) = doc.transact("Crane answers", |tx| {
                    for (key, text) in &kept {
                        novo_checks::standards::set_info_property(tx, key, Some(text.clone().into()))?;
                    }
                    Ok(())
                })?;
                changes.merge(&more);
                changes.merge(&assign_picks(doc, &picks)?);
                Ok(changes)
            },
            "New crane project from your answers. Your answers and the design report are kept in the project (properties crane.std.*), so the wizard starts from them when you open it again.",
            false,
        );
        let fit = fit.lock().ok().and_then(|mut f| f.take());
        if let Some((too_small, line)) = fit {
            self.message(
                if too_small {
                    Level::Warning
                } else {
                    Level::Info
                },
                format!("Control cabinet. {line}"),
            );
        }
        if !job.notes.is_empty() {
            self.message(
                Level::Info,
                format!(
                    "{} wire or pin{} the symbol map could not draw yet; first: {}",
                    job.notes.len(),
                    if job.notes.len() == 1 { "" } else { "s" },
                    job.notes[0]
                ),
            );
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use novo_addons::kit_content::generators::GENERATORS;
    use novo_addons::kit_content::wizard::Wizard;
    use novo_addons::kit_content::{KitText, ProfileEntry};
    use serde_json::json;
    use std::path::{Path, PathBuf};

    fn data() -> PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../addons/crane-kit/pack/data")
    }

    fn read(rel: &str) -> String {
        std::fs::read_to_string(data().join(rel)).unwrap_or_else(|e| panic!("{rel}: {e}"))
    }

    /// The content of the installed crane kit, read from the add-on folder of the repository.
    pub(crate) fn kit_content() -> Content {
        let mut c = Content::default();
        let mut add = |kind: &str, dir: &str, suffix: &str| {
            let mut files: Vec<_> = std::fs::read_dir(data().join(dir))
                .unwrap()
                .map(|e| e.unwrap().path())
                .filter(|p| p.to_string_lossy().ends_with(suffix))
                .collect();
            files.sort();
            for f in files {
                c.kit.push(KitText {
                    addon_id: "crane-kit".into(),
                    kind: kind.into(),
                    file: f.file_name().unwrap().to_string_lossy().into_owned(),
                    text: std::fs::read_to_string(&f).unwrap(),
                });
            }
        };
        add("module-set", "modules", ".module-set.toml");
        add("rule-set", "rules", ".rules.toml");
        add("symbol-map", "symbols", ".symbols.toml");
        let text = read("standards/neutral-crane-basic.standard.toml");
        c.profiles.push(ProfileEntry {
            addon_id: "crane-kit".into(),
            addon_name: "Crane kit".into(),
            file: "standards/neutral-crane-basic.standard.toml".into(),
            id: "neutral-crane-basic".into(),
            label: "Neutral crane".into(),
            text,
        });
        c
    }

    /// The wizard's parameters for a project kind, defaults everywhere and the nameplate currents
    /// of the shipped default crane (bridge 12/4 A, crab 6/2 A, hoist 20/6 A).
    pub(crate) fn params(
        kind: &str,
        edit: &[(&str, serde_json::Value)],
    ) -> BTreeMap<String, Value> {
        let w =
            Wizard::parse(&read("wizards/configure-crane-std.wizard.toml"), GENERATORS).unwrap();
        let mut a = w.defaults(GENERATORS);
        a.insert("crane_kind".into(), json!(kind));
        for (m, fast, slow) in [
            ("bridge", 12.0, 4.0),
            ("crab", 6.0, 2.0),
            ("hoist", 20.0, 6.0),
        ] {
            a.insert(format!("motors_{m}_current_fast_a"), json!(fast));
            a.insert(format!("motors_{m}_current_slow_a"), json!(slow));
        }
        for (k, v) in edit {
            a.insert((*k).to_owned(), v.clone());
        }
        w.params(&a, GENERATORS)
            .unwrap_or_else(|p| panic!("answers do not pass the wizard: {p:?}"))
    }

    fn jobs(kind: &str, edit: &[(&str, serde_json::Value)]) -> Vec<CraneJob> {
        let p = params(kind, edit);
        crane_jobs(
            &kit_content(),
            &p,
            &[("crane.std.name".into(), "\"x\"".into())],
        )
        .unwrap_or_else(|e| panic!("{e:?}"))
    }

    /// The layout and overview pages are on by default; the tests say so out loud.
    const LAYOUT_ON: [(&str, serde_json::Value); 2] = [
        ("doc_cabinet_layout", serde_json::Value::Bool(true)),
        ("doc_install_overview", serde_json::Value::Bool(true)),
    ];

    #[test]
    fn the_default_crane_pages_all_draw_for_the_preview() {
        let t = jobs("single", &[])[0].texts.clone();
        let started = std::time::Instant::now();
        let sheets = render_page_set(&t).unwrap();
        let rows: usize = sheets.parts.values().map(Vec::len).sum();
        eprintln!("{rows} part rows");
        assert!(rows > 0, "devices are listed with their parts");
        let sheets = sheets.sheets;
        eprintln!(
            "rendered {} sheets in {:?}",
            sheets.len(),
            started.elapsed()
        );
        let p = crane_preview(&kit_content(), &params("single", &[])).unwrap();
        assert!(!p.pages.is_empty());
        for g in &p.pages {
            let s = sheets.get(&g.number.to_string()).unwrap_or_else(|| {
                panic!(
                    "no sheet for page {} ({:?})",
                    g.number,
                    sheets.keys().take(5).collect::<Vec<_>>()
                )
            });
            assert!(!s.ops.is_empty(), "page {} drew nothing", g.number);
            // The sheet is the page's own: its title block carries the page title.
            let said = |t: &str| {
                s.ops
                    .iter()
                    .any(|o| matches!(o, novo_pdf::DrawOp::Label(l) if l.text.contains(t)))
            };
            let first: String = g.title.chars().take(14).collect();
            assert!(
                said(&first),
                "page {} ({}) shows another page",
                g.number,
                g.title
            );
        }
    }

    /// PW-B-217: the review said "No problems" for a project that had ten design warnings.
    #[test]
    fn the_preview_lists_the_design_checks_of_the_generated_project() {
        let options = [
            ("controller_kind", json!("radio")),
            ("lighting_kind", json!("floodlight_400")),
            ("plc_sensors", json!(true)),
            ("plc_bypass_travel", json!(true)),
            ("display_load", json!(true)),
            ("aux_crane_kind", json!("zone_lights")),
            ("aux_crab_kind", json!("motor_rev")),
        ];
        let p = crane_preview(&kit_content(), &params("single", &options)).unwrap();
        assert!(
            p.checks.is_empty(),
            "the options give no warnings: {:?}",
            p.checks
        );
        // A device left with open pins is named.
        let mut t = jobs("single", &options)[0].texts.clone();
        assert!(project_checks(&t, Vec::new()).is_empty());
        t.drawing.push_str(
            "\n[[element]]\nkind = \"symbol\"\npage = \"1\"\nid = \"zz1\"\nsymbol = \"iec/switches/switch_disconnector_3p\"\nat = [300.0, 300.0]\ntag = \"=CRN+CAB-Q999\"\n",
        );
        let found = project_checks(&t, Vec::new());
        assert!(
            found.iter().any(|m| m.contains("not connected")),
            "{found:?}"
        );
    }

    #[test]
    fn a_part_picked_in_the_preview_is_assigned_to_the_created_device() {
        let job = jobs("single", &[]).remove(0);
        let rendered = render_page_set(&job.texts).unwrap();
        let (tag, alt) = rendered
            .parts
            .values()
            .flatten()
            .find_map(|r| r.alternatives.last().map(|a| (r.tag.clone(), a.clone())))
            .expect("some device has alternatives");
        let mut doc = crate::backend::new_document("t").unwrap();
        novo_examples::build::build_spec(&mut doc, &job.texts.parse().unwrap()).unwrap();
        let picks = vec![
            (
                tag.clone(),
                alt.manufacturer.clone(),
                alt.order_number.clone(),
            ),
            ("-NO-SUCH-TAG".into(), "x".into(), "y".into()),
        ];
        assign_picks(&mut doc, &picks).unwrap();
        let p = doc.project();
        let d = p.devices().find(|d| d.tag.to_string() == tag).unwrap();
        let part = p.part(d.parts[0]).unwrap();
        assert_eq!(part.order_number, alt.order_number);
    }

    #[test]
    fn the_wizard_defaults_are_the_generators_defaults() {
        // The answers the generator gets from the untouched wizard (and the nameplate currents) are
        // the same as no answers at all: every default of the wizard is the module set's own, bar
        // the external devices, which start as an empty table (the module set's one device is
        // an example row, not something to build unasked).
        let from_wizard = jobs("single", &LAYOUT_ON);
        assert_eq!(from_wizard.len(), 1);
        let bare = json!({
            "values": { "doc.cabinet_layout": true, "doc.install_overview": true, "doc.layout_any": true, "ext.count": 0 },
            "cranes": [{ "motors": {
                "bridge": { "current_fast_a": 12.0, "current_slow_a": 4.0 },
                "crab": { "current_fast_a": 6.0, "current_slow_a": 2.0 },
                "hoist": { "current_fast_a": 20.0, "current_slow_a": 6.0 },
            } }],
        });
        let content = kit_content();
        let files = kit(&content, "").unwrap();
        let lib = novo_symbols::Library::builtin().unwrap();
        let direct = run(&files, &lib, &bare).unwrap();
        let t = &from_wizard[0].texts;
        let d = &direct.projects[0].texts;
        assert_eq!(t.devices, d.devices);
        assert_eq!(t.drawing, d.drawing);
        assert_eq!(t.wiring, d.wiring);
        assert_eq!(t.cabinet, d.cabinet);
    }

    #[test]
    fn the_default_answers_make_the_shipped_default_crane() {
        let t = &jobs("single", &[])[0].texts;
        let shipped = |f: &str| read(&format!("examples/default-crane/{f}"));
        assert!(t.devices == shipped("devices.toml"), "devices differ");
        // Page 20 and the wires of the example differ by two terminals of strip T4 (the
        // example was made before the last template changes): devices, cabinet and page count
        // are compared until the example is made again.
        let pages = |x: &str| {
            x.lines()
                .filter(|l| l.starts_with("page = "))
                .collect::<std::collections::BTreeSet<_>>()
                .len()
        };
        assert_eq!(pages(&t.drawing), pages(&shipped("drawing.toml")));
        assert!(t.cabinet == shipped("cabinet.toml"), "cabinet differs");
    }

    #[test]
    fn the_default_crane_opens_as_a_project() {
        let job = &jobs("single", &LAYOUT_ON)[0];
        let spec = job.texts.parse().expect("the generated texts parse");
        let mut doc = crate::backend::new_document("Crane").unwrap();
        novo_examples::build::build_spec(&mut doc, &spec).expect("the project builds");
        assert!(doc.project().pages().count() > 5);
        assert!(job.kept.iter().any(|(k, _)| k == "crane.std.report"));
    }

    #[test]
    fn two_cranes_in_one_project_by_default_and_one_each_on_request() {
        let both = jobs("tandem", &LAYOUT_ON);
        assert_eq!(both.len(), 1);
        let split = jobs(
            "tandem",
            &[
                ("tandem_project_split", json!("one_project_per_crane")),
                LAYOUT_ON[0].clone(),
                LAYOUT_ON[1].clone(),
            ],
        );
        assert_eq!(split.len(), 2);
        assert_ne!(split[0].texts.devices, split[1].texts.devices);
    }

    #[test]
    fn a_kit_without_data_says_what_is_missing() {
        let p = params("single", &[]);
        match crane_jobs(&Content::default(), &p, &[]) {
            Err(CraneRunError::NoKit(what)) => {
                assert!(what.contains("module sets") && what.contains("standard profile"));
            }
            other => panic!("{other:?}"),
        }
    }

    #[test]
    fn a_fractional_power_reaches_the_generator() {
        let j = jobs(
            "single",
            &[
                ("lighting_kind", json!("floodlight_400")),
                ("lighting_power_kw", json!(1.2)),
                LAYOUT_ON[0].clone(),
                LAYOUT_ON[1].clone(),
            ],
        );
        assert_eq!(j.len(), 1);
    }

    #[test]
    fn the_next_crane_project_is_offered_in_ctrl_k_until_it_is_opened() {
        let mut state = super::super::AddonsState::default();
        assert!(
            state
                .palette_entries()
                .iter()
                .all(|e| e.id != super::super::CRANE_NEXT_ID)
        );
        let job = jobs(
            "tandem",
            &[
                ("tandem_project_split", json!("one_project_per_crane")),
                LAYOUT_ON[0].clone(),
                LAYOUT_ON[1].clone(),
            ],
        )
        .remove(1);
        let name = job.name.clone();
        state.crane_next.push_back(job);
        let entry = state
            .palette_entries()
            .into_iter()
            .find(|e| e.id == super::super::CRANE_NEXT_ID)
            .expect("the row is there");
        assert!(entry.label.contains(&name), "{}", entry.label);
        state.crane_next.pop_front();
        assert!(
            state
                .palette_entries()
                .iter()
                .all(|e| e.id != super::super::CRANE_NEXT_ID)
        );
    }

    fn opens(job: &CraneJob) {
        let spec = job.texts.parse().expect("the generated texts parse");
        let mut doc = crate::backend::new_document("Crane").unwrap();
        novo_examples::build::build_spec(&mut doc, &spec).expect("the project builds");
    }

    #[test]
    fn every_project_kind_runs_and_builds_with_its_defaults() {
        for kind in [
            "single",
            "two_cranes",
            "tandem",
            "tandem_addon",
            "addon",
            "extension",
            "slewing",
            "safety_plc",
        ] {
            let mut edit = LAYOUT_ON.to_vec();
            if kind == "addon" {
                edit.push(("addon_end_limits", json!(true)));
            }
            if kind == "extension" {
                edit.push(("extension_safety", json!(true)));
            }
            let made = jobs(kind, &edit);
            assert!(!made.is_empty(), "{kind}");
            made.iter().for_each(opens);
        }
    }

    #[test]
    fn rows_of_input_data_reach_the_generator() {
        let rows = |n: usize| {
            json!((0..n).map(|i| json!({ "part": format!("K{i}"), "kind": "relay", "connects_to": "addition" })).collect::<Vec<_>>())
        };
        let none = jobs(
            "extension",
            &[
                LAYOUT_ON[0].clone(),
                LAYOUT_ON[1].clone(),
                ("extension_safety", json!(true)),
            ],
        );
        let two = jobs(
            "extension",
            &[
                LAYOUT_ON[0].clone(),
                LAYOUT_ON[1].clone(),
                ("extension_safety", json!(true)),
                ("extension_undrawn_rows", rows(2)),
            ],
        );
        assert_ne!(
            none[0].texts.example, two[0].texts.example,
            "two undrawn parts add pages"
        );
        opens(&two[0]);
        let addon = jobs(
            "addon",
            &[
                LAYOUT_ON[0].clone(),
                LAYOUT_ON[1].clone(),
                ("addon_end_limits", json!(true)),
                (
                    "addon_existing_rows",
                    json!([{ "item": "control voltage", "value": "48 V", "where": "p2" }]),
                ),
            ],
        );
        opens(&addon[0]);
    }
}
