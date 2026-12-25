//! A drawn sheet as a picture: SVG, which stays sharp at every size, or pixels (PNG, the
//! clipboard). Both are made from the same [`DrawnSheet`] the PDF prints, on white paper.
//!
//! The pixels are drawn here and not by the GPU, so a picture can be made without a window and is
//! the same on every machine.

use std::fmt::Write as _;

use novo_canvas::{Color, Label, Photo, Primitive, Shape, Stroke, Vec2, WidthUnit};

use crate::draw::PT_PER_MM;
use crate::inter::{self, Inter};
use crate::{DrawOp, DrawnSheet, font};

/// The resolutions the pictures are offered in, in dots per inch.
pub const DPI: [u32; 3] = [96, 150, 300];

/// The most pixels of one picture: an A0 sheet at 300 dpi comes out with fewer dots per inch.
const MOST_PIXELS: f32 = 60.0e6;

/// Whether a picture file was written here, so that it may be replaced by a newer one.
pub fn is_written_by_us(bytes: &[u8]) -> bool {
    let start = &bytes[..bytes.len().min(256)];
    start.windows(8).any(|w| w == b"KoperCAD")
}

/// Positions beyond this are off any page and are left out.
const FAR_MM: f32 = 1.0e5;

/// How far a drawn curve may be from the true one, in mm.
const TOLERANCE_MM: f32 = 0.01;

fn on_page(points: &[Vec2]) -> bool {
    points
        .iter()
        .all(|p| p.is_finite() && p.x.abs() < FAR_MM && p.y.abs() < FAR_MM)
}

/// The width of a stroke in mm; `None` when it is not drawn.
fn width_mm(stroke: &Stroke) -> Option<f32> {
    let width = match stroke.unit {
        WidthUnit::World => stroke.width,
        WidthUnit::Screen => stroke.width / PT_PER_MM,
    };
    (stroke.color.0[3] > 0 && width.is_finite() && width > 0.0 && width < FAR_MM).then_some(width)
}

/// The fill of a closed shape; an open one is not filled.
fn fill_of(p: &Primitive) -> Option<Color> {
    let closed = matches!(
        p.shape,
        Shape::Rect { .. } | Shape::Circle { .. } | Shape::Polyline { closed: true, .. }
    );
    p.fill.filter(|c| closed && c.0[3] > 0)
}

// --- SVG ---

fn hex(c: Color) -> String {
    let [r, g, b, _] = c.0;
    format!("#{r:02x}{g:02x}{b:02x}")
}

/// A length with at most three decimals and no zeros behind them.
fn mm(v: f32) -> String {
    let text = format!("{v:.3}");
    let text = text.trim_end_matches('0').trim_end_matches('.');
    if text == "-0" { "0" } else { text }.to_owned()
}

fn escaped(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for c in text.chars() {
        match c {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            // XML has no way to write these.
            c if c.is_control() && c != '\t' => {}
            c => out.push(c),
        }
    }
    out
}

/// The sheet as an SVG drawing, in millimetres, with its words as text.
pub fn svg(sheet: &DrawnSheet) -> String {
    let (w, h) = (mm(sheet.size_mm.0), mm(sheet.size_mm.1));
    let mut out = format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<!-- KoperCAD -->\n\
<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"{w}mm\" height=\"{h}mm\" viewBox=\"0 0 {w} {h}\">\n\
<title>{}</title>\n\
<rect width=\"{w}\" height=\"{h}\" fill=\"#ffffff\"/>\n\
<g fill=\"none\" stroke-linecap=\"round\" stroke-linejoin=\"round\" \
font-family=\"Helvetica, Arial, Inter, sans-serif\">\n",
        escaped(&sheet.bookmark)
    );
    for op in &sheet.ops {
        match op {
            DrawOp::Primitive(p) => svg_primitive(&mut out, p),
            DrawOp::Label(l) => svg_label(&mut out, l),
            DrawOp::Photo(p) => svg_photo(&mut out, p),
        }
    }
    out.push_str("</g>\n</svg>\n");
    out
}

