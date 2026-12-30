//! A level tile as it is painted: the symbol, name and foot keep apart at every size.

use super::*;
use crate::app::learn::suite::golden_tests as golden;
use std::fmt::Write;

#[test]
fn the_level_tiles_are_painted_as_designed() {
    let mut now = String::new();
    let sizes = [
        (170.0, 230.0),
        (215.0, 250.0),
        (240.0, 290.0),
        (276.0, 320.0),
        (287.0, 250.0),
        (330.0, 560.0),
    ];
    for m in metals::METALS.iter() {
        for (w, h) in sizes {
            for counts in ["0 of 6 courses", "0 van 22 cursussen"] {
                let shapes = golden::painted(|ui| {
                    let r = egui::Rect::from_min_size(egui::pos2(10.0, 10.0), egui::vec2(w, h));
                    paint_tile(
                        ui,
                        r,
                        m,
                        "Aluminium",
                        "Professional",
                        counts,
                        "Openen",
                        false,
                    );
                });
                writeln!(now, "== {} {w}x{h} {counts}", m.id).unwrap();
                now.push_str(&shapes);
            }
        }
    }
    golden::check(
        "src/app/learn/suite/space/tiles.golden",
        include_str!("tiles.golden"),
        &now,
    );
}
