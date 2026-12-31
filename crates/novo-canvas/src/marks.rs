//! Marks on the drawing (docs/DESIGN.md §5): proposals, problems, overrides
//! and changes, laid out in screen space so they keep their size at every
//! zoom and cluster into a count when zoomed out.
//!
//! This module only decides where marks go ([`layout`]); the egui widget
//! paints them on top of the drawing and its text.

use crate::geom::Aabb;
use crate::scene::{ItemId, Scene};
use crate::viewport::Viewport;
use glam::Vec2;
use std::collections::BTreeMap;

/// What a mark says. Proposal, problem and override differ in colour, line
/// style and position at once, so they stay apart for colour-blind users.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum MarkKind {
    /// A suggested object (terminals, cable, part): a dashed outline.
    Proposal,
    /// Problem triangles (docs/design/problem-triangles.md section 2), at the
    /// top right of the object. Yellow: doubtful or unfinished, a hollow
    /// triangle with a thick coloured outline.
    Warning,
    /// Red: wrong, a solid triangle with a white "!". (The octagon this used
    /// to be is gone: red and yellow differ in fill, not in shape.)
    Error,
    /// Yellow that could not be judged for missing data: the hollow triangle
    /// with a dashed outline.
    Unchecked,
    /// A hollow diamond at the top left, shown only while asked for.
    Override,
    /// Changes mode: an outline in the added colour.
    Added,
    /// Changes mode: an outline in the modified colour.
    Modified,
    /// Changes mode: a dashed ghost where something was removed.
    Removed,
    /// A review note on the object or spot: a speech bubble at the bottom
    /// right.
    Note,
    /// Left out by the machine's current option choice: the object stays on
    /// the drawing, veiled and outlined, so switching the option back is a
    /// look, not a search.
    LeftOut,
    /// [`MarkKind::LeftOut`] for a wire: the veil and dashes follow the
    /// wire's own strokes, so a curved or routed wire does not cover its
    /// active neighbours the way its bounding box would.
    LeftOutPath,
}

impl MarkKind {
    /// Drawn as a screen-sized glyph at a corner (rather than an outline).
    pub fn is_glyph(self) -> bool {
        matches!(
            self,
            MarkKind::Warning
                | MarkKind::Error
                | MarkKind::Unchecked
                | MarkKind::Override
                | MarkKind::Note
        )
    }

    /// Outlines drawn dashed.
    pub fn is_dashed(self) -> bool {
        matches!(
            self,
            MarkKind::Proposal | MarkKind::Removed | MarkKind::LeftOut
        )
    }
}

/// What a mark is attached to.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum MarkTarget {
    /// A canvas item; the mark follows its bounds.
    Item(ItemId),
    /// A world area, for things no longer on the canvas (a removed ghost).
    Area(Aabb),
}

#[derive(Clone, Debug, PartialEq)]
pub struct Mark {
    pub kind: MarkKind,
    pub target: MarkTarget,
    /// Shown on hover (problems) or next to the nearest proposal.
    pub text: String,
    /// What the app knows the mark by (a problem flag's id); 0 is none. A
    /// click on the glyph hands it back so the app can open the popover.
    pub key: u64,
}

impl Mark {
    pub fn on(kind: MarkKind, item: ItemId) -> Self {
        Self {
            kind,
            target: MarkTarget::Item(item),
            text: String::new(),
            key: 0,
        }
    }

    pub fn with_key(mut self, key: u64) -> Self {
        self.key = key;
        self
    }

    pub fn with_text(mut self, text: impl Into<String>) -> Self {
        self.text = text.into();
        self
    }
}

/// The marks a canvas shows, and the switches the app flips.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Marks {
    pub list: Vec<Mark>,
    /// False hides every mark (Shift+P); the app keeps its counters.
    pub hidden: bool,
    /// Overrides are shown only while asked for (Shift+O held).
    pub show_overrides: bool,
}

/// Size of a glyph in screen points.
pub const GLYPH_SIZE: f32 = 14.0;
/// Glyphs of one kind closer than this (screen points) merge into a count.
pub const CLUSTER_PX: f32 = 24.0;
/// Outlines sit this far outside the object, in screen points.
pub const OUTLINE_GAP: f32 = 3.0;

