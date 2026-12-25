//! Text floor and priority hiding for drawing text.
//!
//! Text is drawn in millimetres, so at "fit" on a small screen tags end up
//! at 5 px. The rule (design direction, drawing text): tags and values never
//! render below [`MIN_TEXT_PX`] on screen. A label that would be smaller is
//! enlarged to the floor, and when that does not work it is hidden by
//! priority instead of drawn unreadable:
//!
//! * a label lifted to the floor is dropped when it would overlap a label
//!   already placed (primary text is placed first, so secondary text gives
//!   way);
//! * secondary text (cross references, pin numbers, notes, wire and cable
//!   numbers) is dropped when reaching the floor would enlarge it by more
//!   than [`SECONDARY_MAX_BOOST`], because a blown-up note is worse than
//!   none.
//!
//! An enlarged label first looks for a place close by where it covers no line and no text
//! ([`crate::label_plan`]). Labels already at or above the floor are never touched.

use glam::Vec2;

use crate::geom::Aabb;

/// Smallest text height on screen, in points.
pub const MIN_TEXT_PX: f32 = 9.0;

/// Clear space kept around enlarged text, in points.
const PAD: f32 = 2.0;

/// The most secondary text is enlarged to reach the floor. Wire numbers are
/// 2 mm high, so with the sheet fitted on a 1366x768 laptop (about 1.9 px per
/// mm) they reach the floor at a boost of 2.4; a limit of 2 hid them there.
/// A 683 x 384 window shows the whole sheet at about 0.9 px per mm, a boost
/// of 5; collisions still hide what does not fit.
pub const SECONDARY_MAX_BOOST: f32 = 5.0;

/// Smallest on-screen height a label may have and still be considered, so
/// that it can be lifted to `floor`: the floor over the biggest boost any
/// text gets. Smaller than that is hidden before any layout work, and the
/// result never exceeds `cull`, the canvas's own cull size.
pub fn candidate_size(floor: f32, cull: f32) -> f32 {
    if floor > 0.0 {
        cull.min(floor / SECONDARY_MAX_BOOST)
    } else {
        cull
    }
}

/// How much a label matters when the room runs out.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord)]
pub enum Priority {
    /// Tags, values, column numbers: always kept.
    #[default]
    Primary,
    /// Cross references, pin numbers, notes, wire and cable numbers.
    Secondary,
}

/// One label that is big enough to be drawn at all.
#[derive(Clone, Copy, Debug)]
pub struct Candidate {
    /// Caller's handle, returned unchanged.
    pub key: usize,
    pub priority: Priority,
    /// Text height on screen at the drawing's scale.
    pub size: f32,
    /// Screen position of the anchor (the point the label grows from).
    pub anchor: Vec2,
    /// Screen box of the label at its own scale.
    pub bounds: Aabb,
    /// The widest the label may grow, as a multiple of its own size (a
    /// table cell's text must stay inside its cell); `f32::INFINITY` for
    /// free text. It is lifted to the floor only as far as this allows,
    /// never below its own size.
    pub max_boost: f32,
    /// A line of text beside a symbol, not a number or a name: hidden when enlarging it would lay it
    /// over [`NOTE_COVERS`] lines or more, as a blown-up note is worse than none.
    pub note: bool,
    /// Text of the page furniture (title block, column numbers): it stays in its field, smaller
    /// rather than moved or left out, as a table cell does.
    pub fixed: bool,
    /// In a table row, which `max_boost` keeps it inside: the text of the next row may be right
    /// under it.
    pub in_row: bool,
    /// The box of the same text in two lines, for a note that may be broken.
    pub wrapped: Option<Aabb>,
    /// The box of the first part of the text with an ellipsis, for a note that may be cut.
    pub cut: Option<Aabb>,
}

/// How the text of a label is drawn.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Form {
    #[default]
    Whole,
    /// In two lines ([`Candidate::wrapped`]).
    TwoLines,
    /// Its first part ([`Candidate::cut`]).
    Cut,
}

impl Candidate {
    fn stays_put(&self) -> bool {
        self.fixed || self.max_boost.is_finite()
    }
}

/// A label that is drawn, and how much to enlarge it (1 when it is at the
/// floor already).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Placed {
    pub key: usize,
    pub boost: f32,
    /// How far it is moved from its anchor; zero for text at its own size.
    pub shift: Vec2,
    pub form: Form,
    /// Where it lies.
    pub bounds: Aabb,
}

/// The furthest an enlarged label is moved along its text, in points: near enough to be read with
/// its symbol.
const MAX_SHIFT: f32 = 14.0;

/// Laying a label over another text is as bad as laying it over this many lines.
const TEXT_COST: u32 = 2;

