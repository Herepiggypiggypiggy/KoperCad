//! A frame, line, arrow or ellipse drawn on a page next to the circuit: the border of a cabinet, a
//! box around what is in the field, an arrow to a remark.
//!
//! In the project a shape is a free text with a [`SHAPE_KEY`] property, the words being its
//! caption. So it is selected, moved, copied and deleted like any text. The property holds the
//! shape in TOML, measured in mm from the place of the text.

use serde::{Deserialize, Serialize};

/// The text property that holds the shape.
pub const SHAPE_KEY: &str = "shape";

/// The property that gives a text on a page a colour of its own, `#rrggbb`.
pub const TEXT_COLOR_KEY: &str = "text_color";
/// Text property: `true` keeps the text on the screen; it is not printed or exported.
pub const SCREEN_ONLY_KEY: &str = "screen_only";

/// `#rrggbb`, as [`TEXT_COLOR_KEY`] stores it.
pub fn color_text([r, g, b]: [u8; 3]) -> String {
    format!("#{r:02x}{g:02x}{b:02x}")
}

/// Reads [`color_text`]; `None` for anything else.
pub fn parse_color(text: &str) -> Option<[u8; 3]> {
    let hex = text.trim().strip_prefix('#')?;
    if hex.len() != 6 || !hex.is_ascii() {
        return None;
    }
    let part = |at: usize| u8::from_str_radix(&hex[at..at + 2], 16).ok();
    Some([part(0)?, part(2)?, part(4)?])
}

/// The text property that holds the file of a [`ShapeKind::Picture`] (PNG or JPEG), as base64.
pub const PICTURE_KEY: &str = "picture";

/// The line widths on offer, in mm.
pub const WIDTHS_MM: [f64; 4] = [0.18, 0.25, 0.5, 0.7];

/// The smallest shape that is drawn, in mm: a click without a drag makes nothing.
pub const LEAST_MM: f64 = 2.0;

/// The most dashes on one shape. A longer line gets longer dashes.
const MOST_DASHES: f64 = 400.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ShapeKind {
    #[default]
    Frame,
    Line,
    Arrow,
    Ellipse,
    /// A row of small arcs around something: what changed since a revision.
    Cloud,
    /// A picture (a photo, a logo), its file in the [`PICTURE_KEY`] property.
    Picture,
    /// A table; its cells are the words of the text (see [`crate::page_table`]).
    Table,
    /// A QR code of the words of the text (see [`crate::qr`]).
    Qr,
    /// A dimension: the distance between two points, with its number (see [`crate::dimension`]).
    Dimension,
}

impl ShapeKind {
    /// The kinds that are drawn with two clicks; a picture needs a file, a table its cells.
    pub const ALL: [ShapeKind; 7] = [
        Self::Frame,
        Self::Line,
        Self::Arrow,
        Self::Ellipse,
        Self::Cloud,
        Self::Qr,
        Self::Dimension,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Self::Frame => "Frame",
            Self::Line => "Line",
            Self::Arrow => "Arrow",
            Self::Ellipse => "Ellipse",
            Self::Cloud => "Cloud",
            Self::Picture => "Picture",
            Self::Table => "Table",
            Self::Qr => "QR code",
            Self::Dimension => "Dimension",
        }
    }

    /// Whether it can have a colour inside.
    pub fn can_be_filled(self) -> bool {
        matches!(self, Self::Frame | Self::Ellipse | Self::Cloud)
    }

    /// Drawn around something, not from one point to another.
    pub fn encloses(self) -> bool {
        matches!(
            self,
            Self::Frame | Self::Ellipse | Self::Cloud | Self::Picture | Self::Table | Self::Qr
        )
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum LineStyle {
    #[default]
    Solid,
    Dashed,
    DashDot,
}

impl LineStyle {
    pub const ALL: [LineStyle; 3] = [Self::Solid, Self::Dashed, Self::DashDot];

    pub fn label(self) -> &'static str {
        match self {
            Self::Solid => "Solid",
            Self::Dashed => "Dashed",
            Self::DashDot => "Dash-dot",
        }
    }

    /// Lengths of line and gap in turn, in mm; empty for a solid line.
    fn pattern(self) -> &'static [f64] {
        match self {
            Self::Solid => &[],
            Self::Dashed => &[3.0, 1.5],
            Self::DashDot => &[6.0, 1.5, 0.5, 1.5],
        }
    }
}

