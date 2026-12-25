//! The light colour inside frames, ellipses and clouds: a zone that is seen at a glance, under the
//! wires and symbols that stand in it.
//!
//! All fills of a page are one item of their own that cannot be picked, so a click or a rubber band
//! inside a zone reaches the circuit, and the outline stays what selects the shape.

use novo_core::{Project, Rotation, TextId};
use novo_symbols::page_shape::{SCREEN_ONLY_KEY, ShapeKind};

use super::labels::page_shape;
use super::scene::PageScene;
use super::style::vec;
use crate::scene::{Item, ItemId};
use crate::shape::{Primitive, Shape};
use crate::style::Color;

/// The item that holds the fills of a page.
pub(super) const FILLS_ITEM: ItemId = ItemId(u64::MAX - 6);

/// How much of the chosen colour shows; the rest is the sheet, so lines and texts stay readable on
/// a light and on a dark one.
const SHARE: f32 = 0.22;

/// `color` as a light tint of `sheet`.
fn tint(color: [u8; 3], sheet: Color) -> Color {
    let part = |i: usize| {
        let mixed = f32::from(color[i]) * SHARE + f32::from(sheet.0[i]) * (1.0 - SHARE);
        // Between two bytes, so it is one.
        mixed.round() as u8
    };
    Color::rgb(part(0), part(1), part(2))
}

impl PageScene {
    /// The fill of text `id`, if it is a shape with one that is drawn on this page.
    fn fill_of(&self, project: &Project, id: TextId) -> Option<Primitive> {
        let text = project.text(id).filter(|t| t.page == self.page)?;
        let hidden = text.properties.get(SCREEN_ONLY_KEY) == Some(&novo_core::Value::Bool(true));
        if hidden && self.style.paper {
            return None;
        }
        let shape = page_shape(text).filter(|s| s.kind.can_be_filled())?;
        let color = shape.fill?;
        let pos = project.text_position(id)?;
        let turned: Rotation = text.placement.rotation;
        let place = |[x, y]: [f64; 2]| vec(pos + turned.apply(novo_core::Point::new(x, y)));
        let outline = match shape.kind {
            ShapeKind::Frame => {
                let (a, b) = (place([0.0, 0.0]), place(shape.to));
                Shape::rect(a.min(b), a.max(b))
            }
            _ => {
                let mut line = shape.outline();
                // It is closed by itself.
                line.pop();
                Shape::polyline(line.into_iter().map(place), true)
            }
        };
        let sheet = self.style.sheet_fill.unwrap_or(Color::WHITE);
        Some(Primitive::filled(outline, tint(color, sheet)))
    }

    /// Brings the fill of text `id` up to date.
    pub(super) fn sync_fill(&mut self, project: &Project, id: TextId) {
        let fill = self.fill_of(project, id);
        let same = self.fills.get(&id) == fill.as_ref();
        if same && (fill.is_none() || self.scene.get(FILLS_ITEM).is_some()) {
            return;
        }
        match fill {
            Some(fill) => self.fills.insert(id, fill),
            None => self.fills.remove(&id),
        };
        self.scene.remove(FILLS_ITEM);
        if self.fills.is_empty() {
            return;
        }
        let mut item = Item::new(self.layers.frame).unselectable();
        // The larger one first, so a zone inside a zone is seen.
        let mut all: Vec<(&TextId, &Primitive)> = self.fills.iter().collect();
        let area = |p: &Primitive| {
            let size = p.shape.bounds().max - p.shape.bounds().min;
            size.x * size.y
        };
        all.sort_by(|a, b| area(b.1).total_cmp(&area(a.1)).then(a.0.cmp(b.0)));
        item.primitives = all.into_iter().map(|(_, p)| p.clone()).collect();
        self.scene.insert(FILLS_ITEM, item);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::PlaceholderArt;
    use novo_core::{Document, PageId, Point, Text, TextContent, TextPlacement, Value};
    use novo_symbols::page_shape::{PageShape, SHAPE_KEY};

    fn zones() -> (Document, PageId, Vec<TextId>) {
        let mut doc = Document::default();
        let ((page, ids), _) = doc
            .transact("draw", |tx| {
                let page = tx.add_page("1")?;
                let mut ids = Vec::new();
                for (kind, size, fill) in [
                    (ShapeKind::Ellipse, 20.0, Some([40, 145, 80])),
                    (ShapeKind::Frame, 60.0, Some([205, 50, 45])),
                    (ShapeKind::Frame, 90.0, None),
                    (ShapeKind::Line, 90.0, Some([205, 50, 45])),
                ] {
                    let words = TextContent::Literal { text: "".into() };
                    let at = TextPlacement {
                        offset: Point::new(100.0, 100.0),
                        ..TextPlacement::default()
                    };
                    let id = tx.add_text(page, words, at, None)?;
                    let mut shape = PageShape::new(kind, [size, size]);
                    shape.fill = fill;
                    tx.update::<Text>(id, |t| {
                        t.properties
                            .insert(SHAPE_KEY.into(), Value::Text(shape.to_text()));
                    })?;
                    ids.push(id);
                }
                Ok((page, ids))
            })
            .unwrap();
        (doc, page, ids)
    }

    #[test]
    fn fills_lie_under_the_circuit_the_larger_one_first() {
        let (mut doc, page, ids) = zones();
        let mut scene = PageScene::new(doc.project(), page, &PlaceholderArt);
        let item = scene.scene().get(FILLS_ITEM).unwrap();
        assert!(!item.selectable, "a click in a zone reaches the circuit");
        assert_eq!(item.layer, scene.layers.frame);
        let widths: Vec<f32> = (item.primitives.iter())
            .map(|p| (p.shape.bounds().max.x - p.shape.bounds().min.x).round())
            .collect();
        assert_eq!(widths, [60.0, 20.0], "a line and an empty frame have none");
        // Gone with the shapes.
        for id in &ids[..2] {
            let (_, changes) = doc.transact("away", |tx| tx.remove(*id)).unwrap();
            scene.apply(doc.project(), &changes, &PlaceholderArt);
        }
        assert!(scene.scene().get(FILLS_ITEM).is_none());
    }

    #[test]
    fn a_tint_is_light_on_white_and_dark_on_a_dark_sheet() {
        let light = tint([205, 50, 45], Color::WHITE);
        assert!(light.0[..3].iter().all(|c| *c > 200), "{light:?}");
        let dark = tint([205, 50, 45], Color::rgb(19, 19, 21));
        assert!(dark.0[..3].iter().all(|c| *c < 80), "{dark:?}");
    }
}