/// See [`Candidate::note`].
pub const NOTE_COVERS: u32 = 2;

/// [`plan_clear`] on a drawing without lines.
pub fn plan(labels: Vec<Candidate>, floor: f32) -> Vec<Placed> {
    plan_clear(labels, floor, |_, _| 0)
}

/// Decides which labels are drawn, at what size and where. `floor` is
/// [`MIN_TEXT_PX`] in the app; larger labels come first within a priority.
///
/// `covers` counts the lines a label would lie over in a box. An enlarged label takes the place
/// near its own that covers the least and touches no text, the nearest of equals.
pub fn plan_clear(
    mut labels: Vec<Candidate>,
    floor: f32,
    covers: impl Fn(&Candidate, &Aabb) -> u32,
) -> Vec<Placed> {
    labels.sort_by(|a, b| {
        a.priority
            .cmp(&b.priority)
            .then(b.size.total_cmp(&a.size))
            .then(a.key.cmp(&b.key))
    });
    let mut taken = Boxes::default();
    // Where the texts still to come stand at their own size: laid over one of them, a label would
    // take its place (a part number in two lines hid the first row of the contact list under it).
    // A note gives way to the size they will have, with the gap around it.
    let mut own = Boxes::default();
    let mut grown = Boxes::default();
    for l in &labels {
        own.add(l.key, l.bounds);
        let b = scaled(l.anchor, &l.bounds, boost_to(l, floor));
        grown.add(
            l.key,
            Aabb::new(b.min - Vec2::splat(PAD), b.max + Vec2::splat(PAD)),
        );
    }
    let covers = |l: &Candidate, at: &Aabb| {
        let texts = if l.note || l.cut.is_some() {
            &grown
        } else {
            &own
        };
        (covers(l, at), texts.count_others(l.key, at))
    };
    let mut out = Vec::with_capacity(labels.len());
    for l in labels {
        let boost = boost_to(&l, floor);
        if boost > 1.0 {
            if l.priority == Priority::Secondary && boost > SECONDARY_MAX_BOOST {
                continue;
            }
            let placed = place(&l, boost, &taken, &covers).or_else(|| {
                // A cell always shows its text: smaller, down to its own size on the page.
                l.stays_put().then(|| {
                    [0.85, 0.7, 0.55]
                        .into_iter()
                        .map(|k| (boost * k).max(1.0))
                        .find_map(|b| place(&l, b, &taken, &covers))
                        .unwrap_or_else(|| at_own_size(&l))
                })
            });
            let Some(placed) = placed else { continue };
            taken.add(l.key, placed.bounds);
            out.push(placed);
        } else {
            taken.add(l.key, l.bounds);
            out.push(at_own_size(&l));
        }
    }
    out
}

/// How much a label is enlarged to reach `floor`.
fn boost_to(l: &Candidate, floor: f32) -> f32 {
    if l.size >= floor {
        1.0
    } else {
        (floor / l.size.max(1e-3)).min(l.max_boost.max(1.0))
    }
}

fn at_own_size(l: &Candidate) -> Placed {
    Placed {
        key: l.key,
        boost: 1.0,
        shift: Vec2::ZERO,
        form: Form::Whole,
        bounds: l.bounds,
    }
}

/// The best free place for an enlarged label: in one line, in two when that covers less, or cut when
/// that covers less still.
fn place(
    l: &Candidate,
    boost: f32,
    taken: &Boxes,
    covers: &impl Fn(&Candidate, &Aabb) -> (u32, u32),
) -> Option<Placed> {
    // Cost, lines covered, place.
    let mut best: Option<(u32, u32, Placed)> = None;
    for (form, own) in [
        (Form::Whole, Some(l.bounds)),
        (Form::TwoLines, l.wrapped),
        (Form::Cut, l.cut),
    ] {
        let Some(own) = own else { continue };
        let b = scaled(l.anchor, &own, boost);
        // As far as it grew, so it can step back from what it grew into. The text of a cell or a field stays put.
        let step = if l.stays_put() {
            Vec2::ZERO
        } else {
            (b.size() - own.size()).min(Vec2::splat(MAX_SHIFT))
        };
        let mut shifts: Vec<Vec2> = [0.0, -0.5, 0.5, -1.0, 1.0]
            .into_iter()
            .flat_map(|x| [0.0, -0.5, 0.5, -1.0, 1.0].map(|y| Vec2::new(x, y) * step))
            .collect();
        shifts.sort_by(|a, b| a.length_squared().total_cmp(&b.length_squared()));
        shifts.dedup();
        for shift in shifts {
            let at = Aabb::new(b.min + shift, b.max + shift);
            // Text boxes are estimates and glyphs need air: a gap of PAD
            // keeps neighbouring tags from running into each other.
            let pad = Vec2::new(PAD, if l.in_row { 0.0 } else { PAD });
            let padded = Aabb::new(at.min - pad, at.max + pad);
            if taken.hits(&padded) {
                continue;
            }
            let (lines, texts) = covers(l, &at);
            let cost = lines + TEXT_COST * texts;
            if best.as_ref().is_none_or(|(c, ..)| cost < *c) {
                best = Some((
                    cost,
                    lines,
                    Placed {
                        key: l.key,
                        boost,
                        shift,
                        form,
                        bounds: at,
                    },
                ));
            }
            if cost == 0 {
                break;
            }
        }
        if best.as_ref().is_some_and(|(c, ..)| *c == 0) {
            break;
        }
    }
    best.filter(|(_, lines, _)| !l.note || *lines < NOTE_COVERS)
        .map(|(.., p)| p)
}

