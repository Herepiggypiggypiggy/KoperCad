//! `export eplan | json | aml | step | plc | dxf` and `convert-dwg`: files for other programs.
use std::io::Write;
use std::path::{Path, PathBuf};

use novo_core::{PageId, Project};
use novo_editor::art::LibraryArt;

use crate::commands::export::pdf::{file_stem, select_pages};
use crate::commands::{now_secs, print, read, write_output};
use crate::{Failure, exit};

/// STEP files of the project's enclosures: one `.stp` file, or a directory
/// with one file per enclosure.
pub(crate) fn export_step(
    project: &Project,
    input: &Path,
    output: &Path,
    only: Option<&str>,
    out: &mut dyn Write,
) -> Result<(), Failure> {
    let options = novo_interop::step::StepOptions {
        created: novo_interop::step::iso_utc(now_secs()),
        ..Default::default()
    };
    let mut files = novo_interop::step::export_all(project, &options);
    if let Some(tag) = only {
        let wanted = novo_core::DeviceTag::parse(tag)
            .map_err(|e| Failure::new(exit::USAGE, format!("--enclosure {tag}: {e}")))?
            .to_string();
        files.retain(|f| f.tag == wanted);
    }
    if files.is_empty() {
        return Err(Failure::new(
            exit::USAGE,
            "no enclosure with a mounting plate to export (set its plate size first)",
        ));
    }
    let is_file = output
        .extension()
        .is_some_and(|e| e.eq_ignore_ascii_case("stp") || e.eq_ignore_ascii_case("step"));
    if is_file {
        let [one] = files.as_slice() else {
            return Err(Failure::new(
                exit::USAGE,
                "several enclosures: give a directory as output, or pick one with --enclosure",
            ));
        };
        write_output(input, output, one.export.text.as_bytes(), out)?;
        print(out, &one.export.report.text())?;
    } else {
        std::fs::create_dir_all(output).map_err(|e| {
            Failure::new(
                exit::WRITE,
                format!("cannot create {}: {e}", output.display()),
            )
        })?;
        for f in &files {
            let name = format!("{}.stp", file_stem(&f.tag));
            write_output(input, &output.join(name), f.export.text.as_bytes(), out)?;
        }
        print(out, &format!("{} STEP files written", files.len()))?;
    }
    Ok(())
}

/// GLB files of the project's enclosures: one `.glb` file, or a directory
/// with one file per enclosure.
pub(crate) fn export_glb(
    project: &Project,
    input: &Path,
    output: &Path,
    only: Option<&str>,
    out: &mut dyn Write,
) -> Result<(), Failure> {
    let mut files = novo_interop::glb::export_all(project);
    if let Some(tag) = only {
        let wanted = novo_core::DeviceTag::parse(tag)
            .map_err(|e| Failure::new(exit::USAGE, format!("--enclosure {tag}: {e}")))?
            .to_string();
        files.retain(|f| f.tag == wanted);
    }
    if files.is_empty() {
        return Err(Failure::new(
            exit::USAGE,
            "no enclosure with a mounting plate to export (set its plate size first)",
        ));
    }
    if output
        .extension()
        .is_some_and(|e| e.eq_ignore_ascii_case("glb"))
    {
        let [one] = files.as_slice() else {
            return Err(Failure::new(
                exit::USAGE,
                "several enclosures: give a directory as output, or pick one with --enclosure",
            ));
        };
        write_output(input, output, &one.bytes, out)?;
        print(
            out,
            &format!("{}: {} KB", one.tag, one.bytes.len().div_ceil(1024)),
        )?;
    } else {
        std::fs::create_dir_all(output).map_err(|e| {
            Failure::new(
                exit::WRITE,
                format!("cannot create {}: {e}", output.display()),
            )
        })?;
        for f in &files {
            let name = format!("{}.glb", file_stem(&f.tag));
            write_output(input, &output.join(name), &f.bytes, out)?;
        }
        print(out, &format!("{} GLB files written", files.len()))?;
    }
    Ok(())
}

