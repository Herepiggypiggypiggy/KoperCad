//! The EMC view on the Cabinet's 2D mounting plate: the same picture as the
//! 3D view (`emc::view`), drawn flat over the plate. Wires in their class
//! colour, keep-clear bands, an exposure map, numbered hot spots.

use eframe::egui;
use novo_canvas::Viewport;
use novo_view3d::emc::{self, Class, EmcLayers, Picture, field};

use crate::app::emc::view::style;

/// Length of one dash of a bonding outline, screen points.
const DASH_PX: f32 = 9.0;

fn shield_word(end: emc::ShieldEnd) -> String {
    match end {
        emc::ShieldEnd::Full => "screen connected all round".to_owned(),
        emc::ShieldEnd::Pigtail(mm) => format!("screen on a pigtail of {mm:.0} mm"),
        emc::ShieldEnd::Open => "screen not connected".to_owned(),
    }
}

fn bond_word(q: emc::Quality) -> &'static str {
    match q {
        emc::Quality::Good => "bonded",
        emc::Quality::Weak => "weak bond: see the Plate bonding hot spot",
        emc::Quality::Bad => "no good bond",
    }
}

fn color(c: [u8; 3], a: u8) -> egui::Color32 {
    novo_theme::data::rgba([c[0], c[1], c[2]], a)
}

/// Ring places closer than this, in screen points, are one place.
const SAME_PLACE: f32 = 4.0;

/// One tooltip for each place with screen-end rings: rings closer than a few
/// points are one place, and each different line is said once.
fn ring_tips(
    shields: &[emc::Shield],
    to_screen: impl Fn(f32, f32) -> egui::Pos2,
) -> Vec<(egui::Pos2, String)> {
    let mut tips: Vec<(egui::Pos2, Vec<String>)> = Vec::new();
    for sh in shields {
        let at = to_screen(sh.at[0], sh.at[1]);
        let line = format!("{}: {}", sh.label, shield_word(sh.end));
        match tips.iter_mut().find(|(p, _)| p.distance(at) < SAME_PLACE) {
            Some((_, lines)) if !lines.contains(&line) => lines.push(line),
            Some(_) => {}
            None => tips.push((at, vec![line])),
        }
    }
    tips.into_iter()
        .map(|(at, lines)| (at, lines.join("\n")))
        .collect()
}

/// Where each screen-end ring of radius `r` is drawn: on its place when nothing else is there,
/// else the nearest spot that covers no other ring and none of the `taken` names.
fn spread_rings(
    places: &[egui::Pos2],
    r: f32,
    bounds: egui::Rect,
    taken: &[egui::Rect],
) -> Vec<egui::Pos2> {
    let mut drawn: Vec<egui::Rect> = taken.to_vec();
    let size = egui::Vec2::splat(2.0 * r);
    places
        .iter()
        .map(|&p| {
            let chip = place_badges(&[(p, size)], bounds, &drawn)[0];
            drawn.push(chip);
            chip.center()
        })
        .collect()
}

/// A free place for each badge (point, size), in order: on its point, else the
/// nearest spot around it that covers no other badge and no other point.
fn place_badges(
    wanted: &[(egui::Pos2, egui::Vec2)],
    bounds: egui::Rect,
    taken: &[egui::Rect],
) -> Vec<egui::Rect> {
    /// How many badge widths and heights away a badge may go.
    const RINGS: i32 = 12;
    let mut placed: Vec<egui::Rect> = Vec::with_capacity(wanted.len());
    for (i, &(p, size)) in wanted.iter().enumerate() {
        let step = size + egui::Vec2::splat(3.0);
        let free = |chip: egui::Rect| {
            let near = chip.expand(2.0);
            bounds.contains_rect(chip)
                && !placed.iter().chain(taken).any(|o| near.intersects(*o))
                && !wanted
                    .iter()
                    .enumerate()
                    .any(|(j, (a, _))| j != i && near.contains(*a))
        };
        let home = egui::Rect::from_center_size(p, size);
        let chip = (0..=RINGS)
            .find_map(|ring| {
                let mut around: Vec<egui::Vec2> = (-ring..=ring)
                    .flat_map(|x| (-ring..=ring).map(move |y| (x, y)))
                    .filter(|(x, y)| x.abs().max(y.abs()) == ring)
                    .map(|(x, y)| egui::vec2(x as f32 * step.x, y as f32 * step.y))
                    .collect();
                around.sort_by(|a, b| a.length_sq().total_cmp(&b.length_sq()));
                around
                    .into_iter()
                    .map(|d| home.translate(d))
                    .find(|c| free(*c))
            })
            .unwrap_or(home);
        placed.push(chip);
    }
    placed
}