fn scaled(anchor: Vec2, own: &Aabb, boost: f32) -> Aabb {
    Aabb::new(
        anchor + (own.min - anchor) * boost,
        anchor + (own.max - anchor) * boost,
    )
}

/// Placed boxes in a coarse grid, so a page of thousands of labels does not
/// compare every pair.
#[derive(Default)]
struct Boxes {
    cells: std::collections::HashMap<(i32, i32), Vec<(usize, Aabb)>>,
}

const CELL: f32 = 48.0;

impl Boxes {
    fn range(b: &Aabb) -> (std::ops::RangeInclusive<i32>, std::ops::RangeInclusive<i32>) {
        let c = |v: f32| (v / CELL).floor() as i32;
        (c(b.min.x)..=c(b.max.x), c(b.min.y)..=c(b.max.y))
    }

    fn add(&mut self, key: usize, b: Aabb) {
        let (xs, ys) = Self::range(&b);
        for x in xs {
            for y in ys.clone() {
                self.cells.entry((x, y)).or_default().push((key, b));
            }
        }
    }

    /// How many boxes but that of `key` lie under `b`.
    fn count_others(&self, key: usize, b: &Aabb) -> u32 {
        let (xs, ys) = Self::range(b);
        let mut seen: Vec<usize> = xs
            .flat_map(|x| ys.clone().map(move |y| (x, y)))
            .filter_map(|cell| self.cells.get(&cell))
            .flatten()
            .filter(|(k, o)| *k != key && o.intersects(b))
            .map(|(k, _)| *k)
            .collect();
        seen.sort_unstable();
        seen.dedup();
        seen.len() as u32
    }

