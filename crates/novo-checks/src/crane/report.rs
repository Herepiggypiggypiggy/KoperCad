//! Design report of a check run, and the map from the crane checks to the rules already in
//! `novo-checks`.

use std::collections::BTreeMap;
use std::fmt::Write as _;

use super::{CATALOGUE, Finding, Group, Settings, Severity, checklist_markdown, def};

/// How a crane check relates to the generic checks of this crate.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Mapping {
    pub id: &'static str,
    /// Name of the existing `ProblemKind` that covers (part of) the check.
    pub existing: Option<&'static str>,
    /// What the crane check adds to the existing rule, or why there is none.
    pub note: &'static str,
}

const fn m(id: &'static str, existing: Option<&'static str>, note: &'static str) -> Mapping {
    Mapping { id, existing, note }
}

/// Where each crane check stands against the generic rules: reused, extended or new. Adapters use
/// this to avoid reporting one problem twice.
pub const MAPPING: &[Mapping] = &[
    m("A01", None, "new: exchange-file ids (one shared id space)"),
    m("A02", None, "new: exchange file only"),
    m("A03", None, "new: exchange file only"),
    m("A04", None, "new: exchange file only"),
    m(
        "A05",
        Some("DuplicatePage"),
        "adds continuity of page numbers",
    ),
    m("A06", None, "new: project data placeholders"),
    m("A07", None, "new: revision line"),
    m("A08", None, "new: page title"),
    m("A09", None, "new: exchange file placement"),
    m("A10", None, "new: exchange file placement"),
    m("A11", None, "new: exchange file name"),
    m(
        "B01",
        Some("DanglingJunction"),
        "adds corner, T and rail-cut rules",
    ),
    m("B02", None, "new: auto-connect of facing points"),
    m(
        "B03",
        None,
        "new: stacked terminals with a drawn field device",
    ),
    m("B04", None, "new: height index per page"),
    m(
        "B05",
        Some("DisplayedTag"),
        "adds the foreign function code rule",
    ),
    m("B06", Some("LoneInterruption"), "adds the near-miss hint"),
    m("B07", None, "new: point connected on its page"),
    m(
        "B08",
        Some("AmbiguousInterruption"),
        "adds explicit function and location",
    ),
    m("B09", None, "new: pair on one page"),
    m("B10", None, "new: information only"),
    m("B11", None, "new: texts inside the frame"),
    m("C01", Some("UnconnectedPin"), "same"),
    m("C02", Some("UnwiredTerminal"), "same"),
    m("C03", Some("StrayWireEnd"), "same"),
    m(
        "C04",
        Some("NoMainFunction"),
        "adds a coil without contacts",
    ),
    m("C05", Some("ContactType"), "same"),
    m(
        "C06",
        Some("ContactPosition"),
        "adds numbers against the relay type",
    ),
    m("C07", Some("ContactDrawnTwice"), "same"),
    m("C08", Some("RelaySize"), "same"),
    m(
        "C09",
        Some("PotentialConflict"),
        "adds two sources and two voltages",
    ),
    m(
        "C10",
        Some("VoltageClassMix"),
        "adds the supply and control code rule",
    ),
    m("C11", Some("ConductorContinuity"), "same"),
    m("C12", Some("CableCore"), "adds count, size and use"),
    m("C13", Some("UnnamedTerminal"), "same"),
    m("C14", Some("MotorPhases"), "same"),
    m("C15", Some("CoilSupply"), "same"),
    m("C16", Some("NeutralUse"), "same"),
    m("C17", Some("PlugPinOneSided"), "same"),
    m("C18", Some("PlugPins"), "same"),
    m(
        "D01",
        Some("PartRating"),
        "adds the 0.95-1.10 and 0.85-1.25 bands",
    ),
    m("D02", None, "new: setting inside the breaker range"),
    m("D03", None, "new: selectivity by rated current"),
    m("D04", None, "new: main protection against its branches"),
    m(
        "D05",
        Some("MotorStarter"),
        "adds the switched current per contactor function",
    ),
    m("D06", None, "new: rule-table factor"),
    m("D07", Some("CableRating"), "estimate by ampacity table"),
    m("D08", None, "new: control transformer"),
    m("D09", None, "new: plausible nameplate"),
    m("D10", None, "new: symbol type against nameplate"),
    m("D11", None, "new: setting shown"),
    m("D12", None, "new: inverter output against motor currents"),
    m("E01", None, "new: E-stop path"),
    m("E02", None, "new: fault behaviour of hoists"),
    m("E03", None, "new: thermal monitoring"),
    m("E04", None, "new: lamp states"),
    m("E05", None, "new: information only"),
    m("E06", None, "new: temperature relay supply side"),
    m("E07", None, "new: separate channels"),
    m("F01", Some("TagRule"), "same, rule supplied by the profile"),
    m("F02", None, "new: one tag one type and article"),
    m("F03", Some("SameShortTag"), "same"),
    m("F04", Some("DisplayedTag"), "same"),
    m("F05", None, "new: plug halves keep one number"),
    m("G01", Some("MissingPart"), "restricted to cabinet devices"),
    m("G02", None, "new: type text against part"),
    m("G03", None, "new: coil voltage against control voltage"),
    m("G04", None, "new: preferred parts"),
    m(
        "H01",
        Some("StructureCode"),
        "adds the project structure table",
    ),
    m("H02", None, "new: profile naming of cables and strips"),
    m("H03", None, "new: column titles or explanation"),
    m("H04", None, "new: open points list"),
    m("H05", None, "new: generated stamp"),
    m("H06", None, "new: report pages"),
    m("H07", None, "new: design report and lists"),
];

