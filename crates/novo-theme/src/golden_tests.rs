//! The add-on drawings and colours as they were drawn. They are data, so a number changed by
//! accident shows only here. After a change on purpose, run with `KOPERCAD_UPDATE_GOLDEN=1`
//! and look at the difference.

use crate::{addon_art, metals};
use std::fmt::Write;

fn check(file: &str, kept: &str, now: &str) {
    if std::env::var_os("KOPERCAD_UPDATE_GOLDEN").is_some() {
        let path = format!("{}/src/{file}", env!("CARGO_MANIFEST_DIR"));
        std::fs::write(&path, now).expect(&path);
        return;
    }
    for (n, (a, b)) in kept.lines().zip(now.lines()).enumerate() {
        assert_eq!(a, b, "{file} line {}", n + 1);
    }
    assert_eq!(kept.lines().count(), now.lines().count(), "{file}");
}

#[test]
fn the_add_on_drawings_are_as_drawn() {
    let mut now = String::new();
    for icon in addon_art::ALL {
        writeln!(now, "{} ({}, {:?})", icon.name, icon.title, icon.group).unwrap();
        for shape in icon.shapes {
            writeln!(now, "  {shape:?}").unwrap();
        }
    }
    for size in [20.0, 62.4, 104.0, 208.0] {
        writeln!(now, "line {size}: {}", addon_art::line_width(size)).unwrap();
    }
    check("addon_art.golden", include_str!("addon_art.golden"), &now);
}

#[test]
fn the_add_on_colours_are_as_chosen() {
    let mut now = String::new();
    for id in [
        "crane-kit",
        "mcc-kit",
        "plc-kit",
        "conveyor-kit",
        "process-pumping",
        "building-kit",
        "controllers",
        "somebody-else",
    ] {
        writeln!(now, "{id}: {:?}", metals::addon(id)).unwrap();
    }
    writeln!(now, "absent: {:?}", metals::absent()).unwrap();
    check(
        "addon_metals.golden",
        include_str!("addon_metals.golden"),
        &now,
    );
}
