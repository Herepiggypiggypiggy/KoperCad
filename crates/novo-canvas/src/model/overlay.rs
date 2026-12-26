//! Two states of one page in one drawing: what both have is drawn once and pale, what only the
//! old one has in one colour, what only the new one has in another. The eye goes straight to what
//! changed, and how far a part moved is on the sheet.
//!
//! The scenes themselves are compared, not the project: whatever draws the same is the same, and
//! a change that shows nowhere on the page (a part number, a note) leaves the drawing alone.

use std::collections::BTreeSet;

use glam::Vec2;

use crate::scene::{Item, ItemId, Layer, LayerId, Scene};
use crate::shape::{Primitive, Shape};
use crate::style::{Color, Stroke};
use crate::text::Label;

/// The colours of an overlay.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct OverlayColors {
    pub same: Color,
    pub old: Color,
    pub new: Color,
}

/// How many drawn objects are in which state.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct OverlayCount {
    pub same: usize,
    /// Drawn on the old page only, or drawn otherwise there.
    pub old: usize,
    /// Drawn on the new page only, or drawn otherwise there.
    pub new: usize,
}

/// Object ids are `u64`s counted up from the project's first; what an object lost and what it got
/// are kept under its id with one of these bits set.
const OLD: u64 = 1 << 63;
const NEW: u64 = 1 << 62;

/// `primitives` and `labels` in one colour, for looking at only.
fn tinted(primitives: Vec<&Primitive>, labels: Vec<&Label>, color: Color, layer: LayerId) -> Item {
    let mut out = Item::new(layer).unselectable();
    out.primitives = primitives.into_iter().cloned().collect();
    out.labels = labels.into_iter().cloned().collect();
    for p in &mut out.primitives {
        if let Some(s) = p.stroke.as_mut() {
            s.color = color;
        }
        // A see-through fill (a location frame) stays that: it must not cover the other state.
        if let Some(f) = p.fill.as_mut() {
            *f = color.with_alpha(f.0[3].min(color.0[3]));
        }
    }
    for l in &mut out.labels {
        l.color = color;
        if let Some(alt) = l.alt.as_mut() {
            alt.color = color;
        }
    }
    out
}

/// Strikes the old texts of `item` out, and lifts those that a new text took the place of clear
/// of it, so both can be read.
fn strike_out(item: &mut Item, new: &[&Label], color: Color) {
    for l in &mut item.labels {
        let (sin, cos) = l.rotation.sin_cos();
        let up = Vec2::new(sin, -cos);
        let mut lifted = 0;
        while lifted < 3 && new.iter().any(|n| n.intersects(&l.bounds())) {
            l.pos += up * (l.height * 1.15);
            lifted += 1;
        }
        let b = l.bounds();
        let along = Vec2::new(cos, sin);
        let half = l.size().x / 2.0;
        let line = Shape::line(b.center() - along * half, b.center() + along * half);
        item.primitives.push(Primitive::stroked(
            line,
            Stroke::world(l.height * 0.08, color),
        ));
    }
}

/// `old` and `new` laid over each other. Either may be missing: the page did not exist then.
///
/// An object that is on both is taken apart: the lines and texts it kept are pale, so a renamed
/// device shows its two names and not two devices.
pub fn overlay(
    old: Option<&Scene>,
    new: Option<&Scene>,
    colors: &OverlayColors,
) -> (Scene, OverlayCount) {
    let mut out = Scene::new();
    out.set_sheet(new.or(old).and_then(Scene::sheet).cloned());
    // Pale under old under new.
    let [same, gone, come] =
        [("Same", 0), ("Old", 10), ("New", 20)].map(|(n, o)| out.add_layer(Layer::new(n, o)));
    let mut count = OverlayCount::default();
    let mut ids: BTreeSet<ItemId> = BTreeSet::new();
    for s in [old, new].into_iter().flatten() {
        ids.extend(s.iter().map(|(id, _)| id));
    }
    for id in ids {
        let a = old.and_then(|s| s.get(id));
        let b = new.and_then(|s| s.get(id));
        let parts = |i: Option<&'_ Item>| -> (Vec<Primitive>, Vec<Label>) {
            i.map_or_else(Default::default, |i| {
                (i.primitives.clone(), i.labels.clone())
            })
        };
        let ((old_lines, old_texts), (new_lines, new_texts)) = (parts(a), parts(b));
        let (kept_lines, lost_lines): (Vec<_>, Vec<_>) =
            old_lines.iter().partition(|p| new_lines.contains(p));
        let (kept_texts, lost_texts): (Vec<_>, Vec<_>) =
            old_texts.iter().partition(|l| new_texts.contains(l));
        let more_lines: Vec<_> = new_lines
            .iter()
            .filter(|p| !old_lines.contains(p))
            .collect();
        let more_texts: Vec<_> = new_texts
            .iter()
            .filter(|l| !old_texts.contains(l))
            .collect();
        let (lost, more) = (
            !lost_lines.is_empty() || !lost_texts.is_empty(),
            !more_lines.is_empty() || !more_texts.is_empty(),
        );
        if !kept_lines.is_empty() || !kept_texts.is_empty() {
            count.same += usize::from(!lost && !more);
            out.insert(id, tinted(kept_lines, kept_texts, colors.same, same));
        }
        if lost {
            count.old += 1;
            let mut item = tinted(lost_lines, lost_texts, colors.old, gone);
            strike_out(&mut item, &more_texts, colors.old);
            out.insert(ItemId(id.0 | OLD), item);
        }
        if more {
            count.new += 1;
            out.insert(
                ItemId(id.0 | NEW),
                tinted(more_lines, more_texts, colors.new, come),
            );
        }
    }
    (out, count)
}

