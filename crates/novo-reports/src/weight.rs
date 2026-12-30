//! Weight and lifting sheet: what a built cabinet weighs, where that weight sits and how to move it.
//!
//! One section per cabinet that has devices or a mounting plate. A weight the project states
//! (`weight_kg` on the device, else on its part) is used as it is. Everything else is a
//! **planning value**, worked out from sizes and marked `estimate`: the shell and the plate as
//! steel sheet, rails and ducts per metre, wire as copper plus insulation, and a device without a
//! stated weight by the volume it takes. What is not weighed at all is listed. Because a sheet
//! with guesses in it must not promise who can carry the cabinet, the lifting line only ever says
//! to weigh it, or to use a lifting device when the figure is already heavy. No eye bolt load is
//! given for the same reason. Weigh the cabinet before it is lifted over people.

use novo_core::{AnyId, Device, Project, Structure, Value};
use novo_layout::model::{candidates, device_depth, device_size, load};
use novo_layout::spec::EnclosureSpec;
use novo_layout::state::CabinetLayout;

use crate::order::tag_cmp;
use crate::report::{Dependencies, Report};
use crate::table::{Cell, Column, ReportOutput, Section};

/// Steel, kg per cubic metre.
const STEEL: f64 = 7850.0;
/// Shell and door sheet, mm.
const SHELL_MM: f64 = 1.5;
/// Mounting plate sheet, mm.
const PLATE_MM: f64 = 2.5;
/// A 35 mm top hat rail, 7.5 mm high and 1 mm thick, kg per metre.
const RAIL_KG_M: f64 = 0.3;
/// Slotted PVC duct: wall and height assumed, mm, and PVC in kg per cubic metre.
const DUCT_WALL_MM: f64 = 1.6;
const DUCT_HEIGHT_MM: f64 = 60.0;
const PVC: f64 = 1400.0;
/// Copper, kg per cubic metre, and what the insulation adds to it.
const COPPER: f64 = 8900.0;
const INSULATION: f64 = 1.35;
/// Section assumed for a wire that states none, mm².
const ASSUMED_MM2: f64 = 1.5;
/// A device without a stated weight: kg per litre of the box it takes.
const DEVICE_KG_L: f64 = 0.9;
const ASSUMED_DEPTH_MM: f64 = 70.0;
/// Our own threshold, kg: above it the sheet says to use a lifting device.
const HEAVY_KG: f64 = 40.0;

/// The weight and lifting sheet (`weight`).
pub struct WeightSheet;

impl WeightSheet {
    pub const ID: &'static str = "weight";
}

/// One weighed thing.
struct Item {
    name: String,
    quantity: String,
    kg: f64,
    stated: bool,
    source: Option<AnyId>,
    /// Where it sits on the plate, mm from the top left corner.
    at: Option<(f64, f64)>,
}

fn estimate(name: &str, quantity: String, kg: f64) -> Item {
    Item {
        name: name.to_owned(),
        quantity,
        kg,
        stated: false,
        source: None,
        at: None,
    }
}

fn number(v: &Value) -> Option<f64> {
    match v {
        Value::Float(f) => Some(*f),
        Value::Int(i) => Some(*i as f64),
        Value::Text(t) => t.trim().replace(',', ".").parse().ok(),
        _ => None,
    }
    .filter(|x| x.is_finite() && *x > 0.0)
}

/// The weight of a device and whether the project states all of it: its own `weight_kg`, else
/// the sum over its parts. When a part has none, the sum is only a lower figure.
fn stated_weight(project: &Project, device: &Device) -> (f64, bool) {
    if let Some(kg) = device.properties.get("weight_kg").and_then(number) {
        return (kg, true);
    }
    let parts: Vec<Option<f64>> = device
        .parts
        .iter()
        .filter_map(|p| project.part(*p))
        .map(|p| p.properties.get("weight_kg").and_then(number))
        .collect();
    let sum = parts.iter().flatten().sum();
    (sum, !parts.is_empty() && parts.iter().all(Option::is_some))
}

