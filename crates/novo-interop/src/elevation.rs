//! Front elevation of a multi-section cabinet (a lineup) as DXF: the sections side by side seen
//! from the front, doors closed, with the section tag, its size and a dimension chain along the
//! bottom and the left.
//!
//! Units are millimetres, 1:1. The left bottom corner of the first section is the origin and y
//! points up, as DXF wants. A section's outside size is its chosen enclosure's width and height
//! (the same as the 3D view's body); an enclosure without a complete size is drawn at the size of
//! its mounting plate and its tag says so. Sections are in the natural order of their location tags
//! and stand against each other with no gap. Layers: BODY (outline of every section), DOOR,
//! JOINTS (the line between two sections), DOOR_DEVICES (devices on the door), TEXT, DIMS.

use novo_core::{Device, Project, StructureId};

use crate::dxf::{Drawing, Entity, EntityKind, HAlign, Layer, Point, TextAlign, VAlign};

const TEXT_MM: f64 = 40.0;
const DIM_OFFSET_MM: f64 = 120.0;
const TICK_MM: f64 = 20.0;

/// One section of the elevation.
#[derive(Debug, Clone, PartialEq)]
pub struct Section {
    pub tag: String,
    pub width: f64,
    pub height: f64,
    /// The size came from the mounting plate, not from a chosen enclosure.
    pub from_plate: bool,
    pub has_door: bool,
    /// Devices mounted on the door, seen from the front.
    pub door_devices: Vec<DoorDevice>,
}

/// A device on the door. The rectangle is measured from the left and bottom edge of its section.
#[derive(Debug, Clone, PartialEq)]
pub struct DoorDevice {
    pub label: Option<String>,
    pub x: f64,
    pub y: f64,
    pub w: f64,
    pub h: f64,
}

/// The sections of the project from left to right, `None` for fewer than two enclosures.
pub fn sections(project: &Project) -> Option<Vec<Section>> {
    let mut found: Vec<(String, StructureId)> = project
        .structures()
        .filter(|s| s.enclosure && s.plate.is_some())
        .map(|s| (s.tag.to_string(), s.id))
        .collect();
    found.sort_by(|a, b| novo_core::natural_cmp(&a.0, &b.0).then(a.1.cmp(&b.1)));
    if found.len() < 2 {
        return None;
    }
    let mut out = Vec::new();
    for (tag, id) in found {
        let layout = novo_layout::model::load(project, id)?;
        let chosen = novo_layout::model::spec_of(project, id).and_then(|s| {
            s.interior().ok()?;
            Some((s.width?.value, s.height?.value))
        });
        let (width, height, from_plate) = match chosen {
            Some((w, h)) => (w, h, false),
            None => (layout.plate.width, layout.plate.height, true),
        };
        let has_door =
            novo_layout::model::enclosure_of(project, id).is_some_and(|e| e.door.is_some());
        // The mounting plate sits in the middle of the body, so a plate point is moved by half the
        // difference of the two sizes. The plate's y points down, the elevation's up.
        let (dx, dy) = (
            (width - layout.plate.width) / 2.0,
            (height - layout.plate.height) / 2.0,
        );
        let door_devices = if has_door {
            layout
                .door_devices
                .iter()
                .map(|d| DoorDevice {
                    label: project
                        .get::<Device>(novo_core::DeviceId::from(d.id))
                        .and_then(|dev| dev.tag.device_code().map(|c| format!("-{c}"))),
                    x: dx + d.rect.x,
                    y: dy + layout.plate.height - d.rect.y - d.rect.h,
                    w: d.rect.w,
                    h: d.rect.h,
                })
                .collect()
        } else {
            Vec::new()
        };
        out.push(Section {
            door_devices,
            tag,
            width,
            height,
            from_plate,
            has_door,
        });
    }
    Some(out)
}

fn line(layer: &str, a: (f64, f64), b: (f64, f64)) -> Entity {
    Entity::new(
        layer,
        EntityKind::Line {
            a: Point::new(a.0, a.1),
            b: Point::new(b.0, b.1),
        },
    )
}

fn rect(layer: &str, x: f64, y: f64, w: f64, h: f64) -> Entity {
    Entity::new(
        layer,
        EntityKind::Polyline {
            points: vec![
                Point::new(x, y),
                Point::new(x + w, y),
                Point::new(x + w, y + h),
                Point::new(x, y + h),
            ],
            closed: true,
        },
    )
}