    fn hits(&self, b: &Aabb) -> bool {
        let (xs, ys) = Self::range(b);
        xs.into_iter().any(|x| {
            ys.clone().any(|y| {
                self.cells
                    .get(&(x, y))
                    .is_some_and(|v| v.iter().any(|(_, o)| o.intersects(b)))
            })
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn cand(key: usize, priority: Priority, size: f32, at: Vec2, w: f32) -> Candidate {
        Candidate {
            key,
            priority,
            size,
            anchor: at,
            bounds: Aabb::new(at, at + Vec2::new(w, size)),
            max_boost: f32::INFINITY,
            in_row: false,
            note: false,
            fixed: false,
            wrapped: None,
            cut: None,
        }
    }

    #[test]
    fn a_label_kept_to_its_cell_is_lifted_only_as_far_as_the_cell_allows() {
        // Two table headers side by side, each exactly as wide as its cell
        // at its own size. Lifted to the floor both would overlap and one
        // would be dropped; kept to their cells both stay.
        let (size, floor) = (5.0, 9.0);
        let mut a = cand(0, Priority::Primary, size, Vec2::new(0.0, 0.0), 40.0);
        let mut b = cand(1, Priority::Primary, size, Vec2::new(40.0, 0.0), 40.0);
        let both = |a: &Candidate, b: &Candidate| plan(vec![*a, *b], floor).len();
        assert_eq!(both(&a, &b), 1, "free text collides when lifted");
        a.max_boost = 1.0;
        b.max_boost = 1.0;
        let placed = plan(vec![a, b], floor);
        assert_eq!(placed.len(), 2);
        assert!(placed.iter().all(|p| p.boost == 1.0));
    }

    #[test]
    fn an_enlarged_label_steps_off_a_text_that_is_still_to_come() {
        let (size, floor) = (6.0, 9.0);
        let name = cand(0, Priority::Primary, size, Vec2::new(0.0, 0.0), 60.0);
        let row = cand(1, Priority::Secondary, size, Vec2::new(0.0, 7.0), 30.0);
        let placed = plan(vec![name, row], floor);
        assert_eq!(placed.len(), 2, "both are drawn");
        assert!(!placed[0].bounds.intersects(&placed[1].bounds));
    }

    #[test]
    fn the_title_block_shrinks_a_field_name_that_would_run_into_its_value() {
        let (size, floor) = (6.0, 9.0);
        let value = cand(0, Priority::Primary, size, Vec2::new(44.0, 0.0), 40.0);
        let mut name = cand(1, Priority::Primary, size, Vec2::new(0.0, 0.0), 36.0);
        name.fixed = true;
        let placed = plan(vec![value, name], floor);
        let name = placed.iter().find(|p| p.key == 1).expect("drawn");
        assert_eq!(name.shift, Vec2::ZERO);
        assert!(name.boost < floor / size);
    }

    #[test]
    fn wire_numbers_stay_readable_at_the_fit_zoom_of_a_laptop() {
        // 2 mm wire number at 1.9 px/mm is 3.8 px: below the old pre-cull of
        // 4 px and past the old boost limit of 2.
        let size = 2.0 * 1.9;
        assert!(size >= candidate_size(9.0, 4.0));
        let out = plan(
            vec![cand(0, Priority::Secondary, size, Vec2::ZERO, 12.0)],
            9.0,
        );
        assert_eq!(out.len(), 1);
        assert!(out[0].boost * size >= 9.0 - 1e-4);
    }

    #[test]
    fn wire_numbers_stay_readable_with_the_whole_sheet_in_a_683_by_384_window() {
        // About 0.9 px per mm: a 2 mm wire number is 1.8 px.
        let size = 2.0 * 0.9;
        assert!(size >= candidate_size(9.0, 4.0));
        let out = plan(
            vec![cand(0, Priority::Secondary, size, Vec2::ZERO, 12.0)],
            9.0,
        );
        assert_eq!(out.len(), 1);
    }

    #[test]
    fn candidate_size_never_exceeds_the_cull() {
        assert_eq!(candidate_size(9.0, 4.0), 1.8);
        assert_eq!(candidate_size(9.0, 1.0), 1.0);
        assert_eq!(candidate_size(0.0, 4.0), 4.0);
    }

    #[test]
    fn small_text_is_lifted_to_the_floor() {
        let out = plan(vec![cand(0, Priority::Primary, 5.0, Vec2::ZERO, 20.0)], 9.0);
        assert_eq!(out.len(), 1);
        assert!((out[0].boost - 1.8).abs() < 1e-5);
    }

    #[test]
    fn text_at_or_over_the_floor_is_left_alone() {
        let out = plan(
            vec![
                cand(0, Priority::Primary, 9.0, Vec2::ZERO, 20.0),
                cand(1, Priority::Secondary, 14.0, Vec2::new(5.0, 3.0), 20.0),
            ],
            9.0,
        );
        assert_eq!(out.len(), 2, "native-size text is never culled");
        assert!(out.iter().all(|p| p.boost == 1.0));
    }

    #[test]
    fn secondary_text_gives_way_to_a_tag_it_would_overlap() {
        let out = plan(
            vec![
                cand(0, Priority::Secondary, 6.0, Vec2::new(4.0, 2.0), 20.0),
                cand(1, Priority::Primary, 5.0, Vec2::ZERO, 20.0),
            ],
            9.0,
        );
        assert_eq!(out.iter().map(|p| p.key).collect::<Vec<_>>(), vec![1]);
    }

    #[test]
    fn secondary_text_is_hidden_rather_than_blown_up() {
        let out = plan(
            vec![cand(0, Priority::Secondary, 1.5, Vec2::ZERO, 10.0)],
            9.0,
        );
        assert!(out.is_empty());
        let out = plan(vec![cand(0, Priority::Primary, 3.0, Vec2::ZERO, 10.0)], 9.0);
        assert_eq!(out.len(), 1, "a tag is enlarged however far it has to go");
    }

    #[test]
    fn separate_secondary_text_survives_when_there_is_room() {
        let out = plan(
            vec![
                cand(0, Priority::Primary, 5.0, Vec2::ZERO, 20.0),
                cand(1, Priority::Secondary, 5.0, Vec2::new(0.0, 100.0), 20.0),
            ],
            9.0,
        );
        assert_eq!(out.len(), 2);
    }

    #[test]
    fn the_enlarged_box_grows_from_the_anchor() {
        // A 5 px label hanging under a tag with a gap: its anchor is the
        // bottom right corner, so growing 1.8x reaches up into the tag.
        let mut low = cand(1, Priority::Primary, 5.0, Vec2::new(0.0, 9.5), 10.0);
        low.anchor = low.bounds.max;
        let out = plan(
            vec![cand(0, Priority::Primary, 9.0, Vec2::ZERO, 10.0), low],
            9.0,
        );
        assert_eq!(out.len(), 1, "grown to 9 px it would sit on the first tag");
    }
}