fn svg_photo(out: &mut String, photo: &Photo) {
    let Some(file) = photo.file() else {
        return;
    };
    let kind = if file.starts_with(&[0xff, 0xd8]) {
        "jpeg"
    } else {
        "png"
    };
    let (min, size) = (photo.area.min, photo.area.size());
    let _ = writeln!(
        out,
        "<image x=\"{}\" y=\"{}\" width=\"{}\" height=\"{}\" preserveAspectRatio=\"none\" \
href=\"data:image/{kind};base64,{}\"/>",
        mm(min.x),
        mm(min.y),
        mm(size.x),
        mm(size.y),
        photo.base64()
    );
}

fn svg_primitive(out: &mut String, p: &Primitive) {
    let stroke = p.stroke.as_ref().and_then(|s| Some((s, width_mm(s)?)));
    let fill = fill_of(p);
    if stroke.is_none() && fill.is_none() {
        return;
    }
    let mut look = String::new();
    if let Some(c) = fill {
        let _ = write!(look, " fill=\"{}\"", hex(c));
        if c.0[3] < 255 {
            let _ = write!(look, " fill-opacity=\"{}\"", mm(f32::from(c.0[3]) / 255.0));
        }
    }
    if let Some((s, width)) = stroke {
        let _ = write!(
            look,
            " stroke=\"{}\" stroke-width=\"{}\"",
            hex(s.color),
            mm(width)
        );
        if s.color.0[3] < 255 {
            let _ = write!(
                look,
                " stroke-opacity=\"{}\"",
                mm(f32::from(s.color.0[3]) / 255.0)
            );
        }
    }
    let _ = match &p.shape {
        Shape::Circle { center, radius } if on_page(&[*center, Vec2::splat(*radius)]) => writeln!(
            out,
            "<circle cx=\"{}\" cy=\"{}\" r=\"{}\"{look}/>",
            mm(center.x),
            mm(center.y),
            mm(*radius)
        ),
        Shape::Rect { min, max } if on_page(&[*min, *max]) => writeln!(
            out,
            "<rect x=\"{}\" y=\"{}\" width=\"{}\" height=\"{}\"{look}/>",
            mm(min.x),
            mm(min.y),
            mm(max.x - min.x),
            mm(max.y - min.y)
        ),
        shape => {
            let closed = matches!(shape, Shape::Polyline { closed: true, .. });
            for line in lines_of(shape) {
                let mut d = String::new();
                for (i, p) in line.iter().enumerate() {
                    let letter = if i == 0 { "M" } else { "L" };
                    let _ = write!(d, "{letter}{} {}", mm(p.x), mm(p.y));
                }
                if line.len() == 1 {
                    // A dot: a line without length shows its round ends.
                    d.push_str("h0");
                }
                if closed {
                    d.push('Z');
                }
                let _ = writeln!(out, "<path d=\"{d}\"{look}/>");
            }
            Ok(())
        }
    };
}

/// The outline of a shape as lines on the page; nothing for a shape that is off any page.
fn lines_of(shape: &Shape) -> Vec<Vec<Vec2>> {
    let sound = match shape {
        Shape::Line { a, b } => on_page(&[*a, *b]),
        Shape::Polyline { points, .. } => on_page(points),
        Shape::Rect { min, max } => on_page(&[*min, *max]),
        Shape::Circle { center, radius } => on_page(&[*center, Vec2::splat(*radius)]),
        Shape::Arc {
            center,
            radius,
            start,
            sweep,
        } => on_page(&[*center, Vec2::new(*radius, *start), Vec2::splat(*sweep)]),
    };
    if !sound {
        return Vec::new();
    }
    let mut lines = match shape {
        Shape::Polyline { points, .. } if points.len() == 1 => vec![points.clone()],
        _ => shape.outline(TOLERANCE_MM),
    };
    lines.retain(|l| !l.is_empty());
    lines
}

/// Whether a label is drawn at all.
fn shows(l: &Label) -> bool {
    l.height > 0.0
        && l.color.0[3] > 0
        && !l.text.trim().is_empty()
        && on_page(&[l.pos, Vec2::new(l.height, l.rotation)])
}

