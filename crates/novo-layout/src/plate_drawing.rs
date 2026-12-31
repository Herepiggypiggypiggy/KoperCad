//! The dimensioned mounting-plate drawing and its drill tables, as plain
//! marks (lines, rectangles, circles and text) that the PDF and DXF writers
//! only have to draw. Nothing here knows either format.
//!
//! Marks are in plate millimetres, y down. Annotation (text height,
//! dimension offsets) is sized in *paper* millimetres and multiplied by the
//! drawing's scale denominator, so a 600 mm plate at 1:5 carries text that
//! prints 2.5 mm high. A CAD user opening the DXF at that scale sees the same.

use crate::drill::{DeviceFeatures, DrillTable, Surface, mm};
use crate::state::CabinetLayout;
use crate::{Placement, Rect};

/// Text height on paper.
pub const TEXT_MM: f64 = 2.5;
/// Row height of the tables on paper.
pub const ROW_MM: f64 = 5.0;
/// Height of a table's title line on paper.
pub const TITLE_MM: f64 = 6.0;
/// Standard drawing scales (denominators), tried smallest first.
pub const SCALES: [f64; 9] = [1.0, 2.0, 2.5, 5.0, 10.0, 20.0, 25.0, 50.0, 100.0];
/// Paper room the drawing may use on the PDF sheet (A3 landscape, beside the
/// table column and above the title block), also used to pick the DXF scale.
pub const DRAWING_AREA_MM: (f64, f64) = (275.0, 250.0);
/// Paper room the annotation needs around the plate: left, right, top, bottom.
const MARGINS_MM: (f64, f64, f64, f64) = (32.0, 8.0, 22.0, 18.0);

/// The smallest standard scale at which the plate and its annotation fit
/// the paper `area`; the smallest drawing scale (largest denominator) when
/// nothing fits.
pub fn choose_scale(width: f64, height: f64, area: (f64, f64)) -> f64 {
    let (l, r, t, b) = MARGINS_MM;
    SCALES
        .iter()
        .copied()
        .find(|d| width / d + l + r <= area.0 && height / d + t + b <= area.1)
        .unwrap_or(SCALES[SCALES.len() - 1])
}

