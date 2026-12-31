//! Exploded view: the cabinet pulled apart in the order it is built.
//!
//! The plate stays where it is. Rails, ducts, devices and the wires each stand
//! one layer further out than the one before (the order of the printed assembly
//! pack: `crate::assembly`), and the door stands out furthest. Inside a layer
//! the parts are staggered a little in build order, so the first part put on and
//! the last part put on can be told apart. The shell stays, so the picture still
//! reads as one cabinet.
//!
//! It moves a copy for the picture only; the project is never touched, and
//! `spread` 0 gives the scene back unchanged. Wires are lifted as a whole to
//! the layer after the devices (a wire runs between parts that stand in
//! different layers, so a tube cannot follow them all).

use crate::assembly::Step;
use crate::scene::{ItemId, ItemKind, Scene};
use std::collections::BTreeMap;

/// Gap between two layers at full spread, mm.
pub const LAYER_GAP_MM: f32 = 70.0;
/// Share of a gap the build order staggers parts inside a layer.
const STAGGER: f32 = 0.35;

/// Layer a kind stands on: the plate is 0, the shell does not move.
fn layer(kind: ItemKind) -> Option<f32> {
    match kind {
        ItemKind::Rail => Some(1.0),
        ItemKind::Duct => Some(2.0),
        ItemKind::Device => Some(3.0),
        ItemKind::Wire => Some(4.0),
        ItemKind::Door => Some(5.0),
        _ => None,
    }
}

/// Distance each item stands out of its home place, mm, for the steps given.
/// Items the order does not name get the start of their layer. What hangs on a
/// hinge (the door and what is mounted on it) stays with the door.
pub fn offsets(steps: &[Step], scene: &Scene, spread: f32) -> BTreeMap<ItemId, f32> {
    let spread = spread.clamp(0.0, 1.0);
    let gap = LAYER_GAP_MM * spread;
    // Rank of each named part inside its own kind, 0..1 in build order.
    let mut seen: BTreeMap<ItemKind, Vec<ItemId>> = BTreeMap::new();
    for part in steps.iter().filter_map(|s| s.part) {
        seen.entry(part.kind).or_default().push(part);
    }
    let rank = |id: ItemId| -> f32 {
        let list = match seen.get(&id.kind) {
            Some(l) if l.len() > 1 => l,
            _ => return 0.0,
        };
        let at = list.iter().position(|p| *p == id).unwrap_or(0);
        at as f32 / (list.len() - 1) as f32
    };
    let door = layer(ItemKind::Door).unwrap_or_default() * gap;
    scene
        .items
        .iter()
        // What sits on a wall, the roof or the floor stays on it, like the shell.
        .filter(|i| i.group.is_some() || i.drag_plane.is_none())
        .map(|i| (i.id, i.group.is_some()))
        .chain(scene.wires.iter().map(|w| (w.id, false)))
        .filter_map(|(id, hinged)| {
            if hinged {
                return Some((id, door));
            }
            let base = layer(id.kind)?;
            Some((id, (base + STAGGER * rank(id)) * gap))
        })
        .collect()
}

