//! Which labels of a page are drawn at a zoom, how large and where.
//!
//! A drawing keeps its text clear of lines at its own size in millimetres. On a small screen the
//! text is lifted to a readable size ([`crate::declutter`]), and lifted text may reach over a wire,
//! a symbol, the frame or the edge of the sheet. This looks at what the lifted text would cover and
//! moves it a little, or breaks it in two lines, where that keeps it clear. Text at its own size
//! stays exactly where the page put it.

use glam::Vec2;

use crate::declutter::{Candidate, Form, MIN_TEXT_PX, candidate_size, plan_clear};
use crate::geom::Aabb;
use crate::scene::{ItemId, Scene};
use crate::text::{Label, wrap_lines};
use crate::viewport::Viewport;

/// What the screen can show (see the fields of the same names in `widget::CanvasView`).
#[derive(Clone, Copy, Debug)]
pub struct Limits {
    pub min_text_px: f32,
    pub min_label_size: f32,
    pub budget: usize,
}

impl Default for Limits {
    fn default() -> Self {
        Self {
            min_text_px: MIN_TEXT_PX,
            min_label_size: 4.0,
            budget: 3000,
        }
    }
}

/// A label as it is drawn.
#[derive(Clone, Debug, PartialEq)]
pub struct DrawnLabel {
    pub item: ItemId,
    /// Its place in the item's labels.
    pub label: usize,
    /// Text height on screen, in points.
    pub size: f32,
    /// How far it is moved from its anchor, in screen points.
    pub shift: Vec2,
    /// What is drawn when it is not the label's own text: a note in two lines where one line would
    /// run over something, or a note or table cell cut to the letters that can be read.
    pub text: Option<String>,
    /// Its box on screen.
    pub bounds: Aabb,
}

/// Above this size glyphs get expensive to rasterise and the label fills the screen anyway.
const MAX_SIZE: f32 = 512.0;

/// Text in a table cell is cut (with an ellipsis) rather than drawn smaller than this, in points:
/// a cell is as wide as its text on paper, and the whole text shows when the page is zoomed in.
const CELL_TEXT_PX: f32 = 7.5;

/// How much of its row an enlarged text may fill.
const ROW_FILL: f32 = 0.95;

/// The lines a box may touch before it counts, in screen points: text boxes are estimates.
const TOUCH: f32 = 1.0;