/// One shape. `to` is the far corner or end, in mm from the place of the text.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PageShape {
    pub kind: ShapeKind,
    pub to: [f64; 2],
    #[serde(default)]
    pub style: LineStyle,
    #[serde(default = "default_width")]
    pub width_mm: f64,
    /// Red, green and blue; the drawing's own ink without it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub color: Option<[u8; 3]>,
    /// The light colour inside a shape that can have one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub fill: Option<[u8; 3]>,
    /// The first row of a table holds the names of its columns.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub header: bool,
    /// How a [`ShapeKind::Dimension`] measures.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub measure: Option<crate::dimension::Measure>,
}

/// The width of one arc of a cloud, in mm. A side gets a whole number of arcs near it.
const ARC_MM: f64 = 6.0;
/// The most arcs along one side.
const MOST_ARCS: f64 = 60.0;

/// The outline of a cloud around the box from `lo` to `hi`: arcs side by side that bulge outward.
fn cloud(lo: [f64; 2], hi: [f64; 2]) -> Vec<[f64; 2]> {
    const STEPS: usize = 8;
    let corners = [lo, [hi[0], lo[1]], hi, [lo[0], hi[1]], lo];
    let mut out = vec![lo];
    for side in corners.windows(2) {
        let ([x, y], [to_x, to_y]) = (side[0], side[1]);
        let (dx, dy) = (to_x - x, to_y - y);
        let arcs = (dx.hypot(dy) / ARC_MM).round().clamp(1.0, MOST_ARCS);
        for i in 0..arcs as usize {
            for step in 1..=STEPS {
                let turn = step as f64 / STEPS as f64 * std::f64::consts::PI;
                let along = (i as f64 + (1.0 - turn.cos()) / 2.0) / arcs;
                // A third of the width, to the left of the way round: outside.
                let out_by = turn.sin() / arcs / 3.0;
                out.push([x + dx * along + dy * out_by, y + dy * along - dx * out_by]);
            }
        }
    }
    out
}

fn default_width() -> f64 {
    0.25
}

/// Where the caption stands, from the place of the text.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Caption {
    /// Inside the top left corner of a frame.
    Corner([f64; 2]),
    /// Above this point, the middle of a line.
    Above([f64; 2]),
    /// Around this point, the middle of an ellipse.
    Middle([f64; 2]),
    /// Below this point, the middle of the lower side of a picture.
    Below([f64; 2]),
}

impl PageShape {
    pub fn new(kind: ShapeKind, to: [f64; 2]) -> Self {
        PageShape {
            kind,
            to,
            style: LineStyle::default(),
            width_mm: default_width(),
            color: None,
            fill: None,
            header: false,
            measure: None,
        }
    }

    /// Reads the property; `None` when it holds no shape that can be drawn.
    pub fn parse(text: &str) -> Option<Self> {
        let shape: PageShape = toml::from_str(text).ok()?;
        let numbers = [shape.to[0], shape.to[1], shape.width_mm];
        let measured = shape.measure.is_none_or(|m| {
            m.away_mm.is_finite() && m.away_mm.abs() < 1e5 && m.scale > 0.0 && m.scale < 1e6
        });
        (numbers.iter().all(|n| n.is_finite() && n.abs() < 1e5) && shape.width_mm > 0.0 && measured)
            .then_some(shape)
    }

    pub fn to_text(&self) -> String {
        toml::to_string(self).unwrap_or_default()
    }

    /// Too small to be meant.
    pub fn is_tiny(&self) -> bool {
        let [x, y] = self.to;
        if self.kind == ShapeKind::Dimension {
            return self.dimension().paper_mm < LEAST_MM;
        }
        if self.kind.encloses() {
            x.abs() < LEAST_MM || y.abs() < LEAST_MM
        } else {
            x.hypot(y) < LEAST_MM
        }
    }

    /// Makes the shape `aspect` times as wide as it is high, as large as the far corner asks for.
    pub fn keep_aspect(&mut self, aspect: f64) {
        let [x, y] = self.to;
        if aspect > 0.0 && aspect.is_finite() {
            let width = x.abs().max(y.abs() * aspect);
            self.to = [width.copysign(x), (width / aspect).copysign(y)];
        }
    }

