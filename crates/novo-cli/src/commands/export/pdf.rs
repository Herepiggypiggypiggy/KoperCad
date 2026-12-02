//! `export pdf`: the drawing set, and the page helpers the DXF export shares.
use std::io::Write;
use std::path::PathBuf;

use novo_core::{PageId, Project};
use novo_editor::art::LibraryArt;
use novo_pdf::{NoteAnchor, NoteDensity, NoteGlyph, NoteRow, PageSet, PdfOptions, SymbolNote};

use crate::commands::{read_machine, write_output};
use crate::{Failure, exit};

/// The PDF of the given pages (all when empty), drawn with the symbol
/// library's artwork.
pub(crate) fn pdf(project: &Project, pages: &[String]) -> Result<Vec<u8>, Failure> {
    let mut options = PdfOptions::default();
    if !pages.is_empty() {
        let mut ids = Vec::new();
        for name in pages {
            let page = project
                .pages()
                .find(|p| &p.name == name)
                .ok_or_else(|| Failure::new(exit::USAGE, format!("there is no page `{name}`")))?;
            ids.push(page.id);
        }
        options.pages = PageSet::Pages(ids);
    }
    let library = novo_py::library().map_err(|e| Failure::new(exit::UNAVAILABLE, e.to_string()))?;
    let art = LibraryArt::new(library, options.style.symbol);
    // The cross references the canvas shows, printed the same way.
    let xref = novo_xref::XrefIndex::build(project, library);
    options.notes = project
        .pages()
        .map(|p| {
            let notes = xref.labels_on_page(p.id).into_iter().map(note_of);
            (p.id, notes.collect())
        })
        .collect();
    novo_pdf::export_pdf_with_art(project, &options, &art)
        .map_err(|e| Failure::new(exit::WRITE, e.to_string()))
}

/// A cross-reference label as a note: a coil's contact image becomes the
/// contact table, its warnings stay text below it.
pub(crate) fn note_of(l: novo_xref::Label) -> SymbolNote {
    use novo_xref::ContactKind;
    let glyph_of = |kind| match kind {
        ContactKind::Power => NoteGlyph::Power,
        ContactKind::NormallyClosed => NoteGlyph::NormallyClosed,
        ContactKind::Changeover => NoteGlyph::Changeover,
        ContactKind::NormallyOpen | ContactKind::Other => NoteGlyph::NormallyOpen,
    };
    let rows: Vec<NoteRow> = l
        .rows
        .iter()
        .map(|r| NoteRow {
            target: Some(r.symbol),
            ..NoteRow::new(glyph_of(r.kind), &r.pins, &r.location)
        })
        .chain(l.spare.iter().map(|r| NoteRow {
            spare: true,
            ..NoteRow::new(glyph_of(r.kind), &r.pins, "spare")
        }))
        .collect();
    let mut lines = if rows.is_empty() {
        l.lines.clone()
    } else {
        l.extra_lines().to_vec()
    };
    if !rows.is_empty() {
        lines.extend(l.spare_more_line());
    }
    SymbolNote {
        symbol: l.symbol,
        lines,
        warning: l.warning,
        anchor: match l.anchor {
            novo_xref::LabelAnchor::Below => NoteAnchor::Below,
            novo_xref::LabelAnchor::Right => NoteAnchor::Right,
        },
        rows,
        density: NoteDensity::default(),
        fade: Default::default(),
    }
}

/// The pages to export (all when `names` is empty), as (name, id).
pub(crate) fn select_pages(
    project: &Project,
    names: &[String],
) -> Result<Vec<(String, PageId)>, Failure> {
    if names.is_empty() {
        return Ok(project.pages().map(|p| (p.name.clone(), p.id)).collect());
    }
    names
        .iter()
        .map(|name| {
            project
                .pages()
                .find(|p| &p.name == name)
                .map(|p| (p.name.clone(), p.id))
                .ok_or_else(|| Failure::new(exit::USAGE, format!("there is no page `{name}`")))
        })
        .collect()
}

/// A page name as a file name: path separators and other characters
/// Windows refuses are replaced.
pub(crate) fn file_stem(name: &str) -> String {
    let stem: String = name
        .chars()
        .map(|c| {
            if "\\/:*?\"<>|".contains(c) || c.is_control() {
                '_'
            } else {
                c
            }
        })
        .collect();
    if stem.trim().is_empty() {
        "page".into()
    } else {
        stem
    }
}

/// `export pdf`.
pub(crate) fn drawing_set(
    file: PathBuf,
    output: PathBuf,
    pages: Vec<String>,
    out: &mut dyn Write,
) -> Result<i32, Failure> {
    let project = read_machine(&file)?;
    let bytes = pdf(&project, &pages)?;
    write_output(&file, &output, &bytes, out)?;
    Ok(exit::OK)
}
