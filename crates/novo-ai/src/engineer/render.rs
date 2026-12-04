//! A picture of a draft page for Claude: what the page looks like, so it can
//! see a heap, a wire through a part or an empty page and fix it.
//!
//! A small software drawing, no GPU: the frame and title block, a 50 mm ruler,
//! every symbol's artwork from the library where it sits, pins, tags and wires.
//! It is a map for checking, not the print: text is a tiny built-in font.

use super::layout::{drawing_area, title_block};
use image::{ImageFormat, Rgb, RgbImage};
use novo_core::{Page, Placement, Point, Project};
use novo_symbols::{Graphic, Library};

const INK: Rgb<u8> = Rgb([20, 20, 20]);
const WIRE: Rgb<u8> = Rgb([30, 90, 220]);
const TAG: Rgb<u8> = Rgb([200, 30, 30]);
const PIN: Rgb<u8> = Rgb([0, 150, 60]);
const FRAME: Rgb<u8> = Rgb([140, 140, 140]);
const RULER: Rgb<u8> = Rgb([210, 210, 210]);

/// Longest side of the picture in pixels.
const LONG_SIDE: f64 = 1500.0;

pub(super) struct Canvas {
    pub(super) img: RgbImage,
    pub(super) s: f64,
}

impl Canvas {
    pub(super) fn px(&self, p: Point) -> (i64, i64) {
        ((p.x * self.s).round() as i64, (p.y * self.s).round() as i64)
    }

    pub(super) fn dot(&mut self, x: i64, y: i64, c: Rgb<u8>) {
        if x >= 0 && y >= 0 && (x as u32) < self.img.width() && (y as u32) < self.img.height() {
            self.img.put_pixel(x as u32, y as u32, c);
        }
    }

    pub(super) fn line(&mut self, a: Point, b: Point, c: Rgb<u8>) {
        let (mut x0, mut y0) = self.px(a);
        let (x1, y1) = self.px(b);
        let (dx, dy) = ((x1 - x0).abs(), -(y1 - y0).abs());
        let (sx, sy) = (if x0 < x1 { 1 } else { -1 }, if y0 < y1 { 1 } else { -1 });
        let mut err = dx + dy;
        loop {
            self.dot(x0, y0, c);
            if x0 == x1 && y0 == y1 {
                break;
            }
            let e2 = 2 * err;
            if e2 >= dy {
                err += dy;
                x0 += sx;
            }
            if e2 <= dx {
                err += dx;
                y0 += sy;
            }
        }
    }

    pub(super) fn poly(&mut self, pts: &[Point], closed: bool, c: Rgb<u8>) {
        for w in pts.windows(2) {
            self.line(w[0], w[1], c);
        }
        if closed && pts.len() > 2 {
            self.line(pts[pts.len() - 1], pts[0], c);
        }
    }

    pub(super) fn disc(&mut self, p: Point, r: i64, c: Rgb<u8>) {
        let (cx, cy) = self.px(p);
        for y in -r..=r {
            for x in -r..=r {
                if x * x + y * y <= r * r {
                    self.dot(cx + x, cy + y, c);
                }
            }
        }
    }

    pub(super) fn text(&mut self, at: Point, text: &str, scale: i64, c: Rgb<u8>) {
        let (mut x, y) = self.px(at);
        for ch in text.chars() {
            if let Some(rows) = glyph(ch) {
                for (j, row) in rows.iter().enumerate() {
                    for i in 0..5 {
                        if row & (0x10 >> i) != 0 {
                            for dy in 0..scale {
                                for dx in 0..scale {
                                    self.dot(x + i * scale + dx, y + j as i64 * scale + dy, c);
                                }
                            }
                        }
                    }
                }
            }
            x += 6 * scale;
        }
    }
}

