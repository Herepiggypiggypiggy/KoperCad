//! What the ALU-319 lessons (Documentation and standards II) say about the pump station example and
//! about the documents the program writes, checked against the engines: the Table of contents
//! columns and document kinds, the cover pages, the marking fields, the tags the naming lesson
//! names, and the Issued and Locked columns after a locked revision.

use novo_core::{Command, Document, PageKind};
use novo_reports::{
    FrontMatter, Report, TableOfContents, add_generated_pages, generated_page_spec,
};
use novo_revisions::issue_revision_locked;
use novo_storage::Session;

fn pump_station() -> Document {
    let mut doc = Document::default();
    let spec = novo_examples::registry()
        .into_iter()
        .find(|s| s.id == "pump-station")
        .expect("the pump station example exists");
    (spec.build)(&mut doc).expect("the pump station builds");
    doc
}

/// The contents list as rows of (page, document kind, issued, locked).
fn register(doc: &Document) -> Vec<(String, String, String, String)> {
    let out = TableOfContents.generate(doc.project());
    let section = out
        .section("pages")
        .expect("the contents has a pages section");
    let col = |k: &str| section.column(k).unwrap_or_else(|| panic!("no column {k}"));
    let (page, kind, issued, locked) = (col("page"), col("document"), col("issued"), col("locked"));
    section
        .text_rows()
        .into_iter()
        .map(|r| {
            (
                r[page].clone(),
                r[kind].clone(),
                r[issued].clone(),
                r[locked].clone(),
            )
        })
        .collect()
}

fn add_page(doc: &mut Document, id: &str) {
    let spec = generated_page_spec(doc.project(), id).expect("the report can be a page");
    doc.transact("Add report page", |tx| add_generated_pages(tx, &[spec]))
        .unwrap();
}

#[test]
fn the_document_register_lesson_quotes_the_contents_columns_and_kinds() {
    let mut doc = pump_station();
    let out = TableOfContents.generate(doc.project());
    let headers: Vec<&str> = out
        .section("pages")
        .unwrap()
        .columns
        .iter()
        .map(|c| c.header.as_str())
        .collect();
    for want in [
        "Page",
        "Title",
        "Page group",
        "Panel",
        "Document kind",
        "Issued",
        "Locked",
    ] {
        assert!(headers.contains(&want), "no column {want}: {headers:?}");
    }
    // Five schematic pages, all circuit diagrams, nothing issued or locked yet.
    let rows = register(&doc);
    assert_eq!(rows.len(), 5, "the pump station has five pages");
    assert!(
        rows.iter()
            .all(|r| r.1 == "Circuit diagram" && r.2.is_empty() && r.3.is_empty())
    );
    // The terminal distribution as a page is a terminal list and gets a row of its own.
    add_page(&mut doc, "distribution");
    assert!(doc.project().pages().count() >= 6);
    assert!(register(&doc).iter().any(|r| r.1 == "Terminal list"));
    // A wire list page keeps a blank kind: the program does not invent one.
    add_page(&mut doc, "wires");
    let rows = register(&doc);
    let wires = doc
        .project()
        .pages()
        .find(|p| matches!(&p.kind, PageKind::Generated { generator } if generator == "wires"))
        .expect("the wire list page");
    assert_eq!(novo_reports::document_kind(wires), "");
    assert!(rows.len() >= 7, "{} rows", rows.len());
}

#[test]
fn the_cover_pages_lesson_quotes_the_five_sheets_and_the_marking_fields() {
    let mut doc = pump_station();
    let front = FrontMatter.generate(doc.project());
    let titles: Vec<String> = front
        .sections
        .iter()
        .map(|s| s.title.to_lowercase())
        .collect();
    assert_eq!(front.sections.len(), 5, "{titles:?}");
    for want in [
        "title page",
        "revisions",
        "structure overview",
        "general information",
        "project information",
    ] {
        assert!(
            titles.iter().any(|t| t == want),
            "no sheet {want}: {titles:?}"
        );
    }
    let labels: Vec<&str> = novo_reports::front_keys::FIELDS
        .iter()
        .map(|f| f.1)
        .collect();
    for want in [
        "Customer",
        "Order number",
        "Supplier (marking)",
        "Equipment type (marking)",
        "Serial number (marking)",
        "Main document number (marking)",
    ] {
        assert!(labels.contains(&want), "no field {want}");
    }
    // Added as a drawing page it is five pages in the contents, listed first.
    add_page(&mut doc, "front");
    let rows = register(&doc);
    assert_eq!(rows.len(), 10, "five schematic and five cover pages");
    assert!(
        rows[0].0.starts_with("10"),
        "the cover pages come first: {rows:?}"
    );
}

#[test]
fn the_naming_lesson_names_devices_that_the_pump_station_has() {
    let doc = pump_station();
    let tags: Vec<String> = doc.project().devices().map(|d| d.tag.to_string()).collect();
    for want in ["=PMP+CAB-Q0", "=PMP+CAB-Q10"] {
        assert!(tags.iter().any(|t| t == want), "no device {want}");
    }
    assert!(
        !tags.iter().any(|t| t == "=PMP+CAB-Q3"),
        "the lesson renames -Q10 to -Q3, which must be free"
    );
}

#[test]
fn the_revision_lesson_issues_a_locked_revision_the_contents_show_and_unlock_releases() {
    let mut doc = pump_station();
    let dir = tempfile::tempdir().unwrap();
    let mut session = Session::create(dir.path().join("p.novo"), doc.project()).unwrap();
    issue_revision_locked(
        &mut doc,
        &mut session,
        "A".into(),
        "2026-12-15",
        "",
        "First release",
        "",
    )
    .unwrap();
    let rows = register(&doc);
    assert_eq!(rows.len(), 5);
    assert!(
        rows.iter().all(|r| r.2 == "A" && r.3 == "A"),
        "Issued and Locked both say A: {rows:?}"
    );
    // Unlocking page 1 releases only that page.
    let page1 = doc.project().pages().find(|p| p.name == "1").unwrap().id;
    doc.execute(Command::UnlockPage { page: page1 }).unwrap();
    let rows = register(&doc);
    assert_eq!(rows[0].3, "", "page 1 is unlocked");
    assert!(rows[1..].iter().all(|r| r.3 == "A"));
}
