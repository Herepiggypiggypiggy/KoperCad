//! The camera tour of a lineup in 3D: an overview and one stop in front of each section, from the
//! section extents the 3D scene builder gives (world millimetres, x along the lineup, y up, z out
//! of the front). Pure planning: the stops are positions for the 3D camera; the 3D view does not play
//! them by itself yet.

use std::fmt::Write as _;

use novo_scene3d::build::lineup::Lineup;

/// One place of the tour.
#[derive(Debug, Clone, PartialEq)]
pub struct Stop {
    /// `Overview` or the section tag.
    pub title: String,
    /// Index of the section whose door opens at this stop, `None` for the overview.
    pub open_door: Option<usize>,
    /// How far that door opens, degrees (its limit, at most 100).
    pub door_deg: f64,
    pub eye: [f32; 3],
    pub target: [f32; 3],
    /// Seconds the camera takes to get here from the stop before.
    pub fly_s: f32,
}

const MARGIN: f32 = 1.2;

fn distance_to_fit(width: f32, height: f32, fov_y: f32, aspect: f32) -> f32 {
    let half_v = (fov_y * 0.5).tan();
    let half_h = half_v * aspect;
    let for_h = height * 0.5 / half_v;
    let for_w = width * 0.5 / half_h;
    for_h.max(for_w) * MARGIN
}

/// The tour of a lineup for a lens of `fov_y` radians and a window of `aspect` (width over
/// height). Empty for a lineup without sections.
pub fn plan(lineup: &Lineup, fov_y: f32, aspect: f32) -> Vec<Stop> {
    let (Some(first), Some(last)) = (lineup.sections.first(), lineup.sections.last()) else {
        return Vec::new();
    };
    let height = lineup
        .sections
        .iter()
        .map(|s| s.height)
        .fold(0.0_f32, f32::max);
    let front = lineup
        .sections
        .iter()
        .map(|s| s.front_z)
        .fold(f32::MIN, f32::max);
    let back = lineup
        .sections
        .iter()
        .map(|s| s.back_z)
        .fold(f32::MAX, f32::min);
    let mid_x = (first.x0 + last.x1) * 0.5;
    let mut stops = Vec::new();
    let d = distance_to_fit(lineup.width(), height, fov_y, aspect);
    stops.push(Stop {
        title: "Overview".into(),
        open_door: None,
        door_deg: 0.0,
        eye: [mid_x, height * 0.55, front + d],
        target: [mid_x, height * 0.5, (front + back) * 0.5],
        fly_s: 0.0,
    });
    for s in &lineup.sections {
        let w = s.x1 - s.x0;
        let d = distance_to_fit(w, s.height, fov_y, aspect);
        let cx = (s.x0 + s.x1) * 0.5;
        stops.push(Stop {
            title: s.tag.to_string(),
            open_door: Some(s.index),
            door_deg: s.door_max_deg.unwrap_or(90.0).clamp(0.0, 100.0),
            eye: [cx, s.height * 0.55, s.front_z + d],
            target: [cx, s.height * 0.5, (s.front_z + s.back_z) * 0.5],
            fly_s: 2.5,
        });
    }
    stops
}

/// The tour as plain text, one line per stop.
pub fn report_text(stops: &[Stop], name: &str) -> String {
    let mut out = format!("3D tour of {name}: {} stops\n", stops.len());
    for (i, s) in stops.iter().enumerate() {
        let _ = write!(
            out,
            "{}. {}: eye {:.0}, {:.0}, {:.0} mm, looking at {:.0}, {:.0}, {:.0} mm",
            i + 1,
            s.title,
            s.eye[0],
            s.eye[1],
            s.eye[2],
            s.target[0],
            s.target[1],
            s.target[2]
        );
        if s.open_door.is_some() {
            let _ = write!(out, "; door opens {:.0} degrees", s.door_deg);
        }
        out.push('\n');
    }
    out.push_str("The camera positions are computed from the section sizes of the 3D scene; the 3D view does not play them by itself yet, so this is a list of positions and views to plan the walkthrough with.\n");
    out
}

