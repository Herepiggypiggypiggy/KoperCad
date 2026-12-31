//! The layout of the site as a drawing, to open in other CAD programs (DXF) or a browser (SVG).

use novo_interop::dxf::{
    Drawing, Entity, EntityKind, HAlign, Layer, Point, TextAlign, VAlign, write_dxf,
};
use novo_site::model::{InstanceId, LinkKind, Site};
use novo_site::plan::PlanData;

use super::logic;

/// Layers with their AutoCAD colour index and the SVG colour.
const LAYERS: [(&str, u16, &str); 9] = [
    ("AREAS", 8, "#888888"),
    ("MACHINES", 7, "#111111"),
    ("LABELS", 7, "#111111"),
    ("TRAYS", 9, "#bbbbbb"),
    ("POWER", 1, "#c0392b"),
    ("CONTROL", 5, "#2456a6"),
    ("SAFETY", 2, "#b7950b"),
    ("BUS", 6, "#7d3c98"),
    ("PROCESS", 3, "#1e8449"),
];

fn layer_of(kind: LinkKind) -> &'static str {
    match kind {
        LinkKind::Power => "POWER",
        LinkKind::Signal => "CONTROL",
        LinkKind::Interlock | LinkKind::Safety => "SAFETY",
        LinkKind::Bus => "BUS",
        LinkKind::Process => "PROCESS",
    }
}

/// A point of the plan in the drawing, whose y axis points up.
fn at(x: f64, y: f64) -> Point {
    Point::new(x, -y)
}

fn outline(d: &mut Drawing, layer: &str, x: f64, y: f64, w: f64, h: f64) {
    d.entities.push(Entity::new(
        layer,
        EntityKind::Polyline {
            points: vec![at(x, y), at(x + w, y), at(x + w, y + h), at(x, y + h)],
            closed: true,
        },
    ));
}

fn text(d: &mut Drawing, x: f64, y: f64, height: f64, h: HAlign, s: String) {
    d.entities.push(Entity::new(
        "LABELS",
        EntityKind::Text {
            pos: at(x, y),
            height,
            rotation_deg: 0.0,
            text: s,
            align: TextAlign {
                h,
                v: VAlign::Baseline,
            },
        },
    ));
}

/// The plan of the site: areas, machines with their tags, trays and links.
pub(super) fn layout(site: &Site, plan: &PlanData) -> Drawing {
    let mut d = Drawing::default();
    for (name, colour, _) in LAYERS {
        d.layers.push(Layer::new(name, colour));
    }
    for a in site.areas.values() {
        let Some(r) = a.outline else { continue };
        outline(&mut d, "AREAS", r.x, r.y, r.w, r.h);
        text(
            &mut d,
            r.x + 150.0,
            r.y + 450.0,
            300.0,
            HAlign::Left,
            format!("+{} {}", a.code, a.name),
        );
    }
    for i in site.instances.values() {
        let r = i.footprint();
        let (x, y, w, h) = (r.x, r.y, r.w, r.h);
        outline(&mut d, "MACHINES", x, y, w, h);
        text(
            &mut d,
            x + w / 2.0,
            y + h + 250.0,
            180.0,
            HAlign::Center,
            format!("{} {}", i.tag_prefix, i.name),
        );
    }
    for tray in plan.trays.values() {
        d.entities.push(Entity::new(
            "TRAYS",
            EntityKind::Polyline {
                points: tray.points.iter().map(|&(x, y)| at(x, y)).collect(),
                closed: false,
            },
        ));
    }
    let spot = |id: InstanceId, port: &str| {
        site.instances.get(&id).and_then(|i| {
            logic::port_spots(i)
                .into_iter()
                .find(|(name, _, _)| name == port)
                .map(|(_, _, p)| (p.0, p.1))
        })
    };
    for l in site.links.values() {
        let (Some(a), Some(b)) = (
            spot(l.from.instance, &l.from.port),
            spot(l.to.instance, &l.to.port),
        ) else {
            continue;
        };
        d.entities.push(Entity::new(
            layer_of(l.kind),
            EntityKind::Polyline {
                points: vec![at(a.0, a.1), at(b.0, a.1), at(b.0, b.1)],
                closed: false,
            },
        ));
    }
    if let Some(((x0, _), (_, y1))) = extents(&d) {
        text(
            &mut d,
            x0,
            -y1 - 500.0,
            350.0,
            HAlign::Left,
            format!("{}: layout, dimensions in millimetres", site.name),
        );
    }
    d
}

