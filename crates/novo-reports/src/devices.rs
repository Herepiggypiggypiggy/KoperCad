//! Device list: every device with its structure, part and drawing locations.

use novo_core::{EntityKind, Project};

use crate::bom::kind_name;
use crate::order::{function_of, join_distinct, location_of, location_text, tag_cmp};
use crate::report::{Dependencies, Report};
use crate::table::{Cell, Column, ReportOutput, Section};

/// Property the EPLAN importers set; the same text as `novo_interop`'s `EPLAN_NAME_KEY`.
const EPLAN_NAME_KEY: &str = "eplan.name";

/// The device list: one row per device in natural tag order, with its
/// function (`=A1`) and location (`+CAB`) levels, description, kind, parts
/// (order numbers and manufacturers) and every place it is drawn as
/// `page.column` ([`Project::cross_references`], reading order, the main
/// function first when it is drawn).
#[derive(Debug, Clone, Copy, Default)]
pub struct DeviceList;

impl DeviceList {
    pub const ID: &'static str = "devices";
}

impl Report for DeviceList {
    fn id(&self) -> &str {
        Self::ID
    }

    fn title(&self) -> String {
        "Device list".into()
    }

    fn dependencies(&self) -> Dependencies {
        use EntityKind::*;
        Dependencies::on(&[Device, Symbol, Page, Part, Terminal, CabinetPlacement])
    }

    fn generate(&self, project: &Project) -> ReportOutput {
        // Only imported projects carry the original EPLAN name (`-K12/3`).
        let with_original = project
            .devices()
            .any(|d| d.properties.contains_key(EPLAN_NAME_KEY));
        // Once a plate is being laid out, a cabinet device that is on none of them has no place
        // yet: "In the cabinet" would say it has (PW-B-220, as the check says).
        let placed: std::collections::BTreeSet<_> = project
            .all::<novo_core::CabinetPlacement>()
            .map(|p| p.device)
            .collect();
        // A project with every device in the cabinet has nothing to say here.
        let with_site = project
            .devices()
            .any(|d| novo_layout::site::site_of(project, d).0 != novo_layout::site::Site::Plate);
        let mut columns = vec![
            Column::new("tag", "Tag", 30.0),
            Column::new("function", "Function", 15.0),
            Column::new("location", "Location", 15.0),
            Column::new("description", "Description", 45.0),
            Column::new("kind", "Kind", 18.0),
            Column::new("order_number", "Part", 35.0),
            Column::new("manufacturer", "Manufacturer", 25.0),
            Column::new("drawn_at", "Drawn at", 30.0),
        ];
        if with_original {
            columns.push(Column::new("eplan_name", "EPLAN name", 30.0));
        }
        if with_site {
            columns.push(Column::new("mounted", "Mounted", 22.0));
        }
        let mut section = Section::new("devices", "", columns);
        let mut devices: Vec<_> = project.devices().collect();
        devices.sort_by(|a, b| tag_cmp(&a.tag, &b.tag).then(a.id.cmp(&b.id)));
        for device in devices {
            let parts: Vec<_> = device
                .parts
                .iter()
                .filter_map(|&p| project.part(p))
                .collect();
            let mut references = project.cross_references(device.id);
            // Main function first, the rest in reading order (stable sort).
            references.sort_by_key(|r| !r.main);
            let original = match device.properties.get(EPLAN_NAME_KEY) {
                Some(novo_core::Value::Text(t)) => t.clone(),
                _ => String::new(),
            };
            let mut row = vec![
                Cell::text(device.tag.to_string()),
                Cell::text(function_of(&device.tag)),
                Cell::text(location_of(&device.tag)),
                Cell::text(device.description.clone()),
                Cell::text(kind_name(device.kind)),
                Cell::text(join_distinct(parts.iter().map(|p| p.order_number.as_str()))),
                Cell::text(join_distinct(parts.iter().map(|p| p.manufacturer.as_str()))),
                Cell::text(join_distinct(
                    references.iter().map(|r| location_text(&r.location)),
                )),
            ];
            if with_original {
                row.push(Cell::text(original));
            }
            if with_site {
                let site = novo_layout::site::site_of(project, device).0;
                let unplaced = site == novo_layout::site::Site::Plate
                    && !placed.is_empty()
                    && !placed.contains(&device.id);
                row.push(Cell::text(if unplaced {
                    "Not placed on a plate"
                } else {
                    site.label()
                }));
            }
            section.push(row, vec![device.id.into()]);
        }
        ReportOutput {
            report: Self::ID.into(),
            title: self.title(),
            revision: project.revision(),
            sections: vec![section],
        }
    }
}
