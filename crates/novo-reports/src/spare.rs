//! Spare capacity: what is still free in each cabinet, for a design review or a later addition.
//!
//! One section per cabinet with a mounting plate: every DIN rail (length used by its devices,
//! with the planning gap between neighbours), every duct (cross-section taken by the routed
//! wires against the fill limit), every terminal strip (terminals no wire ends on) and every PLC
//! card in the cabinet (channels no symbol draws). All of it
//! is read from the layout and the routing as they are now; nothing is assumed for the future.

use novo_core::{Project, Rail, RailKind, Structure, natural_cmp};
use novo_layout::model::{belonging, load};
use novo_plc::{ChannelType, FromKey, PlcIndex};
use novo_routing::model::route_project;

use crate::order::tag_cmp;
use crate::report::{Dependencies, Report};
use crate::table::{Cell, Column, ReportOutput, Section};

/// The spare capacity report (`spare`).
pub struct SpareCapacity;

impl SpareCapacity {
    pub const ID: &'static str = "spare";
}

impl Report for SpareCapacity {
    fn id(&self) -> &str {
        Self::ID
    }

    fn title(&self) -> String {
        "Spare capacity".into()
    }

    fn proposed_by_default(&self) -> bool {
        false
    }

    fn dependencies(&self) -> Dependencies {
        use novo_core::EntityKind::*;
        Dependencies::on(&[
            Device, Part, Structure, Rail, Wire, Terminal, Cable, Potential, Symbol,
        ])
    }

    fn generate(&self, project: &Project) -> ReportOutput {
        let mut cabinets: Vec<&Structure> = project
            .structures()
            .filter(|s| s.enclosure && s.plate.is_some())
            .collect();
        cabinets.sort_by(|a, b| tag_cmp(&a.tag, &b.tag).then(a.id.cmp(&b.id)));
        let routed = (!cabinets.is_empty()).then(|| route_project(project));
        let names = crate::wirecut::duct_names(project);
        let plc = PlcIndex::build(project, &FromKey);
        let mut sections = Vec::new();
        for cabinet in cabinets {
            let Some(layout) = load(project, cabinet.id) else {
                continue;
            };
            let tag = cabinet.tag.to_string();
            let mut s = Section::new(
                &tag,
                &format!("{tag}  Spare capacity"),
                vec![
                    Column::new("item", "Item", 20.0),
                    Column::new("size", "Size", 16.0).right(),
                    Column::new("used", "Used", 16.0).right(),
                    Column::new("free", "Free", 16.0).right(),
                    Column::new("free_percent", "Free %", 10.0).right(),
                    Column::new("note", "Note", 30.0),
                ],
            );

            let mut rails: Vec<&Rail> = project
                .all::<Rail>()
                .filter(|r| r.structure == cabinet.id && r.kind == RailKind::DinRail)
                .collect();
            rails.sort_by(|a, b| a.y.total_cmp(&b.y).then(a.x.total_cmp(&b.x)));
            let (mut length, mut used) = (0.0, 0.0);
            for (i, rail) in rails.iter().enumerate() {
                let Some(r) = layout.rails.iter().find(|r| r.id == rail.id.raw()) else {
                    continue;
                };
                let taken = novo_layout::rail_used(r, &layout.placements);
                length += r.length;
                used += taken;
                let note = if taken > r.length { "does not fit" } else { "" };
                row(
                    &mut s,
                    &format!("Rail R{}", i + 1),
                    r.length,
                    taken,
                    "mm",
                    note,
                );
            }
            if rails.len() > 1 {
                row(&mut s, "All rails", length, used, "mm", "");
            }

            let plan = routed
                .as_ref()
                .and_then(|r| r.plans.iter().find(|(id, _)| *id == cabinet.id))
                .map(|(_, p)| p);
            if let Some(plan) = plan {
                let mut ducts: Vec<_> = plan.fill.iter().filter(|f| f.capacity_mm2 > 0.0).collect();
                ducts.sort_by(|a, b| {
                    let name = |id| names.get(id).map(String::as_str).unwrap_or("");
                    natural_cmp(name(&a.duct), name(&b.duct))
                });
                for f in ducts {
                    let name = names.get(&f.duct).map(String::as_str).unwrap_or("?");
                    let note = if f.ratio > 1.0 { "overfull" } else { "" };
                    row(
                        &mut s,
                        &format!("Duct {name}"),
                        f.capacity_mm2,
                        f.used_mm2,
                        "mm²",
                        note,
                    );
                }
            }

            let mut strips = belonging(project, cabinet.id);
            strips.sort_by(|a, b| tag_cmp(&a.tag, &b.tag));
            for strip in strips {
                if project.terminals_of_strip(strip.id).is_empty() {
                    continue;
                }
                // The same "spare" the terminal diagram marks.
                let rows = novo_terminals::screen(project, strip.id).rows;
                let (total, free) = (rows.len(), rows.iter().filter(|r| r.spare).count());
                s.push(
                    vec![
                        Cell::Text(format!("Strip {}", strip.tag)),
                        Cell::Text(format!("{total} terminals")),
                        Cell::Int((total - free) as i64),
                        Cell::Int(free as i64),
                        Cell::Number(percent(free as f64, total as f64)),
                        Cell::Text("free = spare terminals".into()),
                    ],
                    vec![strip.id.into()],
                );
            }
            // PLC cards mounted in this cabinet: channels no symbol draws yet.
            let mut cards = belonging(project, cabinet.id);
            cards.sort_by(|a, b| tag_cmp(&a.tag, &b.tag));
            for device in cards {
                let Some(card) = plc.card(device.id) else {
                    continue;
                };
                let Ok(channels) = &card.layout else {
                    continue;
                };
                for kind in ChannelType::ALL {
                    let total = channels.count(kind);
                    if total == 0 {
                        continue;
                    }
                    let free = plc.free_channels(device.id, kind).len();
                    s.push(
                        vec![
                            Cell::Text(format!("{} {}", device.tag, kind.code())),
                            Cell::Text(format!("{total} channels")),
                            Cell::Int((usize::from(total) - free) as i64),
                            Cell::Int(free as i64),
                            Cell::Number(percent(free as f64, f64::from(total))),
                            Cell::text("free = not drawn"),
                        ],
                        vec![device.id.into()],
                    );
                }
            }
            if !s.rows.is_empty() {
                sections.push(s);
            }
        }
        ReportOutput {
            report: Self::ID.into(),
            title: self.title(),
            revision: project.revision(),
            sections,
        }
    }
}

