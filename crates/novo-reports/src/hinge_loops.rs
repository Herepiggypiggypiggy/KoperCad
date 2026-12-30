//! Door wiring: what every wiring opening between a mounting plate and another surface carries,
//! and how thick that bundle is. The wires come from the routing;
//! the bundle size is an estimate from their cross-sections.

use std::collections::BTreeMap;

use novo_core::{AnyId, Endpoint, Project, StructureId, Wire, WireId};
use novo_routing::model::{device_of_pin, route_project, wire_diameter_mm, wire_section_mm2};

use crate::report::{Dependencies, Report};
use crate::table::{Cell, Column, ReportOutput, Section};

/// Share of a round bundle's area that is wire, the rest is the air between them.
const PACKING: f64 = 0.6;

/// One row per cabinet and opening.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct DoorWiring;

impl DoorWiring {
    pub const ID: &'static str = "door_wiring";
}

#[derive(Default)]
struct Loop {
    surface: String,
    wires: Vec<WireId>,
    area_mm2: f64,
    unsized_wires: usize,
}

/// Diameter of a round bundle holding wires of `area_mm2` summed outer cross-section, mm.
pub fn bundle_diameter_mm(area_mm2: f64) -> f64 {
    2.0 * (area_mm2.max(0.0) / PACKING / std::f64::consts::PI).sqrt()
}

fn cabinet_of(project: &Project, wire: &Wire) -> Option<StructureId> {
    [wire.from, wire.to].into_iter().find_map(|end| {
        let Endpoint::Pin { symbol, pin } = end else {
            return None;
        };
        let device = device_of_pin(project, novo_core::PinRef { symbol, pin })?;
        project
            .all::<novo_core::CabinetPlacement>()
            .find(|p| p.device == device)
            .map(|p| p.structure)
    })
}

fn loops(project: &Project) -> BTreeMap<(StructureId, String), Loop> {
    let mut out: BTreeMap<(StructureId, String), Loop> = BTreeMap::new();
    for (id, leg) in &route_project(project).surface_legs {
        let Some(opening) = &leg.opening else {
            continue;
        };
        let Some(wire) = project.get::<Wire>(WireId::from(*id)) else {
            continue;
        };
        let Some(cabinet) = cabinet_of(project, wire) else {
            continue;
        };
        let found = out.entry((cabinet, opening.clone())).or_default();
        found.surface.clone_from(&leg.surface);
        found.wires.push(wire.id);
        match wire_diameter_mm(wire_section_mm2(project, wire)) {
            Some(d) => found.area_mm2 += std::f64::consts::PI * d * d / 4.0,
            None => found.unsized_wires += 1,
        }
    }
    out
}

impl Report for DoorWiring {
    fn id(&self) -> &str {
        Self::ID
    }

    fn title(&self) -> String {
        "Door wiring".to_owned()
    }

    fn dependencies(&self) -> Dependencies {
        Dependencies::wire_list_inputs()
    }

    fn proposed_by_default(&self) -> bool {
        false
    }

    fn generate(&self, project: &Project) -> ReportOutput {
        let all = loops(project);
        let mut cabinets: Vec<(String, StructureId)> = project
            .structures()
            .filter(|s| all.keys().any(|(c, _)| *c == s.id))
            .map(|s| (s.tag.to_string(), s.id))
            .collect();
        cabinets.sort_by(|a, b| novo_core::natural_cmp(&a.0, &b.0).then(a.1.cmp(&b.1)));
        let mut sections = Vec::new();
        for (tag, id) in cabinets {
            let mut section = Section::new(
                &format!("loops-{}", id.raw()),
                &format!("{tag} door wiring (bundle size estimated from the wire sizes)"),
                vec![
                    Column::new("opening", "Opening", 14.0),
                    Column::new("to", "To", 10.0),
                    Column::new("wires", "Wires", 8.0).right(),
                    Column::new("unsized", "Without a size", 10.0).right(),
                    Column::new("bundle", "Bundle mm", 10.0).right(),
                ],
            );
            for ((_, name), l) in all.iter().filter(|((c, _), _)| *c == id) {
                // Wires without a size add nothing, so the figure is then a lower limit.
                let bundle = if l.area_mm2 > 0.0 {
                    let mm = bundle_diameter_mm(l.area_mm2).ceil();
                    if l.unsized_wires > 0 {
                        format!("at least {mm:.0}")
                    } else {
                        format!("{mm:.0}")
                    }
                } else {
                    "unknown".to_owned()
                };
                section.push(
                    vec![
                        Cell::text(name.clone()),
                        Cell::text(l.surface.clone()),
                        Cell::number_or_text(l.wires.len().to_string()),
                        Cell::number_or_text(l.unsized_wires.to_string()),
                        Cell::number_or_text(bundle),
                    ],
                    l.wires.iter().map(|w| AnyId::Wire(*w)).collect(),
                );
            }
            sections.push(section);
        }
        ReportOutput {
            report: Self::ID.to_owned(),
            title: self.title(),
            revision: project.revision(),
            sections,
        }
    }
}