fn svg_label(out: &mut String, l: &Label) {
    if !shows(l) {
        return;
    }
    let part = l.anchor.fractions();
    let count = l.text.lines().count() as f32;
    let anchor = match part.x {
        x if x < 0.25 => "start",
        x if x < 0.75 => "middle",
        _ => "end",
    };
    let mut look = format!(
        " font-size=\"{}\" fill=\"{}\" text-anchor=\"{anchor}\"",
        mm(l.height),
        hex(l.color)
    );
    if l.bold {
        look.push_str(" font-weight=\"bold\"");
    }
    let turn = if l.rotation == 0.0 {
        String::new()
    } else {
        format!(" rotate({})", mm(l.rotation.to_degrees()))
    };
    for (i, line) in l.text.lines().enumerate() {
        if line.trim().is_empty() {
            continue;
        }
        let y = (i as f32 + font::BASELINE - part.y * count) * l.height;
        let _ = writeln!(
            out,
            "<text transform=\"translate({} {}){turn}\" y=\"{}\"{look}>{}</text>",
            mm(l.pos.x),
            mm(l.pos.y),
            mm(y),
            escaped(line)
        );
    }
}

// --- Pixels ---

/// A picture of a sheet: rows from the top, three bytes (red, green, blue) for each pixel.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PagePixels {
    pub width: usize,
    pub height: usize,
    /// Dots per inch it was drawn at.
    pub dpi: u32,
    pub rgb: Vec<u8>,
}

/// The sheet as pixels at `dpi`, or at fewer where the picture would get too big.
pub fn pixels(sheet: &DrawnSheet, dpi: u32) -> PagePixels {
    let (w, h) = sheet.size_mm;
    let (w, h) = (w.clamp(1.0, 5000.0), h.clamp(1.0, 5000.0));
    let most = (MOST_PIXELS / (w * h)).sqrt();
    let scale = (dpi.clamp(20, 1200) as f32 / 25.4).min(most);
    let mut canvas = Raster::new(
        (w * scale).round().max(1.0) as usize,
        (h * scale).round().max(1.0) as usize,
        scale,
    );
    let inter = Inter::new();
    for op in &sheet.ops {
        match op {
            DrawOp::Primitive(p) => canvas.primitive(p),
            DrawOp::Label(l) => canvas.label(l, &inter),
            DrawOp::Photo(p) => canvas.photo(p),
        }
    }
    PagePixels {
        width: canvas.width,
        height: canvas.height,
        dpi: (scale * 25.4).round() as u32,
        rgb: canvas.rgb,
    }
}

impl PagePixels {
    /// The picture as a PNG file.
    pub fn png(&self) -> Vec<u8> {
        use std::io::Write as _;
        let mut out = b"\x89PNG\r\n\x1a\n".to_vec();
        let mut header = Vec::with_capacity(13);
        header.extend((self.width as u32).to_be_bytes());
        header.extend((self.height as u32).to_be_bytes());
        // Eight bits for each colour, red green blue, and the only compression, filter and order.
        header.extend([8, 2, 0, 0, 0]);
        chunk(&mut out, b"IHDR", &header);
        // Dots per metre, so that a word processor shows it at its real size.
        let per_metre = (f64::from(self.dpi) / 0.0254).round() as u32;
        let mut size = Vec::with_capacity(9);
        size.extend(per_metre.to_be_bytes());
        size.extend(per_metre.to_be_bytes());
        size.push(1);
        chunk(&mut out, b"pHYs", &size);
        chunk(&mut out, b"tEXt", b"Software\0KoperCAD");
        let mut packed =
            flate2::write::ZlibEncoder::new(Vec::new(), flate2::Compression::default());
        for row in self.rgb.chunks(self.width * 3) {
            // Writing to memory cannot fail.
            let _ = packed.write_all(&[0]);
            let _ = packed.write_all(row);
        }
        chunk(&mut out, b"IDAT", &packed.finish().unwrap_or_default());
        chunk(&mut out, b"IEND", &[]);
        out
    }
}

/// One part of a PNG file: length, name, content and checksum.
fn chunk(out: &mut Vec<u8>, name: &[u8; 4], content: &[u8]) {
    out.extend((content.len() as u32).to_be_bytes());
    out.extend(name);
    out.extend(content);
    let mut sum = flate2::Crc::new();
    sum.update(name);
    sum.update(content);
    out.extend(sum.sum().to_be_bytes());
}

