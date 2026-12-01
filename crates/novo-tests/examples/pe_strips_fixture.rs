//! Writes `qa/fixtures/cabinet-pe-strips.novo`: a cabinet plate with a terminal strip that has
//! protective-earth terminals (X1: three feed-through, two PE) and one without (X2), placed on
//! the plate, for the 3D scenario that shows the PE terminals yellow with a green band.
//!
//! `cargo run -p novo-tests --example pe_strips_fixture -- qa/fixtures/cabinet-pe-strips.novo`

use novo_core::{DeviceTag, MountingPlate, Project, Terminal, TerminalKind, Value};
use novo_layout::model::{apply_plan, candidates, load, set_plate};

fn main() {
    let out = std::env::args()
        .nth(1)
        .unwrap_or_else(|| "cabinet-pe-strips.novo".into());
    let mut p = Project::new("PE strips");
    let (cab, _) = p
        .transact("setup", |tx| {
            let cab = tx.add_structure(DeviceTag::parse("+CAB1").unwrap(), "Cabinet", true)?;
            let part = tx.add_part("ACME", "UT4")?;
            tx.set_property(part, "width_mm", Some(Value::Float(60.0)))?;
            tx.set_property(part, "height_mm", Some(Value::Float(48.0)))?;
            tx.set_property(part, "depth_mm", Some(Value::Float(45.0)))?;
            for (tag, kinds) in [
                (
                    "=A1+CAB1-X1",
                    [
                        TerminalKind::Feedthrough,
                        TerminalKind::Feedthrough,
                        TerminalKind::ProtectiveEarth,
                        TerminalKind::ProtectiveEarth,
                        TerminalKind::Feedthrough,
                    ],
                ),
                ("=A1+CAB1-X2", [TerminalKind::Feedthrough; 5]),
            ] {
                let strip = tx.add_terminal_strip(DeviceTag::parse(tag).unwrap())?;
                tx.assign_part(strip, part)?;
                for (i, kind) in kinds.into_iter().enumerate() {
                    let t = tx.add_terminal(strip, format!("{}", i + 1))?;
                    tx.update::<Terminal>(t, |t| {
                        t.kind = kind;
                        t.order = i as i64;
                    })?;
                }
            }
            set_plate(
                tx,
                cab,
                MountingPlate {
                    width: 400.0,
                    height: 300.0,
                    margin: 10.0,
                },
            )?;
            Ok((cab, part))
        })
        .unwrap()
        .0;
    let plan = load(&p, cab).unwrap().preview(&candidates(&p, cab));
    p.transact("Place all", |tx| apply_plan(tx, cab, &plan))
        .unwrap();
    novo_storage::ProjectFile::create(std::path::Path::new(&out), &p).expect("save");
    println!("wrote {out}");
}