/// The labels of `scene` drawn in `view`, in the order they are painted. `badges` are painted over
/// the drawing by others (a place on the page, a radius in screen points).
pub fn layout(
    scene: &Scene,
    view: &Viewport,
    badges: &[(Vec2, f32)],
    limits: Limits,
) -> Vec<DrawnLabel> {
    let zoom = view.zoom;
    // With the text floor on, small text is lifted instead of dropped, so the cull is lower than
    // `min_label_size`.
    let cull = candidate_size(limits.min_text_px, limits.min_label_size);
    // Zoomed out past reading even the tallest text: nothing to visit.
    if scene.max_label_height() * zoom < cull {
        return Vec::new();
    }
    // Collect what is readable first, so a dense page draws its largest text within the budget
    // instead of whichever labels come first.
    let mut todo: Vec<(f32, ItemId, usize)> = Vec::new();
    for id in scene.query(&view.visible_world()) {
        let Some(item) = scene.get(id) else { continue };
        if item.labels.is_empty() || !scene.layer(item.layer).is_some_and(|l| l.visible) {
            continue;
        }
        for (i, l) in item.labels.iter().enumerate() {
            let size = l.height * zoom;
            if size >= cull && size <= MAX_SIZE && !l.text.is_empty() {
                todo.push((size, id, i));
            }
        }
    }
    if todo.len() > limits.budget {
        todo.select_nth_unstable_by(limits.budget, |a, b| b.0.total_cmp(&a.0));
        todo.truncate(limits.budget);
    }
    let label = |key: usize| -> Option<&Label> {
        let (_, id, i) = todo[key];
        scene.get(id)?.labels.get(i)
    };
    let on_screen = |l: &Label| {
        let b = l.bounds();
        Aabb::from_corners(view.world_to_screen(b.min), view.world_to_screen(b.max))
    };
    let drawn = |key: usize, boost: f32, shift: Vec2, text: Option<String>, bounds: Aabb| {
        let (size, item, label) = todo[key];
        DrawnLabel {
            item,
            label,
            size: size * boost,
            shift,
            text,
            bounds,
        }
    };
    if limits.min_text_px <= 0.0 {
        return (0..todo.len())
            .filter_map(|key| Some(drawn(key, 1.0, Vec2::ZERO, None, on_screen(label(key)?))))
            .collect();
    }
    let candidates = (0..todo.len())
        .filter_map(|key| {
            let l = label(key)?;
            let bounds = match cut_cell(l, zoom, limits) {
                Some(text) => on_screen(&Label { text, ..l.clone() }),
                None => on_screen(l),
            };
            Some(Candidate {
                key,
                priority: l.priority,
                size: todo[key].0,
                anchor: view.world_to_screen(l.pos),
                bounds,
                max_boost: l
                    .fit_width
                    .map_or(f32::INFINITY, |w| w * zoom / bounds.size().x.max(1e-3))
                    .min(
                        l.row_height
                            .map_or(f32::INFINITY, |h| ROW_FILL * h / l.height.max(1e-3)),
                    ),
                in_row: l.row_height.is_some(),
                note: is_note(l),
                fixed: furniture(scene, todo[key].1),
                wrapped: two_lines(l).map(|text| on_screen(&Label { text, ..l.clone() })),
                cut: cut_note(l).map(|text| on_screen(&Label { text, ..l.clone() })),
            })
        })
        .collect();
    let badges: Vec<Aabb> = badges
        .iter()
        .map(|&(at, r)| {
            let at = view.world_to_screen(at);
            Aabb::new(at - Vec2::splat(r), at + Vec2::splat(r))
        })
        .collect();
    let mut out = plan_clear(candidates, limits.min_text_px, |c, bounds| {
        let hidden = badges.iter().filter(|b| b.intersects(bounds)).count() as u32;
        hidden + covered(scene, view, todo[c.key].1, label(c.key), bounds)
    });
    out.sort_by_key(|p| p.key);
    let in_place = |p: &crate::declutter::Placed| {
        p.boost <= 1.0 && p.shift == Vec2::ZERO && matches!(p.form, Form::Whole)
    };
    out.into_iter()
        // Better no part number at this zoom than one that reads as the neighbour's, or that hangs
        // over the frame of the page.
        .filter(|p| {
            let world = on_page(view, &p.bounds);
            in_place(p)
                || !label(p.key).is_some_and(|l| l.names_part)
                || !(crate::owner::astray(scene, todo[p.key].1, &world) || on_frame(scene, &world))
        })
        .map(|p| {
            let text = label(p.key).and_then(|l| match p.form {
                Form::Whole => cut_cell(l, zoom, limits),
                Form::TwoLines => two_lines(l),
                Form::Cut => cut_note(l),
            });
            drawn(p.key, p.boost, p.shift, text, p.bounds)
        })
        .collect()
}

fn on_page(view: &Viewport, on_screen: &Aabb) -> Aabb {
    Aabb::from_corners(
        view.screen_to_world(on_screen.min),
        view.screen_to_world(on_screen.max),
    )
}

/// Whether a text at `world` lies over a line of the page frame.
fn on_frame(scene: &Scene, world: &Aabb) -> bool {
    scene.query(world).into_iter().any(|id| {
        furniture(scene, id)
            && scene.get(id).is_some_and(|item| {
                item.primitives
                    .iter()
                    .any(|p| p.shape.outline_intersects(world))
            })
    })
}

/// Part of the page frame: the title block and the column numbers.
fn furniture(scene: &Scene, item: ItemId) -> bool {
    scene
        .get(item)
        .and_then(|item| scene.layer(item.layer))
        .is_some_and(|l| l.name == crate::text_audit::FRAME)
}

/// A note long enough to cover something when it is enlarged.
fn is_note(l: &Label) -> bool {
    l.note
        && l.rotation.abs() < 1e-6
        && l.fit_width.is_none()
        && !l.text.contains('\n')
        && l.text.chars().count() >= 8
}

/// A note such as `Siemens 3RT2016` in two lines; `None` for other text.
fn two_lines(l: &Label) -> Option<String> {
    is_note(l).then(|| wrap_lines(&l.text, 2)).flatten()
}

/// The first two thirds of a long note such as `CONT-3P-25A-24VDC`, in one line also where the page
/// has it in two; `None` for other text.
fn cut_note(l: &Label) -> Option<String> {
    let upright = l.rotation.abs() < 1e-6;
    if !(l.note && upright && l.fit_width.is_none()) {
        return None;
    }
    // A break after a hyphen or slash belongs to the word, any other stands for a space.
    let text = l
        .text
        .replace("-\n", "-")
        .replace("/\n", "/")
        .replace('\n', " ");
    let n = text.chars().count();
    if n < 12 {
        return None;
    }
    let kept: String = text.chars().take(n * 2 / 3).collect();
    Some(format!("{}…", kept.trim_end_matches([' ', '-'])))
}

