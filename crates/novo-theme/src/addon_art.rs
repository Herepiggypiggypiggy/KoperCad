//! Our own drawings for the add-on course cards: one per kit, showing what the kit is for.
//! Same grid as the drawn icon set (24 units, round ends, one colour), with more detail,
//! because a card shows them large. Paint with [`paint`], which draws a fine line.

use crate::drawn::{self, Group, Icon, Seg, Shape};
use egui::{Color32, Painter, Rect};
use std::f32::consts::{FRAC_PI_2, PI};

const fn line(a: f32, b: f32, c: f32, d: f32) -> Shape {
    Shape::Line([a, b, c, d])
}

const fn rect(x: f32, y: f32, w: f32, h: f32, r: f32) -> Shape {
    Shape::Rect { x, y, w, h, r }
}

const fn ring(cx: f32, cy: f32, r: f32) -> Shape {
    Shape::Circle {
        cx,
        cy,
        r,
        filled: false,
    }
}

const fn dot(cx: f32, cy: f32, r: f32) -> Shape {
    Shape::Circle {
        cx,
        cy,
        r,
        filled: true,
    }
}

/// An overhead crane: the bridge on its two runway ends, the trolley, the rope, the hook and
/// its load.
const CRANE: Icon = Icon {
    name: "addon-art-crane",
    group: Group::Addon,
    title: "Cranes",
    shapes: &[
        rect(1.8, 3.0, 2.4, 5.0, 0.6),
        rect(19.8, 3.0, 2.4, 5.0, 0.6),
        line(4.2, 4.2, 19.8, 4.2),
        line(4.2, 6.6, 19.8, 6.6),
        line(3.0, 8.0, 3.0, 21.5),
        line(21.0, 8.0, 21.0, 21.5),
        rect(9.0, 6.6, 6.0, 2.8, 0.6),
        line(12.0, 9.4, 12.0, 12.2),
        Shape::Path {
            start: [12.0, 12.2],
            segs: &[Seg::Arc {
                cx: 12.0,
                cy: 13.6,
                rx: 1.4,
                ry: 1.4,
                from: -FRAC_PI_2,
                to: PI,
            }],
            closed: false,
        },
        Shape::Poly(&[[8.6, 17.4], [12.0, 15.2], [15.4, 17.4]], false),
        rect(8.0, 17.4, 8.0, 4.1, 0.5),
    ],
};

/// A motor control centre: three columns of withdrawable feeders, each with its handle.
const MCC: Icon = Icon {
    name: "addon-art-mcc",
    group: Group::Addon,
    title: "MCC and switchgear",
    shapes: &[
        rect(2.0, 3.0, 20.0, 17.5, 1.0),
        line(8.7, 3.0, 8.7, 20.5),
        line(15.3, 3.0, 15.3, 20.5),
        line(2.0, 6.5, 22.0, 6.5),
        line(2.0, 11.2, 8.7, 11.2),
        line(2.0, 15.8, 8.7, 15.8),
        line(8.7, 13.5, 22.0, 13.5),
        line(4.2, 8.8, 6.4, 8.8),
        line(4.2, 13.5, 6.4, 13.5),
        line(4.2, 18.1, 6.4, 18.1),
        ring(12.0, 10.0, 1.3),
        ring(18.6, 10.0, 1.3),
        line(11.0, 17.0, 13.0, 17.0),
        line(17.6, 17.0, 19.6, 17.0),
        line(4.0, 20.5, 4.0, 22.0),
        line(20.0, 20.5, 20.0, 22.0),
    ],
};

/// A PLC on its rail: the processor with its lamps and two I/O cards with their terminals.
const PLC: Icon = Icon {
    name: "addon-art-plc",
    group: Group::Addon,
    title: "PLC",
    shapes: &[
        line(1.5, 8.0, 2.5, 8.0),
        line(21.5, 8.0, 22.5, 8.0),
        line(1.5, 16.0, 2.5, 16.0),
        line(21.5, 16.0, 22.5, 16.0),
        rect(2.5, 3.5, 8.5, 17.0, 1.0),
        rect(11.0, 3.5, 5.25, 17.0, 0.6),
        rect(16.25, 3.5, 5.25, 17.0, 0.6),
        rect(4.5, 6.0, 4.5, 3.0, 0.4),
        dot(5.0, 12.0, 0.45),
        dot(5.0, 14.6, 0.45),
        dot(5.0, 17.2, 0.45),
        line(7.0, 12.0, 9.0, 12.0),
        line(7.0, 14.6, 9.0, 14.6),
        dot(13.6, 6.8, 0.5),
        dot(13.6, 10.2, 0.5),
        dot(13.6, 13.6, 0.5),
        dot(13.6, 17.0, 0.5),
        dot(18.9, 6.8, 0.5),
        dot(18.9, 10.2, 0.5),
        dot(18.9, 13.6, 0.5),
        dot(18.9, 17.0, 0.5),
    ],
};