/// Lines of samples in one row of pixels.
const SAMPLES: usize = 5;

struct Raster {
    width: usize,
    height: usize,
    /// Pixels for each mm.
    scale: f32,
    rgb: Vec<u8>,
    /// How much of each pixel of the row at hand is covered.
    cover: Vec<f32>,
}

impl Raster {
    fn new(width: usize, height: usize, scale: f32) -> Self {
        Raster {
            width,
            height,
            scale,
            rgb: vec![255; width * height * 3],
            cover: vec![0.0; width],
        }
    }

    fn primitive(&mut self, p: &Primitive) {
        let fill = fill_of(p);
        let stroke = p.stroke.as_ref().and_then(|s| Some((s, width_mm(s)?)));
        if fill.is_none() && stroke.is_none() {
            return;
        }
        let lines = lines_of(&p.shape);
        if let Some(color) = fill {
            self.fill(&lines, color);
        }
        if let Some((s, width)) = stroke {
            let closed = matches!(
                p.shape,
                Shape::Rect { .. } | Shape::Polyline { closed: true, .. }
            );
            // A line thinner than a pixel would fade away.
            let half = width.max(0.9 / self.scale) / 2.0;
            let mut parts = Vec::new();
            for line in &lines {
                stroke_parts(line, closed, half, 1.0 / self.scale, &mut parts);
            }
            self.fill(&parts, s.color);
        }
    }

    /// Lays a picture over what is there. Each pixel of the page takes the mean of what of the
    /// picture falls on it, or the nearest where the picture is coarser.
    fn photo(&mut self, photo: &Photo) {
        let Some(pixels) = photo.pixels() else {
            return;
        };
        let (min, size) = (photo.area.min * self.scale, photo.area.size() * self.scale);
        if !(min.is_finite() && size.min_element() > 0.0) {
            return;
        }
        let (across, down) = (pixels.width as usize, pixels.height as usize);
        // Where the page pixels from `at` to `at + 1` fall in the picture.
        let part = |at: usize, start: f32, length: f32, count: usize| {
            let place = |p: f32| ((p - start) / length * count as f32).clamp(0.0, count as f32);
            let first = (place(at as f32) as usize).min(count - 1);
            let last = (place((at + 1) as f32).ceil() as usize).clamp(first + 1, count);
            first..last
        };
        let span = |start: f32, length: f32, most: usize| {
            let from = start.round().clamp(0.0, most as f32) as usize;
            from..(start + length).round().clamp(0.0, most as f32) as usize
        };
        for y in span(min.y, size.y, self.height) {
            let rows = part(y, min.y, size.y, down);
            for x in span(min.x, size.x, self.width) {
                let columns = part(x, min.x, size.x, across);
                let mut sum = [0u32; 4];
                for row in rows.clone() {
                    for column in columns.clone() {
                        let at = (row * across + column) * 4;
                        let px = &pixels.rgba[at..at + 4];
                        let a = u32::from(px[3]);
                        for (s, c) in sum.iter_mut().zip(&px[..3]) {
                            *s += u32::from(*c) * a / 255;
                        }
                        sum[3] += a;
                    }
                }
                let count = (rows.len() * columns.len()) as u32;
                let clear = 255 - (sum[3] / count).min(255);
                let at = (y * self.width + x) * 3;
                for (under, s) in self.rgb[at..at + 3].iter_mut().zip(sum) {
                    let laid = s / count + u32::from(*under) * clear / 255;
                    *under = laid.min(255) as u8;
                }
            }
        }
    }

