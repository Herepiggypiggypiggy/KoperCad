//! Front elevation of a multi-section cabinet (a lineup) as one PDF sheet: A3 landscape at a
//! standard scale, the sections side by side with their tags, sizes, doors, devices on the door
//! and a dimension chain, in a frame with a title block. The caller gives plain section data
//! (`novo_interop::elevation` computes the same figures for the DXF), so this crate stays free of
//! the interop crate.

use novo_canvas::Vec2;
use novo_layout::plate_drawing::{
    DRAWING_AREA_MM, HAlign, Layer, Marks, Shape as MarkShape, Text, VAlign, choose_scale,
    scale_text,
};
use pdf_writer::{Finish, Name, Pdf, Rect, Ref, TextStr};

use crate::draw::{PT_PER_MM, PageWriter};
use crate::plate::render;
use crate::{font, inter};

const PAGE_MM: (f64, f64) = (420.0, 297.0);
const BORDER_MM: f64 = 10.0;
const TITLE_BLOCK_MM: f64 = 15.0;
const DIM_OFFSET_MM: f64 = 120.0;
const TICK_MM: f64 = 20.0;
const TEXT_MM: f64 = 40.0;

/// A device on the door, measured from the section's left and bottom edge, in mm.
#[derive(Debug, Clone, PartialEq)]
pub struct LineupDoorDevice {
    pub label: Option<String>,
    pub x: f64,
    pub y: f64,
    pub w: f64,
    pub h: f64,
}

/// One section of the lineup, left to right.
#[derive(Debug, Clone, PartialEq)]
pub struct LineupSection {
    pub tag: String,
    pub width: f64,
    pub height: f64,
    pub from_plate: bool,
    pub has_door: bool,
    pub door_devices: Vec<LineupDoorDevice>,
}

fn text(layer: Layer, pos: (f64, f64), height: f64, s: String, h: HAlign, bold: bool) -> Text {
    Text {
        layer,
        pos,
        height,
        rotation_deg: 0.0,
        h,
        v: VAlign::Middle,
        text: s,
        bold,
    }
}

/// The elevation in drawing millimetres: x to the right from the first section's left edge, y
/// DOWN from the top of the tallest section (the page is y-down).
pub fn elevation_marks(sections: &[LineupSection]) -> Marks {
    let tallest = sections.iter().map(|s| s.height).fold(0.0, f64::max);
    let total: f64 = sections.iter().map(|s| s.width).sum();
    let mut m = Marks::default();
    let line = |m: &mut Marks, layer, a, b| m.shapes.push((layer, MarkShape::Line { a, b }));
    let rect = |m: &mut Marks, layer, x: f64, y: f64, w: f64, h: f64| {
        m.shapes.push((
            layer,
            MarkShape::Rect {
                min: (x, y),
                max: (x + w, y + h),
            },
        ))
    };
    let mut x = 0.0;
    for (i, s) in sections.iter().enumerate() {
        // The bottom of every section is on the floor line, y = tallest.
        let top = tallest - s.height;
        rect(&mut m, Layer::Plate, x, top, s.width, s.height);
        if s.has_door {
            let inset = 10.0_f64.min(s.width / 4.0).min(s.height / 4.0);
            rect(
                &mut m,
                Layer::Rails,
                x + inset,
                top + inset,
                s.width - 2.0 * inset,
                s.height - 2.0 * inset,
            );
        }
        for d in &s.door_devices {
            let y = tallest - d.y - d.h;
            rect(&mut m, Layer::Devices, x + d.x, y, d.w, d.h);
            if let Some(l) = &d.label {
                m.texts.push(text(
                    Layer::Text,
                    (x + d.x + d.w / 2.0, y + d.h / 2.0),
                    TEXT_MM * 0.5,
                    l.clone(),
                    HAlign::Center,
                    false,
                ));
            }
        }
        let label = if s.from_plate {
            format!("{} (plate size)", s.tag)
        } else {
            s.tag.clone()
        };
        let mid = top + s.height / 2.0;
        m.texts.push(text(
            Layer::Text,
            (x + s.width / 2.0, mid - TEXT_MM),
            TEXT_MM,
            label,
            HAlign::Center,
            true,
        ));
        m.texts.push(text(
            Layer::Text,
            (x + s.width / 2.0, mid + TEXT_MM),
            TEXT_MM * 0.7,
            format!("{:.0} x {:.0} mm", s.width, s.height),
            HAlign::Center,
            false,
        ));
        dim_h(&mut m, x, x + s.width, tallest + DIM_OFFSET_MM);
        x += s.width;
        if i + 1 < sections.len() {
            line(&mut m, Layer::Margin, (x, 0.0), (x, tallest));
        }
    }
    dim_h(&mut m, 0.0, total, tallest + 2.0 * DIM_OFFSET_MM);
    let dx = -DIM_OFFSET_MM;
    line(&mut m, Layer::Dimensions, (dx, 0.0), (dx, tallest));
    for y in [0.0, tallest] {
        line(
            &mut m,
            Layer::Dimensions,
            (dx - TICK_MM, y),
            (dx + TICK_MM, y),
        );
    }
    let mut t = text(
        Layer::Dimensions,
        (dx - TICK_MM, tallest / 2.0),
        TEXT_MM * 0.8,
        format!("{tallest:.0}"),
        HAlign::Center,
        false,
    );
    t.rotation_deg = -90.0;
    m.texts.push(t);
    m
}