/// A belt conveyor carrying two boxes, on its legs.
const CONVEYOR: Icon = Icon {
    name: "addon-art-conveyor",
    group: Group::Addon,
    title: "Conveyor and packaging",
    shapes: &[
        Shape::Path {
            start: [5.0, 11.5],
            segs: &[
                Seg::Line([19.0, 11.5]),
                Seg::Arc {
                    cx: 19.0,
                    cy: 14.5,
                    rx: 3.0,
                    ry: 3.0,
                    from: -FRAC_PI_2,
                    to: FRAC_PI_2,
                },
                Seg::Line([5.0, 17.5]),
                Seg::Arc {
                    cx: 5.0,
                    cy: 14.5,
                    rx: 3.0,
                    ry: 3.0,
                    from: FRAC_PI_2,
                    to: FRAC_PI_2 + PI,
                },
            ],
            closed: true,
        },
        ring(5.0, 14.5, 1.3),
        ring(12.0, 14.5, 1.3),
        ring(19.0, 14.5, 1.3),
        rect(4.0, 5.5, 6.0, 6.0, 0.5),
        line(7.0, 5.5, 7.0, 7.8),
        rect(13.0, 3.0, 7.0, 8.5, 0.5),
        line(16.5, 3.0, 16.5, 6.0),
        line(6.0, 17.5, 4.5, 22.0),
        line(18.0, 17.5, 19.5, 22.0),
    ],
};

/// A centrifugal pump: the volute with its impeller, suction on the left, delivery upward, on
/// its base over water.
const PUMP: Icon = Icon {
    name: "addon-art-pump",
    group: Group::Addon,
    title: "Process and pumping",
    shapes: &[
        ring(12.5, 12.0, 6.5),
        ring(12.5, 12.0, 1.4),
        Shape::Path {
            start: [13.6, 11.1],
            segs: &[Seg::Cubic([[15.6, 9.9], [16.9, 11.0], [16.8, 12.9]])],
            closed: false,
        },
        Shape::Path {
            start: [12.1, 13.3],
            segs: &[Seg::Cubic([[11.6, 15.6], [10.0, 16.2], [8.3, 15.2]])],
            closed: false,
        },
        Shape::Path {
            start: [11.4, 11.1],
            segs: &[Seg::Cubic([[9.6, 9.6], [9.9, 7.9], [11.6, 7.0]])],
            closed: false,
        },
        line(2.0, 10.2, 6.3, 10.2),
        line(2.0, 13.8, 6.3, 13.8),
        line(2.0, 9.0, 2.0, 15.0),
        line(15.4, 6.1, 15.4, 2.8),
        line(19.0, 12.0, 19.0, 2.8),
        line(14.2, 2.8, 20.2, 2.8),
        line(10.0, 18.1, 9.0, 20.0),
        line(15.0, 18.1, 16.0, 20.0),
        line(6.0, 20.0, 19.0, 20.0),
        Shape::Path {
            start: [3.0, 22.5],
            segs: &[
                Seg::Cubic([[5.0, 21.3], [6.5, 21.3], [8.0, 22.3]]),
                Seg::Cubic([[9.5, 23.0], [11.0, 23.0], [12.5, 22.3]]),
                Seg::Cubic([[14.0, 21.3], [15.5, 21.3], [17.0, 22.3]]),
                Seg::Cubic([[18.5, 23.0], [20.0, 23.0], [21.0, 22.5]]),
            ],
            closed: false,
        },
    ],
};