/// Side of one cell of the keep-clear bands, screen points.
const BAND_CELL_PX: f32 = 4.0;
/// Opacity of a band from its outer third to its middle, and of its outline.
const BAND_ALPHA: [u8; 4] = [14, 26, 40, 130];
/// The strength that stands for a cell on the outline of the bands.
const OUTLINE: u8 = 4;

/// The keep-clear bands of every noisy run as one layer: a place inside several
/// bands is as strong as inside the nearest one, so many runs never add up to a
/// solid colour that hides the devices.
struct Bands {
    area: egui::Rect,
    cell: f32,
    nx: usize,
    /// Strength (0 none, 3 strongest) and colour of each cell, row by row.
    cells: Vec<(u8, [u8; 3])>,
}

impl Bands {
    fn new(area: egui::Rect, cell: f32) -> Self {
        let nx = (area.width() / cell).ceil().max(0.0) as usize;
        let ny = (area.height() / cell).ceil().max(0.0) as usize;
        Self {
            area,
            cell,
            nx,
            cells: vec![(0, [0; 3]); nx * ny],
        }
    }

    /// The band `reach` wide on either side of the segment `a` to `b`.
    fn add(&mut self, a: egui::Pos2, b: egui::Pos2, reach: f32, colour: [u8; 3]) {
        if self.cells.is_empty() || reach <= 0.0 {
            return;
        }
        let ny = self.cells.len() / self.nx;
        let around = egui::Rect::from_two_pos(a, b).expand(reach);
        let index = |v: f32, n: usize| ((v / self.cell).floor().max(0.0) as usize).min(n);
        let along = b - a;
        for j in index(around.min.y - self.area.min.y, ny)
            ..index(around.max.y - self.area.min.y + self.cell, ny)
        {
            for i in index(around.min.x - self.area.min.x, self.nx)
                ..index(around.max.x - self.area.min.x + self.cell, self.nx)
            {
                let at = self.area.min
                    + egui::vec2((i as f32 + 0.5) * self.cell, (j as f32 + 0.5) * self.cell);
                let t = if along.length_sq() > 0.0 {
                    ((at - a).dot(along) / along.length_sq()).clamp(0.0, 1.0)
                } else {
                    0.0
                };
                let d = at.distance(a + along * t);
                if d > reach {
                    continue;
                }
                let strength = if d <= reach / 3.0 {
                    3
                } else if d <= reach * 2.0 / 3.0 {
                    2
                } else {
                    1
                };
                let cell = &mut self.cells[j * self.nx + i];
                if strength > cell.0 {
                    *cell = (strength, colour);
                }
            }
        }
    }

    /// Cell `i`, `j` as it is painted: a cell of a band with a neighbour
    /// outside every band is part of the outline.
    fn shown(&self, i: usize, j: usize) -> (u8, [u8; 3]) {
        let ny = self.cells.len() / self.nx;
        let here = self.cells[j * self.nx + i];
        let outside = |i: usize, j: usize| self.cells[j * self.nx + i].0 == 0;
        let edge = here.0 > 0
            && ((i > 0 && outside(i - 1, j))
                || (i + 1 < self.nx && outside(i + 1, j))
                || (j > 0 && outside(i, j - 1))
                || (j + 1 < ny && outside(i, j + 1)));
        if edge { (OUTLINE, here.1) } else { here }
    }

    /// One rectangle for each stretch of equal cells in a row.
    fn mesh(&self) -> egui::Mesh {
        let mut mesh = egui::Mesh::default();
        let ny = self.cells.len().checked_div(self.nx).unwrap_or(0);
        for j in 0..ny {
            let mut i = 0;
            while i < self.nx {
                let here = self.shown(i, j);
                let mut end = i + 1;
                while end < self.nx && self.shown(end, j) == here {
                    end += 1;
                }
                if here.0 > 0 {
                    let min = self.area.min + egui::vec2(i as f32, j as f32) * self.cell;
                    let max = self.area.min + egui::vec2(end as f32, (j + 1) as f32) * self.cell;
                    mesh.add_colored_rect(
                        egui::Rect::from_min_max(min, max.min(self.area.max)),
                        color(here.1, BAND_ALPHA[usize::from(here.0) - 1]),
                    );
                }
                i = end;
            }
        }
        mesh
    }
}

/// What the plate view draws.
pub(in crate::app) struct Shown<'a> {
    pub(in crate::app) pic: &'a Picture,
    /// The exposure map of `pic`.
    pub(in crate::app) field: Option<&'a emc::Field>,
    pub(in crate::app) layers: &'a EmcLayers,
    pub(in crate::app) selected: Option<u32>,
    /// The placed devices, so their outlines and names stay readable under the layers.
    pub(in crate::app) devices: &'a [Device],
}