fn text(
    layer: &str,
    at: (f64, f64),
    height: f64,
    s: String,
    h: HAlign,
    v: VAlign,
    deg: f64,
) -> Entity {
    Entity::new(
        layer,
        EntityKind::Text {
            pos: Point::new(at.0, at.1),
            height,
            rotation_deg: deg,
            text: s,
            align: TextAlign { h, v },
        },
    )
}

/// A horizontal dimension from `x0` to `x1` at height `y`, with the length written above it.
fn dim_h(d: &mut Drawing, x0: f64, x1: f64, y: f64) {
    d.push(line("DIMS", (x0, y), (x1, y)));
    for x in [x0, x1] {
        d.push(line("DIMS", (x, y - TICK_MM), (x, y + TICK_MM)));
    }
    d.push(text(
        "DIMS",
        ((x0 + x1) / 2.0, y + TICK_MM),
        TEXT_MM * 0.8,
        format!("{:.0}", x1 - x0),
        HAlign::Center,
        VAlign::Bottom,
        0.0,
    ));
}

/// The elevation of the lineup, `None` when the project has fewer than two enclosures with a plate.
pub fn lineup_elevation_dxf(project: &Project) -> Option<Drawing> {
    Some(elevation_of(&sections(project)?))
}

/// The elevation of the given sections, left to right.
pub fn elevation_of(sections: &[Section]) -> Drawing {
    let mut d = Drawing::default();
    for (name, colour) in [
        ("BODY", 7),
        ("DOOR", 5),
        ("DOOR_DEVICES", 6),
        ("JOINTS", 8),
        ("TEXT", 7),
        ("DIMS", 3),
    ] {
        d.layers.push(Layer::new(name, colour));
    }
    let mut x = 0.0;
    let tallest = sections.iter().map(|s| s.height).fold(0.0, f64::max);
    for s in sections {
        d.push(rect("BODY", x, 0.0, s.width, s.height));
        if s.has_door {
            // The door is drawn a little inside the body outline, so it is told from it.
            let inset = 10.0_f64.min(s.width / 4.0).min(s.height / 4.0);
            d.push(rect(
                "DOOR",
                x + inset,
                inset,
                s.width - 2.0 * inset,
                s.height - 2.0 * inset,
            ));
        }
        for dd in &s.door_devices {
            d.push(rect("DOOR_DEVICES", x + dd.x, dd.y, dd.w, dd.h));
            if let Some(l) = &dd.label {
                d.push(text(
                    "TEXT",
                    (x + dd.x + dd.w / 2.0, dd.y + dd.h / 2.0),
                    TEXT_MM * 0.5,
                    l.clone(),
                    HAlign::Center,
                    VAlign::Middle,
                    0.0,
                ));
            }
        }
        let label = if s.from_plate {
            format!("{} (plate size)", s.tag)
        } else {
            s.tag.clone()
        };
        d.push(text(
            "TEXT",
            (x + s.width / 2.0, s.height / 2.0 + TEXT_MM),
            TEXT_MM,
            label,
            HAlign::Center,
            VAlign::Middle,
            0.0,
        ));
        d.push(text(
            "TEXT",
            (x + s.width / 2.0, s.height / 2.0 - TEXT_MM),
            TEXT_MM * 0.7,
            format!("{:.0} x {:.0} mm", s.width, s.height),
            HAlign::Center,
            VAlign::Middle,
            0.0,
        ));
        dim_h(&mut d, x, x + s.width, -DIM_OFFSET_MM);
        x += s.width;
        if (x - sections.iter().map(|s| s.width).sum::<f64>()).abs() > 1e-6 {
            d.push(line("JOINTS", (x, 0.0), (x, tallest)));
        }
    }
    dim_h(&mut d, 0.0, x, -2.0 * DIM_OFFSET_MM);
    // The height of the tallest section on the left.
    d.push(line(
        "DIMS",
        (-DIM_OFFSET_MM, 0.0),
        (-DIM_OFFSET_MM, tallest),
    ));
    for y in [0.0, tallest] {
        d.push(line(
            "DIMS",
            (-DIM_OFFSET_MM - TICK_MM, y),
            (-DIM_OFFSET_MM + TICK_MM, y),
        ));
    }
    d.push(text(
        "DIMS",
        (-DIM_OFFSET_MM - TICK_MM, tallest / 2.0),
        TEXT_MM * 0.8,
        format!("{tallest:.0}"),
        HAlign::Center,
        VAlign::Bottom,
        90.0,
    ));
    d
}

