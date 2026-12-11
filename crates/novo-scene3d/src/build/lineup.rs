//! The lineup: the scenes of the sections of a multi-section cabinet put side by side into one
//! scene, the way the sections stand bolted together on the floor.
//!
//! Every section scene is built as before (its plate at the origin, plate surface at z = 0). The
//! lineup moves each one so that
//!
//! * the sections follow each other along X, bodies one [`JOIN_GAP_MM`] apart (two translucent
//!   faces in one plane would flicker),
//! * the floor of every body is at y = 0 (sections of different heights stand on one floor),
//! * the fronts line up: a shallower section moves forward until its door is in the plane of the
//!   deepest section's door,
//! * every section keeps its own door: door `i` is `ItemId(Door, i)` hinged on `door_group(i)`, so
//!   one door opens while its neighbours stay shut.
//!
//! Busbars that run in a section are joined to the busbars of the next section by link bars through
//! the joint, so the lineup shows one continuous main bus (a step in height or depth between two
//! sections is bridged by a riser, so a mismatch is visible rather than hidden).
//!
//! Pure geometry: no project, no GPU. [`super::model::lineup`] reads a project into it.

use std::collections::HashSet;
use std::sync::Arc;

use glam::Vec3;

use super::BUSBAR_TINT;
use crate::scene::{GroupId, Item, ItemId, ItemKind, PlateFrame, Pose, Scene, Shape};

/// Distance between the bodies of two neighbouring sections.
pub const JOIN_GAP_MM: f32 = 1.0;
/// Group ids of door `i` are `1 + i * GROUP_STRIDE`: the first section keeps `DOOR_HINGE`.
pub const GROUP_STRIDE: u32 = 100;
/// Raw ids of the link bars start here (model ids are far below).
const LINK_BASE: u64 = 1 << 48;
/// Raw ids of an item that clashes with an earlier section's are moved up by section * this.
const CLASH_STRIDE: u64 = 1 << 40;

/// The hinge of the door of section `index`.
pub fn door_group(index: usize) -> GroupId {
    GroupId(1 + index as u32 * GROUP_STRIDE)
}

/// One section scene to put in the lineup, with its location tag (`+CAB2`).
#[derive(Debug, Clone)]
pub struct SectionScene {
    pub tag: Arc<str>,
    pub scene: Scene,
}

/// Where a section ended up, in world millimetres.
#[derive(Debug, Clone, PartialEq)]
pub struct SectionExtent {
    pub index: usize,
    pub tag: Arc<str>,
    /// Left and right outside faces of the body.
    pub x0: f32,
    pub x1: f32,
    /// Floor to top of the body.
    pub height: f32,
    /// Back wall to front of the door (the depth of the section).
    pub back_z: f32,
    pub front_z: f32,
    /// How far this section's door opens, in degrees; `None` without a door or when unknown.
    pub door_max_deg: Option<f64>,
    /// Where the section's own scene (plate frame, plate surface at z = 0) moved to: add it to a
    /// plate point in world millimetres to get the lineup position.
    pub origin: Vec3,
}

/// The lineup scene and the extent of each section.
#[derive(Debug, Clone)]
pub struct Lineup {
    pub scene: Scene,
    pub sections: Vec<SectionExtent>,
}

impl Lineup {
    /// The section a scene item belongs to, by where it stands.
    pub fn section_at(&self, x: f32) -> Option<usize> {
        self.sections
            .iter()
            .find(|s| x >= s.x0 && x <= s.x1)
            .map(|s| s.index)
    }

    /// Width of the whole lineup.
    pub fn width(&self) -> f32 {
        match (self.sections.first(), self.sections.last()) {
            (Some(a), Some(b)) => b.x1 - a.x0,
            _ => 0.0,
        }
    }
}

/// A busbar of a section, in world coordinates.
#[derive(Clone, Copy)]
struct Bar {
    x0: f32,
    x1: f32,
    y: f32,
    /// Middle of the bar's depth.
    z: f32,
    /// Bar section: height (y) and depth (z).
    h: f32,
    d: f32,
}