    fn label(&mut self, l: &Label, inter: &Inter) {
        if !shows(l) {
            return;
        }
        let lines: Vec<(Vec<inter::Placed>, f32)> =
            l.text.lines().map(|line| inter.place(line)).collect();
        let widest = lines.iter().map(|x| x.1).fold(0.0, f32::max);
        let part = l.anchor.fractions();
        let u = Vec2::from_angle(l.rotation);
        let v = Vec2::new(-u.y, u.x);
        for (i, ((glyphs, width), text)) in lines.iter().zip(l.text.lines()).enumerate() {
            let side = if part.x == 0.0 && inter::is_rtl(text) {
                1.0
            } else {
                part.x
            };
            let x = -part.x * widest + side * (widest - width);
            let y = i as f32 + font::BASELINE - part.y * lines.len() as f32;
            let mut outline = Vec::new();
            for glyph in glyphs {
                for contour in inter.contours(glyph) {
                    // Glyphs are drawn y up, the page y down.
                    let place =
                        |p: &Vec2| l.pos + (u * (x + glyph.x + p.x) + v * (y - p.y)) * l.height;
                    outline.push(contour.iter().map(place).collect::<Vec<_>>());
                }
            }
            self.fill(&outline, l.color);
            if l.bold {
                // The interface font has no bold here: a second pass beside the first, as on screen.
                let shift = u * (novo_canvas::text::BOLD_SHIFT * l.height);
                for line in &mut outline {
                    for p in line {
                        *p += shift;
                    }
                }
                self.fill(&outline, l.color);
            }
        }
    }

    /// Fills the area the closed outlines go around (in mm; what is inside is what the lines wind
    /// around at least once).
    fn fill(&mut self, outlines: &[Vec<Vec2>], color: Color) {
        // Every slanted or upright side: from top to bottom, with its direction.
        let mut sides: Vec<(Vec2, Vec2, i32)> = Vec::new();
        for line in outlines {
            for i in 0..line.len() {
                let (a, b) = (
                    line[i] * self.scale,
                    line[(i + 1) % line.len()] * self.scale,
                );
                if a.y < b.y {
                    sides.push((a, b, 1));
                } else if b.y < a.y {
                    sides.push((b, a, -1));
                }
            }
        }
        if sides.is_empty() {
            return;
        }
        sides.sort_by(|a, b| a.0.y.total_cmp(&b.0.y));
        let top = sides[0].0.y.max(0.0) as usize;
        let bottom = sides.iter().map(|s| s.1.y).fold(0.0, f32::max).ceil();
        let bottom = (bottom.max(0.0) as usize).min(self.height);
        let mut next = 0;
        let mut active: Vec<(Vec2, Vec2, i32)> = Vec::new();
        let mut cuts: Vec<(f32, i32)> = Vec::new();
        for row in top..bottom {
            while next < sides.len() && sides[next].0.y < (row + 1) as f32 {
                active.push(sides[next]);
                next += 1;
            }
            active.retain(|s| s.1.y > row as f32);
            let (mut left, mut right) = (self.width, 0);
            for sample in 0..SAMPLES {
                let y = row as f32 + (sample as f32 + 0.5) / SAMPLES as f32;
                cuts.clear();
                for (a, b, way) in &active {
                    if a.y <= y && y < b.y {
                        cuts.push((a.x + (b.x - a.x) * (y - a.y) / (b.y - a.y), *way));
                    }
                }
                cuts.sort_by(|a, b| a.0.total_cmp(&b.0));
                let (mut wound, mut from) = (0, 0.0);
                for &(x, way) in &cuts {
                    if wound == 0 {
                        from = x;
                    }
                    wound += way;
                    if wound == 0 {
                        self.span(from, x, &mut left, &mut right);
                    }
                }
            }
            if left < right {
                self.paint(row, left, right, color);
            }
        }
    }

    /// Adds the stretch from `a` to `b` of one line of samples to the row at hand.
    fn span(&mut self, a: f32, b: f32, left: &mut usize, right: &mut usize) {
        let (a, b) = (
            a.clamp(0.0, self.width as f32),
            b.clamp(0.0, self.width as f32),
        );
        if b <= a {
            return;
        }
        let share = 1.0 / SAMPLES as f32;
        let (first, last) = (a as usize, (b.ceil() as usize).min(self.width));
        for (x, cover) in self.cover.iter_mut().enumerate().take(last).skip(first) {
            let over = b.min((x + 1) as f32) - a.max(x as f32);
            *cover += over * share;
        }
        *left = (*left).min(first);
        *right = (*right).max(last);
    }