/// One placed device as the overlay keeps it readable: its footprint on screen and its name.
pub(in crate::app) struct Device {
    pub(in crate::app) footprint: egui::Rect,
    /// The name's point, anchor (as fractions), text and size.
    pub(in crate::app) names: Vec<(egui::Pos2, egui::Vec2, String, f32)>,
}

/// Screen area, square points, that one hot spot badge needs around it.
const ROOM_PER_BADGE: f32 = 8000.0;

/// A small plate has room for fewer badges than the cap; zooming in brings the rest. The list is
/// worst first, and the picked one is kept even when it is not among the worst.
fn thin_to_plate<T>(spots: &mut Vec<T>, plate_area: f32, picked: impl Fn(&T) -> bool) {
    let room = ((plate_area / ROOM_PER_BADGE) as usize).max(12);
    if let Some(on) = spots.iter().position(&picked)
        && on >= room
    {
        spots.swap(room - 1, on);
    }
    spots.truncate(room);
}

/// Paints the picture over the plate. `rect` is the canvas widget's screen
/// rectangle. Returns the hot spot whose badge was clicked; `on_mark` is set
/// when the pointer is on a ring, badge or bond, so the device under it
/// keeps its own tooltip to itself.
pub(in crate::app) fn draw(
    ui: &egui::Ui,
    rect: egui::Rect,
    view: &Viewport,
    shown: &Shown,
    dark: bool,
    on_mark: &mut bool,
) -> Option<u32> {
    let Shown {
        pic,
        field,
        layers,
        selected,
        devices,
    } = *shown;
    let st = style(dark);
    let pal = crate::theme::ui_palette();
    let painter = ui.painter_at(rect);
    let to_screen = |x: f32, y: f32| {
        let s = view.world_to_screen(novo_canvas::vec2(x, y));
        egui::pos2(rect.min.x + s.x, rect.min.y + s.y)
    };
    let px_per_mm = (to_screen(1.0, 0.0).x - to_screen(0.0, 0.0).x).abs();
    // Maps, glows and bands end at the plate edge: they never run over the
    // tool column or the canvas around the plate.
    let plate_rect =
        egui::Rect::from_two_pos(to_screen(0.0, 0.0), to_screen(pic.plate[0], pic.plate[1]))
            .intersect(rect);
    let bands = ui.painter_at(plate_rect);

    if layers.risk
        && let Some(f) = field
    {
        for j in 0..f.ny {
            for i in 0..f.nx {
                let v = f.values[j * f.nx + i];
                let a = (((v - 0.04) / 0.5).clamp(0.0, 1.0) * 150.0).round() as u8;
                if a == 0 {
                    continue;
                }
                let (x, y) = (
                    f.origin[0] + i as f32 * f.cell,
                    f.origin[1] + j as f32 * f.cell,
                );
                let cell =
                    egui::Rect::from_two_pos(to_screen(x, y), to_screen(x + f.cell, y + f.cell));
                bands.rect_filled(cell, 0.0, color(st.risk(v), a));
            }
        }
    }
    if layers.sources {
        for n in pic.nodes.iter().filter(|n| n.role == emc::Role::Source) {
            let c = n.centre();
            let reach = field::reach_mm(n.level) * 1.6;
            let colour = st.colour(Class::Motor);
            for k in 1..=3u8 {
                let r = reach * f32::from(k) / 3.0 * px_per_mm;
                bands.circle_filled(to_screen(c[0], c[1]), r, color(colour, 5 + 4 * (4 - k)));
            }
        }
    }
    if layers.halos {
        let mut grid = Bands::new(plate_rect, BAND_CELL_PX);
        for r in pic.runs.iter().filter(|r| r.halo_mm > 0.0) {
            let c = st.colour(r.class);
            for seg in r.path.windows(2) {
                grid.add(
                    to_screen(seg[0][0], seg[0][1]),
                    to_screen(seg[1][0], seg[1][1]),
                    r.halo_mm * px_per_mm,
                    c,
                );
            }
        }
        bands.add(egui::Shape::mesh(grid.mesh()));
    }
    // The picked hot spot's wires get a wide accent line under them.
    if let Some(h) = selected.and_then(|id| pic.hotspot(id)) {
        for r in pic.runs.iter().filter(|r| h.runs.contains(&r.id)) {
            painter.add(egui::Shape::line(
                r.path.iter().map(|p| to_screen(p[0], p[1])).collect(),
                egui::Stroke::new(8.0, pal.accent),
            ));
        }
    }
    if layers.classes {
        for r in &pic.runs {
            let pts: Vec<egui::Pos2> = r.path.iter().map(|p| to_screen(p[0], p[1])).collect();
            let c = st.colour(r.class);
            painter.add(egui::Shape::line(
                pts.clone(),
                egui::Stroke::new(2.5, color(c, 255)),
            ));
            if r.shielded {
                painter.add(egui::Shape::line(pts, egui::Stroke::new(1.0, pal.panel)));
            }
        }
    }
    if layers.loops {
        for l in &pic.loops {
            let pts: Vec<egui::Pos2> = l.outline.iter().map(|p| to_screen(p[0], p[1])).collect();
            painter.add(egui::Shape::convex_polygon(
                pts,
                color(st.risk(l.risk), 50),
                egui::Stroke::new(1.0, color(st.risk(l.risk), 200)),
            ));
        }
    }
    if layers.bonding {
        for b in &pic.bonds {
            let pts: Vec<egui::Pos2> = b.path.iter().map(|p| to_screen(p[0], p[1])).collect();
            let mut k = 0usize;
            for seg in pts.windows(2) {
                let (a, z) = (seg[0], seg[1]);
                let len = a.distance(z);
                let mut at = 0.0;
                while at < len {
                    let end = (at + DASH_PX).min(len);
                    let colour = if k.is_multiple_of(2) {
                        st.earth.0
                    } else {
                        st.earth.1
                    };
                    painter.line_segment(
                        [a + (z - a) * (at / len), a + (z - a) * (end / len)],
                        egui::Stroke::new(3.0, color(colour, 255)),
                    );
                    at = end;
                    k += 1;
                }
            }
            if b.quality != emc::Quality::Good
                && let Some(mid) = pts.get(pts.len() / 2)
            {
                let risk = if b.quality == emc::Quality::Bad {
                    0.95
                } else {
                    0.7
                };
                painter.circle_filled(*mid, 9.0, color(st.risk(risk), 170));
                let spot = egui::Rect::from_center_size(*mid, egui::vec2(18.0, 18.0));
                let tip = ui.interact(
                    spot,
                    egui::Id::new(("emc_plate_bond", &b.label)),
                    egui::Sense::hover(),
                );
                *on_mark |= tip.hovered();
                tip.on_hover_text(format!("{}: {}", b.label, bond_word(b.quality)));
            }
        }
    }
    // The names go on again over the bands and rings, so no layer washes one out.
    let paint_names = |painter: &egui::Painter| -> Vec<egui::Rect> {
        for d in devices {
            painter.rect_stroke(
                d.footprint,
                2.0,
                egui::Stroke::new(1.0, pal.text_secondary),
                egui::StrokeKind::Inside,
            );
        }
        devices
            .iter()
            .flat_map(|d| &d.names)
            .map(|(at, anchor, text, size)| {
                crate::app::live::cabinet::paint_tag(painter, *at, *anchor, text, *size)
            })
            .collect()
    };
    if layers.shields {
        let r = (12.0 * px_per_mm).clamp(5.0, 14.0);
        // Rings that lie on one another share one tooltip, with a line each.
        let tips = ring_tips(&pic.shields, to_screen);
        // Places close together (the screens on a terminal strip) get rings side by side, clear
        // of the names, each with a line back to its place (PC2-280).
        let places: Vec<egui::Pos2> = tips.iter().map(|(at, _)| *at).collect();
        let names = paint_names(&painter.with_clip_rect(egui::Rect::NOTHING));
        let ringed = spread_rings(&places, r, rect, &names);
        for (from, to) in places.iter().zip(&ringed) {
            if from.distance(*to) > 1.0 {
                painter.line_segment(
                    [*from, *to],
                    egui::Stroke::new(3.0, egui::Color32::from_black_alpha(170)),
                );
                painter.line_segment([*from, *to], egui::Stroke::new(1.0, pal.text_secondary));
                painter.circle_filled(*from, 2.0, pal.text_secondary);
            }
        }
        for (i, ((_, text), &at)) in tips.into_iter().zip(&ringed).enumerate() {
            let tip = ui.interact(
                egui::Rect::from_center_size(at, egui::Vec2::splat(2.0 * r)),
                egui::Id::new(("emc_plate_shield", i)),
                egui::Sense::hover(),
            );
            *on_mark |= tip.hovered();
            tip.on_hover_text(text);
        }
        for sh in &pic.shields {
            let place = to_screen(sh.at[0], sh.at[1]);
            let at = places
                .iter()
                .position(|p| p.distance(place) < SAME_PLACE)
                .map_or(place, |i| ringed[i]);
            // A dark backing stroke keeps the pale end of the risk ramp readable on both looks.
            let halo = egui::Color32::from_black_alpha(170);
            let ring = |c: [u8; 3]| {
                painter.circle_stroke(at, r, egui::Stroke::new(4.5, halo));
                painter.circle_stroke(at, r, egui::Stroke::new(2.0, color(c, 255)));
            };
            match sh.end {
                emc::ShieldEnd::Full => ring(st.good),
                emc::ShieldEnd::Pigtail(mm) => {
                    let c = st.risk((0.55 + mm / 150.0).min(1.0));
                    ring(c);
                    let tail = [
                        at + egui::vec2(0.0, r),
                        at + egui::vec2(0.0, r + (mm * px_per_mm).clamp(4.0, 30.0)),
                    ];
                    painter.line_segment(tail, egui::Stroke::new(4.0, halo));
                    painter.line_segment(tail, egui::Stroke::new(1.5, color(c, 255)));
                }
                emc::ShieldEnd::Open => {
                    let c = st.risk(0.95);
                    ring(c);
                    let bar = [at - egui::vec2(r, r) * 0.7, at + egui::vec2(r, r) * 0.7];
                    painter.line_segment(bar, egui::Stroke::new(4.5, halo));
                    painter.line_segment(bar, egui::Stroke::new(2.0, color(c, 255)));
                }
            }
        }
    }
    let mut picked = None;
    // With the Hot spots layer off, the one picked from the list is still marked.
    let show_badges = layers.spots || selected.is_some();
    if !show_badges {
        paint_names(&painter);
    }
    if show_badges {
        let font = egui::FontId::proportional(12.0);
        // Only what is on screen, and only the worst of it (see `MAX_BADGES`).
        let mut spots: Vec<_> = pic
            .hotspots
            .iter()
            .filter(|h| layers.spots || selected == Some(h.id))
            .filter(|h| rect.contains(to_screen(h.at[0], h.at[1])))
            .collect();
        let total = crate::app::emc::view::worst_in_view(
            &mut spots,
            |h| h.risk,
            |h| selected == Some(h.id),
        );
        // The worst are placed first, so they stay nearest their points.
        spots.sort_by(|a, b| b.risk.total_cmp(&a.risk).then(a.id.cmp(&b.id)));
        thin_to_plate(&mut spots, plate_rect.area(), |h| selected == Some(h.id));
        if layers.spots {
            crate::app::emc::view::badge_note(ui, rect, spots.len(), total);
        }
        let badges: Vec<_> = spots
            .iter()
            .map(|h| {
                let fill = st.risk(0.55 + 0.45 * h.risk);
                let galley = painter.layout_no_wrap(
                    emc::label(h),
                    font.clone(),
                    crate::app::emc::view::text_on(fill),
                );
                (*h, fill, galley)
            })
            .collect();
        let wanted: Vec<(egui::Pos2, egui::Vec2)> = badges
            .iter()
            .map(|(h, _, g)| {
                (
                    to_screen(h.at[0], h.at[1]),
                    g.size() + egui::vec2(12.0, 6.0),
                )
            })
            .collect();
        // Where the names will be, so no badge lands on one (measured on a painter that
        // draws nothing).
        let taken = paint_names(&painter.with_clip_rect(egui::Rect::NOTHING));
        let chips = place_badges(&wanted, rect, &taken);
        // Every stalk and ring first and every badge after them, so no line runs
        // through a number.
        for (((h, fill, _), (p, _)), chip) in badges.iter().zip(&wanted).zip(&chips) {
            if !chip.contains(*p) {
                painter.line_segment(
                    [*p, chip.clamp(*p)],
                    egui::Stroke::new(1.5, color(*fill, 230)),
                );
            }
            painter.circle_stroke(
                *p,
                // A ring marks the point; the badge carries the number. A
                // ring sized by risk would overlap its neighbours' rings.
                6.0 + 5.0 * h.risk,
                egui::Stroke::new(1.5, color(*fill, 220)),
            );
        }
        paint_names(&painter);
        for ((h, fill, galley), chip) in badges.into_iter().zip(chips) {
            let on = selected == Some(h.id);
            if on {
                // A ring round the picked spot, to find it on the plate.
                painter.circle_stroke(
                    chip.center(),
                    chip.width().max(chip.height()) * 0.5 + 9.0,
                    egui::Stroke::new(3.0, pal.accent),
                );
            }
            painter.rect(
                chip,
                chip.height() * 0.5,
                color(fill, 255),
                egui::Stroke::new(
                    if on { 2.5 } else { 1.5 },
                    if on { pal.accent } else { pal.panel },
                ),
                egui::StrokeKind::Outside,
            );
            painter.galley(
                chip.min + egui::vec2(6.0, 3.0),
                galley,
                crate::app::emc::view::text_on(fill),
            );
            let r = ui.interact(
                chip,
                egui::Id::new(("emc_plate_badge", h.id)),
                egui::Sense::click(),
            );
            if r.clicked() {
                picked = Some(h.id);
            }
            *on_mark |= r.hovered();
            r.on_hover_text(format!("{}: {}", emc::label(h), h.title));
        }
    }
    picked
}