    pub fn caption(&self) -> Caption {
        let [x, y] = self.to;
        match self.kind {
            ShapeKind::Frame | ShapeKind::Cloud | ShapeKind::Table => {
                Caption::Corner([x.min(0.0) + 1.5, y.min(0.0) + 1.5])
            }
            ShapeKind::Line | ShapeKind::Arrow => Caption::Above([x / 2.0, y / 2.0 - 1.0]),
            ShapeKind::Dimension => Caption::Above(self.dimension().words_at),
            ShapeKind::Ellipse => Caption::Middle([x / 2.0, y / 2.0]),
            ShapeKind::Picture | ShapeKind::Qr => Caption::Below([x / 2.0, y.max(0.0) + 1.0]),
        }
    }

    /// The outline as one line, without dashes or arrow head.
    pub fn outline(&self) -> Vec<[f64; 2]> {
        let [x, y] = self.to;
        match self.kind {
            ShapeKind::Frame | ShapeKind::Picture | ShapeKind::Table | ShapeKind::Qr => {
                vec![[0.0, 0.0], [x, 0.0], [x, y], [0.0, y], [0.0, 0.0]]
            }
            ShapeKind::Cloud => cloud([x.min(0.0), y.min(0.0)], [x.max(0.0), y.max(0.0)]),
            ShapeKind::Line | ShapeKind::Arrow => vec![[0.0, 0.0], [x, y]],
            ShapeKind::Dimension => self.dimension().line.to_vec(),
            ShapeKind::Ellipse => {
                const STEPS: usize = 64;
                (0..=STEPS)
                    .map(|i| {
                        let (sin, cos) =
                            (i as f64 / STEPS as f64 * std::f64::consts::TAU).sin_cos();
                        [x / 2.0 * (1.0 + cos), y / 2.0 * (1.0 + sin)]
                    })
                    .collect()
            }
        }
    }

    /// Every stretch of line to draw, dashes cut and the arrow head added. A picture has none, and
    /// those of a table follow from its cells ([`crate::page_table::Layout::lines`]).
    pub fn strokes(&self) -> Vec<Vec<[f64; 2]>> {
        if matches!(self.kind, ShapeKind::Picture | ShapeKind::Table) {
            return Vec::new();
        }
        if self.kind == ShapeKind::Dimension {
            return self.dimension().strokes();
        }
        let mut out = dashes(&self.outline(), self.style.pattern());
        if self.kind == ShapeKind::Arrow {
            let [x, y] = self.to;
            let length = x.hypot(y);
            if length > 0.0 {
                let size = 3.0_f64.min(length);
                let (ux, uy) = (x / length * size, y / length * size);
                // Two sides at a third of the length to either side.
                let side = |s: f64| [x - ux - uy * s, y - uy + ux * s];
                out.push(vec![side(0.35), [x, y], side(-0.35)]);
            }
        }
        out
    }
}

/// `line` cut into the dashes of `pattern`; the line itself for an empty pattern.
fn dashes(line: &[[f64; 2]], pattern: &[f64]) -> Vec<Vec<[f64; 2]>> {
    let period: f64 = pattern.iter().sum();
    let length: f64 = line.windows(2).map(|w| distance(w[0], w[1])).sum();
    if pattern.is_empty() || length <= pattern[0] {
        return vec![line.to_vec()];
    }
    let scale = (length / period / MOST_DASHES).max(1.0);
    // The places along the line where a dash starts or ends. Counted and not added up, so this ends
    // for any length.
    let periods = (length / (period * scale)).ceil() as usize;
    let mut out = Vec::new();
    for n in 0..periods {
        let mut from = n as f64 * period * scale;
        for pair in pattern.chunks(2) {
            let to = from + pair[0] * scale;
            if from < length {
                out.push(stretch(line, from, to.min(length)));
            }
            from = to + pair.get(1).copied().unwrap_or(0.0) * scale;
        }
    }
    out
}

fn distance(a: [f64; 2], b: [f64; 2]) -> f64 {
    (b[0] - a[0]).hypot(b[1] - a[1])
}

