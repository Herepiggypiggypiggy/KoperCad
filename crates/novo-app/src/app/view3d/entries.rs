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
            // The far end of a cable is not in this scene (a field device or another
            // enclosure), so the stub only says which way it leaves: an arrow, not a length.
            let tip = at + n * STUB_MM;
            let side = n.cross(Vec3::Z).normalize_or_zero() * 8.0;
            for path in [
                vec![at, tip],
                vec![tip - n * 14.0 + side, tip, tip - n * 14.0 - side],
            ] {
                lines.starts.push(lines.positions.len() as u32);
                for p in path {
                    lines.positions.push(p);
                    lines.colors.push(stub);
                }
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

/// Moving a gland in the 3D view: click a gland to pick it up, click the plate edge where it goes
/// (it snaps to the nearest wall, like the Cabinet plate), Esc puts it back. One undo step.
#[derive(Default)]
pub(in crate::app) struct GlandMove {
    /// The entry picked up.
    pub(in crate::app) armed: Option<String>,
    /// Where it would land, plate mm, from the pointer of the last frame.
    pub(in crate::app) landing: Option<(Side, f64, f64)>,
    /// The overlay for the picked-up gland, and the state it was built for.
    pub(in crate::app) marks: Vec<Overlay>,
    pub(in crate::app) shown: (Option<String>, Option<(i64, i64)>),
}

impl GlandMove {
    /// What the overlay depends on.
    pub(in crate::app) fn key(&self) -> (Option<String>, Option<(i64, i64)>) {
        (
            self.armed.clone(),
            self.landing
                .filter(|_| self.armed.is_some())
                .map(|(_, x, y)| (x.round() as i64, y.round() as i64)),
        )
    }

    /// One frame: the pointer on the plate and whether it was clicked. Returns the edit when a
    /// picked-up gland is put down.
    pub(in crate::app) fn step(
        &mut self,
        project: &Project,
        structure: StructureId,
        plate_point: Option<(f64, f64)>,
        clicked: bool,
        escape: bool,
    ) -> Option<crate::app::cabinet::Ask> {
        use crate::app::cabinet::entries::{EntriesView, edge_point, pick};
        let data = EntriesView::light(project, structure);
        let Some(data) = data else {
            self.armed = None;
            self.landing = None;
            return None;
        };
        if escape && self.armed.take().is_some() {
            self.landing = None;
            return None;
        }
        // The picked-up entry may have been removed meanwhile.
        if self
            .armed
            .as_ref()
            .is_some_and(|n| data.entries.iter().all(|e| &e.name != n))
        {
            self.armed = None;
        }
        self.landing = plate_point.map(|(x, y)| edge_point(data.plate, x, y));
        let (x, y) = plate_point?;
        if !clicked {
            return None;
        }
        match self.armed.take() {
            Some(name) => {
                let (side, ex, ey) = self.landing?;
                let mut e = data.entries.iter().find(|e| e.name == name)?.clone();
                if (side, ex.round(), ey.round()) == (e.side, e.x, e.y) {
                    return None;
                }
                (e.side, e.x, e.y) = (side, ex.round(), ey.round());
                Some(crate::app::cabinet::Ask::EntrySet(structure, e))
            }
            None => {
                self.armed = pick(&data, x, y, 10.0);
                None
            }
        }
    }

    /// The picked-up gland drawn at its landing, in white so it reads on any wall.
    pub(in crate::app) fn build(&mut self, scene: &Scene, project: &Project, structure: StructureId) {
        self.shown = self.key();
        self.marks.clear();
        let (Some(name), Some((side, x, y))) = (&self.armed, self.landing) else {
            return;
        };
        let (list, _) = ep::read(project, structure);
        let Some(e) = list.iter().find(|e| &e.name == name) else {
            return;
        };
        let moved = Entry {
            side,
            x,
            y,
            ..e.clone()
        };
        let mut lines = OverlayLines {
            width_px: 3.0,
            order: 24,
            ..OverlayLines::default()
        };
        draw_gland(scene, &moved, [255, 255, 255, 255], &mut lines);
        self.marks.push(Overlay::Lines(lines));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    use novo_core::{DeviceTag, MountingPlate};

    fn project_with_gland() -> (Project, StructureId) {
        let mut p = Project::new("t");
        let (cab, _) = p
            .transact("setup", |tx| {
                let cab = tx.add_structure(DeviceTag::parse("+CAB1").unwrap(), "", true)?;
                tx.set_plate(
                    cab,
                    Some(MountingPlate {
                        width: 600.0,
                        height: 800.0,
                        margin: 10.0,
                    }),
                )?;
                ep::set_entry(
                    tx,
                    cab,
                    &Entry::parse("e1", "bottom 300 800 M25").unwrap(),
                )?;
                Ok(cab)
            })
            .unwrap();
        (p, cab)
    }

    #[test]
    fn click_a_gland_then_the_edge_moves_it_and_esc_puts_it_back() {
        let (p, cab) = project_with_gland();
        let mut g = GlandMove::default();
        // A click away from any gland picks nothing up.
        assert!(g.step(&p, cab, Some((100.0, 400.0)), true, false).is_none());
        assert!(g.armed.is_none());
        // A click on it picks it up; nothing is edited yet.
        assert!(g.step(&p, cab, Some((303.0, 797.0)), true, false).is_none());
        assert_eq!(g.armed.as_deref(), Some("e1"));
        // Hovering shows where it would land: the nearest wall.
        g.step(&p, cab, Some((8.0, 200.0)), false, false);
        assert_eq!(g.landing.map(|l| l.0), Some(Side::Left));
        // A click puts it down: the entry moves to the left wall.
        let ask = g.step(&p, cab, Some((8.0, 200.0)), true, false);
        let Some(crate::app::cabinet::Ask::EntrySet(s, e)) = ask else {
            panic!("a click on the edge puts the gland down");
        };
        assert_eq!((s, e.side, e.x, e.y), (cab, Side::Left, 0.0, 200.0));
        assert!(g.armed.is_none());
        // Esc puts a picked-up gland back without an edit.
        g.step(&p, cab, Some((300.0, 800.0)), true, false);
        assert!(g.armed.is_some());
        assert!(g.step(&p, cab, Some((50.0, 50.0)), false, true).is_none());
        assert!(g.armed.is_none());
    }

    #[test]
    fn each_wall_faces_its_own_way() {
        assert_eq!(outward(Side::Bottom), -Vec3::Y);
        assert_eq!(outward(Side::Top), Vec3::Y);
        assert_eq!(outward(Side::Left), -Vec3::X);
        assert_eq!(outward(Side::Right), Vec3::X);
        assert_eq!(outward(Side::Roof), outward(Side::Top));
    }
}
