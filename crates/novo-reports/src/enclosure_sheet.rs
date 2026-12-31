//! Enclosure order sheet: what to ask a supplier for, per cabinet.
//!
//! The enclosure and plate sizes, the door, the article data of the chosen enclosure when there
//! is one, what comes fitted on the plate, and the holes to be punched: glands and holes by size
//! and wall, and the openings. Only what the project states is listed; nothing is assumed, so a
//! cabinet without an enclosure size says so.

use std::collections::BTreeMap;

use novo_core::{Device, DeviceId, DeviceTag, Part, Project, Structure, Value};
use novo_layout::drill::Surface;
use novo_layout::entries::{Entry, Size};
use novo_layout::entry_project as ep;
use novo_layout::entry_work::{NoPlace, PLATE_PREFIX, hole_place, on_wall};
use novo_layout::model::{features, keys, load};
use novo_layout::openings::OpeningShape;
use novo_layout::spec::{EnclosureSpec, PartKind};
use novo_layout::state::CabinetLayout;

use crate::order::tag_cmp;
use crate::report::{Dependencies, Report};
use crate::table::{Cell, Column, ReportOutput, Section};

/// A length to a tenth of a millimetre, without a trailing `.0`: a supplier drills what is
/// printed, so 22.5 must not become 22.
pub(crate) fn mm(v: f64) -> String {
    novo_util::fmt::trim_decimals(v, 1)
}

/// The enclosure order sheet (`enclosure`).
pub struct EnclosureSheet;

impl EnclosureSheet {
    pub const ID: &'static str = "enclosure";
}

impl Report for EnclosureSheet {
    fn id(&self) -> &str {
        Self::ID
    }

    fn title(&self) -> String {
        "Enclosure order sheet".into()
    }

    fn proposed_by_default(&self) -> bool {
        false
    }

    fn dependencies(&self) -> Dependencies {
        Dependencies::wire_list_inputs()
    }

    fn generate(&self, project: &Project) -> ReportOutput {
        let mut cabinets: Vec<&Structure> = project
            .structures()
            .filter(|s| s.enclosure && s.plate.is_some())
            .collect();
        cabinets.sort_by(|a, b| tag_cmp(&a.tag, &b.tag).then(a.id.cmp(&b.id)));
        let sections = cabinets
            .into_iter()
            .map(|cabinet| section(project, cabinet))
            .collect();
        ReportOutput {
            report: Self::ID.into(),
            title: self.title(),
            revision: project.revision(),
            sections,
        }
    }
}

/// What one hole is, as the sheet counts it.
fn size_line(e: &Entry) -> String {
    match e.size {
        Size::Gland(g) if e.shield => {
            format!("gland EMC {} (hole {} mm)", g.name, mm(g.hole_mm))
        }
        Size::Gland(g) => format!("gland {} (hole {} mm)", g.name, mm(g.hole_mm)),
        Size::Hole { dia_mm } => format!("hole {} mm", mm(dia_mm)),
    }
}

/// A centre in its surface's own frame: the edges that frame starts from.
///
/// Without a stated depth the model puts the centre in the middle of the cabinet's depth: that
/// figure says so, so that nobody cuts there as if it were measured.
fn centre(surface: &str, x: f64, y: f64, depth_stated: bool) -> String {
    let (x, y) = (mm(x), mm(y));
    match surface {
        "floor" | "roof" if !depth_stated => {
            format!("{x} mm from left, {y} mm from back (middle, not stated) to the centre")
        }
        "left" | "right" if !depth_stated => {
            format!("{x} mm from back (middle, not stated), {y} mm from top to the centre")
        }
        "floor" | "roof" => format!("{x} mm from left, {y} mm from back to the centre"),
        "left" | "right" => format!("{x} mm from back, {y} mm from top to the centre"),
        _ => format!("{x} mm from left, {y} mm from top to the centre"),
    }
}