#[cfg(test)]
mod tests {
    use super::*;

    fn s(tag: &str, w: f64, h: f64) -> Section {
        Section {
            tag: tag.into(),
            width: w,
            height: h,
            from_plate: false,
            has_door: true,
            door_devices: Vec::new(),
        }
    }

    fn on<'a>(d: &'a Drawing, layer: &str) -> Vec<&'a Entity> {
        d.entities.iter().filter(|e| e.layer == layer).collect()
    }

    #[test]
    fn every_section_has_a_body_and_a_door_side_by_side() {
        let d = elevation_of(&[s("+CAB1", 800.0, 2000.0), s("+CAB2", 600.0, 2200.0)]);
        assert_eq!(on(&d, "BODY").len(), 2);
        assert_eq!(on(&d, "DOOR").len(), 2);
        // One joint, between the sections only, the height of the tallest.
        let joints = on(&d, "JOINTS");
        assert_eq!(joints.len(), 1);
        match &joints[0].kind {
            EntityKind::Line { a, b } => {
                assert_eq!((a.x, b.x), (800.0, 800.0));
                assert_eq!(b.y, 2200.0);
            }
            other => panic!("{other:?}"),
        }
    }

    #[test]
    fn dimensions_give_each_section_the_whole_and_the_height() {
        let d = elevation_of(&[s("+CAB1", 800.0, 2000.0), s("+CAB2", 600.0, 2200.0)]);
        let texts: Vec<String> = on(&d, "DIMS")
            .iter()
            .filter_map(|e| match &e.kind {
                EntityKind::Text { text, .. } => Some(text.clone()),
                _ => None,
            })
            .collect();
        assert_eq!(texts, ["800", "600", "1400", "2200"]);
    }

    #[test]
    fn a_plate_size_is_said_in_the_tag() {
        let mut one = s("+CAB1", 800.0, 2000.0);
        one.from_plate = true;
        let d = elevation_of(&[one, s("+CAB2", 600.0, 2000.0)]);
        let tags: Vec<String> = on(&d, "TEXT")
            .iter()
            .filter_map(|e| match &e.kind {
                EntityKind::Text { text, .. } if text.starts_with('+') => Some(text.clone()),
                _ => None,
            })
            .collect();
        assert_eq!(tags, ["+CAB1 (plate size)", "+CAB2"]);
    }

    #[test]
    fn door_devices_are_drawn_on_their_section_with_their_tag() {
        let mut one = s("+CAB1", 800.0, 2000.0);
        one.door_devices.push(DoorDevice {
            label: Some("-S1".into()),
            x: 100.0,
            y: 1500.0,
            w: 30.0,
            h: 30.0,
        });
        let mut two = s("+CAB2", 600.0, 2000.0);
        two.door_devices.push(DoorDevice {
            label: None,
            x: 50.0,
            y: 100.0,
            w: 40.0,
            h: 40.0,
        });
        let d = elevation_of(&[one, two]);
        let boxes = on(&d, "DOOR_DEVICES");
        assert_eq!(boxes.len(), 2);
        match &boxes[1].kind {
            // The second section starts at x = 800.
            EntityKind::Polyline { points, .. } => assert_eq!(points[0].x, 850.0),
            other => panic!("{other:?}"),
        }
        let labels = on(&d, "TEXT")
            .iter()
            .filter(|e| matches!(&e.kind, EntityKind::Text { text, .. } if text == "-S1"))
            .count();
        assert_eq!(labels, 1);
    }

    #[test]
    fn a_section_without_a_door_draws_none() {
        let mut open = s("+CAB1", 800.0, 2000.0);
        open.has_door = false;
        let d = elevation_of(&[open, s("+CAB2", 600.0, 2000.0)]);
        assert_eq!(on(&d, "DOOR").len(), 1);
    }
}