/// Writes the pages as DXF: one `.dxf` file when `output` ends in `.dxf`
/// (exactly one page), otherwise one file per page in the directory.
pub(crate) fn export_plc(
    project: &Project,
    input: &Path,
    format: &str,
    output: &Path,
    spares: bool,
    out: &mut dyn Write,
) -> Result<(), Failure> {
    let format = novo_plc::link::LinkFormat::from_key(format).ok_or_else(|| {
        Failure::new(
            exit::USAGE,
            format!("unknown format {format:?}: use csv, plcopen, tia, studio5000 or hardware"),
        )
    })?;
    let library = novo_py::library().map_err(|e| Failure::new(exit::UNAVAILABLE, e.to_string()))?;
    let index = novo_plc::PlcIndex::build(project, library);
    if index.cards().is_empty() {
        return Err(Failure::new(exit::USAGE, "the project has no PLC cards"));
    }
    let options = novo_plc::link::ExportOptions {
        include_spares: spares,
        stamp: String::new(),
        project: project.info().name.clone(),
    };
    let exported = novo_plc::link::export(project, &index, format, &options);
    std::fs::create_dir_all(output).map_err(|e| {
        Failure::new(
            exit::WRITE,
            format!("cannot create {}: {e}", output.display()),
        )
    })?;
    let stem = file_stem(&input.file_stem().unwrap_or_default().to_string_lossy());
    for file in &exported.files {
        let name = if file.suffix.is_empty() {
            format!("{stem} PLC.{}", file.extension)
        } else {
            format!("{stem} PLC {}.{}", file_stem(&file.suffix), file.extension)
        };
        // Only an earlier export of ours is replaced; a file with the same
        // name that anyone else saved stays and the new one takes `... 2`.
        let wanted = output.join(&name);
        let mut path = wanted.clone();
        for n in 2.. {
            let ours = std::fs::read(&path)
                .map_or(true, |old| novo_plc::link::is_own_export(format, &old));
            if ours {
                break;
            }
            path = output.join(match name.rsplit_once('.') {
                Some((base, ext)) => format!("{base} {n}.{ext}"),
                None => format!("{name} {n}"),
            });
        }
        write_output(input, &path, &file.bytes, out)?;
        if path != wanted {
            print(
                out,
                &format!(
                    "note: {} is not an export of ours, so it was kept",
                    wanted.display()
                ),
            )?;
        }
        print(out, &format!("{} ({} tags)", path.display(), file.tags))?;
    }
    for warning in &exported.warnings {
        print(out, &format!("note: {warning}"))?;
    }
    let tool = match format {
        novo_plc::link::LinkFormat::PlcOpen => Some("CODESYS"),
        novo_plc::link::LinkFormat::Tia => Some("TIA Portal"),
        novo_plc::link::LinkFormat::Studio5000 => Some("Studio 5000"),
        _ => None,
    };
    if let Some(tool) = tool {
        print(
            out,
            &format!("note: not yet tried in {tool}; import it into a test project first"),
        )?;
    }
    Ok(())
}

pub(crate) fn export_dxf(
    project: &Project,
    input: &Path,
    output: &Path,
    names: &[String],
    out: &mut dyn Write,
) -> Result<(), Failure> {
    let pages = select_pages(project, names)?;
    let library = novo_py::library().map_err(|e| Failure::new(exit::UNAVAILABLE, e.to_string()))?;
    let style = novo_pdf::print_style();
    let art = LibraryArt::new(library, style.symbol);
    let render = |id: PageId| {
        let drawing = novo_interop::bridge::page_drawing(project, id, &art, style)
            .ok_or_else(|| Failure::new(exit::USAGE, "the page does not exist"))?;
        Ok::<_, Failure>(novo_interop::dxf::write_dxf(&drawing))
    };
    let single = output
        .extension()
        .is_some_and(|e| e.eq_ignore_ascii_case("dxf"));
    if single {
        let [(_, id)] = pages.as_slice() else {
            return Err(Failure::new(
                exit::USAGE,
                "a .dxf output holds one page: pick it with --page, or give a directory",
            ));
        };
        return write_output(input, output, render(*id)?.as_bytes(), out);
    }
    std::fs::create_dir_all(output).map_err(|e| {
        Failure::new(
            exit::WRITE,
            format!("cannot create {}: {e}", output.display()),
        )
    })?;
    let mut used = std::collections::HashSet::new();
    for (name, id) in pages {
        let mut stem = file_stem(&name);
        while !used.insert(stem.to_lowercase()) {
            stem.push('_');
        }
        write_output(
            input,
            &output.join(format!("{stem}.dxf")),
            render(id)?.as_bytes(),
            out,
        )?;
    }
    Ok(())
}