fn glyph(c: char) -> Option<[u8; 7]> {
    Some(match c.to_ascii_uppercase() {
        '0' => [0x0E, 0x11, 0x13, 0x15, 0x19, 0x11, 0x0E],
        '1' => [0x04, 0x0C, 0x04, 0x04, 0x04, 0x04, 0x0E],
        '2' => [0x0E, 0x11, 0x01, 0x02, 0x04, 0x08, 0x1F],
        '3' => [0x1F, 0x02, 0x04, 0x02, 0x01, 0x11, 0x0E],
        '4' => [0x02, 0x06, 0x0A, 0x12, 0x1F, 0x02, 0x02],
        '5' => [0x1F, 0x10, 0x1E, 0x01, 0x01, 0x11, 0x0E],
        '6' => [0x06, 0x08, 0x10, 0x1E, 0x11, 0x11, 0x0E],
        '7' => [0x1F, 0x01, 0x02, 0x04, 0x08, 0x08, 0x08],
        '8' => [0x0E, 0x11, 0x11, 0x0E, 0x11, 0x11, 0x0E],
        '9' => [0x0E, 0x11, 0x11, 0x0F, 0x01, 0x02, 0x0C],
        'A' => [0x0E, 0x11, 0x11, 0x1F, 0x11, 0x11, 0x11],
        'B' => [0x1E, 0x11, 0x11, 0x1E, 0x11, 0x11, 0x1E],
        'C' => [0x0E, 0x11, 0x10, 0x10, 0x10, 0x11, 0x0E],
        'D' => [0x1E, 0x11, 0x11, 0x11, 0x11, 0x11, 0x1E],
        'E' => [0x1F, 0x10, 0x10, 0x1E, 0x10, 0x10, 0x1F],
        'F' => [0x1F, 0x10, 0x10, 0x1E, 0x10, 0x10, 0x10],
        'G' => [0x0E, 0x11, 0x10, 0x17, 0x11, 0x11, 0x0F],
        'H' => [0x11, 0x11, 0x11, 0x1F, 0x11, 0x11, 0x11],
        'I' => [0x0E, 0x04, 0x04, 0x04, 0x04, 0x04, 0x0E],
        'J' => [0x07, 0x02, 0x02, 0x02, 0x02, 0x12, 0x0C],
        'K' => [0x11, 0x12, 0x14, 0x18, 0x14, 0x12, 0x11],
        'L' => [0x10, 0x10, 0x10, 0x10, 0x10, 0x10, 0x1F],
        'M' => [0x11, 0x1B, 0x15, 0x15, 0x11, 0x11, 0x11],
        'N' => [0x11, 0x11, 0x19, 0x15, 0x13, 0x11, 0x11],
        'O' => [0x0E, 0x11, 0x11, 0x11, 0x11, 0x11, 0x0E],
        'P' => [0x1E, 0x11, 0x11, 0x1E, 0x10, 0x10, 0x10],
        'Q' => [0x0E, 0x11, 0x11, 0x11, 0x15, 0x12, 0x0D],
        'R' => [0x1E, 0x11, 0x11, 0x1E, 0x14, 0x12, 0x11],
        'S' => [0x0F, 0x10, 0x10, 0x0E, 0x01, 0x01, 0x1E],
        'T' => [0x1F, 0x04, 0x04, 0x04, 0x04, 0x04, 0x04],
        'U' => [0x11, 0x11, 0x11, 0x11, 0x11, 0x11, 0x0E],
        'V' => [0x11, 0x11, 0x11, 0x11, 0x11, 0x0A, 0x04],
        'W' => [0x11, 0x11, 0x11, 0x15, 0x15, 0x15, 0x0A],
        'X' => [0x11, 0x11, 0x0A, 0x04, 0x0A, 0x11, 0x11],
        'Y' => [0x11, 0x11, 0x11, 0x0A, 0x04, 0x04, 0x04],
        'Z' => [0x1F, 0x01, 0x02, 0x04, 0x08, 0x10, 0x1F],
        '-' => [0, 0, 0, 0x1F, 0, 0, 0],
        ':' => [0, 0x04, 0, 0, 0, 0x04, 0],
        '.' => [0, 0, 0, 0, 0, 0x0C, 0x0C],
        '+' => [0, 0x04, 0x04, 0x1F, 0x04, 0x04, 0],
        '=' => [0, 0, 0x1F, 0, 0x1F, 0, 0],
        '/' => [0x01, 0x01, 0x02, 0x04, 0x08, 0x10, 0x10],
        '_' => [0, 0, 0, 0, 0, 0, 0x1F],
        _ => return None,
    })
}

