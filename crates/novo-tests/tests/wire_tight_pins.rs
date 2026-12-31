//! PC2-72: two wires from a supply down to a module one grid step below it, as the redundant 24 V
//! lesson has the learner draw them, ran through each other's pins and read as a short.

use novo_core::{Document, Endpoint, Placement, Point};
use novo_editor::edit;
use novo_editor::geometry::{self, Target};

#[test]
fn wires_between_close_pins_pass_over_no_other_pin() {
    for order in [["L+", "L-"], ["L-", "L+"]] {
        let mut doc = Document::default();
        let lib = novo_symbols::Library::builtin().unwrap();
        let (page, _) = doc.transact("page", |tx| tx.add_page("1")).unwrap();
        doc.transact("draw", |tx| {
            let mut place = |id: &str, x: f64, y: f64| {
                let at = Placement::at(Point::new(x, y));
                edit::place(tx, page, lib.get(id).unwrap(), at, &Default::default())
            };
            let supply = place("iec/supplies/power_supply_dc", 120.0, 128.0)?;
            let module = place("iec/supplies/redundancy_module", 152.0, 156.0)?;
            let pin = |p: &novo_core::Project, s, name: &str| {
                let symbol = p.symbol(s).unwrap();
                let i = symbol.pins.iter().position(|q| q.name == name).unwrap() as u16;
                (Endpoint::pin(s, i), symbol.pin_position(i).unwrap())
            };
            let mut drawn: Vec<Vec<Point>> = Vec::new();
            for from in order {
                let to = if from == "L+" { "+IN1" } else { "-IN1" };
                let (a, pa) = pin(tx.project(), supply, from);
                let (b, pb) = pin(tx.project(), module, to);
                let wire = edit::draw_wire(
                    tx,
                    page,
                    Target::Endpoint(a, pa),
                    &[],
                    Target::Endpoint(b, pb),
                )?;
                let points = geometry::wire_points(tx.project(), wire).unwrap();
                for other in &drawn {
                    for leg in points.windows(2) {
                        for run in other.windows(2) {
                            assert!(
                                novo_wiring::overlap::segment_overlap(
                                    leg[0], leg[1], run[0], run[1]
                                )
                                .is_none(),
                                "the two wires share a run, drawn {order:?}: {points:?} {other:?}"
                            );
                        }
                    }
                }
                drawn.push(points.clone());
                for (s, name) in [
                    (supply, "L+"),
                    (supply, "L-"),
                    (module, "+IN1"),
                    (module, "-IN1"),
                ] {
                    let (_, at) = pin(tx.project(), s, name);
                    if at.approx_eq(pa, 1e-6) || at.approx_eq(pb, 1e-6) {
                        continue;
                    }
                    let hit = points.windows(2).any(|leg| {
                        geometry::closest_on_segment(at, leg[0], leg[1])
                            .0
                            .approx_eq(at, 1e-6)
                    });
                    assert!(
                        !hit,
                        "{from} drawn {order:?} runs through {name}: {points:?}"
                    );
                }
            }
            Ok(())
        })
        .unwrap();
    }
}