fn is_busbar(i: &Item) -> bool {
    i.id.kind == ItemKind::Rail
        && i.tint == Some(BUSBAR_TINT)
        && i.label.as_deref() == Some("Busbar")
}

/// The horizontal busbars of a moved section scene, top bar first.
fn bars_of(items: &[Item]) -> Vec<Bar> {
    let mut bars: Vec<Bar> = items
        .iter()
        .filter(|i| is_busbar(i))
        // A vertical bar has its length along y: it cannot be joined sideways.
        .filter(|i| (i.pose.rotation.mul_vec3(Vec3::X) - Vec3::X).length() < 1e-3)
        .map(|i| Bar {
            x0: i.pose.translation.x - i.size.x / 2.0,
            x1: i.pose.translation.x + i.size.x / 2.0,
            y: i.pose.translation.y,
            z: i.pose.translation.z + i.size.z / 2.0,
            h: i.size.y,
            d: i.size.z,
        })
        .collect();
    bars.sort_by(|a, b| b.y.total_cmp(&a.y).then(a.z.total_cmp(&b.z)));
    bars
}

/// A box from `a` to `b` (one axis differs) with the bar section around it.
fn span(a: Vec3, b: Vec3, bar: &Bar, n: u64) -> Option<Item> {
    let d = (b - a).abs();
    if d.max_element() < 0.01 {
        return None;
    }
    // Thickness across the bar: `h` in x and y, `d` in z.
    let size = Vec3::new(d.x.max(bar.h), d.y.max(bar.h), d.z.max(bar.d));
    let centre = (a + b) / 2.0;
    let mut item = Item::new(
        ItemId::new(ItemKind::Rail, LINK_BASE + n),
        Shape::Box,
        Pose::at(Vec3::new(centre.x, centre.y, centre.z - size.z / 2.0)),
        size,
    );
    item.tint = Some(BUSBAR_TINT);
    item.class_tint = item.tint;
    item.label = Some(Arc::from("Busbar link"));
    Some(item)
}

