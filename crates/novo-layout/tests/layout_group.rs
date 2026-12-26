//! `layout.group`: a breaker is placed beside the residual current device it names (PW-A-067).
use novo_core::{DeviceTag, MountingPlate, Project, StructureId, Value};
use novo_layout::autoplan::plan;
use novo_layout::model::{load, set_plate};
use novo_layout::rules::RuleSet;

/// Q1, two residual current devices and three breakers, fed crosswise; F3 has no group.
fn board() -> (Project, StructureId) {
    let mut p = Project::new("t");
    let (cab, _) = p
        .transact("setup", |tx| {
            let cab = tx.add_structure(DeviceTag::parse("+CAB1").unwrap(), "Cabinet", true)?;
            let part = tx.add_part("ACME", "B1")?;
            tx.set_property(part, "width_mm", Some(Value::Float(18.0)))?;
            tx.set_property(part, "height_mm", Some(Value::Int(90)))?;
            for (tag, group) in [
                ("Q1", None),
                ("F1", Some("F102")),
                ("F2", Some("-F101")),
                ("F3", None),
                ("F101", Some("F101")),
                ("F102", Some("F102")),
            ] {
                let d = tx.add_device(DeviceTag::parse(&format!("=A1+CAB1-{tag}")).unwrap(), "")?;
                tx.assign_part(d, part)?;
                if let Some(group) = group {
                    tx.set_property(d, "layout.group", Some(Value::Text(group.to_owned())))?;
                }
            }
            set_plate(
                tx,
                cab,
                MountingPlate {
                    width: 500.0,
                    height: 500.0,
                    margin: 10.0,
                },
            )?;
            Ok(cab)
        })
        .unwrap();
    (p, cab)
}

#[test]
fn each_residual_current_device_is_followed_by_the_breakers_it_feeds() {
    let (p, cab) = board();
    let layout = load(&p, cab).unwrap();
    let (planned, _) = plan(&p, cab, &layout, &RuleSet::default());
    let mut placed = planned.placements.clone();
    placed.sort_by(|a, b| a.y.total_cmp(&b.y).then(a.x.total_cmp(&b.x)));
    let order: Vec<String> = placed
        .iter()
        .map(|at| {
            let d = p.devices().find(|d| d.id.raw() == at.id).unwrap();
            format!("{}{}", d.tag.letter_code(), d.tag.number().unwrap())
        })
        .collect();
    let at = |tag: &str| order.iter().position(|t| t == tag).unwrap();
    assert_eq!(at("F2"), at("F101") + 1, "{order:?}");
    assert_eq!(at("F1"), at("F102") + 1, "{order:?}");
}

/// PW-A-067, second half: a residual current device never closes a row while the breakers that
/// name it stand on the next one.
#[test]
fn a_residual_current_device_starts_the_next_row_with_its_breakers() {
    let mut p = Project::new("t");
    let (cab, _) = p
        .transact("setup", |tx| {
            let cab = tx.add_structure(DeviceTag::parse("+CAB1").unwrap(), "Cabinet", true)?;
            let part = tx.add_part("ACME", "B1")?;
            tx.set_property(part, "width_mm", Some(Value::Float(36.0)))?;
            tx.set_property(part, "height_mm", Some(Value::Int(90)))?;
            let groups = [("F101", ["F1", "F3", "F5"]), ("F102", ["F2", "F4", "F6"])];
            for (head, members) in groups {
                for tag in std::iter::once(head).chain(members) {
                    let d =
                        tx.add_device(DeviceTag::parse(&format!("=A1+CAB1-{tag}")).unwrap(), "")?;
                    tx.assign_part(d, part)?;
                    tx.set_property(d, "layout.group", Some(Value::Text(head.to_owned())))?;
                }
            }
            // Room for one group and the next residual current device, not for two groups.
            set_plate(
                tx,
                cab,
                MountingPlate {
                    width: 300.0,
                    height: 500.0,
                    margin: 10.0,
                },
            )?;
            Ok(cab)
        })
        .unwrap();
    let layout = load(&p, cab).unwrap();
    let (planned, _) = plan(&p, cab, &layout, &RuleSet::default());
    assert!(planned.unplaced.is_empty());
    let y_of = |tag: &str| {
        let d = p
            .devices()
            .find(|d| format!("{}{}", d.tag.letter_code(), d.tag.number().unwrap()) == tag)
            .unwrap();
        planned
            .placements
            .iter()
            .find(|a| a.id == d.id.raw())
            .unwrap()
            .y
    };
    for member in ["F2", "F4", "F6"] {
        assert_eq!(y_of("F102"), y_of(member), "{member}");
    }
    assert!(y_of("F102") > y_of("F101"));
}
