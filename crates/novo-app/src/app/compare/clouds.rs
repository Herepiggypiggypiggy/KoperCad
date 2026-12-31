//! Clouds round what changed since a revision, drawn on the pages from the Compare window. A
//! cloud is a shape like a frame (`novo_symbols::page_shape`), so it prints, and it is moved,
//! resized and deleted like one. Clouds of an earlier comparison are taken away first.
//!
//! Where the user finds it: File > Revisions > Compare revisions > Draw clouds.

use std::collections::BTreeMap;

use novo_canvas::Aabb;
use novo_canvas::model::item_id;
use novo_core::{
    AnyId, PageId, Point, Project, Result, Text, TextContent, TextPlacement, Tx, Value,
};
use novo_revisions::{ChangeKind, Comparison};
use novo_symbols::Library;
use novo_symbols::page_shape::{PageShape, SHAPE_KEY, ShapeKind, TEXT_COLOR_KEY, color_text};

use crate::app::changes::shown_on;
use crate::app::page_picture::scene_of;
use crate::app::{Level, NovoApp};

/// The property of a cloud this command drew: the index of the revision it was compared with.
const CLOUD_KEY: &str = "revision_cloud";
/// Room between a changed thing and its cloud, in mm.
const ROOM: f32 = 4.0;
/// Clouds nearer to each other than this become one, in mm.
const NEAR: f32 = 6.0;
const RED: [u8; 3] = [0xc6, 0x28, 0x28];

/// The clouds this command drew.
pub(super) fn drawn(project: &Project) -> Vec<AnyId> {
    project
        .texts()
        .filter(|t| t.properties.contains_key(CLOUD_KEY))
        .map(|t| t.id.into())
        .collect()
}

/// Joins boxes that touch or nearly touch until none do.
fn joined(mut boxes: Vec<Aabb>) -> Vec<Aabb> {
    let near = |a: &Aabb, b: &Aabb| {
        a.min.x - NEAR < b.max.x
            && b.min.x - NEAR < a.max.x
            && a.min.y - NEAR < b.max.y
            && b.min.y - NEAR < a.max.y
    };
    let mut out: Vec<Aabb> = Vec::new();
    while let Some(mut one) = boxes.pop() {
        // What it swallowed may reach others now.
        while let Some(at) = out.iter().position(|o| near(o, &one)) {
            one = one.union(&out.swap_remove(at));
        }
        out.push(one);
    }
    out.sort_by(|a, b| {
        (a.min.y, a.min.x)
            .partial_cmp(&(b.min.y, b.min.x))
            .unwrap_or(std::cmp::Ordering::Equal)
    });
    out
}

/// The places to mark on each page of `new`.
pub(super) fn places(
    c: &Comparison,
    old: &Project,
    new: &Project,
    library: Option<&Library>,
) -> BTreeMap<PageId, Vec<Aabb>> {
    let mut by_page: BTreeMap<PageId, Vec<Aabb>> = BTreeMap::new();
    // What went is measured where it stood.
    for (state, gone) in [(old, true), (new, false)] {
        let rows: Vec<_> = c
            .rows
            .iter()
            .filter(|r| matches!(r.kind, ChangeKind::Removed) == gone)
            .filter_map(|r| Some((r.page?, r.id)))
            .filter(|(page, _)| new.page(*page).is_some())
            .collect();
        let mut pages: Vec<PageId> = rows.iter().map(|(page, _)| *page).collect();
        pages.sort();
        pages.dedup();
        for page in pages {
            let scene = scene_of(state, page, library);
            for (_, id) in rows.iter().filter(|(on, _)| *on == page) {
                for shown in shown_on(state, *id, page) {
                    let ours = matches!(shown, AnyId::Text(t)
                        if state.text(t).is_some_and(|t| t.properties.contains_key(CLOUD_KEY)));
                    if ours {
                        continue;
                    }
                    if let Some(b) = scene.scene().item_bounds(item_id(shown)) {
                        by_page.entry(page).or_default().push(b);
                    }
                }
            }
        }
    }
    by_page
        .into_iter()
        .map(|(page, boxes)| (page, joined(boxes)))
        .collect()
}

fn draw(tx: &mut Tx<'_>, page: PageId, area: &Aabb, index: &str) -> Result<()> {
    let at = |v: f32| f64::from(v);
    let from = Point::new(at(area.min.x - ROOM), at(area.min.y - ROOM));
    let to = Point::new(at(area.max.x + ROOM), at(area.max.y + ROOM));
    let content = TextContent::Literal {
        text: String::new(),
    };
    let place = TextPlacement {
        offset: from,
        ..Default::default()
    };
    let text = tx.add_text(page, content, place, None)?;
    let mut shape = PageShape::new(ShapeKind::Cloud, [to.x - from.x, to.y - from.y]);
    shape.color = Some(RED);
    tx.update::<Text>(text, |t| {
        for (key, value) in [
            (SHAPE_KEY, shape.to_text()),
            (TEXT_COLOR_KEY, color_text(RED)),
            (CLOUD_KEY, index.to_owned()),
        ] {
            t.properties.insert(key.into(), Value::Text(value));
        }
    })
}

