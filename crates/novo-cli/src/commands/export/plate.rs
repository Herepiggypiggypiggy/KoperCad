//! `export plate | drill-plan | template`: the mounting plate drawings.
use std::io::Write;
use std::path::{Path, PathBuf};

use novo_core::Project;

use crate::commands::{print, read, write_output};
use crate::{Failure, exit};

/// The enclosure named by `tag`, or the only enclosure that has a plate.
pub(crate) fn pick_enclosure(
    project: &Project,
    tag: Option<&str>,
) -> Result<(novo_core::StructureId, novo_core::DeviceTag), Failure> {
    let usage = |text: String| Failure::new(exit::USAGE, text);
    let with_plate: Vec<_> = project
        .structures()
        .filter(|s| s.enclosure && s.plate.is_some())
        .collect();
    let chosen = match tag {
        Some(tag) => {
            let wanted = tag.trim().to_lowercase();
            let all = project.structures().filter(|s| s.enclosure);
            let found = all
                .into_iter()
                .find(|s| s.tag.to_string().to_lowercase() == wanted)
                // `+CAB1` also names `=A1+CAB1`.
                .or_else(|| {
                    novo_core::DeviceTag::parse(tag.trim())
                        .ok()
                        .filter(|t| t.function.is_empty())
                        .and_then(|t| novo_layout::model::panel_enclosure(project, &t))
                });
            found.ok_or_else(|| usage(format!("there is no enclosure `{tag}`")))?
        }
        None => match with_plate.as_slice() {
            [one] => one,
            [] => return Err(usage("no enclosure has a mounting plate".into())),
            _ => {
                let tags: Vec<String> = with_plate.iter().map(|s| s.tag.to_string()).collect();
                return Err(usage(format!(
                    "several enclosures have a plate, pick one with --enclosure: {}",
                    tags.join(", ")
                )));
            }
        },
    };
    Ok((chosen.id, chosen.tag.clone()))
}

/// The plate PDF of one enclosure: the one named by `tag`, or the only
/// enclosure that has a plate.
/// What an export that writes drawings can be asked to write.
pub(crate) enum OutputKind {
    Pdf,
    Dxf,
}

/// `.pdf` or `.dxf` (any case); anything else is refused, so a file named
/// `.dxf` never holds a PDF and the other way round.
pub(crate) fn output_kind(output: &Path, command: &str) -> Result<OutputKind, Failure> {
    if novo_py::is_project_path(output) {
        // `write_output` says why a project file is never overwritten.
        return Ok(OutputKind::Pdf);
    }
    match output
        .extension()
        .and_then(|e| e.to_str())
        .map(str::to_ascii_lowercase)
        .as_deref()
    {
        Some("pdf") => Ok(OutputKind::Pdf),
        Some("dxf") => Ok(OutputKind::Dxf),
        _ => Err(Failure::new(
            exit::USAGE,
            format!(
                "`kopercad-cli {command}` writes a .pdf or a .dxf: {} is neither",
                output.display()
            ),
        )),
    }
}

/// `output` must be a `.pdf`: these commands have no other format.
pub(crate) fn pdf_only(output: &Path, command: &str) -> Result<(), Failure> {
    if novo_py::is_project_path(output) {
        return Ok(());
    }
    match output
        .extension()
        .and_then(|e| e.to_str())
        .map(str::to_ascii_lowercase)
        .as_deref()
    {
        Some("pdf") => Ok(()),
        _ => Err(Failure::new(
            exit::USAGE,
            format!(
                "`kopercad-cli {command}` writes a PDF: give a .pdf output, not {}",
                output.display()
            ),
        )),
    }
}

/// `plate.dxf` for sheet 0, `plate 2.dxf`, `plate 3.dxf` for the next sheets
/// (the names the app gives them).
pub(crate) fn numbered(output: &Path, sheet: usize) -> PathBuf {
    if sheet == 0 {
        return output.to_owned();
    }
    let stem = output
        .file_stem()
        .map(|s| s.to_string_lossy().into_owned())
        .unwrap_or_default();
    let ext = output
        .extension()
        .map(|e| e.to_string_lossy().into_owned())
        .unwrap_or_default();
    output.with_file_name(format!("{stem} {}.{ext}", sheet + 1))
}

pub(crate) fn plate_pdf(project: &Project, tag: Option<&str>) -> Result<Vec<u8>, Failure> {
    let (id, tag) = pick_enclosure(project, tag)?;
    let (docs, _table) = novo_layout::model::plate_documents(project, id)
        .ok_or_else(|| Failure::new(exit::USAGE, format!("{tag} has no mounting plate")))?;
    Ok(novo_pdf::plate::export_plate_pdf(
        &docs,
        &project.info().name,
    ))
}