#[cfg(test)]
mod tests {
    use super::{BAND_ALPHA, Bands, ROOM_PER_BADGE, place_badges, thin_to_plate};
    use crate::actions::Action;
    use crate::app::gate1_tests::Drive;
    use eframe::egui::{Rect, pos2, vec2};

    #[test]
    fn a_small_plate_keeps_the_worst_badges_and_the_picked_one() {
        let mut spots: Vec<u32> = (0..60).collect();
        thin_to_plate(&mut spots, 25.0 * ROOM_PER_BADGE, |_| false);
        assert_eq!(spots, (0..25).collect::<Vec<_>>());
        let mut spots: Vec<u32> = (0..60).collect();
        thin_to_plate(&mut spots, ROOM_PER_BADGE, |&h| h == 40);
        assert_eq!(spots.len(), 12, "never fewer than twelve");
        assert_eq!(spots[11], 40);
        let mut spots: Vec<u32> = (0..5).collect();
        thin_to_plate(&mut spots, ROOM_PER_BADGE, |&h| h == 4);
        assert_eq!(spots, (0..5).collect::<Vec<_>>());
    }

    #[test]
    fn a_badge_never_lands_on_a_device_name() {
        let bounds = Rect::from_min_size(pos2(0.0, 0.0), vec2(600.0, 600.0));
        let name = Rect::from_center_size(pos2(300.0, 300.0), vec2(30.0, 14.0));
        let wanted: Vec<_> = (0..6)
            .map(|i| (pos2(300.0, 300.0 + 3.0 * i as f32), vec2(34.0, 20.0)))
            .collect();
        for (i, chip) in place_badges(&wanted, bounds, &[name]).iter().enumerate() {
            assert!(!chip.intersects(name), "{i} covers the name");
        }
    }