fn at(placement: Placement, p: [f64; 2]) -> Point {
    placement.apply(Point::new(p[0], p[1]))
}

fn arc_points(centre: [f64; 2], rx: f64, ry: f64, from: f64, to: f64) -> Vec<[f64; 2]> {
    let steps = 24;
    (0..=steps)
        .map(|i| {
            let a = (from + (to - from) * f64::from(i) / f64::from(steps)).to_radians();
            [centre[0] + rx * a.cos(), centre[1] + ry * a.sin()]
        })
        .collect()
}

fn artwork(c: &mut Canvas, library: &Library, symbol: &str, placement: Placement) {
    let Some(sym) = library.get(symbol) else {
        return;
    };
    for g in &sym.graphics {
        match g {
            Graphic::Line { from, to, .. } => c.line(at(placement, *from), at(placement, *to), INK),
            Graphic::Polyline { points, closed, .. } => {
                let pts: Vec<Point> = points.iter().map(|p| at(placement, *p)).collect();
                c.poly(&pts, *closed, INK);
            }
            Graphic::Rect { at: a, size, .. } => {
                let pts = [
                    [a[0], a[1]],
                    [a[0] + size[0], a[1]],
                    [a[0] + size[0], a[1] + size[1]],
                    [a[0], a[1] + size[1]],
                ]
                .map(|p| at(placement, p));
                c.poly(&pts, true, INK);
            }
            Graphic::Circle { center, r, .. } => {
                let pts: Vec<Point> = arc_points(*center, *r, *r, 0.0, 360.0)
                    .into_iter()
                    .map(|p| at(placement, p))
                    .collect();
                c.poly(&pts, true, INK);
            }
            Graphic::Ellipse { center, rx, ry, .. } => {
                let pts: Vec<Point> = arc_points(*center, *rx, *ry, 0.0, 360.0)
                    .into_iter()
                    .map(|p| at(placement, p))
                    .collect();
                c.poly(&pts, true, INK);
            }
            Graphic::Arc {
                center,
                r,
                start,
                end,
                ..
            } => {
                let pts: Vec<Point> = arc_points(*center, *r, *r, *start, *end)
                    .into_iter()
                    .map(|p| at(placement, p))
                    .collect();
                c.poly(&pts, false, INK);
            }
            Graphic::Text { .. } => {}
        }
    }
}

