//! Cable entries in the 3D view (`docs/design/cable-entries.md`, slice E4): a gland ring and
//! body on the wall each entry is on, an EMC gland in the copper accent, and a short stub of
//! cable out of every gland that has a cable. The entries come from the structure's
//! `entry.<name>` properties, the same data the Cabinet's Entries tab edits.
//!
//! The gland is drawn at the plate's edge on its wall: the enclosure's wall itself is not in
//! the scene, so the depth along the wall is where the plate stands, not a measurement.

use glam::Vec3;
use novo_core::{Project, StructureId};
use novo_layout::entries::{self, Entry, Side, Source};
use novo_layout::entry_project as ep;
use novo_view3d::{Overlay, OverlayLines, Scene};

const INFO: [u8; 4] = [110, 170, 235, 255];
const EMC: [u8; 4] = [232, 150, 80, 255];
const CABLE: [u8; 4] = [200, 200, 205, 255];
const PROPOSED: [u8; 4] = [150, 150, 160, 255];
/// How far the gland body stands out of the wall and how long the cable stub is, mm.
const BODY_MM: f32 = 18.0;
const STUB_MM: f32 = 60.0;
const SEGMENTS: usize = 24;

/// Where a wall faces, in the scene (x right, y up, z out of the plate).
fn outward(side: Side) -> Vec3 {
    match side {
        Side::Bottom | Side::Floor => -Vec3::Y,
        Side::Top | Side::Roof => Vec3::Y,
        Side::Left => -Vec3::X,
        Side::Right => Vec3::X,
    }
}

/// The glands of `structure` as overlay lines; empty when it has no entries.
pub(in crate::app) fn overlays(
    scene: &Scene,
    project: &Project,
    structure: StructureId,
) -> Vec<Overlay> {
    let (list, _) = ep::read(project, structure);
    if list.is_empty() {
        return Vec::new();
    }
    let needs: Vec<_> = ep::leaving(project, structure)
        .into_iter()
        .filter_map(|(id, (x, y))| {
            novo_routing::entry::cable_need(project, id, novo_routing::Point::new(x, y))
        })
        .collect();
    let assignment = entries::assign(&list, &needs);
    let mut lines = OverlayLines {
        width_px: 2.0,
        order: 21,
        ..OverlayLines::default()
    };
    for e in &list {
        let who: Vec<_> = assignment
            .assigned
            .iter()
            .filter(|a| a.entry == e.name)
            .collect();
        let colour = if e.shield { EMC } else { INFO };
        draw_gland(scene, e, colour, &mut lines);
        if let Some(a) = who.first() {
            let n = outward(e.side);
            let at = scene.frame.world(e.x, e.y, 20.0) + n * BODY_MM;
            let stub = if a.source == Source::Proposed {
                PROPOSED
            } else {
                CABLE
            };
            lines.starts.push(lines.positions.len() as u32);
            for p in [at, at + n * STUB_MM] {
                lines.positions.push(p);
                lines.colors.push(stub);
            }
        }
    }
    vec![Overlay::Lines(lines)]
}

fn draw_gland(scene: &Scene, e: &Entry, colour: [u8; 4], lines: &mut OverlayLines) {
    let n = outward(e.side);
    let centre = scene.frame.world(e.x, e.y, 20.0);
    // Two axes in the wall's plane.
    let a = if n.x != 0.0 { Vec3::Y } else { Vec3::X };
    let b = n.cross(a).normalize_or_zero();
    let r = (e.size.hole_mm() / 2.0) as f32;
    for (offset, radius) in [(0.0, r), (BODY_MM, r * 0.8)] {
        lines.starts.push(lines.positions.len() as u32);
        for i in 0..=SEGMENTS {
            let t = i as f32 / SEGMENTS as f32 * std::f32::consts::TAU;
            lines
                .positions
                .push(centre + n * offset + (a * t.cos() + b * t.sin()) * radius);
            lines.colors.push(colour);
        }
    }
    for t in [0.0_f32, 0.25, 0.5, 0.75] {
        let t = t * std::f32::consts::TAU;
        let dir = a * t.cos() + b * t.sin();
        lines.starts.push(lines.positions.len() as u32);
        lines.positions.push(centre + dir * r);
        lines.positions.push(centre + n * BODY_MM + dir * r * 0.8);
        lines.colors.push(colour);
        lines.colors.push(colour);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_wall_faces_its_own_way() {
        assert_eq!(outward(Side::Bottom), -Vec3::Y);
        assert_eq!(outward(Side::Top), Vec3::Y);
        assert_eq!(outward(Side::Left), -Vec3::X);
        assert_eq!(outward(Side::Right), Vec3::X);
        assert_eq!(outward(Side::Roof), outward(Side::Top));
    }
}