/// `export eplan`.
pub(crate) fn eplan(file: PathBuf, output: PathBuf, out: &mut dyn Write) -> Result<i32, Failure> {
    if novo_storage::reserved_device_name(&output) {
        return Err(Failure::new(
            exit::WRITE,
            format!(
                "cannot write {}: the name is reserved by Windows for a device; pick another file name",
                output.display()
            ),
        ));
    }
    if output.exists() {
        return Err(Failure::new(
            exit::WRITE,
            format!(
                "cannot write {}: it already exists; export never replaces a file",
                output.display()
            ),
        ));
    }
    let project = read(&file)?;
    let export = novo_interop::eplan::pxf::write_pxf(
        &project,
        &novo_interop::eplan::pxf::PxfWriteOptions::default(),
    );
    std::fs::write(&output, export.text).map_err(|e| {
        Failure::new(
            exit::WRITE,
            format!("cannot write {}: {e}", output.display()),
        )
    })?;
    print(out, &export.report.text())?;
    Ok(exit::OK)
}

/// `export json`.
pub(crate) fn json(
    file: PathBuf,
    output: Option<PathBuf>,
    out: &mut dyn Write,
) -> Result<i32, Failure> {
    let project = read(&file)?;
    let text = project.to_json();
    match output {
        Some(path) => write_output(&file, &path, text.as_bytes(), out)?,
        None => print(out, &text)?,
    }
    Ok(exit::OK)
}

/// `export aml`.
pub(crate) fn aml(file: PathBuf, output: PathBuf, out: &mut dyn Write) -> Result<i32, Failure> {
    let project = read(&file)?;
    let export = novo_interop::aml::export_project(
        &project,
        &novo_interop::aml::AmlOptions {
            created: novo_interop::step::iso_utc(now_secs()),
            ..Default::default()
        },
    );
    write_output(&file, &output, export.text.as_bytes(), out)?;
    print(out, &export.report.text())?;
    Ok(exit::OK)
}

/// `convert-dwg`.
pub(crate) fn convert_dwg(
    file: PathBuf,
    output: PathBuf,
    converter: Option<PathBuf>,
    out: &mut dyn Write,
) -> Result<i32, Failure> {
    let Some(conv) = novo_interop::dwg::find_installed(converter.as_deref()) else {
        return Err(Failure::new(
            exit::UNAVAILABLE,
            format!("no DWG converter found; {}", novo_interop::dwg::guidance()),
        ));
    };
    let work = std::env::temp_dir().join(format!("kopercad-dwg-{}", std::process::id()));
    let result = conv
        .convert(&file, &work, std::time::Duration::from_secs(180))
        .map_err(|e| Failure::new(exit::READ, e.to_string()))
        .and_then(|dxf| {
            let bytes = std::fs::read(&dxf)
                .map_err(|e| Failure::new(exit::READ, format!("{}: {e}", dxf.display())))?;
            write_output(&file, &output, &bytes, out)
        });
    let _ = std::fs::remove_dir_all(&work);
    result?;
    print(out, &format!("Converted with {}", conv.kind.label()))?;
    Ok(exit::OK)
}