/// A house with its distribution board: the roof, and the rows of breakers inside.
const BUILDING: Icon = Icon {
    name: "addon-art-building",
    group: Group::Addon,
    title: "Building and installation",
    shapes: &[
        Shape::Poly(&[[2.0, 11.0], [12.0, 2.5], [22.0, 11.0]], false),
        Shape::Poly(&[[4.5, 9.0], [4.5, 21.5], [19.5, 21.5], [19.5, 9.0]], false),
        rect(7.5, 11.0, 9.0, 8.5, 0.6),
        line(9.3, 12.8, 9.3, 14.4),
        line(11.1, 12.8, 11.1, 14.4),
        line(12.9, 12.8, 12.9, 14.4),
        line(14.7, 12.8, 14.7, 14.4),
        line(9.3, 16.2, 9.3, 17.8),
        line(11.1, 16.2, 11.1, 17.8),
        line(12.9, 16.2, 12.9, 17.8),
        line(14.7, 16.2, 14.7, 17.8),
        ring(12.0, 7.6, 1.4),
    ],
};

/// A radio remote control: aerial with its waves, two joysticks and the emergency stop.
const RADIO: Icon = Icon {
    name: "addon-art-radio",
    group: Group::Addon,
    title: "Controllers",
    shapes: &[
        rect(2.0, 10.0, 20.0, 11.5, 2.5),
        line(6.0, 10.0, 6.0, 3.0),
        dot(6.0, 2.8, 0.55),
        Shape::Path {
            start: [8.4, 2.2],
            segs: &[Seg::Arc {
                cx: 6.6,
                cy: 3.8,
                rx: 2.4,
                ry: 2.4,
                from: -0.73,
                to: 0.73,
            }],
            closed: false,
        },
        Shape::Path {
            start: [10.1, 0.9],
            segs: &[Seg::Arc {
                cx: 6.8,
                cy: 3.8,
                rx: 4.4,
                ry: 4.4,
                from: -0.72,
                to: 0.72,
            }],
            closed: false,
        },
        ring(7.0, 16.8, 2.6),
        line(7.0, 16.8, 5.8, 13.4),
        dot(5.7, 13.0, 0.8),
        ring(17.0, 16.8, 2.6),
        line(17.0, 16.8, 18.2, 13.4),
        dot(18.3, 13.0, 0.8),
        ring(12.0, 13.8, 1.7),
        Shape::Circle {
            cx: 12.0,
            cy: 18.6,
            r: 0.8,
            filled: true,
        },
    ],
};

/// A part fitted into the program: the drawing of an add-on we have no picture of yet.
const OTHER: Icon = Icon {
    name: "addon-art-other",
    group: Group::Addon,
    title: "Add-on",
    shapes: &[
        rect(3.0, 8.0, 13.0, 13.0, 1.5),
        Shape::Circle {
            cx: 17.0,
            cy: 7.0,
            r: 4.0,
            filled: false,
        },
        line(17.0, 5.0, 17.0, 9.0),
        line(15.0, 7.0, 19.0, 7.0),
    ],
};

/// All of them, the general one last.
pub const ALL: [&Icon; 8] = [
    &CRANE, &MCC, &PLC, &CONVEYOR, &PUMP, &BUILDING, &RADIO, &OTHER,
];

/// The line of a drawing shown `size` points wide: fine, like the letters on the level tiles,
/// where the icon set's own weight would be four times as heavy.
pub fn line_width(size: f32) -> f32 {
    (size / 52.0).max(1.2)
}

/// Draws an add-on's picture in `rect`.
pub fn paint(painter: &Painter, rect: Rect, icon: &Icon, color: Color32) {
    let width = line_width(rect.width().min(rect.height()));
    drawn::paint_with_stroke(painter, rect, icon, color, width);
}

/// The drawing of the add-on with this id.
pub fn for_addon(id: &str) -> &'static Icon {
    match id {
        "crane-kit" => &CRANE,
        "mcc-kit" => &MCC,
        "plc-kit" => &PLC,
        "conveyor-kit" => &CONVEYOR,
        "process-pumping" => &PUMP,
        "building-kit" => &BUILDING,
        "controllers" => &RADIO,
        _ => &OTHER,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_kit_has_its_own_drawing_inside_the_grid() {
        let ids = [
            "crane-kit",
            "mcc-kit",
            "plc-kit",
            "conveyor-kit",
            "process-pumping",
            "building-kit",
            "controllers",
        ];
        let names: std::collections::BTreeSet<&str> =
            ids.iter().map(|i| for_addon(i).name).collect();
        assert_eq!(names.len(), ids.len());
        for icon in ALL {
            let b = icon.bounds();
            assert!(
                b.min.x >= 0.5 && b.min.y >= 0.5 && b.max.x <= 23.5 && b.max.y <= 23.5,
                "{}: {b:?}",
                icon.name
            );
        }
        assert_eq!(for_addon("somebody-else").name, OTHER.name);
    }
}
