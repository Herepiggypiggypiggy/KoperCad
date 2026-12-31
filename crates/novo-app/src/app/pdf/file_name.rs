//! The name of the PDFs of a project: File > Export > Export PDF with options > File name. Empty
//! is the name of the project file; a pattern such as `{project.name} rev {revision} {date}`
//! gives every issue a file of its own. The pattern belongs to the project, so everybody who
//! exports it gets the same names.

use novo_core::{Project, Value};
use novo_symbols::title_block::fill;

use crate::app::{Level, NovoApp};

/// The project property that holds the pattern.
const KEY: &str = "pdf_file_name";

/// What a pattern can name, with what it is.
pub(super) const FIELDS: [(&str, &str); 5] = [
    ("file", "the name of the project file"),
    ("project.name", "the name of the project"),
    ("project.description", "its description"),
    ("revision", "the latest revision"),
    ("date", "today, like 2026-12-25"),
];

pub(super) fn pattern_of(project: &Project) -> String {
    match project.info().properties.get(KEY) {
        Some(Value::Text(text)) => text.clone(),
        _ => String::new(),
    }
}

/// The file name without its ending that `pattern` gives; `file` when it gives none.
pub(super) fn named(project: &Project, pattern: &str, file: &str, today: &str) -> String {
    let info = project.info();
    let text = fill(pattern, |name| {
        Some(match name {
            "file" => file.to_owned(),
            "project.name" => info.name.clone(),
            "project.description" => info.description.clone(),
            "revision" => project
                .latest_revision()
                .map(|r| r.index.clone())
                .unwrap_or_default(),
            "date" => today.to_owned(),
            other => match info.properties.get(other)? {
                Value::Text(text) => text.clone(),
                Value::Int(n) => n.to_string(),
                _ => return None,
            },
        })
    });
    // An empty field leaves two spaces behind.
    let text = text.split_whitespace().collect::<Vec<_>>().join(" ");
    if text.is_empty() {
        file.to_owned()
    } else {
        crate::app::workshop::clean(&text)
    }
}

impl NovoApp {
    /// The name of the project file without its ending, or what it would be.
    pub(super) fn project_file_stem(&self) -> String {
        let file = self.backend.file().filter(|_| !self.backend.is_untitled());
        let file = file.unwrap_or_else(|| {
            crate::app::project_file_name(&self.project_name().unwrap_or_default()).into()
        });
        file.file_stem()
            .map(|stem| stem.to_string_lossy().into_owned())
            .unwrap_or_default()
    }

    /// The stem of this project's PDFs, from `file`, the name of the project file.
    pub(super) fn pdf_stem(&self, file: String) -> String {
        match self.backend.document().map(|d| d.project()) {
            Some(project) => named(
                project,
                &pattern_of(project),
                &file,
                &crate::app::revisions::today(),
            ),
            None => file,
        }
    }

    pub(super) fn set_pdf_file_name(&mut self, pattern: &str) {
        let pattern = pattern.trim().to_owned();
        let Some(doc) = self.backend.document_mut() else {
            return;
        };
        if pattern_of(doc.project()) == pattern {
            return;
        }
        let done = doc.transact("Name of the PDF", |tx| {
            tx.set_info(|info| {
                if pattern.is_empty() {
                    info.properties.remove(KEY);
                } else {
                    info.properties.insert(KEY.into(), Value::Text(pattern));
                }
            })
        });
        match done {
            Ok(((), changes)) => self.changed_outside_canvas(&changes),
            Err(e) => self.refuse(Level::Error, format!("Name of the PDF: {e}")),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_pattern_names_the_file_and_an_empty_one_leaves_it() {
        let mut doc = novo_core::Document::default();
        doc.transact("Info", |tx| {
            tx.set_info(|info| {
                info.name = "Line 3: filling".into();
                info.properties
                    .insert("order".into(), Value::Text("2041".into()));
            })
        })
        .unwrap();
        let name = |pattern: &str| named(doc.project(), pattern, "Pump", "2026-12-25");
        assert_eq!(name(""), "Pump");
        // No revision yet: nothing where it goes, and only one space.
        assert_eq!(
            name("{order} {project.name} {revision} {date}"),
            "2041 Line 3- filling 2026-12-25"
        );
        assert_eq!(name("{revision}"), "Pump");
        assert_eq!(name("{file} {nothing}"), "Pump {nothing}");
    }
}