fn dim_h(m: &mut Marks, x0: f64, x1: f64, y: f64) {
    m.shapes.push((
        Layer::Dimensions,
        MarkShape::Line {
            a: (x0, y),
            b: (x1, y),
        },
    ));
    for x in [x0, x1] {
        m.shapes.push((
            Layer::Dimensions,
            MarkShape::Line {
                a: (x, y - TICK_MM),
                b: (x, y + TICK_MM),
            },
        ));
    }
    m.texts.push(text(
        Layer::Dimensions,
        ((x0 + x1) / 2.0, y - TICK_MM * 1.5),
        TEXT_MM * 0.8,
        format!("{:.0}", x1 - x0),
        HAlign::Center,
        false,
    ));
}

fn frame(scale: f64, project: &str, count: usize) -> Marks {
    let (l, t) = (BORDER_MM, BORDER_MM);
    let (r, b) = (PAGE_MM.0 - BORDER_MM, PAGE_MM.1 - BORDER_MM);
    let top = b - TITLE_BLOCK_MM;
    let mut m = Marks::default();
    m.shapes.push((
        Layer::Plate,
        MarkShape::Rect {
            min: (l, t),
            max: (r, b),
        },
    ));
    m.shapes.push((
        Layer::Table,
        MarkShape::Line {
            a: (l, top),
            b: (r, top),
        },
    ));
    let y = top + TITLE_BLOCK_MM / 2.0;
    let cells = [
        (
            l + 3.0,
            format!("Cabinet lineup, front view ({count} sections)"),
            true,
        ),
        (l + 150.0, crate::workpack::clip(project, 105.0, 3.0), false),
        (l + 260.0, format!("Scale {}", scale_text(scale)), false),
        (l + 345.0, "KoperCAD".to_string(), false),
    ];
    for (x, s, bold) in cells {
        m.texts
            .push(text(Layer::Text, (x, y), 3.0, s, HAlign::Left, bold));
    }
    m
}

