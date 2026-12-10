//! Machine scenes: a machine drawn from plain data (parts of boxes in a tree, joints that slide
//! or turn with named signals), so the Machine view can show any machine, not only the crane.
//!
//! A scene is a list of parts. A part has a position in its parent (the world when it has none),
//! a box of its own, a fixed turn and optionally one joint: a slide along an axis or a turn about
//! one, driven by a signal. A signal is a named number (a travel axis position in m, a hoist
//! height, or a value the person sets by hand). The world is x along the machine, y up, z across,
//! in metres in the file and in millimetres in the [`Scene`] this builds.
//!
//! The picture is a picture: boxes, no mass, no collision, no timing of its own. The numbers come
//! from the simulation that drives the signals. Pure data, no GPU, tested headless.

use crate::scene::{Item, ItemId, ItemKind, PlateFrame, Pose, Scene, Shape};
use glam::{Mat4, Quat, Vec3};
use serde::Deserialize;

/// What a signal's value comes from.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum SignalSource {
    /// Set by hand with a slider.
    #[default]
    Manual,
    /// The position in metres of a travel axis of a Drive run, picked in the window.
    Travel,
}

/// A named number that moves joints.
#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct Signal {
    pub id: String,
    /// What the window calls it; the id when empty.
    #[serde(default)]
    pub label: String,
    #[serde(default)]
    pub source: SignalSource,
    /// Unit shown beside the value ("m", "deg").
    #[serde(default)]
    pub unit: String,
    #[serde(default)]
    pub min: f64,
    #[serde(default = "one")]
    pub max: f64,
    /// Value at the start.
    #[serde(default)]
    pub start: f64,
}

fn one() -> f64 {
    1.0
}

impl Signal {
    /// The label for lists.
    pub fn title(&self) -> &str {
        if self.label.is_empty() {
            &self.id
        } else {
            &self.label
        }
    }
}

/// How a joint moves its part.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum JointKind {
    /// Slides along the axis, in metres.
    Slide,
    /// Turns about the axis through the part's position, in degrees.
    Turn,
}

/// One joint: the part moves by `signal * scale + offset` along or about `axis`.
#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct Joint {
    pub kind: JointKind,
    pub axis: [f32; 3],
    pub signal: String,
    #[serde(default = "one32")]
    pub scale: f32,
    #[serde(default)]
    pub offset: f32,
}

fn one32() -> f32 {
    1.0
}

/// One box of the machine.
#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct Part {
    pub id: String,
    /// The part this one moves with; none for a part that stands in the world.
    #[serde(default)]
    pub parent: Option<String>,
    /// Origin of the part in its parent, m.
    #[serde(default)]
    pub at: [f32; 3],
    /// Fixed turn about x, y, z in degrees, applied after the joint.
    #[serde(default)]
    pub turn_deg: [f32; 3],
    /// Where the box starts from the part's origin, m.
    #[serde(default)]
    pub from: [f32; 3],
    /// The box extents along x, y, z, m.
    pub size: [f32; 3],
    #[serde(default = "grey")]
    pub color: [u8; 3],
    #[serde(default)]
    pub label: String,
    #[serde(default)]
    pub joint: Option<Joint>,
}

fn grey() -> [u8; 3] {
    [150, 156, 166]
}

/// A machine to draw.
#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct MachineScene {
    pub id: String,
    pub title: String,
    #[serde(default, rename = "signal")]
    pub signals: Vec<Signal>,
    #[serde(default, rename = "part")]
    pub parts: Vec<Part>,
    /// What this picture leaves out, shown under "Picture, not measurement".
    #[serde(default)]
    pub leaves_out: Vec<String>,
}

/// Why a scene text was not taken.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SceneError(pub String);

impl std::fmt::Display for SceneError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for SceneError {}

const MAX_PARTS: usize = 2000;

impl MachineScene {
    /// Reads a scene from TOML and checks it.
    pub fn from_toml(text: &str) -> Result<Self, SceneError> {
        let scene: MachineScene =
            toml::from_str(text).map_err(|e| SceneError(format!("scene text: {e}")))?;
        scene.check()?;
        Ok(scene)
    }

