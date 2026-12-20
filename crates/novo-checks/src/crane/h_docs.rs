//! Group H: documentation.

use std::collections::BTreeSet;

use super::{Model, PageKind, Sink};

pub(super) fn check(model: &Model, sink: &mut Sink<'_>) {
    structure(model, sink);
    for p in model.pages.iter().filter(|p| p.kind == PageKind::Schematic) {
        if !p.has_column_titles && !p.has_explanation {
            sink.add(
                "H03",
                format!("page {}", p.number),
                "page has neither column titles nor an explanation",
            );
        }
    }
    documentation(model, sink);
}

/// H01: structure codes are standard codes and present in the structure table.
fn structure(model: &Model, sink: &mut Sink<'_>) {
    let Some(s) = &model.structure else { return };
    let standard: BTreeSet<&str> = s.standard.iter().map(String::as_str).collect();
    let table: BTreeSet<&str> = s.table.iter().map(String::as_str).collect();
    let used: BTreeSet<&str> = s.used.iter().map(String::as_str).collect();
    for code in used {
        if !standard.contains(code) {
            sink.add("H01", code, "structure code is not a standard code");
        }
        if !table.contains(code) {
            sink.add(
                "H01",
                code,
                "structure code is missing from the structure table",
            );
        }
    }
}

/// H04 open points, H05 generated stamp, H06 report pages, H07 design report and lists.
fn documentation(model: &Model, sink: &mut Sink<'_>) {
    let Some(d) = &model.documentation else {
        return;
    };
    if !d.open_points_page {
        sink.add("H04", "project", "no open points list");
    }
    if d.generated_stamp_left {
        sink.add(
            "H05",
            "project",
            "the \"automatically generated\" stamp is still on a page",
        );
    }
    let have: BTreeSet<String> = d.report_pages.iter().map(|r| r.to_lowercase()).collect();
    for r in &sink.settings.h.required_reports {
        if !have.iter().any(|h| h.contains(r.as_str())) {
            sink.add("H06", "project", format!("report page `{r}` is missing"));
        }
    }
    if !d.design_report_present {
        sink.add("H07", "project", "no design report next to the project");
    }
    if !d.lists_present {
        sink.add(
            "H07",
            "project",
            "no parts and device lists next to the project",
        );
    }
}
