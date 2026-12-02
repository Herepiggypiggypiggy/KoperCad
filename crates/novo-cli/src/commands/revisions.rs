//! `kopercad-cli revisions list | diff`.
use std::io::Write;
use std::path::PathBuf;

use novo_core::Project;
use novo_py::{comparison_json, group_name, kind_name, page_label, revisions_json};
use novo_revisions::{Comparison, FieldChange, Side, group_of};
use novo_storage::ProjectFile;

use crate::commands::{print, read, read_failure};
use crate::{Failure, exit};

/// One field as `name: old -> new`, with the plain-words note after it.
pub(crate) fn field_text(f: &FieldChange) -> String {
    let show = |v: &Option<String>| v.clone().unwrap_or_else(|| "(none)".into());
    let values = format!("{}: {} -> {}", f.name, show(&f.old), show(&f.new));
    match &f.note {
        Some(note) => format!("{values} ({note})"),
        None => values,
    }
}

pub(crate) fn comparison_text(
    project: &Project,
    from: &str,
    to: &str,
    c: &Comparison,
) -> Vec<String> {
    if c.is_empty() {
        return vec![format!("No differences between {from} and {to}")];
    }
    let mut lines = vec![format!("{from} -> {to}")];
    let mut rows: Vec<_> = c.rows.iter().collect();
    // Stable, so rows keep their page order within a group.
    rows.sort_by_key(|r| group_of(r.id));
    let mut group = None;
    for r in rows {
        let g = group_of(r.id);
        if group != Some(g) {
            lines.push(format!("{}:", group_name(g)));
            group = Some(g);
        }
        let page = page_label(project, r.page).map_or_else(String::new, |p| format!(" (page {p})"));
        lines.push(format!("  {} {}{page}", kind_name(&r.kind), r.label));
        for f in &r.fields {
            lines.push(format!("    {}", field_text(f)));
        }
    }
    for f in &c.info {
        lines.push(format!("project info {}", field_text(f)));
    }
    for s in &c.sheets {
        lines.push(format!("sheet {} ({}): {:?}", s.name, s.report, s.kind));
    }
    lines
}

/// `revisions list`.
pub(crate) fn list(file: PathBuf, json: bool, out: &mut dyn Write) -> Result<i32, Failure> {
    let project = read(&file)?;
    let file_ = ProjectFile::read_only(&file).map_err(|e| read_failure(&file, &e))?;
    let kept = file_.snapshot_revisions().unwrap_or_default();
    let rows: Vec<_> = project
        .revisions()
        .map(|r| (r, kept.contains(&r.id)))
        .collect();
    if json {
        print(out, &format!("{:#}", revisions_json(&project, &kept)))?;
    } else if rows.is_empty() {
        print(out, "No revisions issued yet")?;
    } else {
        for (r, kept) in rows {
            let copy = if kept { "" } else { "  (no kept copy)" };
            print(
                out,
                &format!(
                    "{}  {}  {}  {}{copy}",
                    r.index, r.date, r.author, r.description
                ),
            )?;
            if !r.note().is_empty() {
                print(out, &format!("    Note: {}", r.note().replace('\n', " ")))?;
            }
        }
    }
    Ok(exit::OK)
}

/// `revisions diff`.
pub(crate) fn diff(
    file: PathBuf,
    from: String,
    to: String,
    json: bool,
    out: &mut dyn Write,
) -> Result<i32, Failure> {
    let file_ = ProjectFile::read_only(&file).map_err(|e| read_failure(&file, &e))?;
    let project = file_.load().map_err(|e| read_failure(&file, &e))?;
    let side = |name: &str| -> Result<Side, Failure> {
        if name.eq_ignore_ascii_case("now") {
            return Ok(Side::Now);
        }
        project
            .revision_by_index(name)
            .map(|r| Side::Revision(r.id))
            .ok_or_else(|| {
                Failure::new(
                    exit::USAGE,
                    format!("no revision `{name}` (use an index from `revisions list`, or `now`)"),
                )
            })
    };
    let (a, b) = (side(&from)?, side(&to)?);
    let comparison = novo_revisions::compare(&project, |id| file_.snapshot(id), a, b)
        .map_err(|e| Failure::new(exit::READ, e.to_string()))?;
    if json {
        print(
            out,
            &format!("{:#}", comparison_json(&project, &from, &to, &comparison)),
        )?;
    } else {
        for line in comparison_text(&project, &from, &to, &comparison) {
            print(out, &line)?;
        }
    }
    Ok(exit::OK)
}
