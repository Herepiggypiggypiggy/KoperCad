//! Mounting hardware: the end stops and fixing screws a cabinet's rails and ducts need. These are
//! the small parts that are not devices and so are on no parts list.

use novo_core::{AnyId, Project, RailId, StructureId, Value};

use crate::report::{Dependencies, Report};
use crate::table::{Cell, Column, ReportOutput, Section};

/// Project property: largest distance between two fixing screws, mm.
pub const FIXING_SPACING_KEY: &str = "cabinet.fixing_spacing_mm";
/// Workshop practice, not a rule from a standard; used when the project states none.
pub const FIXING_SPACING_MM: f64 = 200.0;

/// Screws for a rail or duct of `length`: one near each end and no two further apart than `spacing`.
pub fn fixing_screws(length: f64, spacing: f64) -> usize {
    if length <= 0.0 {
        return 0;
    }
    ((length / spacing).ceil() as usize + 1).max(2)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct MountingHardware;

impl MountingHardware {
    pub const ID: &'static str = "mounting_hardware";
}

impl Report for MountingHardware {
    fn id(&self) -> &str {
        Self::ID
    }

    fn title(&self) -> String {
        "Mounting hardware".to_owned()
    }

    fn dependencies(&self) -> Dependencies {
        Dependencies::wire_list_inputs()
    }

    fn proposed_by_default(&self) -> bool {
        false
    }

    fn generate(&self, project: &Project) -> ReportOutput {
        let spacing = match project.info().properties.get(FIXING_SPACING_KEY) {
            Some(Value::Float(f)) if f.is_finite() && *f > 0.0 => *f,
            Some(Value::Int(i)) if *i > 0 => *i as f64,
            _ => FIXING_SPACING_MM,
        };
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
            let ids = |list: &[u64]| {
                list.iter()
                    .map(|i| AnyId::Rail(RailId::from(*i)))
                    .collect::<Vec<_>>()
            };
            // An empty rail holds nothing in place, so it gets no end stops.
            let used: Vec<u64> = layout
                .rails
                .iter()
                .filter(|r| on_plate.iter().any(|p| p.rail == Some(r.id)))
                .map(|r| r.id)
                .collect();
            let rail_screws: usize = layout
                .rails
                .iter()
                .map(|r| fixing_screws(r.length, spacing))
                .sum();
            let duct_screws: usize = layout
                .ducts
                .iter()
                .map(|d| fixing_screws(d.length, spacing))
                .sum();
            let mut section = Section::new(
                &format!("hardware-{}", id.raw()),
                &format!("{tag} mounting hardware (estimated from the layout)"),
                vec![
                    Column::new("part", "Part", 30.0),
                    Column::new("quantity", "Quantity", 10.0).right(),
                ],
            );
            let rails: Vec<u64> = layout.rails.iter().map(|r| r.id).collect();
            let ducts: Vec<u64> = layout.ducts.iter().map(|d| d.id).collect();
            for (part, count, sources) in [
                ("End stop", 2 * used.len(), &used),
                ("Rail fixing screw", rail_screws, &rails),
                ("Duct fixing screw", duct_screws, &ducts),
            ] {
                if count != 0 {
                    section.push(
                        vec![Cell::text(part), Cell::number_or_text(count.to_string())],
                        ids(sources),
                    );
                }
            }
            if !section.rows.is_empty() {
                sections.push(section);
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