/// A mark placed on screen (points, canvas-local).
#[derive(Clone, Debug, PartialEq)]
pub enum Placed {
    /// A glyph at `pos`, standing for `marks` (indices into the list); more
    /// than one means a cluster drawn with its count.
    Glyph {
        kind: MarkKind,
        pos: Vec2,
        marks: Vec<usize>,
    },
    Outline {
        kind: MarkKind,
        rect: Aabb,
        mark: usize,
    },
    /// The strokes of a wire (screen segments), for [`MarkKind::LeftOutPath`].
    Path {
        kind: MarkKind,
        segments: Vec<(Vec2, Vec2)>,
        mark: usize,
    },
}

/// How close (screen points) the pointer must be to a [`Placed::Path`] for
/// its note.
pub const PATH_HIT_PX: f32 = 6.0;

/// The straight pieces of an item's line strokes, in world units.
fn line_pieces(item: &crate::Item) -> Vec<(Vec2, Vec2)> {
    use crate::Shape;
    let mut out = Vec::new();
    for p in &item.primitives {
        match &p.shape {
            Shape::Line { a, b } => out.push((*a, *b)),
            Shape::Polyline { points, closed } => {
                out.extend(points.windows(2).map(|w| (w[0], w[1])));
                if *closed && points.len() > 2 {
                    out.push((points[points.len() - 1], points[0]));
                }
            }
            _ => {}
        }
    }
    // A wire's strokes can be collected twice (a cable core draws along its
    // wire): the same piece, in either direction, is veiled once, or the
    // translucent veil would be laid on twice.
    let key = |(a, b): &(Vec2, Vec2)| {
        let (a, b) = (
            a.to_array().map(f32::to_bits),
            b.to_array().map(f32::to_bits),
        );
        if a <= b { (a, b) } else { (b, a) }
    };
    let mut seen = std::collections::BTreeSet::new();
    out.retain(|piece| seen.insert(key(piece)));
    out
}

/// Distance from `c` to the segment `a`-`b`.
pub fn segment_distance(a: Vec2, b: Vec2, c: Vec2) -> f32 {
    let ab = b - a;
    let len2 = ab.length_squared();
    let t = if len2 <= f32::EPSILON {
        0.0
    } else {
        ((c - a).dot(ab) / len2).clamp(0.0, 1.0)
    };
    (a + ab * t).distance(c)
}

/// Places the visible marks for this view. Glyphs of the same kind that
/// land within [`CLUSTER_PX`] of each other become one cluster.
pub fn layout(marks: &Marks, scene: &Scene, view: &Viewport) -> Vec<Placed> {
    if marks.hidden {
        return Vec::new();
    }
    let screen = Aabb::new(Vec2::ZERO, view.size).expand(GLYPH_SIZE + OUTLINE_GAP);
    let mut out = Vec::new();
    let mut cells: BTreeMap<(MarkKind, i32, i32), (Vec2, Vec<usize>)> = BTreeMap::new();
    for (i, m) in marks.list.iter().enumerate() {
        if m.kind == MarkKind::Override && !marks.show_overrides {
            continue;
        }
        if m.kind == MarkKind::LeftOutPath
            && let MarkTarget::Item(id) = m.target
            && let Some(item) = scene.get(id)
        {
            let segments: Vec<(Vec2, Vec2)> = line_pieces(item)
                .into_iter()
                .map(|(a, b)| (view.world_to_screen(a), view.world_to_screen(b)))
                .filter(|(a, b)| Aabb::from_corners(*a, *b).intersects(&screen))
                .collect();
            if !segments.is_empty() {
                out.push(Placed::Path {
                    kind: m.kind,
                    segments,
                    mark: i,
                });
            }
            continue;
        }
        let world = match m.target {
            // The object's own ink, not its tag: a mark sits on the body.
            MarkTarget::Item(id) => match scene.get(id) {
                Some(item) => {
                    let ink = item
                        .primitives
                        .iter()
                        .fold(Aabb::EMPTY, |b, p| b.union(&p.bounds(f32::INFINITY)));
                    if ink.is_empty() {
                        scene.item_bounds(id).unwrap_or(Aabb::EMPTY)
                    } else {
                        ink
                    }
                }
                None => continue,
            },
            MarkTarget::Area(b) => b,
        };
        if world.is_empty() {
            continue;
        }
        let rect = Aabb::from_corners(
            view.world_to_screen(world.min),
            view.world_to_screen(world.max),
        );
        if !rect.intersects(&screen) {
            continue;
        }
        if m.kind.is_glyph() {
            let pos = match m.kind {
                MarkKind::Override => Vec2::new(rect.min.x, rect.min.y),
                MarkKind::Note => Vec2::new(rect.max.x, rect.max.y),
                _ => Vec2::new(rect.max.x, rect.min.y),
            };
            let key = (
                m.kind,
                (pos.x / CLUSTER_PX).floor() as i32,
                (pos.y / CLUSTER_PX).floor() as i32,
            );
            let cell = cells.entry(key).or_insert((pos, Vec::new()));
            cell.1.push(i);
        } else {
            out.push(Placed::Outline {
                kind: m.kind,
                rect: rect.expand(OUTLINE_GAP),
                mark: i,
            });
        }
    }
    for ((kind, ..), (pos, marks)) in cells {
        out.push(Placed::Glyph { kind, pos, marks });
    }
    out
}