fn on_the(surface: &str) -> &str {
    match surface {
        "door" => "on the door",
        "left" => "on the left wall",
        "right" => "on the right wall",
        "roof" | "top" => "on the roof",
        "floor" | "bottom" => "on the floor",
        "plate" => "on the mounting plate",
        other => other,
    }
}

/// What the devices in the door need. The supplier takes this sheet as the complete hole list,
/// so a door device never drops out of it: one that states no hole is named.
fn door_rows(
    project: &Project,
    layout: Option<&CabinetLayout>,
    row: &mut impl FnMut(&str, String, &str),
) {
    let Some(layout) = layout else {
        return;
    };
    // Holes the drilling plan has positions for.
    let mut planned = 0;
    let mut sized: BTreeMap<String, usize> = BTreeMap::new();
    let mut unstated: Vec<DeviceTag> = Vec::new();
    for p in &layout.placements {
        let Some(device) = project.get::<Device>(DeviceId::from(p.id)) else {
            continue;
        };
        let f = features(project, device);
        let on_door = layout.door_devices.iter().any(|d| d.id == p.id);
        if !on_door && f.surface != Surface::Door {
            continue;
        }
        let holes = f.holes.len() + usize::from(f.cutout.is_some());
        planned += holes;
        if f.cutout.is_some() {
            continue;
        }
        // The keys of the parts catalogue: a round hole by its diameter, or one size of a
        // cut-out whose shape the part does not say.
        let size = |key: &str| {
            device.parts.iter().find_map(|part| {
                match project.get::<Part>(*part)?.properties.get(key)? {
                    Value::Float(v) => Some(*v),
                    Value::Int(v) => Some(*v as f64),
                    _ => None,
                }
            })
        };
        if let Some(d) = size("cutout_diameter_mm") {
            *sized.entry(format!("round {} mm", mm(d))).or_default() += 1;
        } else if let Some(d) = size("cutout_mm") {
            *sized
                .entry(format!("{} mm, shape not stated", mm(d)))
                .or_default() += 1;
        } else if holes == 0 {
            unstated.push(device.tag.clone());
        }
    }
    if planned > 0 {
        row(
            "Devices on the door",
            format!("holes and cut-outs: {planned}, see the drilling plan"),
            "",
        );
    }
    for (size, n) in sized {
        row("Cut-out in the door", format!("{n} x {size}"), "");
    }
    if !unstated.is_empty() {
        unstated.sort_by(tag_cmp);
        let tags: Vec<String> = unstated.iter().map(ToString::to_string).collect();
        row("Door devices, hole not stated", tags.join(", "), "");
    }
}