#[cfg(test)]
mod tests {
    use super::*;

    const COLORS: OverlayColors = OverlayColors {
        same: Color::rgb(1, 1, 1),
        old: Color::RED,
        new: Color::GREEN,
    };

    fn scene(items: &[(u64, f32, &str)]) -> Scene {
        let mut s = Scene::new();
        let layer = s.add_layer(Layer::new("Wires", 0));
        for &(id, x, text) in items {
            let line = Shape::line((x, 0.0), (x, 10.0));
            let item = Item::new(layer)
                .with(Primitive::stroked(line, Stroke::world(0.3, Color::BLACK)))
                .with_label(Label::new((x, 5.0), text, 2.5));
            s.insert(ItemId(id), item);
        }
        s
    }

    fn color(s: &Scene, id: u64) -> Color {
        s.get(ItemId(id)).unwrap().primitives[0]
            .stroke
            .unwrap()
            .color
    }

    #[test]
    fn what_moved_is_there_twice_and_what_stayed_once() {
        let old = scene(&[(1, 0.0, "a"), (2, 20.0, "b"), (3, 40.0, "c")]);
        let new = scene(&[(1, 0.0, "a"), (2, 24.0, "b"), (4, 60.0, "d")]);
        let (both, count) = overlay(Some(&old), Some(&new), &COLORS);
        assert_eq!(
            count,
            OverlayCount {
                same: 1,
                old: 2,
                new: 2
            }
        );
        assert_eq!(both.len(), 5);
        assert_eq!(color(&both, 1), COLORS.same);
        assert_eq!(color(&both, 2 | OLD), Color::RED);
        assert_eq!(color(&both, 2 | NEW), Color::GREEN);
        assert_eq!(color(&both, 3 | OLD), Color::RED);
        assert_eq!(color(&both, 4 | NEW), Color::GREEN);
    }

    #[test]
    fn another_text_on_the_same_lines_is_a_change() {
        let old = scene(&[(1, 0.0, "-K1")]);
        let new = scene(&[(1, 0.0, "-K2")]);
        let (both, count) = overlay(Some(&old), Some(&new), &COLORS);
        assert_eq!(
            count,
            OverlayCount {
                same: 0,
                old: 1,
                new: 1
            }
        );
        // The line it kept is pale and there once; the names are told apart and both readable.
        assert_eq!(color(&both, 1), COLORS.same);
        let (was, is) = (
            both.get(ItemId(1 | OLD)).unwrap(),
            both.get(ItemId(1 | NEW)).unwrap(),
        );
        assert_eq!(
            (was.labels[0].text.as_str(), was.labels[0].color),
            ("-K1", Color::RED)
        );
        assert_eq!(
            (is.labels[0].text.as_str(), is.labels[0].color),
            ("-K2", Color::GREEN)
        );
        assert!(!is.labels[0].intersects(&was.labels[0].bounds()));
        assert_eq!(
            (was.primitives.len(), is.primitives.len()),
            (1, 0),
            "struck out"
        );
    }

    #[test]
    fn a_page_that_is_new_or_gone_is_drawn_whole() {
        let s = scene(&[(1, 0.0, "a"), (2, 20.0, "b")]);
        assert_eq!(overlay(None, Some(&s), &COLORS).1.new, 2);
        assert_eq!(overlay(Some(&s), None, &COLORS).1.old, 2);
        assert!(overlay(None, None, &COLORS).0.is_empty());
    }
}