/// The scene pulled apart by `spread` (0 to 1).
pub fn exploded(steps: &[Step], mut scene: Scene, spread: f32) -> Scene {
    if spread <= 0.0 {
        return scene;
    }
    let by = offsets(steps, &scene, spread);
    // The hinge goes out with its door, or an open door would slide sideways.
    let door = layer(ItemKind::Door).unwrap_or_default() * LAYER_GAP_MM * spread.min(1.0);
    for group in &mut scene.groups {
        group.pivot.z += door;
    }
    for item in &mut scene.items {
        if let Some(d) = by.get(&item.id) {
            item.pose.translation.z += d;
        }
    }
    for wire in &mut scene.wires {
        if let Some(d) = by.get(&wire.id) {
            for p in &mut wire.points {
                p.z += d;
            }
        }
    }
    scene
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::scene::{Group, GroupId, Item, Mark, PlateFrame, Pose, Shape, Wire};
    use glam::Vec3;

    fn id(kind: ItemKind, raw: u64) -> ItemId {
        ItemId::new(kind, raw)
    }

    fn scene() -> Scene {
        let mut s = Scene::new(PlateFrame {
            width: 100.0,
            height: 100.0,
        });
        for (kind, raw) in [
            (ItemKind::Enclosure, 0),
            (ItemKind::Plate, 0),
            (ItemKind::Door, 0),
            (ItemKind::Rail, 1),
            (ItemKind::Duct, 3),
            (ItemKind::Device, 4),
            (ItemKind::Device, 5),
            (ItemKind::Device, 6),
        ] {
            s.push(Item::new(
                id(kind, raw),
                Shape::Box,
                Pose::at(Vec3::new(1.0, 2.0, 3.0)),
                Vec3::splat(10.0),
            ));
        }
        s.wires.push(Wire {
            id: id(ItemKind::Wire, 9),
            points: vec![Vec3::ZERO, Vec3::X],
            radius: 1.0,
            tint: None,
            stripe: None,
            mark: Mark::None,
            label: None,
        });
        s
    }

    fn steps() -> Vec<Step> {
        [
            (Some(id(ItemKind::Rail, 1)), "R1"),
            (Some(id(ItemKind::Duct, 3)), "D1"),
            (Some(id(ItemKind::Device, 4)), "-K1"),
            (Some(id(ItemKind::Device, 5)), "-K2"),
            (Some(id(ItemKind::Device, 6)), "-K3"),
            (None, "Wires"),
        ]
        .into_iter()
        .map(|(part, mark)| Step {
            part,
            mark: mark.into(),
            text: String::new(),
        })
        .collect()
    }

    fn z(s: &Scene, kind: ItemKind, raw: u64) -> f32 {
        s.items
            .iter()
            .find(|i| i.id == id(kind, raw))
            .unwrap()
            .pose
            .translation
            .z
    }

    #[test]
    fn no_spread_gives_the_scene_back_unchanged() {
        assert_eq!(exploded(&steps(), scene(), 0.0), scene());
    }

    #[test]
    fn the_shell_and_plate_stay_and_the_layers_stand_out_in_build_order() {
        let e = exploded(&steps(), scene(), 1.0);
        assert_eq!(z(&e, ItemKind::Enclosure, 0), 3.0);
        assert_eq!(z(&e, ItemKind::Plate, 0), 3.0);
        let rail = z(&e, ItemKind::Rail, 1);
        let duct = z(&e, ItemKind::Duct, 3);
        let first = z(&e, ItemKind::Device, 4);
        let last = z(&e, ItemKind::Device, 6);
        let door = z(&e, ItemKind::Door, 0);
        assert!(3.0 < rail && rail < duct && duct < first && first < last && last < door);
        let wire = e.wires[0].points[0].z;
        assert!(
            last < wire && wire < door,
            "wires lie between devices and door"
        );
    }

    #[test]
    fn devices_are_staggered_by_their_place_in_the_order() {
        let e = exploded(&steps(), scene(), 1.0);
        let (a, b, c) = (
            z(&e, ItemKind::Device, 4),
            z(&e, ItemKind::Device, 5),
            z(&e, ItemKind::Device, 6),
        );
        assert!(a < b && b < c);
        assert!((c - a - STAGGER * LAYER_GAP_MM).abs() < 1e-3);
    }

    #[test]
    fn half_the_spread_is_half_the_distance_and_it_is_clamped() {
        let full = z(&exploded(&steps(), scene(), 1.0), ItemKind::Door, 0) - 3.0;
        let half = z(&exploded(&steps(), scene(), 0.5), ItemKind::Door, 0) - 3.0;
        let over = z(&exploded(&steps(), scene(), 7.0), ItemKind::Door, 0) - 3.0;
        assert!((half * 2.0 - full).abs() < 1e-3);
        assert_eq!(over, full);
    }

    #[test]
    fn a_part_the_order_does_not_name_still_moves_with_its_layer() {
        let mut order = steps();
        order.retain(|s| s.part != Some(id(ItemKind::Device, 6)));
        let e = exploded(&order, scene(), 1.0);
        let named = z(&e, ItemKind::Device, 4);
        let missing = z(&e, ItemKind::Device, 6);
        assert!(missing >= named - 1e-3, "not left behind on the plate");
        assert!(missing > 3.0);
    }

    #[test]
    fn moving_in_z_only_keeps_x_and_y() {
        let e = exploded(&steps(), scene(), 1.0);
        let item = e
            .items
            .iter()
            .find(|i| i.id == id(ItemKind::Duct, 3))
            .unwrap();
        assert_eq!(
            (item.pose.translation.x, item.pose.translation.y),
            (1.0, 2.0)
        );
    }

    #[test]
    fn what_hangs_on_the_door_goes_out_with_it_and_so_does_the_hinge() {
        let mut s = scene();
        let hinge = GroupId(1);
        for i in &mut s.items {
            // The door and a button on it (device 6).
            if i.id == id(ItemKind::Door, 0) || i.id == id(ItemKind::Device, 6) {
                i.group = Some(hinge);
            }
        }
        s.groups.push(Group {
            id: hinge,
            pivot: Vec3::new(0.0, 0.0, 200.0),
            axis: Vec3::Y,
            angle: -1.5,
        });
        let world = |s: &Scene, kind, raw| {
            let i = s.get(id(kind, raw)).unwrap();
            s.world_matrix(i).transform_point3(Vec3::ZERO)
        };
        let out = exploded(&steps(), s.clone(), 1.0);
        for (kind, raw) in [(ItemKind::Door, 0), (ItemKind::Device, 6)] {
            let moved = world(&out, kind, raw) - world(&s, kind, raw);
            assert!(
                (moved - Vec3::new(0.0, 0.0, 5.0 * LAYER_GAP_MM)).length() < 0.01,
                "an open door and its button come straight out: {moved:?}"
            );
        }
    }
}