/// Puts the sections side by side, left to right in the order given.
pub fn assemble(sections: Vec<SectionScene>) -> Lineup {
    let mut scene = Scene::new(PlateFrame {
        width: 0.0,
        height: 0.0,
    });
    let mut extents: Vec<SectionExtent> = Vec::new();
    let mut seen: HashSet<ItemId> = HashSet::new();
    // The fronts line up on the foremost door of all sections.
    let front_of = |s: &Scene| -> f32 {
        let b = |kind| s.items.iter().find(|i| i.id == ItemId::new(kind, 0));
        b(ItemKind::Door)
            .or(b(ItemKind::Enclosure))
            .map(|i| s.world_bounds(i).max.z)
            .unwrap_or_else(|| s.bounds().max.z)
    };
    let front_ref = sections
        .iter()
        .map(|s| front_of(&s.scene))
        .fold(f32::MIN, f32::max);
    let mut cursor = 0.0_f32;
    let mut tallest = 0.0_f32;
    let mut bars: Vec<Vec<Bar>> = Vec::new();

    for (index, section) in sections.into_iter().enumerate() {
        let SectionScene { tag, scene: mut s } = section;
        let body = s
            .items
            .iter()
            .find(|i| i.id == ItemId::new(ItemKind::Enclosure, 0))
            .or_else(|| s.items.iter().find(|i| i.id.kind == ItemKind::Plate))
            .map(|i| s.world_bounds(i))
            .unwrap_or_else(|| s.bounds());
        let front = front_of(&s);
        let d = Vec3::new(cursor - body.min.x, -body.min.y, front_ref - front);
        let (x0, x1) = (cursor, cursor + (body.max.x - body.min.x));
        extents.push(SectionExtent {
            index,
            tag: tag.clone(),
            x0,
            x1,
            height: body.max.y - body.min.y,
            back_z: body.min.z + d.z,
            front_z: front + d.z,
            door_max_deg: None,
            origin: d,
        });
        cursor = x1 + JOIN_GAP_MM;
        tallest = tallest.max(body.max.y - body.min.y);

        let group = |g: GroupId| GroupId(g.0 + index as u32 * GROUP_STRIDE);
        for g in &mut s.groups {
            g.id = group(g.id);
            g.pivot += d;
        }
        let first = scene.items.len();
        for mut item in std::mem::take(&mut s.items) {
            item.pose.translation += d;
            item.group = item.group.map(group);
            if let Some(p) = &mut item.drag_plane {
                p.origin += d;
            }
            // One enclosure, plate and door per section: the section number is their raw id.
            if matches!(
                item.id.kind,
                ItemKind::Enclosure | ItemKind::Plate | ItemKind::Door
            ) {
                item.id.raw = index as u64;
            }
            if item.id.kind == ItemKind::Enclosure {
                item.label = Some(tag.clone());
            }
            while !seen.insert(item.id) {
                item.id.raw += CLASH_STRIDE;
            }
            scene.items.push(item);
        }
        for mut w in std::mem::take(&mut s.wires) {
            for p in &mut w.points {
                *p += d;
            }
            while !seen.insert(w.id) {
                w.id.raw += CLASH_STRIDE;
            }
            scene.wires.push(w);
        }
        scene.groups.append(&mut s.groups);
        scene.pe_strips.append(&mut s.pe_strips);
        bars.push(bars_of(&scene.items[first..]));
    }

    // Link the k-th bar of a section to the k-th of the next.
    let mut n = 0;
    for pair in 0..extents.len().saturating_sub(1) {
        let joint = (extents[pair].x1 + extents[pair + 1].x0) / 2.0;
        for (a, b) in bars[pair].iter().zip(&bars[pair + 1]) {
            let p = [
                Vec3::new(a.x1, a.y, a.z),
                Vec3::new(joint, a.y, a.z),
                Vec3::new(joint, b.y, a.z),
                Vec3::new(joint, b.y, b.z),
                Vec3::new(b.x0, b.y, b.z),
            ];
            for (k, w) in p.windows(2).enumerate() {
                // The first and the last piece have the bar section of their own side.
                let bar = if k < 2 { a } else { b };
                if let Some(link) = span(w[0], w[1], bar, n) {
                    scene.items.push(link);
                    n += 1;
                }
            }
        }
    }
    scene.frame = PlateFrame {
        width: cursor.max(JOIN_GAP_MM) - JOIN_GAP_MM,
        height: tallest,
    };
    Lineup {
        scene,
        sections: extents,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::build::{DOOR_HINGE, Inputs, Options, from_layout};
    use crate::build::{DuctShape, Shell};
    use novo_layout::state::CabinetLayout;
    use novo_layout::{Plate, Rail};

    fn section(tag: &str, w: f64, h: f64, depth: f64, bar_y: f64) -> SectionScene {
        let mut l = CabinetLayout::new(Plate {
            width: w,
            height: h,
            margin: 10.0,
        });
        l.rails.push(Rail {
            id: 2,
            x: 20.0,
            y: 100.0,
            length: w - 40.0,
            vertical: false,
        });
        let mut inputs = Inputs::default();
        inputs.busbars.push(DuctShape {
            id: 7,
            x: 20.0,
            y: bar_y,
            length: w - 40.0,
            vertical: false,
            width: 30.0,
            height: 10.0,
        });
        let options = Options {
            shell: Shell {
                depth,
                ..Shell::default()
            },
            wires: Vec::new(),
        };
        SectionScene {
            tag: tag.into(),
            scene: from_layout(&l, &inputs, &options),
        }
    }

    fn two() -> Lineup {
        assemble(vec![
            section("+CAB1", 600.0, 800.0, 250.0, 300.0),
            section("+CAB2", 400.0, 1000.0, 300.0, 300.0),
        ])
    }

    #[test]
    fn sections_stand_side_by_side_on_one_floor() {
        let l = two();
        assert_eq!(l.sections.len(), 2);
        assert_eq!(l.sections[0].x0, 0.0);
        assert!((l.sections[0].x1 - 600.0).abs() < 1e-3);
        assert!((l.sections[1].x0 - 601.0).abs() < 1e-3);
        assert!((l.sections[1].x1 - 1001.0).abs() < 1e-3);
        for s in &l.sections {
            let e = l
                .scene
                .get(ItemId::new(ItemKind::Enclosure, s.index as u64))
                .unwrap();
            let b = l.scene.world_bounds(e);
            assert!(b.min.y.abs() < 1e-3, "floor at 0");
            assert!((b.max.y - s.height).abs() < 1e-3);
        }
        assert_eq!(l.scene.frame.height, 1000.0);
        assert!((l.width() - 1001.0).abs() < 1e-3);
    }

    #[test]
    fn fronts_line_up_on_the_deepest_door() {
        let l = two();
        let door = |i| {
            let d = l.scene.get(ItemId::new(ItemKind::Door, i)).unwrap();
            l.scene.world_bounds(d).max.z
        };
        assert!((door(0) - door(1)).abs() < 1e-3);
        assert_eq!(l.sections[0].front_z, l.sections[1].front_z);
        assert!(l.sections[0].back_z > l.sections[1].back_z);
    }

    #[test]
    fn every_section_has_its_own_door_and_hinge() {
        let mut l = two();
        assert!(l.scene.group(DOOR_HINGE).is_some());
        assert!(l.scene.group(door_group(1)).is_some());
        let before = l
            .scene
            .world_bounds(l.scene.get(ItemId::new(ItemKind::Door, 0)).unwrap());
        l.scene.set_group_angle(door_group(1), -1.0);
        let after = l
            .scene
            .world_bounds(l.scene.get(ItemId::new(ItemKind::Door, 0)).unwrap());
        assert_eq!(before, after, "door 0 stays shut");
        let d1 = l.scene.get(ItemId::new(ItemKind::Door, 1)).unwrap();
        assert_eq!(d1.group, Some(door_group(1)));
    }

    #[test]
    fn ids_are_unique_and_clashes_are_moved() {
        let l = two();
        let mut seen = HashSet::new();
        assert!(l.scene.items.iter().all(|i| seen.insert(i.id)));
        // Both sections carry rail 2 and busbar 7: the second ones moved up.
        let rails = l
            .scene
            .items
            .iter()
            .filter(|i| i.id.kind == ItemKind::Rail && i.id.raw < LINK_BASE)
            .count();
        assert_eq!(rails, 4);
    }

    #[test]
    fn busbars_are_joined_through_the_joint() {
        let l = assemble(vec![
            section("+CAB1", 600.0, 800.0, 250.0, 300.0),
            section("+CAB2", 400.0, 800.0, 300.0, 300.0),
        ]);
        let links: Vec<&Item> = l
            .scene
            .items
            .iter()
            .filter(|i| i.label.as_deref() == Some("Busbar link"))
            .collect();
        // Same height in both sections, so one straight run with no riser; the depth
        // differs by the section's own door line-up, which a riser bridges.
        assert!(links.len() >= 2);
        let (a, b) = (l.sections[0].x1, l.sections[1].x0);
        let x0 = links
            .iter()
            .map(|i| l.scene.world_bounds(i).min.x)
            .fold(f32::MAX, f32::min);
        let x1 = links
            .iter()
            .map(|i| l.scene.world_bounds(i).max.x)
            .fold(f32::MIN, f32::max);
        assert!(x0 <= a && x1 >= b, "the link crosses the joint");
    }

    #[test]
    fn a_step_between_sections_gets_a_riser() {
        let l = assemble(vec![
            section("+CAB1", 600.0, 800.0, 250.0, 300.0),
            section("+CAB2", 600.0, 800.0, 250.0, 200.0),
        ]);
        let links = l
            .scene
            .items
            .iter()
            .filter(|i| i.label.as_deref() == Some("Busbar link"))
            .count();
        assert_eq!(links, 3);
    }

    #[test]
    fn one_section_is_the_section_itself() {
        let s = section("+CAB1", 600.0, 800.0, 250.0, 300.0);
        let l = assemble(vec![s.clone()]);
        assert_eq!(l.scene.items.len(), s.scene.items.len());
        assert!(l.scene.get(ItemId::new(ItemKind::Door, 0)).is_some());
        assert!(l.scene.group(DOOR_HINGE).is_some());
    }
}
