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
use novo_layout::entry_work::{NoPlace, hole_place};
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
        Dependencies::wire_list_inputs()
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
    let places: Vec<_> = list.iter().map(|e| place(layout.as_ref(), e)).collect();
    for (i, e) in list.iter().enumerate() {
        let size = size_text(e);
        let (place, mut place_notes) = places[i].clone();
        // Two entries on one wall must never read as two holes where there is room for one.
        let wall = |w: &Entry| {
            layout
                .as_ref()
                .and_then(|l| hole_place(l, w).ok())
                .map(|p| p.0)
        };
        for (j, other) in list.iter().enumerate() {
            if i != j
                && same_figures(&places[j].0, &place)
                && place != [Cell::Empty, Cell::Empty, Cell::Empty]
                && wall(e) == wall(other)
                && (wall(e).is_some()
                    || side_of(layout.as_ref(), e) == side_of(layout.as_ref(), other))
            {
                place_notes.push(format!("same place as entry {}", other.name));
            }
        }
        let mut push = |cable: &str, od: Cell, mut notes: Vec<String>| {
            notes.extend(place_notes.iter().cloned());
            s.push(
                vec![
                    Cell::Text(e.name.clone()),
                    Cell::Text(side_of(layout.as_ref(), e).key().into()),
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
            if n.is_some_and(|n| n.od_estimated && n.od_mm.is_some()) {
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
        // Written here and in an entry before this one: the cable runs there, and this entry is
        // not free to count as spare.
        for cable in e.cables.iter().filter(|c| need_of(c).is_some()) {
            if !used {
                used = true;
                let note = format!("{cable} is listed in more than one entry");
                push(cable, Cell::Empty, vec![note]);
            }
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
    let plate_problems = layout
        .iter()
        .flat_map(|l| &l.entry_problems)
        .filter(|p| !unread.contains(p))
        .cloned()
        .collect::<Vec<_>>();
    for problem in unread.into_iter().chain(plate_problems) {
        let mut cells = vec![Cell::Empty; 8];
        cells.push(Cell::Text(problem));
        s.push(cells, vec![]);
    }
    Some(s)
}

/// Whether two rows show one place. A stated depth and the same figure assumed are one place.
fn same_figures(a: &[Cell; 3], b: &[Cell; 3]) -> bool {
    let figure = |c: &Cell| match c {
        Cell::Text(t) => t
            .strip_suffix(" (middle)")
            .and_then(|n| n.parse::<f64>().ok()),
        Cell::Number(n) => Some(*n),
        _ => None,
    };
    a.iter().map(figure).eq(b.iter().map(figure))
}

/// "From back mm": the figure itself says when it is the middle of the cabinet, since the note
/// stands columns away.
fn from_back(mm: f64, assumed: bool) -> Cell {
    if assumed {
        Cell::Text(format!("{} (middle)", (mm * 10.0).round() / 10.0))
    } else {
        tenth(mm)
    }
}

fn tenth(mm: f64) -> Cell {
    Cell::Number((mm * 10.0).round() / 10.0)
}

/// What "From back mm" is when nobody stated a depth: the model's middle of the cabinet.
fn depth_note(layout: Option<&CabinetLayout>, e: &Entry) -> Option<String> {
    let stated = match &e.plate {
        Some(name) => layout.is_some_and(|l| {
            l.entry_plates
                .iter()
                .any(|p| &p.name == name && p.depth_mm.is_some())
        }),
        None => e.depth_mm.is_some(),
    };
    (!stated).then(|| "from back: middle of the cabinet, depth not stated".to_owned())
}

/// The hole's distance from the left wall, from the top and from the back wall (those that apply
/// to its wall), and what the reader has to know about them.
fn place(layout: Option<&CabinetLayout>, e: &Entry) -> ([Cell; 3], Vec<String>) {
    let mut notes = Vec::new();
    if let Some(name) = &e.plate {
        notes.push(format!("on gland plate {name}"));
    }
    let empty = [Cell::Empty, Cell::Empty, Cell::Empty];
    // On the mounting plate's own millimetres, the only thing there is without a wall.
    let on_plate = || {
        [
            tenth(e.x),
            tenth(e.y),
            e.depth_mm.map_or(Cell::Empty, tenth),
        ]
    };
    let past_cut = layout.is_some_and(|l| {
        l.entry_plates
            .iter()
            .any(|p| Some(&p.name) == e.plate.as_ref() && p.hole_past_cut(e))
    });
    let cells = match layout.map(|l| hole_place(l, e)) {
        Some(Ok((wall, u, v))) if wall == "left" || wall == "right" => {
            let note = depth_note(layout, e);
            let back = from_back(u, note.is_some());
            notes.extend(note);
            [Cell::Empty, tenth(v), back]
        }
        Some(Ok((_, u, v))) => {
            let note = depth_note(layout, e);
            let back = from_back(v, note.is_some());
            notes.extend(note);
            [tenth(u), Cell::Empty, back]
        }
        Some(Err(NoPlace::NoSuchPlate(name))) => {
            notes = vec![format!("gland plate {name} is not defined")];
            empty
        }
        Some(Err(NoPlace::OutsidePlate(name))) => {
            notes = vec![format!("outside gland plate {name}")];
            empty
        }
        Some(Err(NoPlace::NoEnclosure)) | None => {
            notes.push("measured on the mounting plate".to_owned());
            on_plate()
        }
    };
    if past_cut && !notes.iter().any(|n| n.starts_with("outside gland plate")) {
        notes.push("reaches past the cut-out".to_owned());
    }
    (cells, notes)
}

/// The wall the hole is in: its gland plate's when it names one that exists, whatever side the
/// entry itself was written with, since the figures are measured there.
fn side_of(layout: Option<&CabinetLayout>, e: &Entry) -> Side {
    e.plate
        .as_ref()
        .and_then(|name| layout?.entry_plates.iter().find(|p| &p.name == name))
        .map_or(e.side, |p| p.side)
}

fn size_text(e: &Entry) -> String {
    match e.size {
        // An EMC gland is another article than the plain one: it is ordered and fitted as such.
        Size::Gland(g) if e.shield => format!("EMC {}", g.name),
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

    /// An EMC gland is another article than the plain one, and a cable written in two entries
    /// leaves neither of them free.
    #[test]
    fn an_emc_gland_and_a_cable_written_twice_are_counted_as_they_are() {
        let mut project = Project::new("t");
        project
            .transact("cabinet", |tx| {
                let id = tx.add_structure("+CAB1".parse()?, "", true)?;
                for (name, text) in [
                    ("E1", "bottom 100 600 M25 shield"),
                    ("E2", "bottom 300 600 M25"),
                ] {
                    tx.set_property(id, entries::key(name), Some(Value::Text(text.into())))?;
                }
                Ok(())
            })
            .unwrap();
        let out = EntrySchedule.generate(&project);
        let rows = out.sections[0].text_rows();
        let gland = |name: &str| rows.iter().find(|r| r[0] == name).expect("row")[5].clone();
        assert_eq!(gland("e1"), "EMC M25");
        assert_eq!(gland("e2"), "M25");
        let glands = out.sections.last().unwrap().text_rows();
        assert!(
            glands.contains(&vec!["EMC M25".into(), "0".into(), "1".into()]),
            "{glands:?}"
        );
        assert!(
            glands.contains(&vec!["M25".into(), "0".into(), "1".into()]),
            "{glands:?}"
        );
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
        assert_eq!(rows[1][2..5], ["", "650", "150 (middle)"]);
    }

    /// Every kind of hole, two rows each, against places worked out by hand. The cabinet is
    /// 1000 x 1400 x 300 inside and the plate 900 x 1300, so the plate starts 50 mm from the
    /// left wall and 50 mm below the top.
    #[test]
    fn every_kind_of_hole_is_where_a_hand_calculation_puts_it() {
        use novo_core::MountingPlate;
        use novo_layout::enclosure::Enclosure;
        use novo_layout::model::set_enclosure;
        // (entry, from left, from top, from back)
        let cases: [(&str, &str, [&str; 3]); 15] = [
            ("b1", "bottom 200 1300 M20 depth 120", ["250", "", "120"]),
            ("b2", "bottom 200 1300 M20 depth 180", ["250", "", "180"]),
            ("f1", "floor 400 0 M20 depth 100", ["450", "", "100"]),
            ("f2", "floor 400 0 M20 depth 200", ["450", "", "200"]),
            ("t1", "top 600 0 M20", ["650", "", "150"]),
            ("o1", "roof 700 0 M20 depth 100", ["750", "", "100"]),
            ("l1", "left 0 600 M20", ["", "650", "150"]),
            ("l2", "left 0 700 M20", ["", "750", "150"]),
            ("r1", "right 900 600 M20 depth 80", ["", "650", "80"]),
            ("r2", "right 900 600 M20 depth 140", ["", "650", "140"]),
            // Gland plate "bottom 180 770 120 60": its back edge is 150 - 30 = 120 from the back.
            ("g1", "bottom 200 780 M20 plate gp", ["250", "", "130"]),
            ("g2", "bottom 200 820 M20 plate gp", ["250", "", "170"]),
            // Gland plate "left 0 400 100 200": centre 150 deep and 50+400+100 = 550 down.
            ("s1", "left 20 450 M20 plate gl", ["", "500", "120"]),
            ("s2", "left 60 450 M20 plate gl", ["", "500", "160"]),
            // Written on the left, but in the plate on the bottom: the wall printed is that one.
            ("x1", "left 220 800 M20 plate gp", ["270", "", "150"]),
        ];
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
                    ("gp", "bottom 180 770 120 60"),
                    ("gl", "left 0 400 100 200"),
                ] {
                    tx.set_property(
                        id,
                        format!("entryplate.{name}"),
                        Some(Value::Text(text.into())),
                    )?;
                }
                for (name, text, _) in cases {
                    tx.set_property(id, entries::key(name), Some(Value::Text(text.into())))?;
                }
                Ok(())
            })
            .unwrap();
        let out = EntrySchedule.generate(&project);
        let rows = out.sections[0].text_rows();
        let mut seen = std::collections::BTreeSet::new();
        for (name, text, place) in cases {
            let row = rows.iter().find(|r| r[0] == name).expect(name);
            let back = row[4].trim_end_matches(" (middle)");
            assert_eq!([row[2].as_str(), row[3].as_str(), back], place, "{name}");
            assert_eq!(
                row[4].ends_with("(middle)"),
                !text.contains("depth"),
                "{name}"
            );
            // Only a figure that nobody stated says that it is the middle of the cabinet.
            assert_eq!(
                row[8].contains("depth not stated"),
                !text.contains("depth"),
                "{name}: {}",
                row[8]
            );
            if name == "x1" {
                assert_eq!(row[1], "bottom");
            }
            let wall = match row[1].as_str() {
                "bottom" => "floor",
                "top" => "roof",
                w => w,
            };
            assert!(
                seen.insert((wall.to_owned(), place)),
                "{name} prints a taken place"
            );
        }
    }

    /// Two entries that are one place are said to be, and a gland plate nobody defined gives no
    /// made-up figures; the notes read in Dutch part by part.
    #[test]
    fn notes_say_what_is_wrong_and_translate_part_by_part() {
        let mut project = Project::new("t");
        project
            .transact("cabinet", |tx| {
                let id = tx.add_structure("+CAB1".parse()?, "", true)?;
                for (name, text) in [
                    ("a1", "bottom 100 600 M20"),
                    ("a2", "bottom 100 600 M20"),
                    ("b1", "bottom 300 600 M20 plate none"),
                ] {
                    tx.set_property(id, entries::key(name), Some(Value::Text(text.into())))?;
                }
                Ok(())
            })
            .unwrap();
        let out = EntrySchedule.generate(&project);
        let rows = out.sections[0].text_rows();
        assert_eq!(
            rows[0][8],
            "spare; measured on the mounting plate; same place as entry a2"
        );
        let nl = crate::i18n::Translator::new("nl", &crate::i18n::ProjectTable::default());
        let dutch = crate::i18n::translate_output(&out, &nl).sections[0].text_rows();
        assert_eq!(
            dutch[0][8],
            "reserve; gemeten op de montageplaat; zelfde plaats als invoer a2"
        );
    }
}