    /// Lays the colour over the covered pixels of a row and clears the row at hand.
    fn paint(&mut self, row: usize, left: usize, right: usize, color: Color) {
        let [r, g, b, a] = color.0;
        let strength = f32::from(a) / 255.0;
        for x in left..right {
            let part = (std::mem::take(&mut self.cover[x])).min(1.0) * strength;
            let at = (row * self.width + x) * 3;
            for (under, over) in self.rgb[at..at + 3].iter_mut().zip([r, g, b]) {
                *under = (f32::from(*under) * (1.0 - part) + f32::from(over) * part).round() as u8;
            }
        }
    }
}

/// The area of a line `half` thick to each side: a box for each stretch and a disc on each corner
/// and end, all wound the same way so that they join. `pixel` is the size of one in mm.
fn stroke_parts(line: &[Vec2], closed: bool, half: f32, pixel: f32, out: &mut Vec<Vec<Vec2>>) {
    let mut points = line.to_vec();
    if closed && points.len() > 2 && points[0] != points[points.len() - 1] {
        points.push(points[0]);
    }
    for w in points.windows(2) {
        let along = w[1] - w[0];
        if along.length_squared() < 1e-12 {
            continue;
        }
        let side = along.normalize().perp() * half;
        out.push(vec![w[0] - side, w[1] - side, w[1] + side, w[0] + side]);
    }
    // Round ends on a hair line cannot be seen.
    if half < pixel * 0.75 && points.len() > 1 {
        return;
    }
    let corners = ((half / pixel).sqrt() * 8.0).clamp(8.0, 48.0) as usize;
    for p in &points {
        out.push(
            (0..corners)
                .map(|i| {
                    let turn = i as f32 / corners as f32 * std::f32::consts::TAU;
                    *p + Vec2::from_angle(turn) * half
                })
                .collect(),
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use novo_canvas::Anchor;

    fn sheet(ops: Vec<DrawOp>) -> DrawnSheet {
        DrawnSheet {
            name: "1".into(),
            page: None,
            bookmark: "1  Pump & fan".into(),
            size_mm: (40.0, 20.0),
            ops,
            image: None,
            links: Vec::new(),
            web: Vec::new(),
        }
    }

    fn at(p: &PagePixels, x: f32, y: f32) -> [u8; 3] {
        let per_mm = p.width as f32 / 40.0;
        let i = ((y * per_mm) as usize * p.width + (x * per_mm) as usize) * 3;
        [p.rgb[i], p.rgb[i + 1], p.rgb[i + 2]]
    }

    fn line(points: &[(f32, f32)], closed: bool, width: f32) -> DrawOp {
        let points = points.iter().map(|&(x, y)| Vec2::new(x, y));
        DrawOp::Primitive(Primitive::stroked(
            Shape::polyline(points, closed),
            Stroke::world(width, Color::BLACK),
        ))
    }

    #[test]
    fn a_line_covers_its_width_and_nothing_else() {
        let p = pixels(
            &sheet(vec![line(&[(5.0, 10.0), (35.0, 10.0)], false, 2.0)]),
            254,
        );
        assert_eq!((p.width, p.height, p.dpi), (400, 200, 254));
        assert_eq!(at(&p, 20.0, 10.0), [0, 0, 0]);
        assert_eq!(at(&p, 20.0, 9.2), [0, 0, 0]);
        assert_eq!(at(&p, 20.0, 8.8), [255, 255, 255]);
        assert_eq!(at(&p, 4.2, 10.0), [0, 0, 0], "the round end");
        assert_eq!(at(&p, 3.5, 10.0), [255, 255, 255]);
    }

    #[test]
    fn a_closed_outline_is_drawn_all_round_and_stays_open_inside() {
        let box_ = [(10.0, 5.0), (30.0, 5.0), (30.0, 15.0), (10.0, 15.0)];
        let p = pixels(&sheet(vec![line(&box_, true, 1.0)]), 254);
        for (x, y) in [(20.0, 5.0), (30.0, 10.0), (20.0, 15.0), (10.0, 10.0)] {
            assert_eq!(at(&p, x, y), [0, 0, 0], "{x} {y}");
        }
        assert_eq!(at(&p, 20.0, 10.0), [255, 255, 255]);
    }

    #[test]
    fn a_thin_line_on_a_small_picture_can_still_be_seen() {
        let p = pixels(
            &sheet(vec![line(&[(5.0, 10.0), (35.0, 10.0)], false, 0.1)]),
            72,
        );
        let dark = p.rgb.chunks(3).filter(|c| c[0] < 160).count();
        assert!(dark > 60, "{dark}");
    }

    #[test]
    fn words_are_drawn_where_the_label_stands() {
        let label = Label::new((20.0, 10.0), "HHH", 5.0).anchored(Anchor::Center);
        let p = pixels(&sheet(vec![DrawOp::Label(label)]), 254);
        let mut found: Option<(usize, usize, usize, usize)> = None;
        for y in 0..p.height {
            for x in 0..p.width {
                if p.rgb[(y * p.width + x) * 3] < 128 {
                    let f = found.get_or_insert((x, x, y, y));
                    *f = (f.0.min(x), f.1.max(x), f.2.min(y), f.3.max(y));
                }
            }
        }
        let (x0, x1, y0, y1) = found.expect("the letters are drawn");
        let middle = ((x0 + x1) as f32 / 20.0, (y0 + y1) as f32 / 20.0);
        assert!((middle.0 - 20.0).abs() < 0.5, "{middle:?}");
        assert!((middle.1 - 10.0).abs() < 0.8, "{middle:?}");
        let height = (y1 - y0) as f32 / 10.0;
        assert!(
            (height - 3.6).abs() < 0.3,
            "capitals of 5 mm text: {height}"
        );
    }

    #[test]
    fn a_position_off_any_page_is_left_out() {
        let far = line(&[(f32::NAN, 1.0), (1e30, 2.0)], false, 1.0);
        let label = DrawOp::Label(Label::new((1e30, 0.0), "x", 5.0));
        let s = sheet(vec![far, label]);
        assert!(pixels(&s, 96).rgb.iter().all(|b| *b == 255));
        assert!(!svg(&s).contains("<path") && !svg(&s).contains("<text"));
    }

    #[test]
    fn the_svg_is_in_millimetres_with_the_words_as_text() {
        let label = Label::new((20.0, 10.0), "A < B & C", 2.5).anchored(Anchor::Center);
        let text = svg(&sheet(vec![
            line(&[(5.0, 10.0), (35.0, 10.0)], false, 0.25),
            DrawOp::Label(label),
        ]));
        assert!(text.contains("width=\"40mm\" height=\"20mm\" viewBox=\"0 0 40 20\""));
        assert!(text.contains("<path d=\"M5 10L35 10\""), "{text}");
        assert!(text.contains(">A &lt; B &amp; C</text>"), "{text}");
        assert!(text.contains("<title>1  Pump &amp; fan</title>"));
    }

    #[test]
    fn a_png_names_its_size_and_unpacks_to_the_same_pixels() {
        use std::io::Read as _;
        let p = pixels(
            &sheet(vec![line(&[(5.0, 5.0), (35.0, 15.0)], false, 1.0)]),
            96,
        );
        let png = p.png();
        assert_eq!(&png[..8], b"\x89PNG\r\n\x1a\n");
        assert!(is_written_by_us(&png) && !is_written_by_us(b"another picture"));
        assert_eq!(png[16..20], (p.width as u32).to_be_bytes());
        let start = png.windows(4).position(|w| w == b"IDAT").unwrap();
        let length = u32::from_be_bytes(png[start - 4..start].try_into().unwrap()) as usize;
        let mut raw = Vec::new();
        flate2::read::ZlibDecoder::new(&png[start + 4..start + 4 + length])
            .read_to_end(&mut raw)
            .unwrap();
        let rows: Vec<u8> = raw
            .chunks(p.width * 3 + 1)
            .flat_map(|r| r[1..].to_vec())
            .collect();
        assert_eq!(rows, p.rgb);
        assert!(png.ends_with(&[0, 0, 0, 0, b'I', b'E', b'N', b'D', 0xae, 0x42, 0x60, 0x82]));
    }
}