    #[test]
    fn badges_on_a_crowded_spot_never_cover_each_other_or_another_point() {
        let bounds = Rect::from_min_size(pos2(0.0, 0.0), vec2(600.0, 600.0));
        // A column of points closer together than a badge is high, as along a duct.
        let wanted: Vec<_> = (0..40)
            .map(|i| (pos2(300.0, 100.0 + 9.0 * i as f32), vec2(34.0, 20.0)))
            .collect();
        let chips = place_badges(&wanted, bounds, &[]);
        for (i, a) in chips.iter().enumerate() {
            assert!(bounds.contains_rect(*a), "{i} is off the canvas");
            for (j, b) in chips.iter().enumerate().skip(i + 1) {
                assert!(!a.intersects(*b), "{i} covers {j}");
            }
            for (j, (p, _)) in wanted.iter().enumerate() {
                assert!(i == j || !a.contains(*p), "{i} covers the point of {j}");
            }
        }
    }

    #[test]
    fn keep_clear_bands_on_top_of_each_other_get_no_stronger() {
        let area = Rect::from_min_size(pos2(0.0, 0.0), vec2(200.0, 100.0));
        let strongest = |runs: usize| {
            let mut bands = Bands::new(area, 4.0);
            for k in 0..runs {
                let y = 50.0 + k as f32;
                bands.add(pos2(0.0, y), pos2(200.0, y), 30.0, [255, 128, 0]);
            }
            let mesh = bands.mesh();
            assert!(!mesh.vertices.is_empty());
            mesh.vertices.iter().map(|v| v.color.a()).max().unwrap()
        };
        assert_eq!(strongest(12), strongest(1));
        assert_eq!(strongest(1), BAND_ALPHA[3], "the outline");
    }