    /// Ids unique, parents known and acyclic, joints name a signal and an axis, sizes positive.
    pub fn check(&self) -> Result<(), SceneError> {
        let err = |m: String| Err(SceneError(m));
        if self.parts.is_empty() {
            return err("the scene has no parts".into());
        }
        if self.parts.len() > MAX_PARTS {
            return err(format!("more than {MAX_PARTS} parts"));
        }
        for (i, s) in self.signals.iter().enumerate() {
            if self.signals[..i].iter().any(|o| o.id == s.id) {
                return err(format!("signal {} twice", s.id));
            }
            if !(s.min.is_finite() && s.max.is_finite() && s.start.is_finite() && s.min < s.max) {
                return err(format!(
                    "signal {}: range must be finite with min < max",
                    s.id
                ));
            }
        }
        for (i, p) in self.parts.iter().enumerate() {
            if self.parts[..i].iter().any(|o| o.id == p.id) {
                return err(format!("part {} twice", p.id));
            }
            let finite =
                p.at.iter()
                    .chain(&p.from)
                    .chain(&p.turn_deg)
                    .all(|v| v.is_finite());
            if !finite || !p.size.iter().all(|v| v.is_finite() && *v > 0.0) {
                return err(format!(
                    "part {}: numbers must be finite and size above 0",
                    p.id
                ));
            }
            if let Some(parent) = &p.parent
                && !self.parts.iter().any(|o| &o.id == parent)
            {
                return err(format!("part {}: unknown parent {parent}", p.id));
            }
            if let Some(j) = &p.joint {
                if !self.signals.iter().any(|s| s.id == j.signal) {
                    return err(format!("part {}: unknown signal {}", p.id, j.signal));
                }
                let a = Vec3::from(j.axis);
                if !a.is_finite()
                    || a.length() < 1e-6
                    || !j.scale.is_finite()
                    || !j.offset.is_finite()
                {
                    return err(format!(
                        "part {}: joint axis, scale or offset is not usable",
                        p.id
                    ));
                }
            }
        }
        // A parent chain longer than the part count has a loop.
        for p in &self.parts {
            let mut at = p;
            for _ in 0..=self.parts.len() {
                match at.parent.as_deref().and_then(|id| self.part(id)) {
                    Some(up) => at = up,
                    None => break,
                }
                if std::ptr::eq(at, p) {
                    return err(format!("part {} is its own ancestor", p.id));
                }
            }
        }
        Ok(())
    }

    fn part(&self, id: &str) -> Option<&Part> {
        self.parts.iter().find(|p| p.id == id)
    }

    /// The start value of every signal, in order.
    pub fn start_values(&self) -> Vec<f64> {
        self.signals.iter().map(|s| s.start).collect()
    }

    /// World matrix of part `i` (metres) for the signal values (same order as `signals`; a
    /// missing value counts as the signal's start).
    fn world(&self, i: usize, values: &[f64]) -> Mat4 {
        let p = &self.parts[i];
        let up = match p.parent.as_deref() {
            Some(id) => self
                .parts
                .iter()
                .position(|o| o.id == id)
                .map_or(Mat4::IDENTITY, |k| self.world(k, values)),
            None => Mat4::IDENTITY,
        };
        let motion = p.joint.as_ref().map_or(Mat4::IDENTITY, |j| {
            let k = self.signals.iter().position(|s| s.id == j.signal);
            let v = k.map_or(0.0, |k| {
                let s = &self.signals[k];
                values
                    .get(k)
                    .copied()
                    .unwrap_or(s.start)
                    .clamp(s.min, s.max)
            });
            let amount = v as f32 * j.scale + j.offset;
            let axis = Vec3::from(j.axis).normalize_or_zero();
            match j.kind {
                JointKind::Slide => Mat4::from_translation(axis * amount),
                JointKind::Turn => Mat4::from_axis_angle(axis, amount.to_radians()),
            }
        });
        let fixed = Quat::from_euler(
            glam::EulerRot::XYZ,
            p.turn_deg[0].to_radians(),
            p.turn_deg[1].to_radians(),
            p.turn_deg[2].to_radians(),
        );
        up * Mat4::from_translation(Vec3::from(p.at)) * motion * Mat4::from_quat(fixed)
    }

