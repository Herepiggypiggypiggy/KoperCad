//! Text collisions on the pages of the crane kit's generic module symbols
//! (`novo_tests::text_stress::crane_matrix`). The general stress matrix leaves these symbols out;
//! they are checked here against a baseline of their own, with the same rules: no cause may grow.
//! Lower the baseline with `UPDATE_TEXT_BASELINE=1 cargo test -p novo-tests --test suite crane_text`.

use std::collections::BTreeMap;

use novo_canvas::model::SymbolArt;
use novo_core::{Document, PageId};
use novo_editor::art::LibraryArt;
use novo_editor::catalog::Catalog;
use novo_tests::text_conflicts::{Conflict, collect, conflicts};
use novo_tests::text_stress::{crane_matrix as matrix, wide_matrix};

const BASELINE: &str = "tests/golden/crane_text_conflicts_baseline.txt";

fn run() -> (Vec<Conflict>, BTreeMap<String, usize>) {
    let mut doc = Document::default();
    let pages = matrix(&mut doc).expect("matrix builds");
    run_pages(doc, pages)
}

fn run_pages(doc: Document, pages: Vec<PageId>) -> (Vec<Conflict>, BTreeMap<String, usize>) {
    let catalog = Catalog::builtin();
    let art = LibraryArt::new(catalog.library(), novo_canvas::Stroke::default());
    let art_ref: &dyn SymbolArt = &art;
    let art_labels = |id: &str| -> Vec<String> {
        catalog
            .get(id)
            .map(|s| {
                novo_editor::art::labels(s)
                    .into_iter()
                    .map(|l| l.text)
                    .collect()
            })
            .unwrap_or_default()
    };
    let project = doc.project();
    let xref = novo_xref::XrefIndex::build(project, catalog.library());
    let mut all = Vec::new();
    for page in pages {
        let (ps, boxes, lines) = collect(project, page, art_ref, &art_labels, Some(&xref));
        let sheet = ps.scene().sheet().map(|s| (s.rect.min, s.rect.max));
        all.extend(conflicts(page, &boxes, &lines, sheet));
    }
    let mut by_cause: BTreeMap<String, usize> = BTreeMap::new();
    for c in &all {
        *by_cause.entry(c.cause()).or_default() += 1;
    }
    (all, by_cause)
}

fn parse(text: &str) -> BTreeMap<String, usize> {
    text.lines()
        .filter(|l| !l.starts_with('#') && !l.trim().is_empty())
        .filter_map(|l| {
            let (n, cause) = l.split_once('\t')?;
            Some((cause.to_string(), n.parse().ok()?))
        })
        .collect()
}

#[test]
fn crane_text_conflicts_do_not_grow() {
    let (_, now) = run();
    let path = format!("{}/{BASELINE}", env!("CARGO_MANIFEST_DIR"));
    if std::env::var_os("UPDATE_TEXT_BASELINE").is_some() {
        let mut out =
            String::from("# conflicts per cause on the crane symbol pages: count<TAB>cause\n");
        for (cause, n) in &now {
            out.push_str(&format!("{n}\t{cause}\n"));
        }
        std::fs::write(&path, out).unwrap();
        return;
    }
    let base = parse(&std::fs::read_to_string(&path).expect("baseline file"));
    let mut worse = Vec::new();
    let mut better = Vec::new();
    for (cause, &n) in &now {
        let was = base.get(cause).copied().unwrap_or(0);
        if n > was {
            worse.push(format!("{cause}: {was} -> {n}"));
        }
    }
    for (cause, &was) in &base {
        let n = now.get(cause).copied().unwrap_or(0);
        if n < was {
            better.push(format!("{cause}: {was} -> {n}"));
        }
    }
    if !better.is_empty() {
        eprintln!(
            "fewer conflicts, lower the baseline (UPDATE_TEXT_BASELINE=1):\n{}",
            better.join("\n")
        );
    }
    assert!(
        worse.is_empty(),
        "more text conflicts than the baseline:\n{}",
        worse.join("\n")
    );
}

#[test]
fn the_wide_symbols_have_no_text_conflicts_in_any_orientation() {
    let mut doc = Document::default();
    let pages = wide_matrix(&mut doc).expect("matrix builds");
    let (all, by_cause) = run_pages(doc, pages);
    assert!(all.is_empty(), "{by_cause:#?}");
}