/// The proposal outline nearest to `cursor` (screen points) among those with a
/// text, which is shown as the hint; the first one when there is no cursor. A
/// proposal without text never takes the hint, however near the pointer is: the
/// app gives text to the highlighted one only, and its note has to follow Tab
/// wherever the pointer rests (CHW-55).
pub fn nearest_proposal<'a>(
    placed: &'a [Placed],
    cursor: Option<Vec2>,
    marks: &Marks,
) -> Option<&'a Placed> {
    let proposals = placed.iter().filter(|p| {
        matches!(
            p,
            Placed::Outline {
                kind: MarkKind::Proposal,
                mark,
                ..
            } if marks.list.get(*mark).is_some_and(|m| !m.text.is_empty())
        )
    });
    match cursor {
        None => proposals.min_by(|a, b| top_left(a).total_cmp(&top_left(b))),
        Some(c) => proposals.min_by(|a, b| distance(a, c).total_cmp(&distance(b, c))),
    }
}

fn top_left(p: &Placed) -> f32 {
    match p {
        Placed::Outline { rect, .. } => rect.min.y * 1e4 + rect.min.x,
        Placed::Glyph { pos, .. } => pos.y * 1e4 + pos.x,
        Placed::Path { segments, .. } => segments.first().map_or(0.0, |(a, _)| a.y * 1e4 + a.x),
    }
}

fn distance(p: &Placed, c: Vec2) -> f32 {
    match p {
        Placed::Outline { rect, .. } => rect.distance_to_point(c),
        Placed::Glyph { pos, .. } => pos.distance(c),
        Placed::Path { segments, .. } => segments
            .iter()
            .map(|(a, b)| segment_distance(*a, *b, c))
            .fold(f32::INFINITY, f32::min),
    }
}

/// Every glyph under `cursor`: an error and a warning on one device sit at
/// the same spot, and a click must reach both. Errors come first.
pub fn glyphs_at(placed: &[Placed], cursor: Vec2) -> Vec<&Placed> {
    glyphs_within(placed, cursor, GLYPH_SIZE * 0.75)
}