/// The tour of the open project: `None` for a project with fewer than two enclosures with a plate.
pub fn plan_for_project(
    project: &novo_core::Project,
    fov_y: f32,
    aspect: f32,
) -> Option<Vec<Stop>> {
    let lineup = novo_scene3d::build::model::lineup(project, false)?;
    Some(plan(&lineup, fov_y, aspect))
}

#[cfg(test)]
mod tests {
    use super::*;
    use novo_scene3d::build::lineup::SectionExtent;
    use std::sync::Arc;

    fn lineup() -> Lineup {
        let ext = |i: usize, tag: &str, x0: f32, x1: f32, h: f32| SectionExtent {
            index: i,
            tag: Arc::from(tag),
            x0,
            x1,
            height: h,
            back_z: -300.0,
            front_z: 200.0,
            door_max_deg: if i == 0 { Some(110.0) } else { None },
            origin: glam::Vec3::ZERO,
        };
        Lineup {
            scene: novo_scene3d::scene::Scene::new(novo_scene3d::scene::PlateFrame {
                width: 1.0,
                height: 1.0,
            }),
            sections: vec![
                ext(0, "+CAB1", 0.0, 800.0, 2000.0),
                ext(1, "+CAB2", 801.0, 1601.0, 2000.0),
                ext(2, "+CAB3", 1602.0, 2402.0, 2200.0),
            ],
        }
    }

    #[test]
    fn a_tour_has_an_overview_and_a_stop_per_section() {
        let stops = plan(&lineup(), 35f32.to_radians(), 16.0 / 9.0);
        assert_eq!(stops.len(), 4);
        assert_eq!(stops[0].title, "Overview");
        assert_eq!(stops[0].open_door, None);
        assert_eq!(stops[2].title, "+CAB2");
        assert_eq!(stops[2].open_door, Some(1));
        // The door limit is kept, capped; an unknown limit opens 90 degrees.
        assert_eq!(stops[1].door_deg, 100.0);
        assert_eq!(stops[2].door_deg, 90.0);
    }

    #[test]
    fn every_stop_looks_at_its_section_from_the_front_and_fits_it() {
        let l = lineup();
        let fov = 35f32.to_radians();
        let aspect = 16.0 / 9.0;
        let stops = plan(&l, fov, aspect);
        for (s, ext) in stops[1..].iter().zip(&l.sections) {
            let cx = (ext.x0 + ext.x1) / 2.0;
            assert!((s.eye[0] - cx).abs() < 1e-3 && (s.target[0] - cx).abs() < 1e-3);
            assert!(s.eye[2] > ext.front_z);
            // The section's height fits the view at that distance.
            let d = s.eye[2] - s.target[2];
            let seen = 2.0 * d * (fov * 0.5).tan();
            assert!(seen >= ext.height, "{seen} < {}", ext.height);
        }
        // The overview is farther back than any single stop and shows the whole width.
        let over = &stops[0];
        let d = over.eye[2] - over.target[2];
        assert!(2.0 * d * (fov * 0.5).tan() * aspect >= l.width());
        assert!(over.eye[2] > stops[1].eye[2]);
    }

    #[test]
    fn an_empty_lineup_has_no_tour_and_the_report_lists_the_stops() {
        let empty = Lineup {
            scene: novo_scene3d::scene::Scene::new(novo_scene3d::scene::PlateFrame {
                width: 1.0,
                height: 1.0,
            }),
            sections: vec![],
        };
        assert!(plan(&empty, 0.6, 1.5).is_empty());
        let stops = plan(&lineup(), 0.6, 1.5);
        let t = report_text(&stops, "Test");
        assert!(t.contains("4 stops") && t.contains("+CAB3") && t.contains("door opens"));
    }
}