fn device_items(
    project: &Project,
    cabinet: &Structure,
    layout: Option<&CabinetLayout>,
) -> Vec<Item> {
    let mut devices: Vec<&Device> = candidates(project, cabinet.id)
        .iter()
        .filter_map(|c| project.get::<Device>(novo_core::DeviceId::from(c.id)))
        .collect();
    devices.sort_by(|a, b| tag_cmp(&a.tag, &b.tag).then(a.id.cmp(&b.id)));
    devices
        .into_iter()
        .map(|d| {
            let size = device_size(project, d);
            let (known, stated) = stated_weight(project, d);
            let kg = if stated {
                known
            } else {
                let depth = device_depth(project, d).unwrap_or(ASSUMED_DEPTH_MM);
                (size.width * size.height * depth / 1.0e6 * DEVICE_KG_L).max(known)
            };
            let at = layout.and_then(|l| {
                l.placements
                    .iter()
                    .find(|p| p.id == d.id.raw() && !l.off_plate.contains_key(&p.id))
                    .map(|p| {
                        let f = p.footprint();
                        (f.x + f.w / 2.0, f.y + f.h / 2.0)
                    })
            });
            Item {
                name: d.tag.to_string(),
                quantity: "1".into(),
                kg,
                stated,
                source: Some(d.id.into()),
                at,
            }
        })
        .collect()
}

fn build_items(layout: &CabinetLayout) -> Vec<Item> {
    let mut items = Vec::new();
    if let Some(e) = &layout.enclosure {
        let m2 = 2.0 * (e.width * e.height + e.width * e.depth + e.height * e.depth) / 1.0e6;
        items.push(estimate(
            "Enclosure shell and door (steel sheet)",
            format!("{:.0} x {:.0} x {:.0} mm", e.width, e.height, e.depth),
            m2 * SHELL_MM / 1000.0 * STEEL,
        ));
    }
    let (w, h) = (layout.plate.width, layout.plate.height);
    items.push(estimate(
        "Mounting plate (steel sheet)",
        format!("{w:.0} x {h:.0} mm"),
        w * h / 1.0e6 * PLATE_MM / 1000.0 * STEEL,
    ));
    let rail_m: f64 = layout.rails.iter().map(|r| r.length).sum::<f64>() / 1000.0;
    if rail_m > 0.0 {
        items.push(estimate(
            "DIN rails",
            format!("{rail_m:.1} m"),
            rail_m * RAIL_KG_M,
        ));
    }
    let duct_m: f64 = layout.ducts.iter().map(|d| d.length).sum::<f64>() / 1000.0;
    if duct_m > 0.0 {
        let kg = layout
            .ducts
            .iter()
            .map(|d| {
                let section = 2.0 * (DUCT_HEIGHT_MM + d.width) * DUCT_WALL_MM / 1.0e6;
                section * d.length / 1000.0 * PVC
            })
            .sum();
        items.push(estimate(
            "Wiring ducts with covers",
            format!("{duct_m:.1} m"),
            kg,
        ));
    }
    items
}

/// `estimated`: some of the weight is a guess, so no number of people is promised for a load
/// light enough to carry by hand.
/// What the sheet knows it leaves out of the total.
fn not_weighed(cabinet: &Structure, layout: Option<&CabinetLayout>) -> Vec<&'static str> {
    let mut out = Vec::new();
    if layout.and_then(|l| l.enclosure).is_none() {
        out.push("enclosure shell and door: no enclosure size");
    }
    if layout.is_none() {
        out.push("mounting plate: none set");
    }
    if layout.is_some_and(|l| !l.busbars.is_empty()) {
        out.push("busbars");
    }
    if !EnclosureSpec::read(&cabinet.properties).parts.is_empty() {
        out.push("rails and ducts fitted at the factory");
    }
    out.push("frame, side panels, plinth, outside cables");
    out
}

fn lift_advice(kg: f64) -> &'static str {
    if kg <= HEAVY_KG {
        "Weigh it first, then decide how to carry it."
    } else {
        "Use a lifting device; weigh it first."
    }
}

impl Report for WeightSheet {
    fn id(&self) -> &str {
        Self::ID
    }

