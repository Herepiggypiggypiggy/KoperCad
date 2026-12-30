//! Enclosure order sheet: what to ask a supplier for, per cabinet.
//!
//! The enclosure and plate sizes, the door, the article data of the chosen enclosure when there
//! is one, what comes fitted on the plate, and the holes to be punched: glands and holes by size
//! and wall, and the openings. Only what the project states is listed; nothing is assumed, so a
//! cabinet without an enclosure size says so.

use std::collections::BTreeMap;

use novo_core::{Project, Structure};
use novo_layout::entries::Size;
use novo_layout::entry_project as ep;
use novo_layout::model::load;
use novo_layout::openings::OpeningShape;
use novo_layout::spec::{EnclosureSpec, PartKind};

use crate::order::tag_cmp;
use crate::report::{Dependencies, Report};
use crate::table::{Cell, Column, ReportOutput, Section};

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
        use novo_core::EntityKind::*;
        Dependencies::on(&[Device, Structure, Rail])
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
    match layout.as_ref().and_then(|l| l.enclosure) {
        Some(e) => {
            row(
                "Enclosure, width x height x depth",
                format!("{:.0} x {:.0} x {:.0} mm", e.width, e.height, e.depth),
                "",
            );
            row("Door", e.door.map_or("none", |_| "with door").into(), "");
            row(
                "Plate setback from the back",
                format!("{:.0} mm", e.plate_setback),
                "",
            );
        }
        None => row(
            "Enclosure size",
            "not set".into(),
            "Cabinet > Size enclosure",
        ),
    }
    if let Some(p) = cabinet.plate {
        row(
            "Mounting plate",
            format!("{:.0} x {:.0} mm", p.width, p.height),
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
    let (list, _) = ep::read(project, cabinet.id);
    let mut holes: BTreeMap<(&'static str, String), usize> = BTreeMap::new();
    for e in &list {
        let size = match e.size {
            Size::Gland(g) => format!("gland {}", g.name),
            Size::Hole { dia_mm } => format!("hole {dia_mm:.0} mm"),
        };
        *holes.entry((e.side.key(), size)).or_default() += 1;
    }
    for ((wall, size), n) in holes {
        row(&format!("Holes, {wall}"), format!("{n} x {size}"), "");
    }
    for o in layout.iter().flat_map(|l| &l.openings) {
        let shape = match o.shape {
            OpeningShape::Round { dia } => format!("round {dia:.0} mm"),
            OpeningShape::Rect { w, h } => format!("{w:.0} x {h:.0} mm"),
        };
        row(
            &format!("Opening {}", o.name),
            format!("{shape} at {:.0}, {:.0}", o.x, o.y),
            &o.surface,
        );
    }
    // A Note column with nothing in it is left out.
    let noted = rows.iter().any(|(_, _, note)| !note.is_empty());
    let mut columns = vec![
        Column::new("item", "Item", 28.0),
        Column::new("value", "Value", 32.0),
    ];
    if noted {
        columns.push(Column::new("note", "Note", 30.0));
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
    use novo_core::{MountingPlate, Value};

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
        assert_eq!(find("Holes, bottom").as_deref(), Some("2 x gland M20"));
        assert_eq!(find("Enclosure size").as_deref(), Some("not set"));
    }
}
