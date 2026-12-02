//! `kopercad-cli import sheet | eplan | crane`.
use std::io::Write;
use std::path::Path;

use novo_core::Project;
use novo_storage::ProjectFile;
use serde_json::{Value, json};

use crate::cli::ResolveSide;
use crate::commands::{print, read};
use crate::{Failure, exit};

/// `kopercad-cli import eplan`: previews a PXF file as an import, and with
/// `output` writes the imported project to a new file.
pub(crate) fn import_eplan(
    pxf: &Path,
    project: Option<&Path>,
    json: bool,
    output: Option<&Path>,
    lang: &str,
    out: &mut dyn Write,
) -> Result<i32, Failure> {
    use novo_interop::eplan::pxf::{PxfOptions, plan_pxf, read_pxf};

    check_import_output(output)?;
    let base = match project {
        Some(path) => read(path)?,
        None => Project::new(
            pxf.file_stem()
                .map(|n| n.to_string_lossy().into_owned())
                .unwrap_or_else(|| "EPLAN import".into()),
        ),
    };
    let file = std::fs::File::open(pxf)
        .map_err(|e| Failure::new(exit::READ, format!("cannot read {}: {e}", pxf.display())))?;
    let parsed = read_pxf(std::io::BufReader::new(file))
        .map_err(|e| Failure::new(exit::READ, format!("cannot import {}: {e}", pxf.display())))?;
    let plan = plan_pxf(
        &base,
        &parsed,
        &PxfOptions {
            lang: lang.to_string(),
            ..PxfOptions::default()
        },
    );
    finish_import(plan, base, json, output, out)
}

/// An import never replaces a project file: the output must be a new
/// `.novo` name.
pub(crate) fn check_import_output(output: Option<&Path>) -> Result<(), Failure> {
    if let Some(path) = output
        && (!novo_py::is_project_path(path) || path.exists())
    {
        let why = if path.exists() {
            "already exists; import never replaces a project file"
        } else {
            "is not a .novo project file name"
        };
        return Err(Failure::new(
            exit::WRITE,
            format!("cannot write {}: it {why}", path.display()),
        ));
    }
    Ok(())
}

/// Prints the plan's report and, with `output`, writes the project.
pub(crate) fn finish_import(
    plan: novo_interop::eplan::pxf::PxfPlan,
    base: Project,
    json: bool,
    output: Option<&Path>,
    out: &mut dyn Write,
) -> Result<i32, Failure> {
    let report = plan.report();
    let mut written = false;
    if let Some(path) = output {
        let mut doc = novo_core::Document::new(base);
        plan.apply(&mut doc)
            .map_err(|e| Failure::new(exit::USAGE, e.to_string()))?;
        ProjectFile::create(path, doc.project()).map_err(|e| {
            Failure::new(exit::WRITE, format!("cannot write {}: {e}", path.display()))
        })?;
        written = true;
    }
    if json {
        let moved: Vec<Value> = report
            .moved
            .iter()
            .map(|(what, n)| json!({"what": what, "count": n}))
            .collect();
        let not_carried: Vec<Value> = report
            .lossy
            .iter()
            .map(|l| json!({"what": l.what, "count": l.count, "why": l.why}))
            .collect();
        let guessed: Vec<Value> = report
            .guessed
            .iter()
            .map(|l| json!({"what": l.what, "count": l.count, "why": l.why}))
            .collect();
        let doc = json!({
            "summary": plan.summary(),
            "creates": plan.creates(),
            "existing": plan.existing,
            "carried": moved,
            "not_carried": not_carried,
            "guessed": guessed,
            "notes": report.notes,
            "written": written,
        });
        print(out, &doc.to_string())?;
    } else {
        print(out, &report.text())?;
        if written {
            print(out, "Written.")?;
        }
    }
    Ok(exit::OK)
}

/// `kopercad-cli import crane`: previews a crane configurator output as an
/// import, and with `output` writes the imported project to a new file.
pub(crate) fn import_crane(
    path: &Path,
    project: Option<&Path>,
    json: bool,
    output: Option<&Path>,
    lang: &str,
    out: &mut dyn Write,
) -> Result<i32, Failure> {
    use novo_interop::eplan::crane::plan_crane;
    use novo_interop::eplan::pxf::PxfOptions;

    check_import_output(output)?;
    let base = match project {
        Some(p) => read(p)?,
        None => Project::new("Crane import"),
    };
    let (plan, _, _) = plan_crane(
        &base,
        path,
        &PxfOptions {
            lang: lang.to_string(),
            ..PxfOptions::default()
        },
    )
    .map_err(|e| Failure::new(exit::READ, format!("cannot import {}: {e}", path.display())))?;
    finish_import(plan, base, json, output, out)
}