/// The text of a table cell that is only legible when it is cut; `None` when it fits.
fn cut_cell(l: &Label, zoom: f32, limits: Limits) -> Option<String> {
    let least = CELL_TEXT_PX.min(limits.min_text_px).max(l.height * zoom);
    let fits = (l.fit_width? * zoom / (least * l.advance())).floor() as usize;
    // Two or three letters and an ellipsis say nothing: such a cell stays small.
    if l.text.contains('\n') || l.text.chars().count() <= fits || fits < 4 {
        return None;
    }
    let kept: String = l.text.chars().take(fits - 1).collect();
    Some(format!("{}…", kept.trim_end()))
}

/// How many lines the box on screen lies over, and more when it leaves the sheet. Only pages with a
/// sheet are looked at: a cabinet or a floor plan names its parts on top of them.
fn covered(
    scene: &Scene,
    view: &Viewport,
    own: ItemId,
    label: Option<&Label>,
    on_screen: &Aabb,
) -> u32 {
    let (Some(sheet), Some(label)) = (scene.sheet(), label) else {
        return 0;
    };
    // Cells, the title block and column numbers belong between their lines.
    if furniture(scene, own) || label.fit_width.is_some() {
        return 0;
    }
    let world = Aabb::new(
        view.screen_to_world(on_screen.min + Vec2::splat(TOUCH)),
        view.screen_to_world(on_screen.max - Vec2::splat(TOUCH)),
    );
    let mut n = 0;
    if label.names_part && crate::owner::astray(scene, own, &world) {
        n += 6;
    }
    if !(sheet.rect.contains_point(world.min) && sheet.rect.contains_point(world.max)) {
        n += 8;
    }
    for id in scene.query(&world) {
        let Some(item) = scene.get(id) else { continue };
        if (id == own && label.inside) || !scene.layer(item.layer).is_some_and(|l| l.visible) {
            continue;
        }
        n += item
            .primitives
            .iter()
            .filter(|p| p.shape.outline_intersects(&world))
            .count() as u32;
    }
    n
}