    #[test]
    fn the_cabinet_shows_the_emc_picture_of_the_example() {
        let dir = tempfile::tempdir().unwrap();
        let mut d = Drive::new(&dir.path().join("untitled"));
        let ctx = d.ctx.clone();
        d.app.run(&ctx, Action::OpenEmcExample);
        d.frame();
        d.app
            .switch_workspace(crate::app::workspace::Workspace::Cabinet);
        d.frame();
        d.app.cabinet.emc.on = true;
        d.frame();
        d.frame();
        let pic = d.app.cabinet.emc.picture().expect("a picture of the plate");
        assert!(!pic.runs.is_empty(), "wires are classed");
        assert!(!pic.nodes.is_empty(), "devices have roles");
        assert_eq!(
            pic.provenance,
            novo_view3d::emc::Provenance::Engine,
            "the rule engine's classes, not the interim guesses"
        );
    }

    #[test]
    fn wires_with_no_duct_route_are_counted_and_not_drawn() {
        use crate::app::cabinet::routes::RouteLine;
        use crate::app::emc::view::EmcState;

        let dir = tempfile::tempdir().unwrap();
        let mut d = Drive::new(&dir.path().join("untitled"));
        let ctx = d.ctx.clone();
        d.app.run(&ctx, Action::NewProject);
        d.frame();
        crate::app::route_all_tests::wired_cabinet(&mut d);
        let project = d.app.backend.document().unwrap().project();
        let id = project.structures().find(|s| s.enclosure).unwrap().id;
        let mut emc = EmcState::default();
        emc.sync_plate(project, id, || {
            vec![RouteLine {
                wire: 1,
                points: vec![(60.0, 60.0), (60.0, 250.0)],
                lane_points: vec![(60.0, 60.0), (60.0, 250.0)],
                free_air: true,
                length_mm: 190.0,
                conductor: novo_routing::look::Conductor::Signal,
                basis: novo_routing::look::Basis::None,
                width_mm: None,
                number: String::new(),
                section_mm2: None,
                section_estimated: false,
            }]
        });
        assert_eq!(emc.left_out, 1);
        let pic = emc.picture().expect("a picture of the plate");
        assert!(pic.runs.is_empty(), "no run is drawn for it");
    }