/// Text of a scale for the title block: `1:5`.
pub fn scale_text(scale: f64) -> String {
    format!("1:{}", mm(scale))
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Layer {
    Plate,
    Margin,
    Rails,
    Devices,
    Holes,
    Cutouts,
    Dimensions,
    Text,
    Table,
}

impl Layer {
    /// The layer name in CAD files.
    pub fn name(self) -> &'static str {
        match self {
            Layer::Plate => "PLATE",
            Layer::Margin => "MARGIN",
            Layer::Rails => "RAILS",
            Layer::Devices => "DEVICES",
            Layer::Holes => "HOLES",
            Layer::Cutouts => "CUTOUTS",
            Layer::Dimensions => "DIMENSIONS",
            Layer::Text => "TEXT",
            Layer::Table => "TABLE",
        }
    }

    pub fn all() -> [Layer; 9] {
        [
            Layer::Plate,
            Layer::Margin,
            Layer::Rails,
            Layer::Devices,
            Layer::Holes,
            Layer::Cutouts,
            Layer::Dimensions,
            Layer::Text,
            Layer::Table,
        ]
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Shape {
    Line { a: (f64, f64), b: (f64, f64) },
    Rect { min: (f64, f64), max: (f64, f64) },
    Circle { centre: (f64, f64), radius: f64 },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HAlign {
    Left,
    Center,
    Right,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VAlign {
    Top,
    Middle,
    Bottom,
}

/// One line of text. `rotation_deg` is clockwise on the y-down page
/// (`-90` reads bottom to top); the anchor is where the text box is pinned.
#[derive(Debug, Clone, PartialEq)]
pub struct Text {
    pub layer: Layer,
    pub pos: (f64, f64),
    pub height: f64,
    pub rotation_deg: f64,
    pub h: HAlign,
    pub v: VAlign,
    pub text: String,
    pub bold: bool,
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct Marks {
    pub shapes: Vec<(Layer, Shape)>,
    pub texts: Vec<Text>,
}

impl Marks {
    pub(crate) fn line(&mut self, layer: Layer, a: (f64, f64), b: (f64, f64)) {
        self.shapes.push((layer, Shape::Line { a, b }));
    }

    pub(crate) fn rect(&mut self, layer: Layer, min: (f64, f64), max: (f64, f64)) {
        self.shapes.push((layer, Shape::Rect { min, max }));
    }

    pub(crate) fn circle(&mut self, layer: Layer, centre: (f64, f64), radius: f64) {
        self.shapes.push((layer, Shape::Circle { centre, radius }));
    }

    #[allow(clippy::too_many_arguments)]
    pub(crate) fn text(
        &mut self,
        layer: Layer,
        pos: (f64, f64),
        height: f64,
        rotation_deg: f64,
        (h, v): (HAlign, VAlign),
        text: impl Into<String>,
        bold: bool,
    ) {
        self.texts.push(Text {
            layer,
            pos,
            height,
            rotation_deg,
            h,
            v,
            text: text.into(),
            bold,
        });
    }

    pub fn extend(&mut self, other: Marks) {
        self.shapes.extend(other.shapes);
        self.texts.extend(other.texts);
    }

    /// The box around every mark; text counts with an estimated width.
    pub fn bounds(&self) -> Option<Rect> {
        let mut pts: Vec<(f64, f64)> = Vec::new();
        for (_, s) in &self.shapes {
            match *s {
                Shape::Line { a, b } => pts.extend([a, b]),
                Shape::Rect { min, max } => pts.extend([min, max]),
                Shape::Circle { centre, radius } => pts.extend([
                    (centre.0 - radius, centre.1 - radius),
                    (centre.0 + radius, centre.1 + radius),
                ]),
            }
        }
        for t in &self.texts {
            let w = t.text.chars().count() as f64 * t.height * 0.6;
            let (x0, x1) = match t.h {
                HAlign::Left => (0.0, w),
                HAlign::Center => (-w / 2.0, w / 2.0),
                HAlign::Right => (-w, 0.0),
            };
            let (y0, y1) = match t.v {
                VAlign::Top => (0.0, t.height),
                VAlign::Middle => (-t.height / 2.0, t.height / 2.0),
                VAlign::Bottom => (-t.height, 0.0),
            };
            let (s, c) = t.rotation_deg.to_radians().sin_cos();
            for (u, v) in [(x0, y0), (x0, y1), (x1, y0), (x1, y1)] {
                pts.push((t.pos.0 + u * c - v * s, t.pos.1 + u * s + v * c));
            }
        }
        let first = *pts.first()?;
        let mut r = Rect {
            x: first.0,
            y: first.1,
            w: 0.0,
            h: 0.0,
        };
        let (mut x1, mut y1) = first;
        for (x, y) in pts {
            r.x = r.x.min(x);
            r.y = r.y.min(y);
            x1 = x1.max(x);
            y1 = y1.max(y);
        }
        r.w = x1 - r.x;
        r.h = y1 - r.y;
        Some(r)
    }
}

/// A table both writers draw alike.
#[derive(Debug, Clone, PartialEq)]
pub struct TableBlock {
    pub title: String,
    pub header: Vec<String>,
    /// Column widths on paper.
    pub widths: Vec<f64>,
    pub rows: Vec<Vec<String>>,
}

impl TableBlock {
    /// Paper height of a chunk of `rows` rows with its title and header.
    pub fn height(rows: usize) -> f64 {
        TITLE_MM + ROW_MM * (rows + 1) as f64
    }

    pub fn width(&self) -> f64 {
        self.widths.iter().sum()
    }

    /// Draws rows `range` with the title and header at `origin` (top left).
    /// `unit` is target millimetres per paper millimetre: 1 on a PDF page,
    /// the scale denominator in plate drawing space.
    pub fn layout(&self, origin: (f64, f64), unit: f64, range: std::ops::Range<usize>) -> Marks {
        let mut m = Marks::default();
        let rows = &self.rows[range.start.min(self.rows.len())..range.end.min(self.rows.len())];
        let cont = if range.start > 0 { " (continued)" } else { "" };
        let h = TEXT_MM * unit;
        m.text(
            Layer::Table,
            (origin.0, origin.1 + TITLE_MM * unit - 1.2 * unit),
            h,
            0.0,
            (HAlign::Left, VAlign::Bottom),
            format!("{}{cont}", self.title),
            true,
        );
        let top = origin.1 + TITLE_MM * unit;
        let width = self.width() * unit;
        let total = (rows.len() + 1) as f64 * ROW_MM * unit;
        m.rect(
            Layer::Table,
            (origin.0, top),
            (origin.0 + width, top + total),
        );
        let mut x = origin.0;
        for (i, w) in self.widths.iter().enumerate() {
            if i > 0 {
                m.line(Layer::Table, (x, top), (x, top + total));
            }
            x += w * unit;
        }
        for r in 0..=rows.len() {
            let y = top + r as f64 * ROW_MM * unit;
            if r > 0 {
                m.line(Layer::Table, (origin.0, y), (origin.0 + width, y));
            }
            let cells: &[String] = if r == 0 { &self.header } else { &rows[r - 1] };
            let mut cx = origin.0;
            for (cell, w) in cells.iter().zip(&self.widths) {
                m.text(
                    Layer::Table,
                    (cx + 1.0 * unit, y + ROW_MM * unit / 2.0),
                    h,
                    0.0,
                    (HAlign::Left, VAlign::Middle),
                    cell.clone(),
                    r == 0,
                );
                cx += w * unit;
            }
        }
        m
    }
}

/// The dimensioned drawing of one surface.
#[derive(Debug, Clone, PartialEq)]
pub struct PlateDrawing {
    pub surface: Surface,
    pub width: f64,
    pub height: f64,
    /// Scale denominator: 5 is 1:5.
    pub scale: f64,
    pub marks: Marks,
}

/// Everything the writers need for one surface: the drawing and its tables.
#[derive(Debug, Clone, PartialEq)]
pub struct PlateDocument {
    /// What the drawing is for, e.g. the enclosure tag.
    pub title: String,
    /// The surface drawn on this sheet: "Mounting plate", "Door", "Floor".
    pub surface: String,
    pub drawing: PlateDrawing,
    pub tables: Vec<TableBlock>,
}

/// The tables of a surface: hole counts per diameter, the numbered holes,
/// and the numbered cut-outs. Empty tables are left out.
pub fn tables(table: &DrillTable, surface: &Surface) -> Vec<TableBlock> {
    let s = |v: &str| v.to_string();
    let (mut holes, cutouts) = table.on(surface);
    let mut out = Vec::new();
    let mut summary: Vec<_> = table
        .summary()
        .into_iter()
        .filter(|(sf, _, _)| sf == surface)
        .collect();
    // The duct fixings are drilled from this sheet too.
    if *surface == Surface::Plate {
        for h in &table.duct_holes {
            holes.push(h);
            match summary.iter_mut().find(|(_, d, _)| *d == h.dia) {
                Some(row) => row.2 += 1,
                None => summary.push((surface.clone(), h.dia, 1)),
            }
        }
        summary.sort_by(|a, b| a.1.total_cmp(&b.1));
    }
    if !summary.is_empty() {
        out.push(TableBlock {
            title: s("Holes by diameter"),
            header: vec![s("Diameter"), s("Count")],
            widths: vec![30.0, 20.0],
            rows: summary
                .iter()
                .map(|(_, d, n)| vec![format!("{} mm", mm(*d)), n.to_string()])
                .collect(),
        });
    }
    if !holes.is_empty() {
        out.push(TableBlock {
            title: s("Drill holes"),
            header: vec![s("No"), s("Dia"), s("X"), s("Y"), s("Source")],
            widths: vec![10.0, 16.0, 22.0, 22.0, 40.0],
            rows: holes
                .iter()
                .map(|h| vec![h.label(), mm(h.dia), mm(h.x), mm(h.y), h.source.clone()])
                .collect(),
        });
    }
    if !cutouts.is_empty() {
        out.push(TableBlock {
            title: s("Cut-outs"),
            header: vec![s("No"), s("Size"), s("X"), s("Y"), s("Device")],
            widths: vec![10.0, 30.0, 22.0, 22.0, 30.0],
            rows: cutouts
                .iter()
                .map(|c| {
                    vec![
                        format!("C{}", c.no),
                        c.shape.describe(),
                        mm(c.x),
                        mm(c.y),
                        c.source.clone(),
                    ]
                })
                .collect(),
        });
    }
    out
}

/// Distinct values (within 0.05 mm), sorted.
fn distinct(mut values: Vec<f64>) -> Vec<f64> {
    values.sort_by(f64::total_cmp);
    values.dedup_by(|a, b| (*a - *b).abs() < 0.05);
    values
}

/// Width and height of a sheet: the plate, or the door, which takes the
/// inside size of the enclosure when that is set.
pub(crate) fn sheet_size(layout: &CabinetLayout, surface: &Surface) -> (f64, f64) {
    match (surface, layout.enclosure) {
        (Surface::Door, Some(e)) if e.width > 0.0 && e.height > 0.0 => (e.width, e.height),
        (Surface::Named(n), _) => layout
            .surface_sizes
            .get(n)
            .copied()
            .unwrap_or((layout.plate.width, layout.plate.height)),
        _ => (layout.plate.width, layout.plate.height),
    }
}

type TextBox = (f64, f64, f64, f64);

/// The first of `cands` (anchor, alignment) whose text box lies on the sheet
/// and clear of the other text and the device outlines; else the first that
/// is on the sheet and clear of text; else the first.
fn place_mark(
    text: &str,
    cands: &[(f64, f64, HAlign, VAlign)],
    glyph: f64,
    t: f64,
    (w, h): (f64, f64),
    taken: &[TextBox],
    devices: &[TextBox],
) -> (String, TextBox) {
    let wd = glyph * text.chars().count() as f64;
    let boxes: Vec<TextBox> = cands
        .iter()
        .map(|&(x, y, ha, va)| {
            let x0 = match ha {
                HAlign::Left => x,
                HAlign::Center => x - wd / 2.0,
                HAlign::Right => x - wd,
            };
            let y0 = match va {
                VAlign::Top => y,
                VAlign::Middle => y - t / 2.0,
                VAlign::Bottom => y - t,
            };
            (x0, y0, x0 + wd, y0 + t)
        })
        .collect();
    let hit = |b: TextBox, others: &[TextBox]| {
        others
            .iter()
            .any(|o| b.0 < o.2 && o.0 < b.2 && b.1 < o.3 && o.1 < b.3)
    };
    let on_sheet = |b: TextBox| b.0 >= 0.0 && b.1 >= 0.0 && b.2 <= w && b.3 <= h;
    let pick = boxes
        .iter()
        .find(|&&b| on_sheet(b) && !hit(b, taken) && !hit(b, devices))
        .or_else(|| boxes.iter().find(|&&b| on_sheet(b) && !hit(b, taken)))
        .or(boxes.first());
    (text.to_owned(), pick.copied().unwrap_or((0.0, 0.0, wd, t)))
}

/// Builds the drawing of `surface` at `scale` (denominator).
///
/// The plate drawing shows the plate edge and its margin, the DIN rails,
/// every placed device outline with its tag, the numbered drill holes and
/// cut-outs, overall dimensions, and ordinate dimensions (the X of every
/// feature along the top edge, the Y along the left edge). Ordinate labels
/// closer than one text height to the previous one are left out; the table
/// has every coordinate. The door drawing has the door edge, cut-outs and
/// holes only. The door is as large as the inside of the enclosure (the
/// door is taken as wide and high as the inside, see `enclosure`); without
/// enclosure fields it is taken to be as large as the plate.
pub fn plate_drawing(
    layout: &CabinetLayout,
    features: &[DeviceFeatures],
    table: &DrillTable,
    surface: &Surface,
    scale: f64,
) -> PlateDrawing {
    let u = scale;
    let (w, h) = sheet_size(layout, surface);
    let t = TEXT_MM * u;
    let cx = Cx {
        layout,
        features,
        table,
        surface,
        u,
        w,
        h,
        t,
    };
    let mut m = Marks::default();
    m.rect(Layer::Plate, (0.0, 0.0), (w, h));

    if *surface == Surface::Plate {
        plate_outlines(&cx, &mut m);
        let mut taken = taken_texts(&cx);
        rail_duct_marks(&cx, &mut m, &mut taken);
        device_tags(&cx, &mut m, &mut taken);
    }

    let (xs, ys) = hole_marks(&cx, &mut m);
    ordinate_dimensions(&cx, &mut m, xs, ys);
    overall_dimensions(&cx, &mut m);

    PlateDrawing {
        surface: surface.clone(),
        width: w,
        height: h,
        scale,
        marks: m,
    }
}

/// What every part of the drawing reads: the cabinet, the drill table and the sheet.
#[derive(Clone, Copy)]
struct Cx<'a> {
    layout: &'a CabinetLayout,
    features: &'a [DeviceFeatures],
    table: &'a DrillTable,
    surface: &'a Surface,
    /// The scale denominator.
    u: f64,
    w: f64,
    h: f64,
    /// The text height on the sheet.
    t: f64,
}

/// The plate edge margin, the rails and the ducts.
fn plate_outlines(cx: &Cx<'_>, m: &mut Marks) {
    let layout = cx.layout;
    let usable = layout.plate.usable();
    if layout.plate.margin > 0.0 {
        m.rect(
            Layer::Margin,
            (usable.x, usable.y),
            (usable.right(), usable.bottom()),
        );
    }
    for r in &layout.rails {
        for d in [-17.5, 17.5] {
            let (a, b) = if r.vertical {
                ((r.x + d, r.y), (r.x + d, r.y + r.length))
            } else {
                ((r.x, r.y + d), (r.x + r.length, r.y + d))
            };
            m.line(Layer::Rails, a, b);
        }
    }
    // Ducts are drawn as outlines, like the rails.
    for d in &layout.ducts {
        let f = d.footprint();
        m.rect(Layer::Rails, (f.x, f.y), (f.right(), f.bottom()));
    }
}

/// Text already on the sheet: the hole and cut-out numbers. A tag is
/// moved to a free spot instead of lying on them.
fn taken_texts(cx: &Cx<'_>) -> Vec<(f64, f64, f64, f64)> {
    let Cx {
        table,
        surface,
        u,
        t,
        ..
    } = *cx;
    let glyph = 0.6 * t;
    let mut taken: Vec<(f64, f64, f64, f64)> = Vec::new();
    let (plate_holes, plate_cutouts) = table.on(surface);
    for hr in &plate_holes {
        let c = hr.dia / 2.0 + 1.5 * u;
        let wd = glyph * hr.no.to_string().len() as f64;
        taken.push((hr.x + c, hr.y - 0.5 * u - t, hr.x + c + wd, hr.y - 0.5 * u));
    }
    for c in &plate_cutouts {
        let half_w = match c.shape {
            crate::drill::CutoutShape::Rect { w, .. } => w / 2.0,
            crate::drill::CutoutShape::Round { dia } => dia / 2.0,
        };
        let half_h = match c.shape {
            crate::drill::CutoutShape::Rect { h, .. } => h / 2.0,
            crate::drill::CutoutShape::Round { dia } => dia / 2.0,
        };
        let wd = glyph * (c.no.to_string().len() + 1) as f64;
        let (x0, y0) = (c.x + half_w + u, c.y - half_h);
        taken.push((x0, y0, x0 + wd, y0 + t));
    }
    taken
}

/// The rail and duct marks (`R1`, `D1`) of the cut list, the drill plan and the assembly
/// checklist: each sits at the start of its rail, on a free spot, before the device tags are placed around it.
fn rail_duct_marks(cx: &Cx<'_>, m: &mut Marks, taken: &mut Vec<(f64, f64, f64, f64)>) {
    let Cx {
        layout, u, w, h, t, ..
    } = *cx;
    let glyph = 0.6 * t;
    let features = cx.features;
    let boxes: Vec<(f64, f64, f64, f64)> = layout
        .on_plate()
        .iter()
        .filter(|p| !goes_on_door(features, p.id))
        .map(|p| {
            let f = p.footprint();
            (f.x, f.y, f.right(), f.bottom())
        })
        .collect();
    let mut bar_marks: Vec<(String, (f64, f64, f64, f64))> = Vec::new();
    // Vertical ducts carry their name upright inside: "Duct 1" is wider than a trunk.
    let mut upright: Vec<(String, (f64, f64))> = Vec::new();
    let rail_marks = crate::marks::rail_marks(&layout.rails);
    for r in &layout.rails {
        let Some(text) = rail_marks.get(&r.id) else {
            continue;
        };
        let band = crate::RAIL_BAND_MM / 2.0;
        let (x0, y0) = (r.x, r.y);
        let cands: [(f64, f64, HAlign, VAlign); 3] = if r.vertical {
            [
                (x0 + band + u, y0 + t, HAlign::Left, VAlign::Top),
                (x0 - band - u, y0 + t, HAlign::Right, VAlign::Top),
                (x0, y0 - 0.8 * u, HAlign::Center, VAlign::Bottom),
            ]
        } else {
            [
                (x0 - u, y0, HAlign::Right, VAlign::Middle),
                (x0, y0 - band - 0.8 * u, HAlign::Left, VAlign::Bottom),
                (x0, y0 + band + 0.8 * u, HAlign::Left, VAlign::Top),
            ]
        };
        bar_marks.push(place_mark(text, &cands, glyph, t, (w, h), taken, &boxes));
        if let Some((_, b)) = bar_marks.last() {
            taken.push(*b);
        }
    }
    let duct_marks = crate::marks::duct_marks(&layout.ducts);
    for d in &layout.ducts {
        let Some(text) = duct_marks.get(&d.id) else {
            continue;
        };
        let f = d.footprint();
        if d.vertical {
            let (cx, cy) = (f.x + f.w / 2.0, f.y + f.h / 2.0);
            let half = glyph * text.chars().count() as f64 / 2.0;
            taken.push((cx - t / 2.0, cy - half, cx + t / 2.0, cy + half));
            upright.push((text.clone(), (cx, cy)));
            continue;
        }
        let cands: [(f64, f64, HAlign, VAlign); 3] = [
            (f.x + u, f.y + f.h / 2.0, HAlign::Left, VAlign::Middle),
            (f.x, f.y - 0.8 * u, HAlign::Left, VAlign::Bottom),
            (f.x, f.bottom() + 0.8 * u, HAlign::Left, VAlign::Top),
        ];
        bar_marks.push(place_mark(text, &cands, glyph, t, (w, h), taken, &boxes));
        if let Some((_, b)) = bar_marks.last() {
            taken.push(*b);
        }
    }
    for (text, at) in upright {
        let middle = (HAlign::Center, VAlign::Middle);
        m.text(Layer::Text, at, t, 90.0, middle, text, true);
    }
    for (text, b) in &bar_marks {
        let (hx, vy) = ((b.0 + b.2) / 2.0, (b.1 + b.3) / 2.0);
        m.text(
            Layer::Text,
            (hx, vy),
            t,
            0.0,
            (HAlign::Center, VAlign::Middle),
            text.clone(),
            true,
        );
    }
}

/// Whether the part of this device mounts in the door (`mounting = door_cutout`).
fn goes_on_door(features: &[DeviceFeatures], id: u64) -> bool {
    features
        .iter()
        .any(|f| f.id == id && f.surface == Surface::Door)
}

/// Every device outline with its tag.
fn device_tags(cx: &Cx<'_>, m: &mut Marks, taken: &mut Vec<(f64, f64, f64, f64)>) {
    let Cx {
        layout,
        features,
        u,
        w,
        h,
        t,
        ..
    } = *cx;
    let glyph = 0.6 * t;
    let label = |p: &Placement| {
        features
            .iter()
            .find(|f| f.id == p.id)
            .map_or_else(|| format!("#{}", p.id), |f| f.label.clone())
    };
    // Texts closer than a fifth of a text height count as touching.
    let pad = 0.2 * t;
    let hits = |b: (f64, f64, f64, f64), taken: &[(f64, f64, f64, f64)]| {
        taken
            .iter()
            .any(|o| b.0 < o.2 + pad && o.0 < b.2 + pad && b.1 < o.3 + pad && o.1 < b.3 + pad)
    };
    // A device on the door or another surface is not on this sheet: its
    // position is measured on that surface, not on the plate. Nor is a part that
    // mounts in a door cut-out, even while it still stands on a rail.
    for p in layout
        .on_plate()
        .iter()
        .filter(|p| !goes_on_door(features, p.id))
    {
        let f = p.footprint();
        m.rect(Layer::Devices, (f.x, f.y), (f.right(), f.bottom()));
        // The short tag (`-F1` of `=A1+CAB-F1`) sits above the outline, so
        // it never lies on the hole numbers inside the device and
        // neighbouring tags stay apart. The full tag is in the tables.
        let full = label(p);
        let short = full
            .rfind('-')
            .map_or(full.as_str(), |i| &full[i..])
            .to_owned();
        // A long tag is cut to what fits between the sheet edges and a
        // sane length; the full tag is in the tables.
        let cx = f.x + f.w / 2.0;
        let room = cx.min(w - cx).max(0.0) * 2.0;
        let fit = ((room / glyph).floor() as usize).clamp(3, 24);
        let short: String = short.chars().take(fit).collect();
        let wd = glyph * short.chars().count() as f64;
        let (x0, x1) = (cx - wd / 2.0, cx + wd / 2.0);
        // Above the outline, else below it; when tags of narrow neighbours
        // meet, a second and third row each way. Never across the plate's
        // top edge line or the sheet's bottom edge.
        let row = t + 0.3 * u;
        let mut spots: Vec<(f64, VAlign, TextBox)> = Vec::new();
        for k in 0..3 {
            let up = f.y - 0.8 * u - k as f64 * row;
            if up - t >= u {
                spots.push((up, VAlign::Bottom, (x0, up - t, x1, up)));
            }
            let down = f.bottom() + 0.8 * u + k as f64 * row;
            if down + t <= h - u {
                spots.push((down, VAlign::Top, (x0, down, x1, down + t)));
            }
        }
        // All rows taken: the one that lies on the fewest other texts.
        let crowd = |b: TextBox| {
            taken
                .iter()
                .filter(|o| hits(b, std::slice::from_ref(*o)))
                .count()
        };
        let &(y, v, b) = spots
            .iter()
            .find(|(_, _, b)| !hits(*b, taken))
            .or_else(|| spots.iter().min_by_key(|(_, _, b)| crowd(*b)))
            .unwrap_or(&(
                f.bottom() + 0.8 * u,
                VAlign::Top,
                (x0, f.bottom() + 0.8 * u, x1, f.bottom() + 0.8 * u + t),
            ));
        taken.push(b);
        m.text(
            Layer::Text,
            (cx, y),
            t,
            0.0,
            (HAlign::Center, v),
            short,
            false,
        );
    }
}

/// The drill holes and cut-outs with their numbers; gives back the X and Y of every feature.
fn hole_marks(cx: &Cx<'_>, m: &mut Marks) -> (Vec<f64>, Vec<f64>) {
    let Cx {
        table,
        surface,
        u,
        t,
        ..
    } = *cx;
    let (mut holes, cutouts) = table.on(surface);
    if *surface == Surface::Plate {
        holes.extend(table.duct_holes.iter());
    }
    let mut xs = Vec::new();
    let mut ys = Vec::new();
    for hr in &holes {
        m.circle(Layer::Holes, (hr.x, hr.y), hr.dia / 2.0);
        let c = hr.dia / 2.0 + 1.5 * u;
        m.line(Layer::Holes, (hr.x - c, hr.y), (hr.x + c, hr.y));
        m.line(Layer::Holes, (hr.x, hr.y - c), (hr.x, hr.y + c));
        m.text(
            Layer::Holes,
            (hr.x + c, hr.y - 0.5 * u),
            t,
            0.0,
            (HAlign::Left, VAlign::Bottom),
            hr.label(),
            false,
        );
        xs.push(hr.x);
        ys.push(hr.y);
    }
    for c in &cutouts {
        let (half_w, half_h) = match c.shape {
            crate::drill::CutoutShape::Rect { w, h } => {
                m.rect(
                    Layer::Cutouts,
                    (c.x - w / 2.0, c.y - h / 2.0),
                    (c.x + w / 2.0, c.y + h / 2.0),
                );
                (w / 2.0, h / 2.0)
            }
            crate::drill::CutoutShape::Round { dia } => {
                m.circle(Layer::Cutouts, (c.x, c.y), dia / 2.0);
                (dia / 2.0, dia / 2.0)
            }
        };
        m.text(
            Layer::Cutouts,
            (c.x + half_w + 1.0 * u, c.y - half_h),
            t,
            0.0,
            (HAlign::Left, VAlign::Top),
            format!("C{}", c.no),
            false,
        );
        xs.push(c.x);
        ys.push(c.y);
    }
    (xs, ys)
}

/// Ordinate dimensions: X along the top, Y along the left.
fn ordinate_dimensions(cx: &Cx<'_>, m: &mut Marks, xs: Vec<f64>, ys: Vec<f64>) {
    let Cx { u, t, .. } = *cx;
    let xs = distinct(xs);
    let mut last = f64::NEG_INFINITY;
    for x in xs {
        m.line(Layer::Dimensions, (x, -u), (x, -6.0 * u));
        if x - last >= t * 1.2 {
            m.text(
                Layer::Dimensions,
                (x, -7.0 * u),
                t,
                -90.0,
                (HAlign::Left, VAlign::Middle),
                mm(x),
                false,
            );
            last = x;
        }
    }
    let ys = distinct(ys);
    let mut last = f64::NEG_INFINITY;
    for y in ys {
        m.line(Layer::Dimensions, (-u, y), (-6.0 * u, y));
        if y - last >= t * 1.2 {
            m.text(
                Layer::Dimensions,
                (-7.0 * u, y),
                t,
                0.0,
                (HAlign::Right, VAlign::Middle),
                mm(y),
                false,
            );
            last = y;
        }
    }
}

/// Overall dimensions: width below, height at the far left.
fn overall_dimensions(cx: &Cx<'_>, m: &mut Marks) {
    let Cx { u, w, h, t, .. } = *cx;
    let by = h + 12.0 * u;
    m.line(Layer::Dimensions, (0.0, h + 2.0 * u), (0.0, by + 2.0 * u));
    m.line(Layer::Dimensions, (w, h + 2.0 * u), (w, by + 2.0 * u));
    m.line(Layer::Dimensions, (0.0, by), (w, by));
    for x in [0.0, w] {
        m.line(Layer::Dimensions, (x - u, by + u), (x + u, by - u));
    }
    m.text(
        Layer::Dimensions,
        (w / 2.0, by - 0.8 * u),
        t,
        0.0,
        (HAlign::Center, VAlign::Bottom),
        mm(w),
        false,
    );
    let bx = -22.0 * u;
    m.line(Layer::Dimensions, (-2.0 * u, 0.0), (bx - 2.0 * u, 0.0));
    m.line(Layer::Dimensions, (-2.0 * u, h), (bx - 2.0 * u, h));
    m.line(Layer::Dimensions, (bx, 0.0), (bx, h));
    for y in [0.0, h] {
        m.line(Layer::Dimensions, (bx - u, y + u), (bx + u, y - u));
    }
    m.text(
        Layer::Dimensions,
        (bx - 0.8 * u, h / 2.0),
        t,
        -90.0,
        (HAlign::Center, VAlign::Bottom),
        mm(h),
        false,
    );
}

/// The surfaces that get a sheet: always the mounting plate, then every
/// other surface (door, wall, roof, extra plate) that has holes or
/// cut-outs, in surface order.
pub(crate) fn sheet_surfaces(table: &DrillTable) -> Vec<Surface> {
    let mut surfaces = vec![Surface::Plate];
    let mut used: Vec<Surface> = table
        .holes
        .iter()
        .map(|h| h.surface.clone())
        .chain(table.cutouts.iter().map(|c| c.surface.clone()))
        .filter(|s| *s != Surface::Plate)
        .collect();
    used.sort();
    used.dedup();
    surfaces.extend(used);
    surfaces
}

/// The documents to export for a layout: always the mounting plate, then a
/// sheet for the door and for every other surface (wall, roof, extra plate)
/// that has holes or cut-outs, in that order. All sheets of one export
/// share the scale picked for the largest of them.
pub fn documents(
    title: &str,
    layout: &CabinetLayout,
    features: &[DeviceFeatures],
) -> (Vec<PlateDocument>, DrillTable) {
    let table = crate::drill::drill_table(layout, features);
    let surfaces = sheet_surfaces(&table);
    let (mut sw, mut sh) = (0.0_f64, 0.0_f64);
    for s in &surfaces {
        let (w, h) = sheet_size(layout, s);
        sw = sw.max(w);
        sh = sh.max(h);
    }
    let scale = choose_scale(sw, sh, DRAWING_AREA_MM);
    let docs = surfaces
        .iter()
        .map(|surface| PlateDocument {
            title: title.to_string(),
            surface: surface.name(),
            drawing: plate_drawing(layout, features, &table, surface, scale),
            tables: tables(&table, surface),
        })
        .collect();
    (docs, table)
}