fn percent(part: f64, whole: f64) -> f64 {
    if whole > 0.0 {
        (part / whole * 100.0).round()
    } else {
        0.0
    }
}

fn row(s: &mut Section, name: &str, size: f64, used: f64, unit: &str, note: &str) {
    let free = (size - used).max(0.0);
    s.push(
        vec![
            Cell::Text(name.into()),
            Cell::Text(format!("{size:.0} {unit}")),
            Cell::Text(format!("{used:.0} {unit}")),
            Cell::Text(format!("{free:.0} {unit}")),
            Cell::Number(percent(free, size)),
            Cell::text(note),
        ],
        vec![],
    );
}

#[cfg(test)]
mod tests {
    use super::*;
    use novo_core::MountingPlate;

    /// An empty rail is all free.
    #[test]
    fn an_empty_rail_is_reported_all_free() {
        let mut project = Project::new("t");
        project
            .transact("cabinet", |tx| {
                let cab = tx.add_structure("+CAB1".parse()?, "", true)?;
                tx.update::<Structure>(cab, |s| {
                    s.plate = Some(MountingPlate {
                        width: 500.0,
                        height: 600.0,
                        margin: 0.0,
                    });
                })?;
                tx.add_rail(cab, 20.0, 100.0, 400.0, RailKind::DinRail)?;
                Ok(())
            })
            .unwrap();
        let rows = SpareCapacity.generate(&project).sections[0].text_rows();
        assert_eq!(rows[0][0], "Rail R1");
        assert_eq!(rows[0][1], "400 mm");
        assert_eq!(rows[0][4], "100");
    }

    /// A card in a cabinet with nothing drawn has every channel free.
    #[test]
    fn a_plc_card_lists_its_free_channels() {
        let mut project = Project::new("t");
        project
            .transact("cabinet", |tx| {
                let cab = tx.add_structure("+CAB1".parse()?, "", true)?;
                tx.update::<Structure>(cab, |s| {
                    s.plate = Some(MountingPlate {
                        width: 500.0,
                        height: 600.0,
                        margin: 0.0,
                    });
                })?;
                let card =
                    tx.add_device_of_kind("+CAB1-K1".parse()?, "", novo_core::DeviceKind::Plc)?;
                tx.set_property(
                    card,
                    novo_plc::card::CHANNELS,
                    Some(novo_core::Value::from("DI8 DQ8")),
                )?;
                Ok(())
            })
            .unwrap();
        let out = SpareCapacity.generate(&project);
        let rows: Vec<String> = out.sections[0]
            .rows
            .iter()
            .map(|r| {
                r.cells
                    .iter()
                    .map(|c| c.to_string())
                    .collect::<Vec<_>>()
                    .join("|")
            })
            .collect();
        assert!(
            rows.iter()
                .any(|r| r.starts_with("+CAB1-K1 DI|8 channels|0|8|100")),
            "{rows:?}"
        );
        assert!(
            rows.iter().any(|r| r.starts_with("+CAB1-K1 DQ|")),
            "{rows:?}"
        );
    }
}
