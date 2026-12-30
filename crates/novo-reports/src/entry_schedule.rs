//! Cable entry schedule: which cable goes through which gland of each cabinet, for whoever
//! pulls the cables in.
//!
//! One section per cabinet that has entries or cables leaving it. The entries and the
//! assignment are the ones the Cabinet's Entries tab shows: what the designer wrote first, a
//! proposal (marked so) for the rest. An entry no cable uses is listed as spare, and a cable
//! that fits no entry is listed with what is wrong.

use std::collections::BTreeMap;

use novo_core::{Project, Structure};
use novo_layout::entries::{self, CableNeed, Entry, Side, Size, Source};
use novo_layout::entry_project as ep;
use novo_layout::entry_work::on_wall;
use novo_layout::model::load;
use novo_layout::state::CabinetLayout;

use crate::order::tag_cmp;
use crate::report::{Dependencies, Report};
use crate::table::{Cell, Column, ReportOutput, Section};

/// The cable entry schedule (`entries`).
pub struct EntrySchedule;

impl EntrySchedule {
    pub const ID: &'static str = "entries";
}

impl Report for EntrySchedule {
    fn id(&self) -> &str {
        Self::ID
    }

    fn title(&self) -> String {
        "Cable entry schedule".into()
    }

    fn proposed_by_default(&self) -> bool {
        false
    }

    fn dependencies(&self) -> Dependencies {
        use novo_core::EntityKind::*;
        Dependencies::on(&[
            Device,
            Part,
            Structure,
            Wire,
            Terminal,
            Cable,
            Potential,
            CabinetPlacement,
        ])
    }

    fn generate(&self, project: &Project) -> ReportOutput {
        let mut cabinets: Vec<&Structure> = project.structures().filter(|s| s.enclosure).collect();
        cabinets.sort_by(|a, b| tag_cmp(&a.tag, &b.tag).then(a.id.cmp(&b.id)));
        // Size -> (entries with a cable, entries without), over all cabinets.
        let mut order: BTreeMap<String, (i64, i64)> = BTreeMap::new();
        let mut sections: Vec<Section> = cabinets
            .into_iter()
            .filter_map(|cabinet| section(project, cabinet, &mut order))
            .collect();
        if !order.is_empty() {
            sections.push(order_section(order));
        }
        ReportOutput {
            report: Self::ID.into(),
            title: self.title(),
            revision: project.revision(),
            sections,
        }
    }
}

fn order_section(order: BTreeMap<String, (i64, i64)>) -> Section {
    let mut s = Section::new(
        "glands",
        "Glands and holes in all cabinets",
        vec![
            Column::new("size", "Gland or hole", 30.0),
            Column::new("used", "Used", 10.0).right(),
            Column::new("spare", "Spare", 10.0).right(),
        ],
    );
    for (size, (used, spare)) in order {
        s.push(
            vec![Cell::Text(size), Cell::Int(used), Cell::Int(spare)],
            vec![],
        );
    }
    s
}