/// `export plate`.
pub(crate) fn plate(
    file: PathBuf,
    output: PathBuf,
    enclosure: Option<String>,
    out: &mut dyn Write,
) -> Result<i32, Failure> {
    let project = read(&file)?;
    match output_kind(&output, "export plate")? {
        OutputKind::Dxf => {
            let (id, tag) = pick_enclosure(&project, enclosure.as_deref())?;
            let (docs, _table) = novo_layout::model::plate_documents(&project, id)
                .ok_or_else(|| Failure::new(exit::USAGE, format!("{tag} has no mounting plate")))?;
            for (n, doc) in docs.iter().enumerate() {
                let path = numbered(&output, n);
                let text = novo_interop::dxf::write_dxf(&novo_interop::plate::plate_dxf(doc));
                write_output(&file, &path, text.as_bytes(), out)?;
            }
        }
        OutputKind::Pdf => {
            let bytes = plate_pdf(&project, enclosure.as_deref())?;
            write_output(&file, &output, &bytes, out)?;
        }
    }
    Ok(exit::OK)
}

/// `export drill-plan`.
pub(crate) fn drill_plan(
    file: PathBuf,
    output: PathBuf,
    enclosure: Option<String>,
    out: &mut dyn Write,
) -> Result<i32, Failure> {
    pdf_only(&output, "export drill-plan")?;
    let project = read(&file)?;
    let chosen = pick_enclosure(&project, enclosure.as_deref())?;
    let plan = novo_layout::model::drill_plan(&project, chosen.0, &project.info().name)
        .ok_or_else(|| Failure::new(exit::USAGE, format!("{} has no mounting plate", chosen.1)))?;
    if plan.sheets.is_empty() {
        return Err(Failure::new(
            exit::USAGE,
            format!(
                "nothing to drill on {} yet: place devices that have a hole pattern, or add a rail",
                chosen.1
            ),
        ));
    }
    let bytes = novo_pdf::drill_plan::export_drill_plan_pdf(&plan);
    write_output(&file, &output, &bytes, out)?;
    Ok(exit::OK)
}

/// `export template`.
pub(crate) fn template(
    file: PathBuf,
    output: PathBuf,
    enclosure: Option<String>,
    paper: String,
    cards: Option<PathBuf>,
    scale_check: Option<PathBuf>,
    out: &mut dyn Write,
) -> Result<i32, Failure> {
    let paper = match paper.to_lowercase().as_str() {
        "a4" => novo_layout::template::Paper::A4,
        "a3" => novo_layout::template::Paper::A3,
        other => {
            return Err(Failure::new(
                exit::USAGE,
                format!("unknown paper {other:?}: use a4 or a3"),
            ));
        }
    };
    pdf_only(&output, "export template")?;
    let project = read(&file)?;
    let chosen = pick_enclosure(&project, enclosure.as_deref())?;
    let name = project.info().name.clone();
    let (sheets, _) = novo_layout::model::template_documents(&project, chosen.0)
        .ok_or_else(|| Failure::new(exit::USAGE, format!("{} has no mounting plate", chosen.1)))?;
    let pages = sheets.iter().fold(0usize, |n, sh| {
        n.saturating_add(novo_pdf::template::page_count(sh, paper))
    });
    if pages > novo_layout::template::MAX_TEMPLATE_PAGES {
        // Refuse before drawing anything: a plate this large is a data entry slip
        // (metres typed as millimetres) and the file would be hundreds of megabytes.
        return Err(Failure::new(
            exit::USAGE,
            format!(
                "the drilling template of {} would take {pages} pages (the limit is {}): check the plate size, or use `export plate` for the one-sheet drawing",
                chosen.1,
                novo_layout::template::MAX_TEMPLATE_PAGES
            ),
        ));
    }
    let bytes = novo_pdf::template::export_template_pdf(&sheets, &name, paper);
    write_output(&file, &output, &bytes, out)?;
    if let Some(first) = sheets.first()
        && let Some(note) =
            novo_layout::template::large_template_note(pages, first.width, first.height)
    {
        print(out, &note)?;
    }
    if let Some(path) = cards {
        match novo_pdf::template_cards::export_cutout_cards_pdf(&sheets, &name) {
            Some(c) => {
                write_output(&file, &path, &c.pdf, out)?;
                print(out, &format!("{} cut-outs on {} cards", c.cutouts, c.pages))?;
            }
            None => print(out, "No cut-outs to put on cards")?,
        }
    }
    if let Some(path) = scale_check {
        let bytes = novo_pdf::template_cards::export_scale_check_pdf(&name);
        write_output(&file, &path, &bytes, out)?;
    }
    Ok(exit::OK)
}