/// Options of [`report_markdown`].
#[derive(Debug, Clone, Default)]
pub struct ReportOptions {
    pub title: String,
    pub two_cranes: bool,
}

/// The design report of a check run as Markdown: summary per group, every finding with its check
/// id, the thresholds that are only assumed (to be confirmed) and the commissioning checklist.
pub fn report_markdown(findings: &[Finding], settings: &Settings, opts: &ReportOptions) -> String {
    let mut out = String::new();
    let title = if opts.title.trim().is_empty() {
        "Project check report"
    } else {
        opts.title.trim()
    };
    let _ = writeln!(out, "# {title}\n");

    let count = |g: Group, s: Severity| {
        findings
            .iter()
            .filter(|f| f.group == g && f.severity == s)
            .count()
    };
    out.push_str(
        "## Summary\n\n| Group | Errors | Warnings | Info |\n| --- | ---: | ---: | ---: |\n",
    );
    for g in [
        Group::A,
        Group::B,
        Group::C,
        Group::D,
        Group::E,
        Group::F,
        Group::G,
        Group::H,
    ] {
        let _ = writeln!(
            out,
            "| {} {} | {} | {} | {} |",
            g.letter(),
            g.title(),
            count(g, Severity::Error),
            count(g, Severity::Warning),
            count(g, Severity::Info)
        );
    }
    let errors = findings
        .iter()
        .filter(|f| f.severity == Severity::Error)
        .count();
    let _ = writeln!(
        out,
        "\n{}",
        if errors == 0 {
            "No errors."
        } else {
            "Errors must be fixed before the project is released."
        }
    );

    out.push_str("\n## Findings\n");
    let mut by_group: BTreeMap<Group, Vec<&Finding>> = BTreeMap::new();
    for f in findings {
        by_group.entry(f.group).or_default().push(f);
    }
    if by_group.is_empty() {
        out.push_str("\nNothing found.\n");
    }
    for (g, list) in by_group {
        let _ = writeln!(out, "\n### {} {}\n", g.letter(), g.title());
        for f in list {
            let title = def(f.check).map_or("", |d| d.title);
            let _ = writeln!(
                out,
                "- **{}** [{}] {}: {} ({})",
                f.check, f.severity, f.subject, f.message, title
            );
        }
    }

    out.push_str("\n## To be confirmed\n\n");
    if settings.assumed.is_empty() {
        out.push_str("No thresholds are marked as assumed.\n");
    } else {
        out.push_str(
            "These threshold tables are editable starting values, not confirmed data:\n\n",
        );
        for t in &settings.assumed {
            let _ = writeln!(out, "- `{t}` in the rules file");
        }
    }

    out.push('\n');
    out.push_str(&checklist_markdown(opts.two_cranes));
    out
}

/// Markdown table of every check: id, group, default severity, title and its relation to the
/// generic rules. Used for the documentation of the rule pack.
pub fn catalogue_markdown() -> String {
    let mut out =
        String::from("| Id | Default | Check | Generic rule |\n| --- | --- | --- | --- |\n");
    for d in CATALOGUE {
        let map = MAPPING.iter().find(|x| x.id == d.id);
        let generic = map.map_or_else(String::new, |x| match x.existing {
            Some(e) => format!("`{e}`: {}", x.note),
            None => x.note.to_owned(),
        });
        let _ = writeln!(
            out,
            "| {} | {} | {} | {} |",
            d.id, d.severity, d.title, generic
        );
    }
    out
}