impl NovoApp {
    /// Draws a cloud round every place of `places`, in the stead of the ones that are there.
    pub(super) fn draw_clouds(&mut self, index: &str, places: &BTreeMap<PageId, Vec<Aabb>>) {
        let Some(doc) = self.backend.document_mut() else {
            return;
        };
        let locked = |p: &Project, page: PageId| p.page(page).is_none_or(|p| p.locked.is_some());
        let skipped = places.keys().filter(|p| locked(doc.project(), **p)).count();
        let done = doc.transact("Draw clouds", |tx| {
            for id in drawn(tx.project()) {
                let page = tx.project().record(id).and_then(|r| r.page());
                if page.is_some_and(|p| !locked(tx.project(), p)) {
                    tx.remove(id)?;
                }
            }
            let mut n = 0;
            for (page, areas) in places {
                if locked(tx.project(), *page) {
                    continue;
                }
                for area in areas {
                    draw(tx, *page, area, index)?;
                    n += 1;
                }
            }
            Ok(n)
        });
        match done {
            Ok((n, changes)) => {
                self.changed_outside_canvas(&changes);
                let clouds = if n == 1 { "cloud" } else { "clouds" };
                let left = match skipped {
                    0 => String::new(),
                    1 => ". 1 locked page was left alone".to_owned(),
                    s => format!(". {s} locked pages were left alone"),
                };
                self.message(
                    Level::Info,
                    format!("Drew {n} {clouds} for the changes since {index}{left}"),
                );
            }
            Err(e) => self.refuse(Level::Error, format!("Draw clouds: {e}")),
        }
    }

    pub(super) fn remove_clouds(&mut self) {
        let Some(doc) = self.backend.document_mut() else {
            return;
        };
        let ids = drawn(doc.project());
        let done = doc.transact("Remove clouds", |tx| {
            ids.iter().try_for_each(|id| tx.remove(*id))
        });
        match done {
            Ok(((), changes)) => self.changed_outside_canvas(&changes),
            Err(e) => self.refuse(Level::Error, format!("Remove clouds: {e}")),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::actions::Action;
    use crate::app::gate1_tests::Drive;
    use novo_canvas::Vec2;
    use novo_revisions::{Comparison, Side, diff, list_of};

    #[test]
    fn boxes_that_nearly_touch_become_one() {
        let at = |x: f32, y: f32| Aabb {
            min: Vec2::new(x, y),
            max: Vec2::new(x + 10.0, y + 10.0),
        };
        let out = joined(vec![
            at(0.0, 0.0),
            at(28.0, 0.0),
            at(14.0, 0.0),
            at(100.0, 80.0),
        ]);
        assert_eq!(out.len(), 2, "{out:?}");
        assert_eq!((out[0].min.x, out[0].max.x), (0.0, 38.0));
    }

    #[test]
    fn a_changed_place_gets_a_cloud_and_the_next_round_replaces_it() {
        let dir = tempfile::tempdir().unwrap();
        let mut d = Drive::new(&dir.path().join("untitled"));
        let ctx = d.ctx.clone();
        d.app.run(&ctx, Action::NewProject);
        d.frame();
        let first = d.place("coil", 60.0, 60.0);
        d.frame();
        let old = d.app.backend.document().unwrap().project().clone();
        d.place("coil", 200.0, 60.0);
        d.frame();
        let round = |d: &Drive| {
            let new = d.app.backend.document().unwrap().project();
            let c = Comparison {
                from: Side::Now,
                to: Side::Now,
                rows: list_of(&diff(&old, new), &old, new),
                sheets: Vec::new(),
                info: Vec::new(),
            };
            places(&c, &old, new, d.app.library())
        };
        let found = round(&d);
        assert_eq!(found.values().map(Vec::len).sum::<usize>(), 1, "{found:?}");
        let area = &found.values().next().unwrap()[0];
        assert!(area.min.x > 150.0 && area.max.x < 260.0, "{area:?}");
        d.app.draw_clouds("A", &found);
        let clouds = |d: &Drive| drawn(d.app.backend.document().unwrap().project()).len();
        assert_eq!(clouds(&d), 1);
        // The cloud itself is no change to mark; what is deleted is.
        d.app
            .canvas
            .schematic()
            .unwrap()
            .select_ids(&[first.into()]);
        d.app.run_command(&ctx, "edit.delete", None);
        d.frame();
        let found = round(&d);
        assert_eq!(found.values().map(Vec::len).sum::<usize>(), 2, "{found:?}");
        d.app.draw_clouds("A", &found);
        assert_eq!(clouds(&d), 2);
        d.app.remove_clouds();
        assert_eq!(clouds(&d), 0);
        d.app.run(&ctx, Action::Undo);
        assert_eq!(clouds(&d), 2);
    }
}