    fn title(&self) -> String {
        "Weight and lifting".into()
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
            Rail,
            Wire,
            Terminal,
            Cable,
            Potential,
            CabinetPlacement,
        ])
    }

    fn generate(&self, project: &Project) -> ReportOutput {
        let jobs = crate::wire_cut_jobs(project);
        let mut cabinets: Vec<&Structure> = project.structures().filter(|s| s.enclosure).collect();
        cabinets.sort_by(|a, b| tag_cmp(&a.tag, &b.tag).then(a.id.cmp(&b.id)));
        let mut sections = Vec::new();
        for cabinet in cabinets {
            let layout = load(project, cabinet.id);
            let mut items = layout.as_ref().map(build_items).unwrap_or_default();
            let devices = device_items(project, cabinet, layout.as_ref());
            if items.is_empty() && devices.is_empty() {
                continue;
            }
            let routed: Vec<_> = jobs
                .iter()
                .filter(|j| j.path.as_ref().is_some_and(|p| p.plate == cabinet.id))
                .collect();
            if !routed.is_empty() {
                let kg: f64 = routed
                    .iter()
                    .map(|j| {
                        let mm2 = j.cross_section_mm2.unwrap_or(ASSUMED_MM2);
                        mm2 / 1.0e6 * j.cut_mm / 1000.0 * COPPER * INSULATION
                    })
                    .sum();
                let m: f64 = routed.iter().map(|j| j.cut_mm).sum::<f64>() / 1000.0;
                items.push(estimate(
                    "Wires routed on the plate",
                    format!("{} wires, {m:.0} m", routed.len()),
                    kg,
                ));
            }
            items.extend(devices);
            sections.push(section(cabinet, layout.as_ref(), &items));
        }
        ReportOutput {
            report: Self::ID.into(),
            title: self.title(),
            revision: project.revision(),
            sections,
        }
    }
}

fn section(cabinet: &Structure, layout: Option<&CabinetLayout>, items: &[Item]) -> Section {
    let tag = cabinet.tag.to_string();
    let mut s = Section::new(
        &tag,
        &format!("{tag}  Weight and lifting"),
        vec![
            Column::new("item", "Item", 34.0),
            Column::new("quantity", "Quantity", 36.0),
            Column::new("weight_kg", "Weight kg", 14.0).right(),
            Column::new("basis", "Basis", 20.0),
        ],
    );
    let round = |kg: f64| (kg * 100.0).round() / 100.0;
    for i in items {
        s.push(
            vec![
                Cell::Text(i.name.clone()),
                Cell::Text(i.quantity.clone()),
                Cell::Number(round(i.kg)),
                Cell::Text(if i.stated { "stated" } else { "estimate" }.into()),
            ],
            i.source.into_iter().collect(),
        );
    }
    let total: f64 = items.iter().map(|i| i.kg).sum();
    let estimated: f64 = items.iter().filter(|i| !i.stated).map(|i| i.kg).sum();
    let tenth = |kg: f64| (kg * 10.0).round() / 10.0;
    let mut line = |name: &str, quantity: String, kg: Option<f64>, basis: &str| {
        s.push(
            vec![
                Cell::Text(name.into()),
                Cell::Text(quantity),
                kg.map_or(Cell::Empty, |v| Cell::Number(tenth(v))),
                Cell::Text(basis.into()),
            ],
            vec![],
        );
    };
    line(
        "Total",
        if estimated > 0.0 {
            "estimate, can be more".into()
        } else {
            "of what is listed".into()
        },
        Some(total),
        if estimated > 0.0 {
            "estimate"
        } else {
            "stated"
        },
    );
    if estimated > 0.0 {
        line(
            "Estimated part",
            format!("{estimated:.0} of {total:.0} kg is estimated"),
            None,
            "estimate",
        );
    }
    for what in not_weighed(cabinet, layout) {
        line("Not weighed", what.into(), None, "own rule");
    }
    line("Lifting", lift_advice(total).into(), None, "own rule");
    line(
        "Before lifting",
        "weigh it before lifting over people".into(),
        None,
        "own rule",
    );
    let on_plate: Vec<_> = items
        .iter()
        .filter_map(|i| i.at.map(|at| (i.kg, at)))
        .collect();
    let mass: f64 = on_plate.iter().map(|(kg, _)| kg).sum();
    if layout.is_some() && mass > 0.0 {
        let x = on_plate.iter().map(|(kg, at)| kg * at.0).sum::<f64>() / mass;
        let y = on_plate.iter().map(|(kg, at)| kg * at.1).sum::<f64>() / mass;
        line(
            "Devices' centre of weight",
            format!("{x:.0} mm from left, {y:.0} mm from top"),
            None,
            "estimate",
        );
    }
    s
}