/// `kopercad-cli import sheet`: previews the sheet, and with `output`
/// writes the imported project to a new file.
pub(crate) fn import_sheet(
    file: &Path,
    sheet: &Path,
    json: bool,
    output: Option<&Path>,
    resolve: Option<ResolveSide>,
    skip: &[String],
    out: &mut dyn Write,
) -> Result<i32, Failure> {
    use novo_interop::sheets::{Resolution, plan_import_with, read_file};

    let project = read(file)?;
    let name = sheet
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default();
    let bytes = std::fs::read(sheet)
        .map_err(|e| Failure::new(exit::READ, format!("cannot read {}: {e}", sheet.display())))?;
    let book = read_file(&name, &bytes)
        .map_err(|e| Failure::new(exit::READ, format!("cannot import {name}: {e}")))?;
    let mut skipped = Vec::new();
    for spec in skip {
        let parsed = spec.split_once(':').and_then(|(table, line)| {
            let kind = novo_interop::sheets::TableKind::from_name(table)?;
            Some((kind, line.trim().parse::<usize>().ok()?))
        });
        match parsed {
            Some(row) => skipped.push(row),
            None => {
                return Err(Failure::new(
                    exit::USAGE,
                    format!("--skip wants SHEET:ROW such as Devices:5, not {spec:?}"),
                ));
            }
        }
    }
    // Check the output before any work is shown as done.
    if let Some(path) = output
        && (!novo_py::is_project_path(path) || path.exists())
    {
        let why = if path.exists() {
            "already exists; import never replaces a project file"
        } else {
            "is not a .novo project file name"
        };
        return Err(Failure::new(
            exit::WRITE,
            format!("cannot write {}: it {why}", path.display()),
        ));
    }
    let catalog = novo_parts::Catalog::load_default().unwrap_or_default();
    let mut plan = plan_import_with(&project, &book, &catalog);
    match resolve {
        Some(ResolveSide::Sheet) => plan.resolve(Resolution::Sheet),
        Some(ResolveSide::Project) => plan.resolve(Resolution::Project),
        None => {}
    }
    for index in 0..plan.changes.len() {
        let change = &plan.changes[index];
        if skipped.contains(&(change.table, change.line)) {
            plan.select(index, false);
        }
    }
    for index in 0..plan.new_devices.len() {
        if skipped.contains(&(
            novo_interop::sheets::TableKind::Devices,
            plan.new_devices[index].line,
        )) {
            plan.select_new(index, false);
        }
    }
    let mut written = false;
    if let Some(path) = output
        && let Some(command) = plan
            .command(&project)
            .map_err(|e| Failure::new(exit::USAGE, e.to_string()))?
    {
        let mut doc = novo_core::Document::new(project.clone());
        doc.execute(command)
            .map_err(|e| Failure::new(exit::USAGE, e.to_string()))?;
        ProjectFile::create(path, doc.project()).map_err(|e| {
            Failure::new(exit::WRITE, format!("cannot write {}: {e}", path.display()))
        })?;
        written = true;
    }
    if json {
        let changes: Vec<Value> = plan
            .changes
            .iter()
            .map(|c| {
                json!({
                    "sheet": c.table.name(),
                    "row": c.line,
                    "item": c.item,
                    "column": c.header,
                    "before": c.before,
                    "after": c.after,
                    "conflict": c.conflict.is_some(),
                    "applied": c.selected,
                })
            })
            .collect();
        let new_devices: Vec<Value> = plan
            .new_devices
            .iter()
            .map(|n| {
                json!({
                    "row": n.line,
                    "tag": n.tag.to_string(),
                    "description": n.description,
                    "kind": format!("{:?}", n.kind),
                    "order_number": n.order_number(),
                    "applied": n.selected,
                })
            })
            .collect();
        let rejected: Vec<Value> = plan
            .rejected
            .iter()
            .map(|r| {
                json!({
                    "sheet": r.table.name(),
                    "row": r.line,
                    "item": r.item,
                    "reasons": r.reasons,
                })
            })
            .collect();
        let value = json!({
            "summary": plan.summary(),
            "changes": changes,
            "new_devices": new_devices,
            "rejected": rejected,
            "warnings": plan.warnings,
            "notes": plan.notes,
            "rows_unchanged": plan.rows_unchanged,
            "written": written,
        });
        print(out, &format!("{value:#}"))?;
    } else {
        for c in &plan.changes {
            let mark = match (&c.conflict, c.selected) {
                (Some(_), _) => "conflict",
                (None, true) => "change",
                (None, false) => "skipped",
            };
            let shown = |v: &str| {
                if v.is_empty() {
                    "(empty)".to_owned()
                } else {
                    v.to_owned()
                }
            };
            print(
                out,
                &format!(
                    "{mark}: {} row {} {}: {} = {} -> {}",
                    c.table.name(),
                    c.line,
                    c.item,
                    c.header,
                    shown(&c.before),
                    shown(&c.after)
                ),
            )?;
        }
        for n in &plan.new_devices {
            let mark = if n.selected { "new" } else { "skipped" };
            let order = n
                .order_number()
                .map_or(String::new(), |o| format!(", order number {o}"));
            print(
                out,
                &format!(
                    "{mark}: Devices row {} {}: {:?}{order}, {:?}",
                    n.line, n.tag, n.description, n.kind
                ),
            )?;
        }
        for r in &plan.rejected {
            let item = if r.item.is_empty() {
                String::new()
            } else {
                format!(" ({})", r.item)
            };
            print(
                out,
                &format!(
                    "rejected: {} row {}{item}: {}",
                    r.table.name(),
                    r.line,
                    r.reasons.join("; ")
                ),
            )?;
        }
        for text in &plan.warnings {
            print(out, &format!("warning: {text}"))?;
        }
        for text in &plan.notes {
            print(out, &format!("note: {text}"))?;
        }
        print(out, &plan.summary())?;
        match (output, written) {
            (Some(path), true) => print(out, &format!("wrote {}", path.display()))?,
            (Some(_), false) => print(out, "nothing to apply, no file written")?,
            (None, _) => print(out, "preview only: give --output <new.novo> to apply")?,
        }
    }
    Ok(if plan.rejected.is_empty() {
        exit::OK
    } else {
        exit::PROBLEMS
    })
}
