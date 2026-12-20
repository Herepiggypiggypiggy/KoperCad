//! Text, Markdown and JSON output of the gate reports.

use std::fmt::Write as _;

use super::{ExampleReport, Gate, Group, Status};

fn mark(s: Status) -> &'static str {
    match s {
        Status::Done => "done",
        Status::Partial => "partial",
        Status::Missing => "MISSING",
        Status::NotApplicable => "n/a",
    }
}

/// One example, every gate with its numbers (what `example verify` prints).
pub fn verify_text(r: &ExampleReport) -> String {
    let mut out = format!("{} ({})\n", r.name, r.id);
    for (g, c) in &r.gates {
        let _ = writeln!(out, "  {:<10} {:<8} {}", g.name(), mark(c.status), c.detail);
    }
    let _ = writeln!(out, "  {} of {} gates pass", r.passed(), r.gates.len());
    out
}

/// The whole scorecard as Markdown: one gates table, one component table and the details.
pub fn scorecard_markdown(reports: &[ExampleReport]) -> String {
    let mut out = String::from("## Gates\n\n| Example |");
    for g in Gate::ALL {
        let _ = write!(out, " {} |", g.name().trim_start_matches("G-"));
    }
    out.push_str(" pass |\n|---|");
    out.push_str(&"---|".repeat(Gate::ALL.len() + 1));
    out.push('\n');
    for r in reports {
        let _ = write!(out, "| {} |", r.id);
        for g in Gate::ALL {
            let _ = write!(out, " {} |", mark(r.gate(g).status));
        }
        let _ = writeln!(out, " {}/{} |", r.passed(), r.gates.len());
    }
    out.push_str("\n## Components\n\n| Example |");
    for g in Group::ALL {
        let _ = write!(out, " {} |", g.title());
    }
    out.push_str("\n|---|");
    out.push_str(&"---|".repeat(Group::ALL.len()));
    out.push('\n');
    for r in reports {
        let _ = write!(out, "| {} |", r.id);
        for (_, c) in &r.groups {
            let _ = write!(out, " {} |", mark(c.status));
        }
        out.push('\n');
    }
    out.push_str("\n## Details\n");
    for r in reports {
        let _ = write!(out, "\n### {} ({})\n\n", r.name, r.id);
        for (g, c) in &r.gates {
            let _ = writeln!(out, "- {} {}: {}", g.name(), mark(c.status), c.detail);
        }
        out.push('\n');
        for (g, c) in &r.groups {
            let _ = writeln!(out, "- {} {}: {}", g.title(), mark(c.status), c.detail);
        }
    }
    out
}

fn esc(s: &str) -> String {
    s.replace('\\', "\\\\")
        .replace('"', "\\\"")
        .replace('\n', " ")
}

/// The scorecard as JSON, for diffing between PRs (`scorecard --json`).
pub fn scorecard_json(reports: &[ExampleReport]) -> String {
    let mut out = String::from("[\n");
    for (i, r) in reports.iter().enumerate() {
        let _ = write!(
            out,
            "  {{\"id\":\"{}\",\"name\":\"{}\",\"gates\":{{",
            r.id,
            esc(r.name)
        );
        let gates: Vec<String> = r
            .gates
            .iter()
            .map(|(g, c)| {
                format!(
                    "\"{}\":{{\"status\":\"{}\",\"detail\":\"{}\"}}",
                    g.name(),
                    c.status.word(),
                    esc(&c.detail)
                )
            })
            .collect();
        out.push_str(&gates.join(","));
        out.push_str("},\"groups\":{");
        let groups: Vec<String> = r
            .groups
            .iter()
            .map(|(g, c)| {
                format!(
                    "\"{}\":{{\"status\":\"{}\",\"detail\":\"{}\"}}",
                    g.title(),
                    c.status.word(),
                    esc(&c.detail)
                )
            })
            .collect();
        out.push_str(&groups.join(","));
        out.push_str("}}");
        out.push_str(if i + 1 < reports.len() { ",\n" } else { "\n" });
    }
    out.push(']');
    out
}