/// [`glyphs_at`] with its own reach in screen points, for a finger.
pub fn glyphs_within(placed: &[Placed], cursor: Vec2, reach: f32) -> Vec<&Placed> {
    let mut found: Vec<&Placed> = placed
        .iter()
        .filter(|p| match p {
            Placed::Glyph { pos, .. } => pos.distance(cursor) <= reach,
            Placed::Outline { .. } | Placed::Path { .. } => false,
        })
        .collect();
    found.sort_by_key(|p| {
        !matches!(
            p,
            Placed::Glyph {
                kind: MarkKind::Error,
                ..
            }
        )
    });
    found
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::scene::{Item, LayerId};
    use crate::shape::{Primitive, Shape};
    use crate::style::Stroke;

    fn scene(n: u64, spacing: f32) -> Scene {
        let mut s = Scene::new();
        for i in 0..n {
            let x = i as f32 * spacing;
            s.insert(
                ItemId(i + 1),
                Item::new(LayerId(0)).with(Primitive::stroked(
                    Shape::rect(Vec2::new(x, 0.0), Vec2::new(x + 4.0, 4.0)),
                    Stroke::default(),
                )),
            );
        }
        s
    }

    fn view(zoom: f32) -> Viewport {
        Viewport {
            center: Vec2::new(10.0, 2.0),
            zoom,
            size: Vec2::new(800.0, 600.0),
            ..Default::default()
        }
    }

    #[test]
    fn glyphs_sit_on_corners_at_screen_size() {
        let s = scene(1, 10.0);
        let marks = Marks {
            list: vec![
                Mark::on(MarkKind::Warning, ItemId(1)),
                Mark::on(MarkKind::Override, ItemId(1)),
            ],
            show_overrides: true,
            ..Default::default()
        };
        for zoom in [1.0, 10.0] {
            let v = view(zoom);
            let placed = layout(&marks, &s, &v);
            let b = s.item_bounds(ItemId(1)).unwrap();
            let tr = v.world_to_screen(Vec2::new(b.max.x, b.min.y));
            let tl = v.world_to_screen(b.min);
            assert!(placed.iter().any(|p| matches!(p,
                Placed::Glyph { kind: MarkKind::Warning, pos, .. } if pos.distance(tr) < 1e-3)));
            assert!(placed.iter().any(|p| matches!(p,
                Placed::Glyph { kind: MarkKind::Override, pos, .. } if pos.distance(tl) < 1e-3)));
        }
    }

    #[test]
    fn glyphs_at_reaches_every_glyph_under_the_cursor_errors_first() {
        let placed = vec![
            Placed::Glyph {
                kind: MarkKind::Warning,
                pos: Vec2::new(100.0, 100.0),
                marks: vec![0],
            },
            Placed::Glyph {
                kind: MarkKind::Error,
                pos: Vec2::new(102.0, 100.0),
                marks: vec![1],
            },
            // Further than 0.75 of a glyph from the cursor.
            Placed::Glyph {
                kind: MarkKind::Error,
                pos: Vec2::new(100.0 + GLYPH_SIZE * 0.75 + 1.0, 100.0),
                marks: vec![2],
            },
        ];
        let found = glyphs_at(&placed, Vec2::new(100.0, 100.0));
        assert_eq!(found.len(), 2);
        assert!(matches!(
            found[0],
            Placed::Glyph { kind: MarkKind::Error, marks, .. } if marks == &vec![1]
        ));
        assert!(matches!(
            found[1],
            Placed::Glyph {
                kind: MarkKind::Warning,
                ..
            }
        ));
        assert!(glyphs_at(&placed, Vec2::new(500.0, 500.0)).is_empty());
    }

    #[test]
    fn a_wider_reach_finds_a_glyph_a_mouse_would_miss() {
        let placed = vec![Placed::Glyph {
            kind: MarkKind::Error,
            pos: Vec2::new(100.0, 100.0),
            marks: vec![0],
        }];
        let near = Vec2::new(100.0 + GLYPH_SIZE, 100.0);
        assert!(glyphs_at(&placed, near).is_empty());
        assert_eq!(glyphs_within(&placed, near, GLYPH_SIZE * 1.5).len(), 1);
    }

    #[test]
    fn overrides_and_everything_hide_on_request() {
        let s = scene(1, 10.0);
        let mut marks = Marks {
            list: vec![
                Mark::on(MarkKind::Override, ItemId(1)),
                Mark::on(MarkKind::Error, ItemId(1)),
            ],
            ..Default::default()
        };
        let placed = layout(&marks, &s, &view(4.0));
        assert_eq!(placed.len(), 1, "overrides wait for Shift+O");
        marks.hidden = true;
        assert!(layout(&marks, &s, &view(4.0)).is_empty());
    }

    #[test]
    fn zoomed_out_glyphs_cluster_into_a_count() {
        let s = scene(20, 10.0);
        let marks = Marks {
            list: (1..=20)
                .map(|i| Mark::on(MarkKind::Warning, ItemId(i)))
                .collect(),
            ..Default::default()
        };
        let near = layout(&marks, &s, &view(8.0));
        let far = layout(&marks, &s, &view(0.2));
        let glyphs = |p: &[Placed]| {
            p.iter()
                .filter(|p| matches!(p, Placed::Glyph { .. }))
                .count()
        };
        assert!(
            glyphs(&far) < glyphs(&near),
            "{} vs {}",
            glyphs(&far),
            glyphs(&near)
        );
        // Every mark is still counted somewhere.
        let counted: usize = far
            .iter()
            .map(|p| match p {
                Placed::Glyph { marks, .. } => marks.len(),
                _ => 0,
            })
            .sum();
        assert_eq!(counted, 20);
    }

    #[test]
    fn proposals_outline_and_the_nearest_gets_the_hint() {
        let s = scene(3, 10.0);
        let marks = Marks {
            list: (1..=3)
                .map(|i| Mark::on(MarkKind::Proposal, ItemId(i)).with_text("↵ accept · Tab next"))
                .collect(),
            ..Default::default()
        };
        let v = view(4.0);
        let placed = layout(&marks, &s, &v);
        assert_eq!(placed.len(), 3);
        let cursor = v.world_to_screen(Vec2::new(22.0, 2.0));
        let Some(Placed::Outline { mark, rect, .. }) =
            nearest_proposal(&placed, Some(cursor), &marks)
        else {
            panic!()
        };
        assert_eq!(*mark, 2);
        // The outline stands off the object by the gap.
        let b = s.item_bounds(ItemId(3)).unwrap();
        assert!((v.world_to_screen(b.min).x - rect.min.x - OUTLINE_GAP).abs() < 1e-3);
    }

    #[test]
    fn the_hint_stays_on_the_texted_proposal_wherever_the_pointer_is() {
        let s = scene(3, 10.0);
        let marks = Marks {
            list: (1..=3)
                .map(|i| {
                    Mark::on(MarkKind::Proposal, ItemId(i)).with_text(if i == 1 {
                        "the highlighted one"
                    } else {
                        ""
                    })
                })
                .collect(),
            ..Default::default()
        };
        let v = view(4.0);
        let placed = layout(&marks, &s, &v);
        let cursor = v.world_to_screen(Vec2::new(22.0, 2.0));
        let Some(Placed::Outline { mark, .. }) = nearest_proposal(&placed, Some(cursor), &marks)
        else {
            panic!()
        };
        assert_eq!(*mark, 0);
    }

    #[test]
    fn removed_ghosts_use_an_area_and_offscreen_marks_are_skipped() {
        let s = scene(1, 10.0);
        let marks = Marks {
            list: vec![
                Mark {
                    kind: MarkKind::Removed,
                    target: MarkTarget::Area(Aabb::new(Vec2::ZERO, Vec2::splat(5.0))),
                    text: String::new(),
                    key: 0,
                },
                Mark {
                    kind: MarkKind::Added,
                    target: MarkTarget::Area(Aabb::new(Vec2::splat(5000.0), Vec2::splat(5001.0))),
                    text: String::new(),
                    key: 0,
                },
                Mark::on(MarkKind::Error, ItemId(99)),
            ],
            ..Default::default()
        };
        let placed = layout(&marks, &s, &view(4.0));
        assert_eq!(placed.len(), 1);
        assert!(matches!(
            placed[0],
            Placed::Outline {
                kind: MarkKind::Removed,
                ..
            }
        ));
    }

    #[test]
    fn a_left_out_wire_is_veiled_along_its_strokes_not_its_box() {
        let mut s = Scene::new();
        let id = ItemId(1);
        // An L-shaped route: its box would also cover the empty corner.
        s.insert(
            id,
            Item::new(LayerId(0)).with(Primitive::stroked(
                Shape::Polyline {
                    points: vec![
                        Vec2::new(0.0, 0.0),
                        Vec2::new(40.0, 0.0),
                        Vec2::new(40.0, 40.0),
                    ],
                    closed: false,
                },
                Stroke::default(),
            )),
        );
        let marks = Marks {
            list: vec![Mark::on(MarkKind::LeftOutPath, id)],
            ..Default::default()
        };
        let placed = layout(&marks, &s, &view(4.0));
        let Some(Placed::Path { segments, .. }) = placed.first() else {
            panic!("{placed:?}");
        };
        assert_eq!(segments.len(), 2);
        // The same strokes twice (a reversed copy too) are veiled once.
        let mut doubled = s.get(id).unwrap().clone();
        doubled.primitives.push(Primitive::stroked(
            Shape::line(Vec2::new(40.0, 40.0), Vec2::new(40.0, 0.0)),
            Stroke::default(),
        ));
        s.insert(id, doubled);
        let placed = layout(&marks, &s, &view(4.0));
        let Some(Placed::Path { segments, .. }) = placed.first() else {
            panic!("{placed:?}");
        };
        assert_eq!(segments.len(), 2, "no piece twice");
        // The empty corner is far from the strokes.
        let corner = view(4.0).world_to_screen(Vec2::new(0.0, 40.0));
        assert!(distance(&placed[0], corner) > PATH_HIT_PX);
        let on = view(4.0).world_to_screen(Vec2::new(20.0, 0.0));
        assert!(distance(&placed[0], on) <= 0.01);
    }
}