/// The page as a PNG, and the scale it was drawn at (pixels per mm).
pub fn page_png(project: &Project, library: &Library, page: &Page) -> Option<(Vec<u8>, f64)> {
    let (w, h) = page.format.size_mm();
    let s = LONG_SIDE / w.max(h);
    let mut c = Canvas {
        img: RgbImage::from_pixel((w * s) as u32 + 1, (h * s) as u32 + 1, Rgb([255, 255, 255])),
        s,
    };
    // Ruler: a line every 50 mm with its number.
    let mut x = 50.0;
    while x < w {
        c.line(Point::new(x, 0.0), Point::new(x, h), RULER);
        c.text(Point::new(x + 0.5, 0.5), &format!("{x:.0}"), 1, FRAME);
        x += 50.0;
    }
    let mut y = 50.0;
    while y < h {
        c.line(Point::new(0.0, y), Point::new(w, y), RULER);
        c.text(Point::new(0.5, y + 0.5), &format!("{y:.0}"), 1, FRAME);
        y += 50.0;
    }
    let a = drawing_area(page);
    let corners = [
        Point::new(a.min_x, a.min_y),
        Point::new(a.max_x, a.min_y),
        Point::new(a.max_x, a.max_y),
        Point::new(a.min_x, a.max_y),
    ];
    c.poly(&corners, true, FRAME);
    let t = title_block(page);
    c.poly(
        &[
            Point::new(t.min_x, t.min_y),
            Point::new(t.max_x, t.min_y),
            Point::new(t.max_x, t.max_y),
            Point::new(t.min_x, t.max_y),
        ],
        true,
        FRAME,
    );
    c.text(
        Point::new(t.min_x + 3.0, t.min_y + 3.0),
        "TITLE BLOCK",
        2,
        FRAME,
    );
    for sym in project.symbols().filter(|s| s.page == page.id) {
        artwork(&mut c, library, &sym.symbol.0, sym.placement);
    }
    for wire in project.wires().filter(|w| w.page == page.id) {
        if let Some(pts) = novo_wiring::geometry::wire_points(project, wire.id) {
            c.poly(&pts, false, WIRE);
        }
    }
    for sym in project.symbols().filter(|s| s.page == page.id) {
        for i in 0..sym.pins.len() as u16 {
            if let Some(p) = sym.pin_position(i) {
                c.disc(p, 2, PIN);
                c.text(
                    Point::new(p.x + 1.0, p.y - 3.5),
                    &sym.pins[usize::from(i)].name,
                    1,
                    PIN,
                );
            }
        }
        if let Some(d) = sym.device().and_then(|d| project.device(d)) {
            let r = super::layout::symbol_rect(library, sym);
            c.text(
                Point::new(
                    r.max_x.min(sym.placement.origin.x + 12.0) + 1.0,
                    sym.placement.origin.y,
                ),
                &d.tag.to_string(),
                2,
                TAG,
            );
        }
    }
    let mut out = Vec::new();
    c.img
        .write_to(&mut std::io::Cursor::new(&mut out), ImageFormat::Png)
        .ok()?;
    Some((out, s))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::consent::DataScope;
    use crate::engineer::snapshot::snapshot_of;
    use crate::engineer::{EngineerHost, Resources};
    use serde_json::json;

    #[test]
    fn a_page_with_parts_draws_to_a_png_with_ink() {
        let mut h = EngineerHost::new(
            Project::new("T"),
            Vec::new(),
            DataScope::Project,
            Resources::new(Vec::new()),
            Box::new(|p| snapshot_of(p, &[], DataScope::Project)),
        );
        h.apply("add_page", &json!({"name": "1"})).unwrap();
        h.apply(
            "place_symbol",
            &json!({"symbol": "iec/protection/fuse", "page": "1"}),
        )
        .unwrap();
        h.apply(
            "place_symbol",
            &json!({"symbol": "iec/coils/relay", "page": "1"}),
        )
        .unwrap();
        let page = h.draft().pages().next().unwrap();
        let (png, s) = page_png(h.draft(), crate::engineer::host::library(), page).unwrap();
        assert!(png.starts_with(&[0x89, b'P', b'N', b'G']));
        assert!((s - 1500.0 / 420.0).abs() < 1e-9);
        let img = image::load_from_memory(&png).unwrap().to_rgb8();
        let ink = img.pixels().filter(|p| **p == INK).count();
        let red = img.pixels().filter(|p| **p == TAG).count();
        assert!(ink > 50, "symbol artwork is drawn");
        assert!(red > 20, "tags are drawn");
    }
}

#[cfg(test)]
mod tool_tests {
    use crate::consent::DataScope;
    use crate::engineer::snapshot::snapshot_of;
    use crate::engineer::{EngineerHost, Resources};
    use crate::tools::ToolHost;
    use serde_json::json;

    #[test]
    fn view_page_returns_a_picture_with_the_answer_once() {
        let mut h = EngineerHost::new(
            novo_core::Project::new("T"),
            Vec::new(),
            DataScope::Project,
            Resources::new(Vec::new()),
            Box::new(|p| snapshot_of(p, &[], DataScope::Project)),
        );
        h.apply("add_page", &json!({"name": "1"})).unwrap();
        h.apply(
            "place_symbol",
            &json!({"symbol": "iec/protection/fuse", "page": "1"}),
        )
        .unwrap();
        let r = h.call("view_page", &json!({"page": "1"}));
        assert!(!r.is_error, "{}", r.text);
        assert!(r.text.contains("Layout findings: none"), "{}", r.text);
        let pics = h.take_images();
        assert_eq!(pics.len(), 1);
        assert_eq!(pics[0].media_type, "image/png");
        assert!(h.take_images().is_empty());
        let bad = h.call("view_page", &json!({"page": "nope"}));
        assert!(bad.is_error);
        assert!(h.take_images().is_empty());
    }
}