    /// The lesson on previewing a fix points at the window's first repair that
    /// the plate can draw, its card's "On the plate" button, and the banner.
    #[test]
    fn the_emc_check_window_and_the_banner_register_their_lesson_anchors() {
        let dir = tempfile::tempdir().unwrap();
        let mut d = Drive::new(&dir.path().join("untitled"));
        let path = dir.path().join("shields.novo");
        std::fs::copy(
            std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
                .join("../../qa/fixtures/emc-cabinet-shields.novo"),
            &path,
        )
        .unwrap();
        d.app.open_path_as(&path, false);
        d.frame();
        d.app.emc.open = true;
        // As a lesson step does: scroll the repair into view.
        d.app.emc.reveal = Some("emc.check.preview");
        d.frame();
        d.frame();
        d.frame();
        // The scroll to the repair takes a few frames.
        for _ in 0..40 {
            d.frame();
        }
        let rect = d
            .app
            .learn_drawn("emc.check.preview")
            .expect("a repair the plate can draw is offered");
        assert!(d.app.learn_drawn("emc.check.show_plate").is_none());
        d.pointer_click(rect.center(), false);
        d.frame();
        d.frame();
        assert!(
            d.app.emc.previewed().is_some(),
            "the click opened no preview"
        );
        for _ in 0..40 {
            d.frame();
        }
        for id in ["emc.check.apply", "emc.check.show_plate"] {
            assert!(d.app.learn_drawn(id).is_some(), "{id} is not drawn");
        }
        let rect = d.app.learn_drawn("emc.check.show_plate").unwrap();
        d.pointer_click(rect.center(), false);
        d.frame();
        d.frame();
        assert_eq!(d.app.workspace(), crate::app::workspace::Workspace::Cabinet);
        for id in ["emc.whatif.before", "emc.whatif.after", "emc.whatif.apply"] {
            assert!(d.app.learn_drawn(id).is_some(), "{id} is not drawn");
        }
    }

    #[test]
    fn the_plate_picture_of_a_painted_plate_has_a_bond_to_draw() {
        let dir = tempfile::tempdir().unwrap();
        let mut d = Drive::new(&dir.path().join("untitled"));
        // A copy: opening upgrades an old file in place, and the fixture stays as committed.
        let path = dir.path().join("bonding.novo");
        std::fs::copy(
            std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
                .join("../../qa/fixtures/emc-cabinet-bonding.novo"),
            &path,
        )
        .unwrap();
        d.app.open_path_as(&path, false);
        d.frame();
        d.app
            .switch_workspace(crate::app::workspace::Workspace::Cabinet);
        d.frame();
        d.app.cabinet.emc.on = true;
        d.app.cabinet.emc.layers.bonding = true;
        d.frame();
        d.frame();
        let pic = d.app.cabinet.emc.picture().expect("a picture of the plate");
        assert!(!pic.bonds.is_empty(), "the fixture has a weak bond");
    }

    #[test]
    fn rings_of_neighbouring_screens_are_drawn_side_by_side() {
        let bounds = eframe::egui::Rect::from_min_size(
            eframe::egui::Pos2::ZERO,
            eframe::egui::vec2(600.0, 600.0),
        );
        // Three screens 8 points apart on a terminal strip, rings 12 points wide, and a name.
        let places = [
            eframe::egui::pos2(300.0, 500.0),
            eframe::egui::pos2(308.0, 500.0),
            eframe::egui::pos2(316.0, 500.0),
        ];
        let name = eframe::egui::Rect::from_center_size(
            eframe::egui::pos2(300.0, 488.0),
            eframe::egui::vec2(20.0, 10.0),
        );
        let drawn = super::spread_rings(&places, 6.0, bounds, &[name]);
        let ring = |p: eframe::egui::Pos2| {
            eframe::egui::Rect::from_center_size(p, eframe::egui::Vec2::splat(12.0))
        };
        for (i, a) in drawn.iter().enumerate() {
            assert!(!ring(*a).intersects(name), "{a:?} on the name");
            for b in &drawn[i + 1..] {
                assert!(!ring(*a).intersects(ring(*b)), "{a:?} on {b:?}");
            }
        }
        // A ring alone stays on its place.
        assert_eq!(
            super::spread_rings(&places[..1], 6.0, bounds, &[]),
            places[..1]
        );
    }