    /// The scene for one frame, in millimetres. A scene that failed [`check`](Self::check) gives
    /// what it can: unknown parents stand in the world.
    pub fn build(&self, values: &[f64]) -> Scene {
        let mut scene = Scene::new(PlateFrame {
            width: 1000.0,
            height: 1000.0,
        });
        for (i, p) in self.parts.iter().enumerate() {
            let m = self.world(i, values);
            // The scene's box is centred in x and y of its own frame and runs from 0 to size.z;
            // turning its z to world y (as the crane builder does) puts the box on the part's
            // from-corner. Millimetres from here on.
            let size = Vec3::from(p.size) * 1000.0;
            let from = Vec3::from(p.from) * 1000.0;
            let mut mm = m;
            mm.w_axis = (m.w_axis.truncate() * 1000.0).extend(1.0);
            let to_corner =
                Mat4::from_translation(from + Vec3::new(size.x * 0.5, 0.0, size.z * 0.5))
                    * Mat4::from_quat(Quat::from_rotation_x(-std::f32::consts::FRAC_PI_2));
            let (_, rotation, translation) = (mm * to_corner).to_scale_rotation_translation();
            let mut item = Item::new(
                ItemId::new(ItemKind::Other, 1 + i as u64),
                Shape::Box,
                Pose {
                    translation,
                    rotation,
                },
                Vec3::new(size.x, size.z, size.y),
            );
            item.tint = Some(p.color);
            if !p.label.is_empty() {
                item.label = Some(p.label.as_str().into());
            }
            scene.push(item);
        }
        scene
    }
}

/// The scenes the program ships.
pub const BUILT_IN: &[(&str, &str)] = &[
    ("linear-axis", include_str!("../scenes/linear-axis.toml")),
    ("slewing-arm", include_str!("../scenes/slewing-arm.toml")),
];

