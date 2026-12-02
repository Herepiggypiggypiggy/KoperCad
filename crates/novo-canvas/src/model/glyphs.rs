//! Junction and wire-end glyphs.

use super::*;

/// How a junction is drawn. Wiring is pin to pin, so a junction's shape is
/// never placed by hand: [`JunctionGlyph::from_directions`] derives it from
/// the directions its wires leave in.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum JunctionGlyph {
    /// A connection dot.
    Dot,
    /// A T: the dot plus stubs on the three connected sides. `stem` is the
    /// quarter turn (0 = down, 1 = left, 2 = up, 3 = right, clockwise on
    /// screen) of the branch leaving the through line.
    Tee { stem: u8 },
    /// A corner joining two sides; `quarter_turns` rotates the default
    /// (right and down) clockwise.
    Corner { quarter_turns: u8 },
    /// Nothing drawn: fewer than three conductors join here (a straight
    /// run, a loose end), so it is no connection point on paper.
    Plain,
}

impl JunctionGlyph {
    /// The glyph for wires leaving a point in `dirs`, one entry per wire
    /// (any length; they are snapped to the nearest of the four axes).
    /// Wires are counted, not sides: three or more wires are an electrical
    /// node and always get a dot (a T when they use exactly three sides).
    /// Fewer get no dot (docs/DESIGN.md §2): two wires at a right angle
    /// make a corner, anything else (a straight run, a loose end) is
    /// [`Plain`](Self::Plain).
    pub fn from_directions(dirs: impl IntoIterator<Item = Vec2>) -> Self {
        let mut sides = [false; 4];
        let mut wires = 0usize;
        for d in dirs {
            wires += 1;
            if d.length_squared() > 1e-12 {
                sides[quarter_of(d) as usize] = true;
            }
        }
        let used = sides.iter().filter(|s| **s).count();
        match (wires, used) {
            (3.., 3) => {
                let missing = sides.iter().position(|s| !s).unwrap_or(0) as u8;
                JunctionGlyph::Tee {
                    stem: (missing + 2) % 4,
                }
            }
            (2, 2) => (0..4u8)
                .find(|&q| sides[q as usize] && sides[((q + 3) % 4) as usize])
                .map_or(JunctionGlyph::Plain, |q| JunctionGlyph::Corner {
                    quarter_turns: q,
                }),
            (3.., _) => JunctionGlyph::Dot,
            _ => JunctionGlyph::Plain,
        }
    }
}

/// The quarter turn (see [`quarter_dir`]) nearest to a direction.
fn quarter_of(d: Vec2) -> u8 {
    if d.x.abs() >= d.y.abs() {
        if d.x > 0.0 { 3 } else { 1 }
    } else if d.y > 0.0 {
        0
    } else {
        2
    }
}

/// Length of the orientation stubs on oriented junctions, in mm.
pub const JUNCTION_STUB: f32 = 1.5;

/// Unit direction of a quarter turn, clockwise on screen from "down"
/// (y grows downwards).
fn quarter_dir(q: u8) -> Vec2 {
    match q % 4 {
        0 => Vec2::new(0.0, 1.0),
        1 => Vec2::new(-1.0, 0.0),
        2 => Vec2::new(0.0, -1.0),
        _ => Vec2::new(1.0, 0.0),
    }
}

/// The primitives of a junction glyph at `pos`.
pub fn junction_glyph(glyph: JunctionGlyph, pos: Vec2, style: &ModelStyle) -> Vec<Primitive> {
    let dot = Primitive::filled(Shape::circle(pos, style.junction_radius), style.joint_color);
    let stubs = |dirs: &[Vec2]| {
        dirs.iter()
            .map(|d| Primitive::stroked(Shape::line(pos, pos + *d * JUNCTION_STUB), style.wire))
            .collect::<Vec<_>>()
    };
    match glyph {
        JunctionGlyph::Dot => vec![dot],
        JunctionGlyph::Plain => Vec::new(),
        JunctionGlyph::Tee { stem } => {
            let stem = stem % 4;
            // The stem and the through line across it.
            let mut out = stubs(&[
                quarter_dir(stem),
                quarter_dir(stem + 1),
                quarter_dir(stem + 3),
            ]);
            out.push(dot);
            out
        }
        JunctionGlyph::Corner { quarter_turns } => {
            let quarter_turns = quarter_turns % 4;
            stubs(&[quarter_dir(quarter_turns + 3), quarter_dir(quarter_turns)])
        }
    }
}

/// The mark on a wire ended unconnected (a double click in open space): an
/// open ring on the end (a screen-size [`Handle::ring`], added by the caller)
/// and a flag, so a loose end is never mistaken for a
/// connection. `away` points from the wire out past its end; the flag leans
/// to the side that keeps it clear of the wire.
pub fn wire_end_glyph(end: Vec2, away: Vec2, style: &ModelStyle) -> Vec<Primitive> {
    let r = style.wire_end_radius;
    let out = if away.length_squared() > 0.0 {
        away.normalize()
    } else {
        Vec2::X
    };
    let side = Vec2::new(-out.y, out.x);
    let foot = end + out * r;
    let top = foot + side * (r * 4.0);
    let pennant = [
        top,
        top + out * (r * 2.8) + side * (r * 0.9),
        top + side * (r * 1.8),
    ];
    let flag = Stroke::world(0.25, style.unconnected_color);
    vec![
        Primitive::stroked(Shape::line(foot, top), flag),
        Primitive::filled(
            Shape::polyline(pennant.to_vec(), true),
            style.unconnected_color,
        ),
    ]
}