#[cfg(test)]
mod tests {
    use novo_core::{DeviceTag, Document, MountingPlate, Value};
    use novo_layout::enclosure::Enclosure;
    use novo_layout::model::set_enclosure;

    use super::*;

    fn project(weight: Option<f64>) -> Project {
        let mut doc = Document::new(Project::new("t"));
        doc.transact("Cabinet", |tx| {
            let cab = tx.add_structure(DeviceTag::parse("+CAB1")?, "Cabinet", true)?;
            tx.set_plate(
                cab,
                Some(MountingPlate {
                    width: 700.0,
                    height: 900.0,
                    margin: 10.0,
                }),
            )?;
            set_enclosure(
                tx,
                cab,
                &Enclosure {
                    width: 800.0,
                    height: 1000.0,
                    depth: 300.0,
                    plate_setback: 0.0,
                    door: None,
                    front_clearance: None,
                    hinge_side_clearance: None,
                },
            )?;
            let device = tx.add_device(DeviceTag::parse("+CAB1-K1")?, "")?;
            if let Some(kg) = weight {
                tx.set_property(device, "weight_kg", Some(Value::Float(kg)))?;
            }
            Ok(())
        })
        .expect("builds");
        doc.project().clone()
    }

    fn rows(p: &Project) -> Vec<Vec<String>> {
        WeightSheet.generate(p).sections[0].text_rows()
    }

    fn row<'a>(rows: &'a [Vec<String>], name: &str) -> &'a [String] {
        rows.iter().find(|r| r[0] == name).expect(name)
    }

    #[test]
    fn a_stated_weight_is_used_and_the_rest_is_marked_estimate() {
        let rows = rows(&project(Some(12.5)));
        assert_eq!(row(&rows, "+CAB1-K1")[2..], ["12.5", "stated"]);
        // 2 * (0.8*1.0 + 0.8*0.3 + 1.0*0.3) m² of 1.5 mm steel.
        assert_eq!(
            row(&rows, "Enclosure shell and door (steel sheet)")[2],
            "31.56"
        );
        assert_eq!(row(&rows, "Mounting plate (steel sheet)")[2], "12.36");
        let total = row(&rows, "Total");
        assert_eq!(total[2], "56.4");
        assert_eq!(total[3], "estimate");
        assert!(row(&rows, "Lifting")[1].contains("lifting device"));
        assert!(row(&rows, "Estimated part")[1].ends_with("kg is estimated"));
        assert!(row(&rows, "Before lifting")[1].contains("weigh it"));
    }

    #[test]
    fn a_device_without_a_weight_is_weighed_by_its_size() {
        let rows = rows(&project(None));
        let k1 = row(&rows, "+CAB1-K1");
        assert_eq!(k1[3], "estimate");
        assert!(k1[2].parse::<f64>().unwrap() > 0.0);
    }

    #[test]
    fn the_sheet_never_says_who_can_carry_it() {
        for kg in [1.0, 20.0, 40.0] {
            assert!(lift_advice(kg).starts_with("Weigh it first"), "{kg}");
        }
        assert!(lift_advice(41.0).contains("lifting device"));
        let rows = rows(&project(Some(1.0)));
        assert!(rows.iter().all(|r| !r[1].contains("person")));
        assert!(rows.iter().all(|r| r[0] != "Load per eye bolt"));
        assert!(rows.iter().any(|r| r[0] == "Not weighed"));
    }

    #[test]
    fn a_cabinet_without_a_plate_says_what_is_not_weighed() {
        let mut project = Project::new("t");
        project
            .transact("cabinet", |tx| {
                tx.add_structure("+CAB1".parse()?, "", true)?;
                let device = tx.add_device("+CAB1-K1".parse()?, "")?;
                tx.set_property(device, "weight_kg", Some(Value::Float(5.0)))?;
                Ok(())
            })
            .unwrap();
        let rows = rows(&project);
        let missing: Vec<_> = rows.iter().filter(|r| r[0] == "Not weighed").collect();
        assert!(missing.iter().any(|r| r[1].contains("no enclosure size")));
        assert!(missing.iter().any(|r| r[1].contains("mounting plate")));
        assert!(row(&rows, "Lifting")[1].starts_with("Weigh it first"));
    }

    #[test]
    fn a_project_without_a_cabinet_has_no_section() {
        assert!(WeightSheet.generate(&Project::new("t")).sections.is_empty());
    }
}