/// Lowest and highest corner of the drawing, in drawing coordinates.
fn extents(d: &Drawing) -> Option<((f64, f64), (f64, f64))> {
    let mut out: Option<((f64, f64), (f64, f64))> = None;
    for e in &d.entities {
        let points: Vec<Point> = match &e.kind {
            EntityKind::Polyline { points, .. } => points.clone(),
            EntityKind::Line { a, b } => vec![*a, *b],
            EntityKind::Text { pos, .. } => vec![*pos],
            _ => Vec::new(),
        };
        for p in points {
            let b = out.get_or_insert(((p.x, p.y), (p.x, p.y)));
            b.0 = (b.0.0.min(p.x), b.0.1.min(p.y));
            b.1 = (b.1.0.max(p.x), b.1.1.max(p.y));
        }
    }
    out
}

pub(super) fn dxf(site: &Site, plan: &PlanData) -> String {
    write_dxf(&layout(site, plan))
}

/// The same drawing as SVG, with the layers as groups.
pub(super) fn svg(site: &Site, plan: &PlanData) -> String {
    let d = layout(site, plan);
    let ((x0, y0), (x1, y1)) = extents(&d).unwrap_or(((0.0, 0.0), (1000.0, 1000.0)));
    let pad = 1500.0;
    let (w, h) = (x1 - x0 + 2.0 * pad, y1 - y0 + 2.0 * pad);
    let esc = |s: &str| {
        s.replace('&', "&amp;")
            .replace('<', "&lt;")
            .replace('>', "&gt;")
    };
    let mut out = format!(
        "<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"{:.0} {:.0} {w:.0} {h:.0}\" \
         width=\"1600\" font-family=\"sans-serif\">\n<rect x=\"{:.0}\" y=\"{:.0}\" \
         width=\"{w:.0}\" height=\"{h:.0}\" fill=\"white\"/>\n",
        x0 - pad,
        -y1 - pad,
        x0 - pad,
        -y1 - pad
    );
    for (name, _, colour) in LAYERS {
        out.push_str(&format!("<g id=\"{name}\">\n"));
        for e in d.entities.iter().filter(|e| e.layer == name) {
            match &e.kind {
                EntityKind::Polyline { points, closed } => {
                    let pts: Vec<String> = points
                        .iter()
                        .map(|p| format!("{:.0},{:.0}", p.x, -p.y))
                        .collect();
                    let tag = if *closed { "polygon" } else { "polyline" };
                    let width = if name == "TRAYS" { 120 } else { 30 };
                    out.push_str(&format!(
                        "<{tag} points=\"{}\" fill=\"none\" stroke=\"{colour}\" \
                         stroke-width=\"{width}\"/>\n",
                        pts.join(" ")
                    ));
                }
                EntityKind::Text {
                    pos,
                    height,
                    text,
                    align,
                    ..
                } => {
                    let anchor = if align.h == HAlign::Center {
                        "middle"
                    } else {
                        "start"
                    };
                    out.push_str(&format!(
                        "<text x=\"{:.0}\" y=\"{:.0}\" font-size=\"{height:.0}\" \
                         text-anchor=\"{anchor}\" fill=\"{colour}\">{}</text>\n",
                        pos.x,
                        -pos.y,
                        esc(text)
                    ));
                }
                _ => {}
            }
        }
        out.push_str("</g>\n");
    }
    out.push_str("</svg>\n");
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_drawing_has_every_machine_and_reads_back() {
        let mut site = Site::new("Plan <1>");
        let palette = logic::palette(None).0;
        let template = super::super::template::TEMPLATES
            .iter()
            .find(|t| t.name == "Recycling plant")
            .expect("template");
        super::super::template::apply(&mut site, template, &palette).expect("apply");
        let plan = super::super::example::routes(&site);
        let d = layout(&site, &plan);
        let outlines = d.entities.iter().filter(|e| e.layer == "MACHINES").count();
        assert_eq!(outlines, site.instances.len());
        let back = novo_interop::dxf::read_dxf(dxf(&site, &plan).as_bytes()).expect("reads");
        assert_eq!(back.drawing.entities.len(), d.entities.len());
        let picture = svg(&site, &plan);
        assert!(picture.contains("Plan &lt;1&gt;") && picture.contains("id=\"POWER\""));
    }
}