/// How many of the drawn labels lie over a line or leave the sheet: the measure of a page at a
/// window size, for tests and audits. The text says what each covers.
pub fn over_lines(scene: &Scene, view: &Viewport, drawn: &[DrawnLabel]) -> Vec<(String, u32)> {
    drawn
        .iter()
        .filter_map(|d| {
            let label = scene.get(d.item)?.labels.get(d.label)?;
            let n = covered(scene, view, d.item, Some(label), &d.bounds);
            (n > 0).then(|| (label.text.clone(), n))
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::scene::{Item, Layer, LayerId, Sheet};
    use crate::{Anchor, Color, Primitive, Shape, Stroke, vec2};

    fn page() -> (Scene, LayerId) {
        let mut s = Scene::new();
        s.set_sheet(Some(Sheet {
            rect: Aabb::new(Vec2::ZERO, vec2(420.0, 297.0)),
            fill: None,
            lines: Vec::new(),
        }));
        let layer = s.add_layer(Layer::new("wires", 1));
        (s, layer)
    }

    fn line(s: &mut Scene, layer: LayerId, id: u64, a: Vec2, b: Vec2) {
        let stroke = Stroke::world(0.25, Color::BLACK);
        s.insert(
            ItemId(id),
            Item::new(layer).with(Primitive::stroked(Shape::line(a, b), stroke)),
        );
    }

    /// The whole sheet in a laptop window: 2 points per mm.
    fn view() -> Viewport {
        let mut v = Viewport::new(vec2(1366.0, 640.0));
        v.fit(&Aabb::new(Vec2::ZERO, vec2(420.0, 297.0)), 20.0);
        v
    }

    fn drawn(s: &Scene) -> Vec<DrawnLabel> {
        layout(s, &view(), &[], Limits::default())
    }

    #[test]
    fn enlarged_text_steps_off_the_wire_it_would_grow_over() {
        let (mut s, layer) = page();
        line(&mut s, layer, 1, vec2(100.0, 50.0), vec2(100.0, 90.0));
        // 0.4 mm left of the wire and centred on its anchor: grown in place it covers the wire.
        let l = Label::new(vec2(96.6, 70.0), "K12", 2.0).anchored(Anchor::Center);
        assert!(l.bounds().max.x < 100.0);
        s.insert(ItemId(2), Item::new(layer).with_label(l));
        let out = drawn(&s);
        assert_eq!(out.len(), 1);
        assert!(out[0].size >= MIN_TEXT_PX - 1e-3);
        assert_ne!(out[0].shift, Vec2::ZERO);
        assert_eq!(over_lines(&s, &view(), &out), Vec::new());
    }

    #[test]
    fn a_note_at_the_edge_takes_two_lines_rather_than_leave_the_frame() {
        let (mut s, layer) = page();
        line(&mut s, layer, 1, vec2(10.0, 10.0), vec2(10.0, 287.0));
        line(&mut s, layer, 3, vec2(42.0, 100.0), vec2(42.0, 180.0));
        let note = Label::new(vec2(40.0, 140.0), "Siemens 3RT2016", 2.5)
            .anchored(Anchor::CenterRight)
            .as_note();
        assert!(note.bounds().min.x > 10.0);
        s.insert(ItemId(2), Item::new(layer).with_label(note));
        let out = drawn(&s);
        assert_eq!(out[0].text.as_deref(), Some("Siemens\n3RT2016"));
        assert_eq!(over_lines(&s, &view(), &out), Vec::new());
    }

    #[test]
    fn a_note_is_cut_rather_than_hide_the_contact_list_under_it() {
        // Where the page has it in one line, and where the page broke it already.
        for text in ["CONT-3P-25A-24VDC", "CONT-3P-\n25A-24VDC"] {
            let (mut s, layer) = page();
            // The frame on the left, the coil's wire on the right, the tag above, the list below.
            line(&mut s, layer, 1, vec2(5.0, 10.0), vec2(5.0, 287.0));
            line(&mut s, layer, 3, vec2(41.5, 100.0), vec2(41.5, 180.0));
            let note = Label::new(vec2(40.0, 140.0), text, 2.0)
                .anchored(Anchor::TopRight)
                .as_note();
            let tag = Label::new(vec2(40.0, 138.5), "-K4", 2.5).anchored(Anchor::BottomRight);
            s.insert(ItemId(2), Item::new(layer).with_label(note));
            s.insert(ItemId(4), Item::new(layer).with_label(tag));
            for (i, row) in ["1", "3", "5"].into_iter().enumerate() {
                let at = vec2(28.0, 149.0 + 6.0 * i as f32);
                let l = Label::new(at, row, 2.0)
                    .anchored(Anchor::Center)
                    .secondary();
                s.insert(ItemId(10 + i as u64), Item::new(layer).with_label(l));
            }
            let out = drawn(&s);
            assert_eq!(out.len(), 5, "{out:?}");
            assert_eq!(over_lines(&s, &view(), &out), Vec::new());
            let note = out.iter().find(|d| d.item == ItemId(2)).unwrap();
            assert_eq!(note.text.as_deref(), Some("CONT-3P-25A…"));
        }
    }

    #[test]
    fn text_with_room_and_text_at_its_own_size_stay_where_the_page_put_them() {
        let (mut s, layer) = page();
        line(&mut s, layer, 1, vec2(100.0, 50.0), vec2(100.0, 90.0));
        let free = Label::new(vec2(200.0, 70.0), "Siemens 3RT2016", 2.0).as_note();
        // Over the wire at its own size: where the page wants it.
        let big = Label::new(vec2(90.0, 70.0), "PUMP HALL", 8.0);
        s.insert(ItemId(2), Item::new(layer).with_label(free));
        s.insert(ItemId(3), Item::new(layer).with_label(big));
        for d in drawn(&s) {
            assert_eq!((d.shift, d.text), (Vec2::ZERO, None));
        }
    }

    #[test]
    fn a_long_cell_is_cut_to_a_readable_size_and_shown_whole_when_zoomed_in() {
        let (mut s, layer) = page();
        let text = "Contactor S00, 3 pole, AC-3 9 A / 4 kW at 400 V";
        let own = Label::new(vec2(100.0, 50.0), text, 2.0);
        let width = own.size().x + 1.0;
        s.insert(ItemId(1), Item::new(layer).with_label(own.fitted_to(width)));
        let out = drawn(&s);
        assert!(out[0].size >= CELL_TEXT_PX - 1e-3, "{}", out[0].size);
        let cut = out[0].text.clone().expect("cut");
        assert!(cut.starts_with("Contactor S00") && cut.ends_with('…'));
        assert!(out[0].bounds.size().x <= width * view().zoom + 1e-3);
        let mut near = view();
        near.zoom_at(vec2(0.0, 0.0), 6.0);
        near.reveal(&s.bounds(), 10.0, near.zoom);
        let out = layout(&s, &near, &[], Limits::default());
        assert_eq!(out[0].text, None);
    }

    #[test]
    fn enlarged_text_steps_aside_for_a_badge() {
        let (mut s, layer) = page();
        let l = Label::new(vec2(100.0, 70.0), "3RT2016", 2.0).secondary();
        s.insert(ItemId(1), Item::new(layer).with_label(l));
        let badge = [(vec2(100.0, 72.0), 6.0)];
        let out = layout(&s, &view(), &badge, Limits::default());
        let at = view().world_to_screen(badge[0].0);
        assert!(out[0].bounds.min.y > at.y + 6.0 || out[0].bounds.max.y < at.y - 6.0);
        assert_eq!(drawn(&s)[0].shift, Vec2::ZERO);
    }
}
