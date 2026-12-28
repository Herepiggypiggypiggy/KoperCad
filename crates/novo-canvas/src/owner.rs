//! Whose part number is it: which device a text on a page stands nearest to.
//!
//! A part number between two devices is read as the part of the nearer one, and a part number that
//! is read wrongly is ordered wrongly. The page asks this when it gives a part number its place, and
//! the view asks it again when a small screen enlarges the text.

use crate::geom::Aabb;
use crate::scene::{Item, ItemId, Scene};

/// The device an item draws.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Owner {
    pub device: ItemId,
    /// How many of its first primitives draw the symbol: a contact table may come after them.
    pub ink: usize,
    /// Its first label is the tag of the device.
    pub tagged: bool,
}

/// Another device farther away than this is not taken for the owner, in mm.
const REACH: f32 = 25.0;

/// A text this far under a tag, in line heights of the tag, reads as the tag's second line.
const SECOND_LINE: f32 = 1.5;

fn gap(item: &Item, owner: Owner, text: &Aabb) -> f32 {
    let ink = item.primitives.iter().take(owner.ink);
    let ink = ink.fold(Aabb::EMPTY, |b, p| b.union(&p.shape.bounds()));
    // The letters a symbol draws belong to it too: the `Q` of a flow switch.
    let letters = item.labels.iter().filter(|l| l.inside && l.alt.is_none());
    let ink = letters.fold(ink, |b, l| b.union(&l.bounds()));
    let tag = item
        .labels
        .first()
        .filter(|l| owner.tagged && !l.text.is_empty());
    // A part number is read with the tag above it, so the line under a tag counts as the tag's.
    let tag = tag.map(|l| {
        let mut b = l.bounds();
        b.max.y += SECOND_LINE * (b.max.y - b.min.y);
        b
    });
    std::iter::once(ink)
        .chain(tag)
        .filter(|b| !b.is_empty())
        .map(|b| b.gap(text))
        .fold(f32::INFINITY, f32::min)
}

/// How far `text` (on the page) stands from the device of `id`, drawn as `item`, and from the
/// nearest other device, with the item of that one: to the drawing of a symbol or to its tag.
/// `None` for an item that draws no device.
pub fn nearest(
    scene: &Scene,
    id: ItemId,
    item: &Item,
    text: &Aabb,
) -> Option<(f32, Option<(f32, ItemId)>)> {
    let mine = item.owner?;
    let mut own = gap(item, mine, text);
    let mut other: Option<(f32, ItemId)> = None;
    for key in scene.query(&text.expand(REACH)) {
        let Some((drawn, owner)) = scene.get(key).and_then(|i| Some((i, i.owner?))) else {
            continue;
        };
        if key == id {
            continue;
        }
        let gap = gap(drawn, owner, text);
        if owner.device == mine.device {
            own = own.min(gap);
        } else if other.is_none_or(|(g, o)| (gap, key) < (g, o)) {
            other = Some((gap, key));
        }
    }
    Some((own, other))
}

/// Whether `text` reads as the text of another device than that of `id`.
pub fn astray(scene: &Scene, id: ItemId, text: &Aabb) -> bool {
    scene
        .get(id)
        .and_then(|item| nearest(scene, id, item, text))
        .is_some_and(|(own, other)| other.is_some_and(|(gap, _)| gap <= own))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::scene::{Layer, LayerId};
    use crate::vec2;
    use crate::{Label, Primitive, Shape, Stroke};

    /// A device: a box from `x` 0 to 4 mm right of `at`, and its tag beside it.
    fn device(layer: LayerId, id: ItemId, x: f32, tag_y: f32) -> Item {
        let body = Shape::rect(vec2(x, 0.0), vec2(x + 4.0, 10.0));
        Item {
            layer,
            primitives: vec![Primitive::stroked(body, Stroke::default())],
            labels: vec![Label::new(vec2(x + 5.0, tag_y), "=PLC+OP-S3", 2.5)],
            owner: Some(Owner {
                device: id,
                ink: 1,
                tagged: true,
            }),
            ..Item::default()
        }
    }

    #[test]
    fn a_part_number_under_a_neighbours_tag_reads_as_the_neighbours() {
        let mut scene = Scene::new();
        let layer = scene.add_layer(Layer::new("symbols", 0));
        let (left, right) = (ItemId(1), ItemId(2));
        scene.insert(left, device(layer, left, 0.0, 8.0));
        scene.insert(right, device(layer, right, 36.0, 8.0));
        // Nearer to the right-hand drawing, but on the line under the left-hand tag.
        let under = Aabb::from_corners(vec2(12.0, 11.0), vec2(35.0, 13.5));
        assert!(astray(&scene, right, &under));
        // On the same line but clear of that tag it is its own.
        let beside = Aabb::from_corners(vec2(28.0, 11.0), vec2(35.0, 13.5));
        assert!(!astray(&scene, right, &beside));
    }
}
