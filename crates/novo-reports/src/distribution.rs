//! The terminal distribution report: the alternate view of the strips.
//!
//! The terminal diagram ([`crate::TerminalDiagram`]) lists every clamp with
//! its internal and external designations, which fits feed-through
//! terminals that bring field devices into a cabinet. For distribution
//! blocks inside the cabinet (24 V and 0 V bars, combs, chains of bridged
//! clamps) that view says little. This one lists the physical blocks per
//! potential: how many positions, how many are used, what they feed and
//! how many are left. An `overview` section sums it per potential for the
//! whole project. The rows come from [`novo_terminals::distribution`], the
//! same blocks the bill of materials counts, so the numbers agree.

use std::collections::BTreeMap;

use novo_core::{DeviceKind, Project};

use crate::diagrams::model_dependencies;
use crate::order::tag_cmp;
use crate::report::{Dependencies, Report};
use crate::table::{Cell, Column, ReportOutput, Section};

/// The potential column text: the name, or a dash when nothing says.
fn potential_text(potential: &str) -> String {
    if potential.is_empty() {
        "-".into()
    } else {
        potential.to_owned()
    }
}

/// Totals of one potential over all strips: blocks, positions, used, strips.
#[derive(Default)]
struct Totals {
    blocks: u32,
    positions: u32,
    used: u32,
    strips: Vec<String>,
}

/// Terminal distribution: per strip and potential, the blocks with their
/// positions, what is used and what is free.
#[derive(Debug, Clone, Copy, Default)]
pub struct TerminalDistribution;

impl TerminalDistribution {
    pub const ID: &'static str = "distribution";
}

impl Report for TerminalDistribution {
    fn id(&self) -> &str {
        Self::ID
    }

    fn title(&self) -> String {
        "Terminal distribution".into()
    }

    fn dependencies(&self) -> Dependencies {
        model_dependencies()
    }

    /// An alternate view of the strips: its page is added by hand, so a
    /// project's default pages stay as they were.
    fn proposed_by_default(&self) -> bool {
        false
    }

    fn generate(&self, project: &Project) -> ReportOutput {
        let mut strips: Vec<_> = project
            .devices()
            .filter(|d| d.kind == DeviceKind::TerminalStrip)
            .collect();
        strips.sort_by(|a, b| tag_cmp(&a.tag, &b.tag).then(a.id.cmp(&b.id)));
        // Totals per potential over all strips: blocks, positions, used.
        let mut totals: BTreeMap<(u8, String), Totals> = BTreeMap::new();
        let mut sections = Vec::new();
        let ids: Vec<_> = strips.iter().map(|s| s.id).collect();
        let all = novo_terminals::distribution_all(project, &ids);
        for (strip, (_, rows)) in strips.into_iter().zip(all) {
            let tag = strip.tag.to_string();
            let mut section = Section::new(
                &tag,
                &tag,
                vec![
                    Column::new("potential", "Potential", 18.0),
                    Column::new("block", "Block", 12.0),
                    Column::new("shape", "Shape", 12.0),
                    Column::new("article", "Article", 24.0),
                    Column::new("positions", "Positions", 12.0).right(),
                    Column::new("used", "Used", 10.0).right(),
                    Column::new("free", "Free", 10.0).right(),
                    Column::new("loads", "Connected to", 50.0),
                    Column::new("wires", "Wires", 20.0),
                    Column::new("pages", "Pages", 15.0),
                    Column::new("note", "Note", 28.0),
                ],
            );
            for row in rows {
                let entry = totals
                    .entry((row.group, row.potential.clone()))
                    .or_default();
                entry.blocks += 1;
                entry.positions += row.positions;
                entry.used += row.used;
                if !entry.strips.contains(&tag) {
                    entry.strips.push(tag.clone());
                }
                let note = if row.partial {
                    format!("{} of {} positions fitted", row.fitted, row.positions)
                } else if row.free == 0 {
                    "full".to_owned()
                } else {
                    String::new()
                };
                section.push(
                    vec![
                        Cell::text(potential_text(&row.potential)),
                        Cell::text(row.block),
                        Cell::text(row.shape),
                        Cell::text(row.article),
                        i64::from(row.positions).into(),
                        i64::from(row.used).into(),
                        i64::from(row.free).into(),
                        Cell::text(row.loads.join(", ")),
                        Cell::text(row.wires.join(", ")),
                        Cell::text(row.pages.join(", ")),
                        Cell::text(note),
                    ],
                    vec![strip.id.into()],
                );
            }
            sections.push(section);
        }
        let mut overview = Section::new(
            "overview",
            "Overview",
            vec![
                Column::new("potential", "Potential", 18.0),
                Column::new("blocks", "Blocks", 12.0).right(),
                Column::new("positions", "Positions", 12.0).right(),
                Column::new("used", "Used", 10.0).right(),
                Column::new("free", "Free", 10.0).right(),
                Column::new("strips", "Strips", 30.0),
            ],
        );
        for ((_, potential), t) in totals {
            overview.push(
                vec![
                    Cell::text(potential_text(&potential)),
                    i64::from(t.blocks).into(),
                    i64::from(t.positions).into(),
                    i64::from(t.used).into(),
                    i64::from(t.positions - t.used).into(),
                    Cell::text(t.strips.join(", ")),
                ],
                Vec::new(),
            );
        }
        sections.insert(0, overview);
        ReportOutput {
            report: Self::ID.into(),
            title: self.title(),
            revision: project.revision(),
            sections,
        }
    }
}