fn section(
    project: &Project,
    cabinet: &Structure,
    order: &mut BTreeMap<String, (i64, i64)>,
) -> Option<Section> {
    let (list, unread) = ep::read(project, cabinet.id);
    let needs: Vec<CableNeed> = ep::leaving(project, cabinet.id)
        .into_iter()
        .filter_map(|(id, (x, y))| {
            novo_routing::entry::cable_need(project, id, novo_routing::Point::new(x, y))
        })
        .collect();
    if list.is_empty() && needs.is_empty() && unread.is_empty() {
        return None;
    }
    let assignment = entries::assign(&list, &needs);
    let tag = cabinet.tag.to_string();
    let mut s = Section::new(
        &tag,
        &format!("{tag}  Cable entry schedule"),
        vec![
            Column::new("entry", "Entry", 6.0),
            Column::new("wall", "Wall", 7.0),
            Column::new("left_mm", "From left mm", 7.0).right(),
            Column::new("top_mm", "From top mm", 7.0).right(),
            Column::new("back_mm", "From back mm", 7.0).right(),
            Column::new("size", "Gland or hole", 12.0),
            Column::new("cable", "Cable", 10.0),
            Column::new("od_mm", "Cable mm", 8.0).right(),
            Column::new("note", "Note", 45.0),
        ],
    );
    let need_of = |cable: &str| needs.iter().find(|n| n.tag == cable);
    let note_of = |cable: &str| {
        assignment
            .problems
            .iter()
            .filter(|p| p.cable == cable)
            .map(|p| p.text.clone())
            .collect::<Vec<_>>()
    };
    let diameter = |n: Option<&CableNeed>| {
        n.and_then(|n| n.od_mm)
            .map_or(Cell::Empty, |v| Cell::Number((v * 10.0).round() / 10.0))
    };
    // The places are those of the drilling plan, on the wall itself; without an enclosure size
    // there is only the plate to measure from, and the note says so.
    let layout = load(project, cabinet.id);
    for e in &list {
        let size = size_text(e);
        let (place, on_plate) = place(layout.as_ref(), e);
        let mut push = |cable: &str, od: Cell, mut notes: Vec<String>| {
            if on_plate {
                notes.push("measured on the mounting plate".to_owned());
            }
            s.push(
                vec![
                    Cell::Text(e.name.clone()),
                    Cell::Text(e.side.key().into()),
                    place[0].clone(),
                    place[1].clone(),
                    place[2].clone(),
                    Cell::Text(size.clone()),
                    Cell::text(cable),
                    od,
                    Cell::text(notes.join("; ")),
                ],
                vec![],
            );
        };
        let mut used = false;
        for a in assignment.assigned.iter().filter(|a| a.entry == e.name) {
            used = true;
            let n = need_of(&a.cable);
            let mut notes = Vec::new();
            if a.source == Source::Proposed {
                notes.push("proposed".to_owned());
            }
            if n.is_some_and(|n| n.od_estimated) {
                notes.push("cable diameter estimated".to_owned());
            }
            if n.is_some_and(|n| n.shielded) {
                notes.push(if e.shield {
                    "shielded, EMC gland".to_owned()
                } else {
                    "shielded".to_owned()
                });
            }
            notes.extend(note_of(&a.cable));
            push(&a.cable, diameter(n), notes);
        }
        // A cable the designer wrote in this entry that is not wired out yet still takes it.
        for cable in e.cables.iter().filter(|c| need_of(c).is_none()) {
            used = true;
            push(cable, Cell::Empty, vec!["not wired yet".to_owned()]);
        }
        let count = order.entry(size.clone()).or_default();
        if used {
            count.0 += 1;
        } else {
            count.1 += 1;
        }
        if !used {
            push("", Cell::Empty, vec!["spare".to_owned()]);
        }
    }
    for n in needs
        .iter()
        .filter(|n| assignment.entry_of(&n.tag).is_none())
    {
        // The assignment's own sentence says why; without one, say that there is none.
        let mut notes = note_of(&n.tag);
        if notes.is_empty() {
            notes.push("no entry".to_owned());
        }
        s.push(
            vec![
                Cell::Empty,
                Cell::Empty,
                Cell::Empty,
                Cell::Empty,
                Cell::Empty,
                Cell::Empty,
                Cell::Text(n.tag.clone()),
                diameter(Some(n)),
                Cell::Text(notes.join("; ")),
            ],
            vec![],
        );
    }
    // An entry that cannot be read is on no drawing: say so rather than leave it out.
    for problem in unread {
        let mut cells = vec![Cell::Empty; 8];
        cells.push(Cell::Text(problem));
        s.push(cells, vec![]);
    }
    Some(s)
}

fn tenth(mm: f64) -> Cell {
    Cell::Number((mm * 10.0).round() / 10.0)
}

/// The hole's distance from the left wall, from the top and from the back wall (those that apply
/// to its wall), and whether only the plate could be measured from.
fn place(layout: Option<&CabinetLayout>, e: &Entry) -> ([Cell; 3], bool) {
    let side_wall = matches!(e.side, Side::Left | Side::Right);
    match layout.and_then(|l| on_wall(l, e.side, e.x, e.y, e.depth_mm)) {
        Some((_, u, v)) if side_wall => ([Cell::Empty, tenth(v), tenth(u)], false),
        Some((_, u, v)) => ([tenth(u), Cell::Empty, tenth(v)], false),
        None => (
            [
                tenth(e.x),
                tenth(e.y),
                e.depth_mm.map_or(Cell::Empty, tenth),
            ],
            true,
        ),
    }
}