/// The shipped scenes, parsed. A broken shipped scene is a bug the tests catch, so it is skipped
/// here rather than panicking in the app.
pub fn built_in() -> Vec<MachineScene> {
    BUILT_IN
        .iter()
        .filter_map(|(_, t)| MachineScene::from_toml(t).ok())
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn scene(extra: &str) -> String {
        format!(
            r#"
id = "t"
title = "Test"
[[signal]]
id = "x"
max = 2.0
[[signal]]
id = "a"
min = -180.0
max = 180.0
[[part]]
id = "base"
size = [1.0, 0.1, 0.5]
[[part]]
id = "car"
parent = "base"
at = [0.0, 0.1, 0.0]
size = [0.2, 0.2, 0.2]
joint = {{ kind = "slide", axis = [1,0,0], signal = "x" }}
{extra}
"#
        )
    }

    fn centre(s: &Scene, k: usize) -> Vec3 {
        s.world_bounds(&s.items[k]).center()
    }

    #[test]
    fn slide_moves_the_part_in_millimetres() {
        let m = MachineScene::from_toml(&scene("")).unwrap();
        let a = centre(&m.build(&[0.0, 0.0]), 1);
        let b = centre(&m.build(&[1.5, 0.0]), 1);
        assert!(((b - a).x - 1500.0).abs() < 0.01, "{a} {b}");
        assert!((b - a).y.abs() < 0.01 && (b - a).z.abs() < 0.01);
        // The box sits on its corner: x 0..200, y 100..300 mm at the start.
        let bb = m.build(&[0.0, 0.0]);
        let bb = bb.world_bounds(&bb.items[1]);
        assert!(
            (bb.min.x - 0.0).abs() < 0.01 && (bb.max.x - 200.0).abs() < 0.01,
            "{bb:?}"
        );
        assert!(
            (bb.min.y - 100.0).abs() < 0.01 && (bb.max.y - 300.0).abs() < 0.01,
            "{bb:?}"
        );
        assert!(
            (bb.min.z - 0.0).abs() < 0.01 && (bb.max.z - 200.0).abs() < 0.01,
            "{bb:?}"
        );
    }

    #[test]
    fn value_is_clamped_to_the_signal_range() {
        let m = MachineScene::from_toml(&scene("")).unwrap();
        let a = centre(&m.build(&[2.0, 0.0]), 1);
        let b = centre(&m.build(&[9.0, 0.0]), 1);
        assert!((a - b).length() < 1e-3);
        // A missing value counts as the start.
        let c = centre(&m.build(&[]), 1);
        let d = centre(&m.build(&[0.0, 0.0]), 1);
        assert!((c - d).length() < 1e-3);
    }

    #[test]
    fn turn_of_ninety_degrees_swings_a_child_about_the_parent_origin() {
        let text = scene(
            r#"
[[part]]
id = "arm"
at = [1.0, 0.0, 0.0]
size = [0.1, 0.1, 0.1]
joint = { kind = "turn", axis = [0,1,0], signal = "a" }
[[part]]
id = "tip"
parent = "arm"
at = [1.0, 0.0, 0.0]
size = [0.1, 0.1, 0.1]
"#,
        );
        let m = MachineScene::from_toml(&text).unwrap();
        let tip = |deg: f64| centre(&m.build(&[0.0, deg]), 3);
        let p0 = tip(0.0);
        let p90 = tip(90.0);
        // Pivot at x = 1000; the tip 1000 mm along the arm, its box centre 50 mm further. A turn of +90 deg about y takes +x
        // to -z.
        assert!((p0.x - 2050.0).abs() < 0.1, "{p0}");
        assert!(
            (p90.x - 1050.0).abs() < 0.1 && (p90.z + 1050.0).abs() < 0.1,
            "{p90}"
        );
        assert!((p0.y - p90.y).abs() < 1e-3);
    }

    #[test]
    fn bad_scenes_are_refused_with_the_part_named() {
        let cases = [("parent = \"nobody\"", "unknown parent")];
        for (extra, want) in cases {
            let t = scene(&format!("[[part]]\nid = \"z\"\nsize = [1,1,1]\n{extra}\n"));
            let e = MachineScene::from_toml(&t).unwrap_err().0;
            assert!(e.contains(want) && e.contains("part z"), "{e}");
        }
        let dup = scene("[[part]]\nid = \"base\"\nsize = [1,1,1]\n");
        assert!(
            MachineScene::from_toml(&dup)
                .unwrap_err()
                .0
                .contains("twice")
        );
        let sig = scene(
            "[[part]]\nid = \"q\"\nsize = [1,1,1]\njoint = { kind = \"slide\", axis = [1,0,0], signal = \"nope\" }\n",
        );
        assert!(
            MachineScene::from_toml(&sig)
                .unwrap_err()
                .0
                .contains("unknown signal")
        );
        let flat = scene("[[part]]\nid = \"q\"\nsize = [1,0,1]\n");
        assert!(MachineScene::from_toml(&flat).is_err());
        let axis = scene(
            "[[part]]\nid = \"q\"\nsize = [1,1,1]\njoint = { kind = \"turn\", axis = [0,0,0], signal = \"a\" }\n",
        );
        assert!(MachineScene::from_toml(&axis).is_err());
    }

    #[test]
    fn a_loop_of_parents_is_refused() {
        let t = r#"
id = "t"
title = "T"
[[part]]
id = "a"
parent = "b"
size = [1,1,1]
[[part]]
id = "b"
parent = "a"
size = [1,1,1]
"#;
        assert!(
            MachineScene::from_toml(t)
                .unwrap_err()
                .0
                .contains("ancestor")
        );
    }

    #[test]
    fn shipped_scenes_are_valid_and_move() {
        assert_eq!(built_in().len(), BUILT_IN.len());
        for m in built_in() {
            let a = m.build(&m.start_values());
            // Every signal at its top moves at least one part from where the start put it.
            for (k, s) in m.signals.iter().enumerate() {
                let mut v = m.start_values();
                v[k] = s.max;
                let b = m.build(&v);
                let moved = a.items.iter().zip(&b.items).any(|(x, y)| {
                    (x.pose.translation - y.pose.translation).length() > 1.0
                        || x.pose.rotation.angle_between(y.pose.rotation) > 1e-3
                });
                assert!(moved, "{}: signal {} moves nothing", m.id, s.id);
            }
        }
    }
}