    #[test]
    fn the_plate_picture_carries_all_three_shield_ends() {
        let dir = tempfile::tempdir().unwrap();
        let mut d = Drive::new(&dir.path().join("untitled"));
        // A copy: opening upgrades an old file in place, and the fixture stays as committed.
        let path = dir.path().join("shields.novo");
        std::fs::copy(
            std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
                .join("../../qa/fixtures/emc-cabinet-shields.novo"),
            &path,
        )
        .unwrap();
        d.app.open_path_as(&path, false);
        d.frame();
        d.app
            .switch_workspace(crate::app::workspace::Workspace::Cabinet);
        d.frame();
        d.app.cabinet.emc.on = true;
        d.app.cabinet.emc.layers.shields = true;
        d.frame();
        d.frame();
        for id in ["emc.plate.bonding", "emc.plate.shields"] {
            assert!(d.app.learn_drawn(id).is_some(), "{id} is not drawn");
        }
        let pic = d.app.cabinet.emc.picture().expect("a picture of the plate");
        let ends: Vec<_> = pic.shields.iter().map(|s| s.end).collect();
        assert!(
            ends.contains(&novo_view3d::emc::ShieldEnd::Full),
            "{ends:?}"
        );
        assert!(
            ends.contains(&novo_view3d::emc::ShieldEnd::Pigtail(60.0)),
            "{ends:?}"
        );
        assert!(
            ends.contains(&novo_view3d::emc::ShieldEnd::Open),
            "{ends:?}"
        );
        for sh in &pic.shields {
            assert!(
                sh.label.starts_with("Cable -W") && !sh.label.contains("start"),
                "a ring names its cable end: {}",
                sh.label
            );
        }
        assert!(
            pic.shields.iter().any(|s| s.label.contains(", end at -")),
            "{:?}",
            pic.shields
        );
        // Rings on one spot make one tooltip, each line once.
        let mut twice = pic.shields.clone();
        twice.extend(pic.shields.iter().cloned());
        let spot = |x: f32, y: f32| eframe::egui::pos2(x, y);
        let (once, doubled) = (
            super::ring_tips(&pic.shields, spot),
            super::ring_tips(&twice, spot),
        );
        assert_eq!(once, doubled);
        d.app.cabinet.emc.layers.bonding = true;
        d.frame();
        let pic = d.app.cabinet.emc.picture().expect("a picture of the plate");
        assert!(
            pic.bonds
                .iter()
                .all(|b| b.quality == novo_view3d::emc::Quality::Good)
        );
        assert!(!pic.bonds.is_empty());
    }

    /// The rules the plate's picture holds a marker for, on a fixture.
    fn marked_rules(fixture: &str) -> Vec<String> {
        let dir = tempfile::tempdir().unwrap();
        let mut d = Drive::new(&dir.path().join("untitled"));
        // Opened from a copy: the app saves generated pages into what it opens.
        let path = dir.path().join(fixture);
        std::fs::copy(
            std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
                .join("../../qa/fixtures")
                .join(fixture),
            &path,
        )
        .unwrap();
        d.app.open_path_as(&path, false);
        d.frame();
        d.app
            .switch_workspace(crate::app::workspace::Workspace::Cabinet);
        d.frame();
        d.app.cabinet.emc.on = true;
        d.frame();
        d.frame();
        let pic = d.app.cabinet.emc.picture().expect("a picture of the plate");
        pic.hotspots.iter().map(|h| h.rule.clone()).collect()
    }

    #[test]
    fn the_motor_cable_and_pigtail_findings_have_a_marker_on_the_plate() {
        // The engine gives these two no place of its own: the view marks them
        // at the drive and at the pigtail end.
        let rules = marked_rules("emc-cabinet.novo");
        assert!(rules.iter().any(|r| r == "EMC-04"), "{rules:?}");
        let rules = marked_rules("emc-cabinet-shields.novo");
        assert!(rules.iter().any(|r| r == "EMC-05"), "{rules:?}");
        assert!(rules.iter().any(|r| r == "EMC-04"), "{rules:?}");
    }
}
