//! Spare space: how much of every DIN rail and wiring duct in every cabinet is still free.

use novo_core::{AnyId, Project, RailId, StructureId};
use novo_layout::stock::RAIL_END_MM;

use crate::report::{Dependencies, Report};
use crate::table::{Cell, Column, ReportOutput, Section};

/// One table of rails and one of ducts per cabinet. A rail's free length is what is left after
/// its devices, the planning gap between them and 10 mm at each end. A duct's free share is what
/// is left of its fill limit; the fill comes from the wire routing and is an estimate.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct SpareSpace;

impl SpareSpace {
    pub const ID: &'static str = "spare";
}

impl Report for SpareSpace {
    fn id(&self) -> &str {
        Self::ID
    }

    fn title(&self) -> String {
        "Spare space".to_owned()
    }

    fn dependencies(&self) -> Dependencies {
        Dependencies::wire_list_inputs()
    }

    fn proposed_by_default(&self) -> bool {
        false
    }

    fn generate(&self, project: &Project) -> ReportOutput {
        let names = crate::duct_names(project);
        let fills = crate::wirecut::duct_fills(project);
        let mut cabinets: Vec<(String, StructureId)> = project
            .structures()
            .filter(|s| s.plate.is_some())
            .map(|s| (s.tag.to_string(), s.id))
            .collect();
        cabinets.sort_by(|a, b| novo_core::natural_cmp(&a.0, &b.0).then(a.1.cmp(&b.1)));
        let mut sections = Vec::new();
        for (tag, id) in cabinets {
            let Some(layout) = novo_layout::model::load(project, id) else {
                continue;
            };
            let on_plate = layout.on_plate();
            let mut rails = Section::new(
                &format!("rails-{}", id.raw()),
                &format!("{tag} DIN rails"),
                vec![
                    Column::new("rail", "Rail", 8.0),
                    Column::new("at", "At x, y mm", 14.0),
                    Column::new("length", "Length mm", 10.0).right(),
                    Column::new("used", "Used mm", 10.0).right(),
                    Column::new("free", "Free mm in total", 14.0).right(),
                    Column::new("share", "Free %", 8.0).right(),
                ],
            );
            let mut sorted: Vec<_> = layout.rails.iter().collect();
            sorted.sort_by(|a, b| a.y.total_cmp(&b.y).then(a.x.total_cmp(&b.x)));
            let rail_names = novo_layout::marks::structure_names(project, id);
            for r in &sorted {
                let used = novo_layout::rail_used(r, &on_plate);
                let free = (r.length - used - 2.0 * RAIL_END_MM).max(0.0);
                rails.push(
                    vec![
                        Cell::text(rail_names.get(&r.id).cloned().unwrap_or_default()),
                        Cell::text(format!("{:.0}, {:.0}", r.x, r.y)),
                        Cell::number_or_text(format!("{:.0}", r.length)),
                        Cell::number_or_text(format!("{used:.0}")),
                        Cell::number_or_text(format!("{free:.0}")),
                        Cell::number_or_text(format!("{:.0}", percent(free, r.length))),
                    ],
                    vec![AnyId::Rail(RailId::from(r.id))],
                );
            }
            let mut ducts = Section::new(
                &format!("ducts-{}", id.raw()),
                &format!("{tag} wiring ducts (fill estimated from the routing)"),
                vec![
                    Column::new("duct", "Duct", 8.0),
                    Column::new("length", "Length mm", 10.0).right(),
                    Column::new("filled", "Filled % of limit", 14.0).right(),
                    Column::new("free", "Free % of limit", 14.0).right(),
                ],
            );
            let name_of = |duct: u64| {
                names
                    .get(&duct)
                    .cloned()
                    .unwrap_or_else(|| "duct ?".to_owned())
            };
            let mut in_order: Vec<_> = layout.ducts.iter().collect();
            in_order.sort_by(|a, b| novo_core::natural_cmp(&name_of(a.id), &name_of(b.id)));
            for d in in_order {
                let fill = fills
                    .iter()
                    .find(|(s, f)| *s == id && f.duct == d.id)
                    .map(|(_, f)| f)
                    .filter(|f| f.capacity_mm2 > 0.0);
                let (filled, free) = fill.map_or_else(
                    || ("unknown".to_owned(), "unknown".to_owned()),
                    |f| {
                        let filled = 100.0 * f.used_mm2 / f.capacity_mm2;
                        (
                            format!("{filled:.0}"),
                            format!("{:.0}", (100.0 - filled).max(0.0)),
                        )
                    },
                );
                ducts.push(
                    vec![
                        Cell::text(name_of(d.id)),
                        Cell::number_or_text(format!("{:.0}", d.length)),
                        Cell::number_or_text(filled),
                        Cell::number_or_text(free),
                    ],
                    vec![AnyId::Rail(RailId::from(d.id))],
                );
            }
            if !rails.rows.is_empty() {
                sections.push(rails);
            }
            if !ducts.rows.is_empty() {
                sections.push(ducts);
            }
        }
        ReportOutput {
            report: Self::ID.to_owned(),
            title: self.title(),
            revision: project.revision(),
            sections,
        }
    }
}

fn percent(part: f64, whole: f64) -> f64 {
    if whole > 0.0 {
        100.0 * part / whole
    } else {
        0.0
    }
}