fn size_text(e: &Entry) -> String {
    match e.size {
        Size::Gland(g) => g.name.to_owned(),
        Size::Hole { dia_mm } => format!("hole {} mm", crate::enclosure_sheet::mm(dia_mm)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use novo_core::Value;

    /// An entry written in the cabinet with no cable through it is listed as spare.
    #[test]
    fn an_unused_entry_is_listed_as_spare() {
        let mut project = Project::new("t");
        let (id, _) = project
            .transact("cabinet", |tx| {
                let id = tx.add_structure("+CAB1".parse()?, "", true)?;
                tx.set_property(
                    id,
                    entries::key("B1"),
                    Some(Value::Text("bottom 100 600 M20".into())),
                )?;
                Ok(id)
            })
            .unwrap();
        assert!(project.get::<Structure>(id).is_some());
        let out = EntrySchedule.generate(&project);
        let rows = out.sections[0].text_rows();
        assert_eq!(rows.len(), 1, "{rows:?}");
        assert_eq!(rows[0][0], "b1");
        assert_eq!(rows[0][5], "M20");
        assert_eq!(rows[0][8], "spare; measured on the mounting plate");
        let glands = out.sections.last().unwrap();
        assert_eq!(glands.key, "glands");
        assert_eq!(glands.text_rows(), vec![vec!["M20", "0", "1"]]);
    }

    /// A hole in a wall with a depth says how far from the back wall it is, to a tenth.
    #[test]
    fn the_schedule_gives_the_place_of_a_hole_to_a_tenth_and_its_depth() {
        let mut project = Project::new("t");
        project
            .transact("cabinet", |tx| {
                let id = tx.add_structure("+CAB1".parse()?, "", true)?;
                tx.set_property(
                    id,
                    entries::key("R1"),
                    Some(Value::Text("roof 700.5 0 hole 22.5 depth 120.5".into())),
                )?;
                tx.set_property(
                    id,
                    entries::key("R2"),
                    Some(Value::Text("roof 100 0 hole 22.5".into())),
                )?;
                Ok(())
            })
            .unwrap();
        let rows = EntrySchedule.generate(&project).sections[0].text_rows();
        assert_eq!(rows[0][2..5], ["700.5", "0", "120.5"]);
        assert_eq!(rows[1][4], "");
        assert!(rows[0][8].contains("measured on the mounting plate"));
    }

    /// With an enclosure size the places are on the wall: the plate is centred, and a bottom
    /// entry of a second row says how far from the back it sits.
    #[test]
    fn the_places_are_measured_on_the_wall_as_the_drilling_plan_does() {
        use novo_core::MountingPlate;
        use novo_layout::enclosure::Enclosure;
        use novo_layout::model::set_enclosure;
        let mut project = Project::new("t");
        project
            .transact("cabinet", |tx| {
                let id = tx.add_structure("+CAB1".parse()?, "", true)?;
                tx.update::<Structure>(id, |s| {
                    s.plate = Some(MountingPlate {
                        width: 900.0,
                        height: 1300.0,
                        margin: 0.0,
                    });
                })?;
                set_enclosure(
                    tx,
                    id,
                    &Enclosure {
                        width: 1000.0,
                        height: 1400.0,
                        depth: 300.0,
                        plate_setback: 0.0,
                        door: None,
                        front_clearance: None,
                        hinge_side_clearance: None,
                    },
                )?;
                for (name, text) in [
                    ("B1", "bottom 200 1300 M20 depth 120"),
                    ("L1", "left 0 600 M20"),
                ] {
                    tx.set_property(id, entries::key(name), Some(Value::Text(text.into())))?;
                }
                Ok(())
            })
            .unwrap();
        let rows = EntrySchedule.generate(&project).sections[0].text_rows();
        assert_eq!(rows[0][2..5], ["250", "", "120"]);
        assert_eq!(rows[1][2..5], ["", "650", "150"]);
    }
}