/// The part of `line` between two lengths along it, corners included.
fn stretch(line: &[[f64; 2]], from: f64, to: f64) -> Vec<[f64; 2]> {
    let mut out = Vec::new();
    let mut at = 0.0;
    for w in line.windows(2) {
        let leg = distance(w[0], w[1]);
        let end = at + leg;
        if leg > 0.0 && end >= from && at <= to {
            let point = |t: f64| {
                let f = ((t - at) / leg).clamp(0.0, 1.0);
                [
                    w[0][0] + (w[1][0] - w[0][0]) * f,
                    w[0][1] + (w[1][1] - w[0][1]) * f,
                ]
            };
            if out.is_empty() {
                out.push(point(from));
            }
            out.push(point(to));
        }
        at = end;
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn total(strokes: &[Vec<[f64; 2]>]) -> f64 {
        strokes
            .iter()
            .flat_map(|s| s.windows(2))
            .map(|w| distance(w[0], w[1]))
            .sum()
    }

    #[test]
    fn a_shape_is_kept_as_text_and_read_back() {
        let mut shape = PageShape::new(ShapeKind::Arrow, [30.0, -12.5]);
        shape.style = LineStyle::DashDot;
        shape.color = Some([200, 30, 30]);
        assert_eq!(PageShape::parse(&shape.to_text()), Some(shape));
        assert_eq!(PageShape::parse("nothing"), None);
        assert_eq!(PageShape::parse("kind = \"frame\"\nto = [nan, 1.0]"), None);
    }

    #[test]
    fn a_solid_frame_is_one_closed_line_and_dashes_leave_gaps() {
        let mut frame = PageShape::new(ShapeKind::Frame, [40.0, 20.0]);
        let solid = frame.strokes();
        assert_eq!(solid.len(), 1);
        assert_eq!(total(&solid), 120.0);
        frame.style = LineStyle::Dashed;
        let dashed = frame.strokes();
        // 3 of every 4.5 mm.
        assert!((total(&dashed) - 80.0).abs() < 2.0, "{}", total(&dashed));
        // A dash that meets a corner goes around it.
        assert!(dashed.iter().any(|d| d.len() == 3));
    }

    #[test]
    fn a_very_long_line_gets_longer_dashes_and_not_more_of_them() {
        let mut line = PageShape::new(ShapeKind::Line, [9.0e4, 0.0]);
        line.style = LineStyle::DashDot;
        assert!(line.strokes().len() <= 2 * MOST_DASHES as usize + 2);
    }

    #[test]
    fn an_arrow_has_its_head_at_the_far_end() {
        let arrow = PageShape::new(ShapeKind::Arrow, [0.0, 20.0]);
        let head = arrow.strokes().pop().unwrap();
        assert_eq!(head[1], [0.0, 20.0]);
        assert!(head[0][1] < 20.0 && head[2][1] < 20.0);
        assert!((head[0][0] + head[2][0]).abs() < 1e-9, "both sides alike");
    }

    #[test]
    fn a_click_without_a_drag_is_no_shape() {
        assert!(PageShape::new(ShapeKind::Frame, [30.0, 0.0]).is_tiny());
        assert!(!PageShape::new(ShapeKind::Line, [30.0, 0.0]).is_tiny());
    }

    #[test]
    fn a_colour_reads_back_and_nonsense_is_none() {
        assert_eq!(parse_color(&color_text([205, 50, 5])), Some([205, 50, 5]));
        for bad in ["", "red", "#12", "#12345g", "#ééé"] {
            assert_eq!(parse_color(bad), None, "{bad}");
        }
    }

    #[test]
    fn a_cloud_goes_round_its_box_and_bulges_outward() {
        for to in [[60.0, 40.0], [-60.0, 40.0], [60.0, -40.0]] {
            let cloud = PageShape::new(ShapeKind::Cloud, to);
            let line = cloud.outline();
            let (first, last) = (line[0], line[line.len() - 1]);
            assert!((first[0] - last[0]).abs() < 1e-6 && (first[1] - last[1]).abs() < 1e-6);
            let (x, y): (f64, f64) = (to[0].min(0.0), to[1].min(0.0));
            let inside = line.iter().any(|p| {
                p[0] > x + 1e-6
                    && p[0] < x + 60.0 - 1e-6
                    && p[1] > y + 1e-6
                    && p[1] < y + 40.0 - 1e-6
            });
            assert!(!inside, "no arc runs through what it goes round");
            let least = line.iter().map(|p| p[1]).fold(f64::INFINITY, f64::min);
            assert!((y - 2.5..y - 1.5).contains(&least), "{least}");
        }
    }
}
