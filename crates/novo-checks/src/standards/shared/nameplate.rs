//! Part of the former single-file `shared.rs`; no behaviour change.

use super::*;

/// The machine data a nameplate carries is stated in the project.
pub(in crate::standards) fn nameplate(
    e: &Env<'_>,
    s: &mut Sink,
    id: &'static str,
    with_sccr: bool,
) {
    let has_machine = e.project.symbols().any(|x| class_of(x).is_power_load());
    if !has_machine {
        return;
    }
    let mut needed: Vec<(&str, &str)> = vec![
        (keys::RATED_VOLTAGE_V, "rated voltage"),
        (keys::PHASES, "number of phases"),
        (keys::FREQUENCY_HZ, "frequency"),
        (keys::FULL_LOAD_CURRENT_A, "full-load current"),
    ];
    // Clause 16.4 asks for the supplier's name or trade mark on the plate of
    // the IEC set; type, serial number and main document number apply "where
    // applicable" and are shown on the cover pages, not demanded.
    if !with_sccr {
        needed.insert(0, ("machine.supplier", "supplier"));
    }
    if with_sccr {
        needed.push((keys::PANEL_SCCR_KA, "short-circuit current rating"));
    }
    let missing: Vec<&str> = needed
        .iter()
        .filter(|(key, _)| e.params.value(key).is_none())
        .map(|(_, name)| *name)
        .collect();
    if missing.is_empty() {
        s.pass(id);
    } else {
        s.fail(
            id,
            e.anchor(),
            format!(
                "The nameplate data is incomplete; not stated: {}",
                missing.join(", ")
            ),
        );
    }
}

/// Clause 17.2: the installation information the project can state, and the
/// main document that lists the others.
pub(in crate::standards) fn installation_data(e: &Env<'_>, s: &mut Sink, id: &'static str) {
    if !e.project.symbols().any(|x| class_of(x).is_power_load()) {
        return;
    }
    let missing: Vec<&str> = [
        (
            keys::SUPPLY_SHORT_CIRCUIT_KA,
            "short-circuit current of the supply",
        ),
        (crate::plant::EARTHING, "system type (earthing system)"),
    ]
    .iter()
    .filter(|(key, _)| e.params.value(key).is_none())
    .map(|(_, name)| *name)
    .collect();
    if missing.is_empty() {
        s.pass(id);
    } else {
        s.fail(
            id,
            e.anchor(),
            format!(
                "The installation information is incomplete; not stated: {}",
                missing.join(", ")
            ),
        );
    }
}

/// Clause 17.3: the documents are listed with number and title. The contents
/// page lists each page by its name and title; a drawn page without a title
/// is listed as "(untitled)". Generated pages are titled by their report.
pub(in crate::standards) fn document_list(e: &Env<'_>, s: &mut Sink, id: &'static str) {
    if e.project.pages().count() < 2 {
        return;
    }
    let untitled: Vec<_> = e
        .project
        .pages()
        .filter(|p| {
            p.title.trim().is_empty() && !matches!(p.kind, novo_core::PageKind::Generated { .. })
        })
        .collect();
    if untitled.is_empty() {
        s.pass(id);
    } else {
        let names: Vec<&str> = untitled.iter().take(6).map(|p| p.name.as_str()).collect();
        let more = if untitled.len() > names.len() {
            ", ..."
        } else {
            ""
        };
        s.fail(
            id,
            e.anchor(),
            format!(
                "{} drawn page(s) have no title, so the contents list shows them as (untitled): page {}{}",
                untitled.len(),
                names.join(", "),
                more
            ),
        );
    }
}

/// Clause 17.2 a): with more than one page there is a main document that
/// lists the others, here a generated contents page.
pub(in crate::standards) fn main_document(e: &Env<'_>, s: &mut Sink, id: &'static str) {
    if e.project.pages().count() < 2 {
        return;
    }
    let has_contents = e.project.pages().any(|p| {
        matches!(&p.kind, novo_core::PageKind::Generated { generator }
            if generator == novo_core::CONTENTS_GENERATOR)
    });
    if has_contents {
        s.pass(id);
    } else {
        s.fail(
            id,
            e.anchor(),
            "No contents page lists the pages of this project; add one under Reports > Add generated page".to_owned(),
        );
    }
}