/// The lineup as a one-sheet PDF. Deterministic: the same sections give the same bytes.
pub fn export_lineup_pdf(sections: &[LineupSection], project_name: &str) -> Vec<u8> {
    let marks = elevation_marks(sections);
    let bounds = marks.bounds();
    let scale = bounds.map_or(1.0, |b| choose_scale(b.w, b.h, DRAWING_AREA_MM));

    let (catalog_id, tree_id, font_id, info_id, page_id, content_id) = (
        Ref::new(1),
        Ref::new(2),
        Ref::new(3),
        Ref::new(4),
        Ref::new(5),
        Ref::new(6),
    );
    let mut next = 7;
    let mut alloc = || {
        let r = Ref::new(next);
        next += 1;
        r
    };
    let mut pdf = Pdf::new();
    pdf.catalog(catalog_id).pages(tree_id);
    pdf.pages(tree_id).kids([page_id]).count(1);
    pdf.type1_font(font_id)
        .base_font(Name(b"Helvetica"))
        .encoding_predefined(Name(b"WinAnsiEncoding"));
    let mut info = pdf.document_info(info_id);
    info.title(TextStr(&format!("{project_name} - cabinet lineup")));
    info.producer(TextStr("KoperCAD"));
    info.finish();

    let mut inter = inter::Inter::new();
    let mut inter_ids: std::collections::BTreeMap<usize, Ref> = std::collections::BTreeMap::new();
    let mut bold_id: Option<Ref> = None;
    let (pw, ph) = (PAGE_MM.0 as f32, PAGE_MM.1 as f32);
    let mut w = PageWriter::new(ph, &mut inter);
    let identity = |p: (f64, f64)| Vec2::new(p.0 as f32, p.1 as f32);
    render(
        &mut w,
        &frame(scale, project_name, sections.len()),
        &identity,
        1.0,
    );
    if let Some(b) = bounds {
        // Centre the drawing, annotation included, in its area.
        let s = 1.0 / scale;
        let ox = BORDER_MM + (DRAWING_AREA_MM.0 - b.w * s) / 2.0 - b.x * s;
        let oy = BORDER_MM + (DRAWING_AREA_MM.1 - b.h * s) / 2.0 - b.y * s;
        let map = move |p: (f64, f64)| Vec2::new((ox + p.0 * s) as f32, (oy + p.1 * s) as f32);
        render(&mut w, &marks, &map, s);
    }
    let mut page = pdf.page(page_id);
    page.parent(tree_id)
        .media_box(Rect::new(0.0, 0.0, pw * PT_PER_MM, ph * PT_PER_MM))
        .contents(content_id);
    let mut resources = page.resources();
    let mut fonts = resources.fonts();
    fonts.pair(Name(font::FONT_NAME), font_id);
    for face in w.inter_faces() {
        let id = *inter_ids.entry(face).or_insert_with(&mut alloc);
        fonts.pair(Name(inter::font_name(face)), id);
    }
    if w.uses_bold() {
        let id = *bold_id.get_or_insert_with(&mut alloc);
        fonts.pair(Name(font::BOLD_NAME), id);
    }
    fonts.finish();
    resources.finish();
    page.finish();
    pdf.stream(content_id, &w.finish());
    for (face, id) in inter_ids {
        inter.write(&mut pdf, face, id, &mut alloc);
    }
    if let Some(id) = bold_id {
        pdf.type1_font(id)
            .base_font(Name(b"Helvetica-Bold"))
            .encoding_predefined(Name(b"WinAnsiEncoding"));
    }
    pdf.finish()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn s(tag: &str, w: f64, h: f64) -> LineupSection {
        LineupSection {
            tag: tag.into(),
            width: w,
            height: h,
            from_plate: false,
            has_door: true,
            door_devices: Vec::new(),
        }
    }

    #[test]
    fn the_marks_have_a_body_per_section_and_a_joint_between() {
        let m = elevation_marks(&[s("+CAB1", 800.0, 2000.0), s("+CAB2", 600.0, 2200.0)]);
        let bodies = m.shapes.iter().filter(|(l, _)| *l == Layer::Plate).count();
        assert_eq!(bodies, 2);
        let joints = m.shapes.iter().filter(|(l, _)| *l == Layer::Margin).count();
        assert_eq!(joints, 1);
    }

    #[test]
    fn a_site_lineup_fits_a_standard_scale_and_the_pdf_is_deterministic() {
        let sections: Vec<_> = (1..=7)
            .map(|i| s(&format!("+CAB{i}"), 800.0, 2000.0))
            .collect();
        let a = export_lineup_pdf(&sections, "Site");
        let b = export_lineup_pdf(&sections, "Site");
        assert!(a.starts_with(b"%PDF"));
        assert_eq!(a, b);
    }
}