fn section(project: &Project, cabinet: &Structure) -> Section {
    let tag = cabinet.tag.to_string();
    let mut rows: Vec<(String, String, String)> = Vec::new();
    let mut row = |item: &str, value: String, note: &str| {
        rows.push((item.to_owned(), value, note.to_owned()));
    };
    let layout = load(project, cabinet.id);
    let spec = EnclosureSpec::read(&cabinet.properties);
    if !spec.article.is_empty() {
        row("Article", spec.article.clone(), "");
    }
    if !spec.series.is_empty() {
        row("Series", spec.series.clone(), "");
    }
    if !spec.ip.is_empty() {
        row("Degree of protection (IP)", spec.ip.clone(), "");
    }
    if let (Some(w), Some(h), Some(d)) = (&spec.width, &spec.height, &spec.depth) {
        row(
            "Outside size, width x height x depth",
            format!("{} x {} x {} mm", mm(w.value), mm(h.value), mm(d.value)),
            "",
        );
    }
    match layout.as_ref().and_then(|l| l.enclosure) {
        Some(e) => {
            row(
                "Inside size, width x height x depth",
                format!("{} x {} x {} mm", mm(e.width), mm(e.height), mm(e.depth)),
                "",
            );
            // A cabinet taken from the list says nothing about its door or its setback: that is
            // "not set", not "no door".
            row("Door", e.door.map_or("not set", |_| "with door").into(), "");
            let setback = spec.plate_setback.is_some()
                || cabinet.properties.contains_key(keys::PLATE_SETBACK);
            row(
                "Plate setback from the back",
                if setback {
                    format!("{} mm", mm(e.plate_setback))
                } else {
                    "not set".into()
                },
                "",
            );
        }
        // With an outside size above, what is missing is the inside.
        None => row(
            if spec.width.is_some() {
                "Inside size, width x height x depth"
            } else {
                "Enclosure size"
            },
            "not set".into(),
            "Cabinet > Size enclosure",
        ),
    }
    if let Some(p) = cabinet.plate {
        row(
            "Mounting plate",
            format!("{} x {} mm", mm(p.width), mm(p.height)),
            "",
        );
    }
    let count = |kind: PartKind| spec.parts.iter().filter(|p| p.kind == kind).count();
    for (kind, name) in [(PartKind::Rail, "Rails"), (PartKind::Duct, "Ducts")] {
        if count(kind) > 0 {
            row(
                &format!("{name} fitted at delivery"),
                count(kind).to_string(),
                "",
            );
        }
    }
    door_rows(project, layout.as_ref(), &mut row);
    let (list, unread) = ep::read(project, cabinet.id);
    // A hole in a gland plate is drilled in the plate; the wall gets the plate's cut-out.
    let mut holes: BTreeMap<(&'static str, String), usize> = BTreeMap::new();
    let mut on_plates: BTreeMap<(String, String), usize> = BTreeMap::new();
    for e in &list {
        let size = size_line(e);
        match &e.plate {
            Some(name) => *on_plates.entry((name.clone(), size)).or_default() += 1,
            None => {
                // "floor" and "bottom" are one wall, and so are "roof" and "top": one row.
                let wall = match e.side.key() {
                    "floor" => "bottom",
                    "top" => "roof",
                    other => other,
                };
                *holes.entry((wall, size)).or_default() += 1;
            }
        }
    }
    for ((wall, size), n) in holes {
        row(&format!("Holes, {wall}"), format!("{n} x {size}"), "");
    }
    let plates = layout.as_ref().map_or(&[][..], |l| &l.entry_plates[..]);
    for plate in plates {
        let cut = layout.as_ref().and_then(|l| {
            on_wall(
                l,
                plate.side,
                plate.x + plate.w / 2.0,
                plate.y + plate.h / 2.0,
                plate.centre_depth(),
            )
        });
        let wall = cut.map_or(on_the(plate.side.key()), |c| on_the(c.0));
        row(
            &format!("Gland plate {}", plate.name),
            format!("{} x {} mm", mm(plate.w), mm(plate.h)),
            wall,
        );
        // Only the maker's figure: nothing about the opening follows from the plate's size.
        let size = plate.cut.map_or_else(
            || "size: see maker's drawing".to_owned(),
            |(w, h)| format!("{} x {} mm", mm(w), mm(h)),
        );
        let value = match cut {
            Some((surface, u, v)) => format!(
                "{size}; {}",
                centre(surface, u, v, plate.depth_mm.is_some())
            ),
            None => size,
        };
        row(&format!("Cut-out, gland plate {}", plate.name), value, wall);
        if plate.fix_dia_mm.is_some() {
            row(
                &format!("Fixing holes, gland plate {}", plate.name),
                "positions not given, see the maker's drawing".into(),
                "",
            );
        }
    }
    for ((name, size), n) in on_plates {
        // The note is about the holes of this row: this plate and this size.
        let here = || {
            list.iter()
                .filter(|e| e.plate.as_ref() == Some(&name) && size_line(e) == size)
        };
        let outside = here().any(|e| {
            layout
                .as_ref()
                .is_some_and(|l| matches!(hole_place(l, e), Err(NoPlace::OutsidePlate(_))))
        });
        let note = if !plates.iter().any(|p| p.name == name) {
            format!("gland plate {name} is not defined")
        } else if outside {
            format!("outside gland plate {name}")
        } else if here().any(|e| plates.iter().any(|p| p.name == name && p.hole_past_cut(e))) {
            "reaches past the cut-out".to_owned()
        } else {
            String::new()
        };
        row(
            &format!("Holes, gland plate {name}"),
            format!("{n} x {size}"),
            &note,
        );
    }
    if !list.is_empty() {
        row("Hole positions", "see the cable entry schedule".into(), "");
    }
    // An entry that cannot be read is a hole the supplier would not get: say so.
    for problem in &unread {
        row("Entry not readable", problem.clone(), "");
    }
    // By name: the reason is shown in the Cabinet, where it can be put right.
    for l in layout.iter() {
        for problem in l.entry_problems.iter().filter(|p| !unread.contains(p)) {
            let name = problem.split(':').next().unwrap_or_default();
            let name = name.trim_start_matches(PLATE_PREFIX);
            row("Gland plate not readable", name.to_owned(), "");
        }
        for problem in &l.opening_problems {
            let name = match problem.strip_prefix("Opening '") {
                Some(rest) => rest.split('\'').next(),
                None => problem.split(':').next(),
            };
            let name = name.unwrap_or_default().to_owned();
            row("Opening with a problem", name, "see the Cabinet");
        }
    }
    for o in layout.iter().flat_map(|l| &l.openings) {
        let shape = match o.shape {
            OpeningShape::Round { dia } => format!("round {} mm", mm(dia)),
            OpeningShape::Rect { w, h } => format!("{} x {} mm", mm(w), mm(h)),
        };
        row(
            &format!("Opening {}", o.name),
            format!("{shape}; {}", centre(&o.surface, o.x, o.y, true)),
            on_the(&o.surface),
        );
    }
    // A Note column with nothing in it is left out.
    let noted = rows.iter().any(|(_, _, note)| !note.is_empty());
    let mut columns = vec![
        Column::new("item", "Item", 28.0),
        Column::new("value", "Value", 52.0),
    ];
    if noted {
        columns.push(Column::new("note", "Note", 20.0));
    }
    let mut s = Section::new(&tag, &format!("{tag}  Enclosure order sheet"), columns);
    for (item, value, note) in rows {
        let mut cells = vec![Cell::Text(item), Cell::text(value)];
        if noted {
            cells.push(Cell::text(note));
        }
        s.push(cells, vec![]);
    }
    s
}

#[cfg(test)]
mod tests {
    use super::*;
    use novo_core::MountingPlate;

    #[test]
    fn a_cabinet_lists_its_plate_and_holes_by_wall_and_size() {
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
                for (name, x) in [("B1", 100), ("B2", 200)] {
                    tx.set_property(
                        cab,
                        novo_layout::entries::key(name),
                        Some(Value::Text(format!("bottom {x} 600 M20"))),
                    )?;
                }
                Ok(())
            })
            .unwrap();
        let rows = EnclosureSheet.generate(&project).sections[0].text_rows();
        let find = |item: &str| rows.iter().find(|r| r[0] == item).map(|r| r[1].clone());
        assert_eq!(find("Mounting plate").as_deref(), Some("500 x 600 mm"));
        assert_eq!(
            find("Holes, bottom").as_deref(),
            Some("2 x gland M20 (hole 20.5 mm)")
        );
        assert_eq!(find("Enclosure size").as_deref(), Some("not set"));
    }

    /// What goes to the supplier is what the design says.
    #[test]
    fn the_sizes_on_the_sheet_are_the_sizes_of_the_design() {
        use novo_layout::enclosure::Enclosure;
        use novo_layout::model::set_enclosure;
        let mut project = Project::new("t");
        let cab = project
            .transact("cabinet", |tx| {
                let cab = tx.add_structure("+CAB1".parse()?, "", true)?;
                tx.update::<Structure>(cab, |s| {
                    s.plate = Some(MountingPlate {
                        width: 250.0,
                        height: 350.0,
                        margin: 0.0,
                    });
                })?;
                set_enclosure(
                    tx,
                    cab,
                    &Enclosure {
                        width: 292.0,
                        height: 392.0,
                        depth: 192.0,
                        plate_setback: 0.0,
                        door: None,
                        front_clearance: None,
                        hinge_side_clearance: None,
                    },
                )?;
                tx.set_property(
                    cab,
                    novo_layout::entries::key("R1"),
                    Some(Value::Text("roof 100 0 hole 22.5".into())),
                )?;
                Ok(cab)
            })
            .unwrap()
            .0;
        let spec = EnclosureSpec::read(&project.get::<Structure>(cab).unwrap().properties);
        let inside = load(&project, cab).and_then(|l| l.enclosure).unwrap();
        let rows = EnclosureSheet.generate(&project).sections[0].text_rows();
        let find = |item: &str| rows.iter().find(|r| r[0] == item).map(|r| r[1].clone());
        assert_eq!(
            find("Inside size, width x height x depth"),
            Some(format!(
                "{} x {} x {} mm",
                mm(inside.width),
                mm(inside.height),
                mm(inside.depth)
            ))
        );
        if let (Some(w), Some(h), Some(d)) = (spec.width, spec.height, spec.depth) {
            assert_eq!(
                find("Outside size, width x height x depth"),
                Some(format!(
                    "{} x {} x {} mm",
                    mm(w.value),
                    mm(h.value),
                    mm(d.value)
                ))
            );
        }
        assert_eq!(find("Holes, roof").as_deref(), Some("1 x hole 22.5 mm"));
    }

    /// A cabinet taken from the list: its outside size is on the sheet, what it does not say
    /// about the door is "not set", and an entry that cannot be read is named.
    #[test]
    fn a_listed_cabinet_says_what_is_not_set_and_what_cannot_be_read() {
        use novo_layout::spec::{Field, Source};
        let mut project = Project::new("t");
        let cab = project
            .transact("cabinet", |tx| {
                let cab = tx.add_structure("+CAB1".parse()?, "", true)?;
                let field = |v| Some(Field::new(v, Source::Typed));
                let spec = EnclosureSpec {
                    article: "AE 1".into(),
                    width: field(300.0),
                    height: field(400.0),
                    depth: field(200.0),
                    wall: field(1.5),
                    plate_setback: field(10.5),
                    ..EnclosureSpec::default()
                };
                tx.update::<Structure>(cab, |s| {
                    s.plate = Some(MountingPlate {
                        width: 250.0,
                        height: 350.0,
                        margin: 0.0,
                    });
                    spec.write(&mut s.properties);
                })?;
                tx.set_property(
                    cab,
                    novo_layout::entries::key("X1"),
                    Some(Value::Text("nowhere at all".into())),
                )?;
                Ok(cab)
            })
            .unwrap()
            .0;
        assert!(load(&project, cab).and_then(|l| l.enclosure).is_some());
        let rows = EnclosureSheet.generate(&project).sections[0].text_rows();
        let find = |item: &str| rows.iter().find(|r| r[0] == item).map(|r| r[1].clone());
        assert_eq!(
            find("Outside size, width x height x depth").as_deref(),
            Some("300 x 400 x 200 mm")
        );
        assert_eq!(find("Door").as_deref(), Some("not set"));
        assert_eq!(
            find("Plate setback from the back").as_deref(),
            Some("10.5 mm")
        );
        assert!(find("Entry not readable").is_some_and(|t| t.contains("x1")));
    }

    /// An opening says from which edges its centre is measured, for each kind of surface.
    #[test]
    fn an_opening_names_the_edges_it_is_measured_from() {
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
                for (name, text) in [
                    ("a", "door round 22 100 200"),
                    ("b", "floor round 22 100 200"),
                    ("c", "left round 22 100 200"),
                ] {
                    tx.set_property(
                        cab,
                        novo_layout::openings::key(name),
                        Some(Value::Text(text.into())),
                    )?;
                }
                Ok(())
            })
            .unwrap();
        let rows = EnclosureSheet.generate(&project).sections[0].text_rows();
        let find = |item: &str| rows.iter().find(|r| r[0] == item).map(|r| r[1].clone());
        for (item, place) in [
            ("Opening a", "from left, 200 mm from top to the centre"),
            ("Opening b", "from left, 200 mm from back"),
            ("Opening c", "from back, 200 mm from top"),
        ] {
            let value = find(item).unwrap();
            assert!(value.contains(place), "{item}: {value}");
        }
    }

    /// The wall under a gland plate gets one cut-out; its holes are listed on the plate.
    #[test]
    fn holes_in_a_gland_plate_are_the_plates_and_the_wall_gets_the_cut_out() {
        use novo_layout::enclosure::Enclosure;
        use novo_layout::model::set_enclosure;
        let mut project = Project::new("t");
        let cab = project
            .transact("cabinet", |tx| {
                let cab = tx.add_structure("+CAB1".parse()?, "", true)?;
                tx.update::<Structure>(cab, |s| {
                    s.plate = Some(MountingPlate {
                        width: 900.0,
                        height: 1300.0,
                        margin: 0.0,
                    });
                })?;
                set_enclosure(
                    tx,
                    cab,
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
                tx.set_property(
                    cab,
                    "entryplate.gp",
                    Some(Value::Text("bottom 180 770 120 60".into())),
                )?;
                for (name, text) in [
                    ("a", "bottom 200 780 M20 plate gp"),
                    ("b", "left 220 800 M20 plate gp"),
                    ("c", "bottom 100 600 M20 plate none"),
                ] {
                    tx.set_property(
                        cab,
                        novo_layout::entries::key(name),
                        Some(Value::Text(text.into())),
                    )?;
                }
                Ok(cab)
            })
            .unwrap()
            .0;
        let rows = EnclosureSheet.generate(&project).sections[0].text_rows();
        let find = |item: &str| rows.iter().find(|r| r[0] == item);
        assert_eq!(
            find("Cut-out, gland plate gp").unwrap()[1..],
            [
                "size: see maker's drawing; 290 mm from left, 150 mm from back (middle, not stated) to the centre",
                "on the floor"
            ]
        );
        assert!(
            find("Holes, gland plate gp").unwrap()[1].starts_with("2 x gland M20"),
            "{rows:?}"
        );
        // With a depth the figure is the person's own, and nothing is added to it.
        project
            .transact("depth", |tx| {
                tx.set_property(
                    cab,
                    "entryplate.gp",
                    Some(Value::Text("bottom 180 770 120 60 depth 100".into())),
                )
            })
            .unwrap();
        let again = EnclosureSheet.generate(&project).sections[0].text_rows();
        let cut = again
            .iter()
            .find(|r| r[0] == "Cut-out, gland plate gp")
            .unwrap();
        assert!(
            cut[1].ends_with("130 mm from back to the centre"),
            "{cut:?}"
        );
        assert!(find("Fixing holes, gland plate gp").is_some());
        assert_eq!(
            find("Holes, gland plate none").unwrap()[2],
            "gland plate none is not defined"
        );
        assert!(
            rows.iter()
                .all(|r| r[0] != "Holes, bottom" && r[0] != "Holes, left")
        );
    }

    #[test]
    fn a_gland_plate_or_opening_that_cannot_be_read_is_named() {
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
                for (key, text) in [("entryplate.bad", "bottom 1"), ("opening.odd", "door")] {
                    tx.set_property(cab, key, Some(Value::Text(text.into())))?;
                }
                Ok(())
            })
            .unwrap();
        let rows = EnclosureSheet.generate(&project).sections[0].text_rows();
        let find = |item: &str| rows.iter().find(|r| r[0] == item).map(|r| r[1].clone());
        assert_eq!(find("Gland plate not readable").as_deref(), Some("bad"));
        assert_eq!(find("Opening with a problem").as_deref(), Some("odd"));
    }
}
