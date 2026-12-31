//! One module per subcommand, plus the helpers they share (reading a project, printing,
//! writing an output file without overwriting anything of the user's).

use std::io::Write;
use std::path::Path;

use novo_core::Project;
use novo_storage::{ProjectFile, StorageError};

use crate::{Failure, exit};

pub(crate) mod calc;
pub(crate) mod check;
pub(crate) mod commissioning;
pub(crate) mod example;
pub(crate) mod export;
pub(crate) mod import;
pub(crate) mod info;
pub(crate) mod lesson;
pub(crate) mod lesson_qa;
pub(crate) mod manual;
pub(crate) mod query;
pub(crate) mod revisions;

/// A text file as UTF-8 without a leading byte-order mark, which Windows
/// editors add and neither JSON nor CSV parsers expect.
pub(crate) fn read_text(path: &Path) -> std::io::Result<String> {
    let text = std::fs::read_to_string(path)?;
    Ok(match text.strip_prefix('\u{feff}') {
        Some(rest) => rest.to_owned(),
        None => text,
    })
}

pub(crate) fn read(path: &Path) -> Result<Project, Failure> {
    open_reading(path)?
        .load()
        .map_err(|e| read_failure(path, &e))
}

/// The project file, open for reading. One that is open in the app is read as
/// it was last saved, with a note on standard error.
pub(crate) fn open_reading(path: &Path) -> Result<ProjectFile, Failure> {
    match ProjectFile::read_only(path) {
        Err(StorageError::Locked(_)) => {
            let file = ProjectFile::read_held(path).map_err(|e| read_failure(path, &e))?;
            eprintln!(
                "kopercad-cli: note: {} is open in another window; this is its last saved state.",
                path.display()
            );
            Ok(file)
        }
        other => other.map_err(|e| read_failure(path, &e)),
    }
}

/// The project as outputs read it: with the machine's current choice of options applied, the
/// same variant the app lists and exports (what the choice leaves out is left out). A project
/// without options is read as it is.
pub(crate) fn read_machine(path: &Path) -> Result<Project, Failure> {
    let project = read(path)?;
    if novo_workflow::options::options(&project).is_empty() {
        return Ok(project);
    }
    let choice = novo_workflow::options::current(&project);
    novo_workflow::options::machine_project(&project, &choice).map_err(|e| {
        Failure::new(
            exit::READ,
            format!("cannot apply the options of {}: {e}", path.display()),
        )
    })
}

pub(crate) fn read_failure(path: &Path, e: &novo_storage::StorageError) -> Failure {
    Failure::new(exit::READ, format!("cannot read {}: {e}", path.display()))
}

pub(crate) fn now_secs() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_secs())
}

pub(crate) fn print(out: &mut dyn Write, text: &str) -> Result<(), Failure> {
    writeln!(out, "{text}")
        .map_err(|e| Failure::new(exit::WRITE, format!("cannot write output: {e}")))
}

/// Writes an export file. Never over the input or another project or recovery
/// file (the shared guard in `novo_py::write_export`), atomically, and never
/// silently over a file that was already there:
///
/// - a PDF or DXF that KoperCAD wrote is replaced, with a note;
/// - a PDF or DXF that another program saved since (a viewer's markup, a CAD
///   program's header) is kept: the export goes to the next free
///   `<stem> (n).<ext>` and a note says so, the same rule as the app;
/// - other formats (CSV, Excel, text, PLC files) carry no marker to tell
///   ours from the person's own edits, so the file is replaced and a note
///   says which one.
pub(crate) fn write_output(
    input: &Path,
    output: &Path,
    bytes: &[u8],
    out: &mut dyn Write,
) -> Result<(), Failure> {
    let write = |path: &Path| {
        novo_py::write_export(path, bytes, Some(input))
            .map_err(|e| Failure::new(exit::WRITE, e.to_string()))
    };
    novo_py::check_export_target(output, Some(input))
        .map_err(|e| Failure::new(exit::WRITE, e.to_string()))?;
    if !output.is_file() {
        return write(output);
    }
    let kind = if bytes.starts_with(b"%PDF") {
        Marked::Pdf
    } else if novo_interop::dxf::is_written_by_us(bytes) {
        Marked::Dxf
    } else {
        Marked::None
    };
    if kind == Marked::None || is_ours(output, kind) {
        write(output)?;
        return print(out, &format!("note: replaced {}", output.display()));
    }
    let stem = output
        .file_stem()
        .map(|s| s.to_string_lossy().into_owned())
        .unwrap_or_default();
    let ext = output
        .extension()
        .map(|e| e.to_string_lossy().into_owned())
        .unwrap_or_default();
    let path = (2..)
        .map(|n| output.with_file_name(format!("{stem} ({n}).{ext}")))
        .find(|p| !p.is_file() || is_ours(p, kind))
        .expect("an unbounded range has a free name");
    let replaced = path.is_file();
    write(&path)?;
    print(
        out,
        &format!(
            "note: {} was saved by another program and is kept; {} {} instead",
            output.display(),
            if replaced { "replaced" } else { "wrote" },
            path.display()
        ),
    )
}

/// What an export carries that shows KoperCAD wrote it.
#[derive(Clone, Copy, PartialEq)]
pub(crate) enum Marked {
    Pdf,
    Dxf,
    None,
}

/// Whether `path` is a file of `kind` that KoperCAD wrote and nobody saved
/// since: a DXF starts with our producer comment (a CAD program rewrites the
/// header); a PDF has our one Producer and one `%%EOF` (a viewer's markup
/// appends another).
pub(crate) fn is_ours(path: &Path, kind: Marked) -> bool {
    let Ok(bytes) = std::fs::read(path) else {
        return false;
    };
    match kind {
        Marked::Dxf => novo_interop::dxf::is_written_by_us(&bytes[..bytes.len().min(64)]),
        Marked::Pdf => {
            let count = |pattern: &[u8]| {
                bytes
                    .windows(pattern.len())
                    .filter(|w| *w == pattern)
                    .count()
            };
            count(b"/Producer (KoperCAD)") + count(b"/Producer (NovoElectric)") == 1
                && count(b"%%EOF") == 1
        }
        Marked::None => false,
    }
}
