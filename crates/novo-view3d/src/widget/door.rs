//! Part of the former single-file `widget.rs`; no behaviour change.

use super::*;

impl View3d {
    /// Swings the hinge group (the door) to `angle` radians, easing unless
    /// reduced motion is on. This is view state: the project is not touched
    /// and the angle outlives scene rebuilds. `open_angle` gives the signed
    /// angle for "open by N degrees".
    pub fn set_door(&mut self, group: GroupId, angle: f32, now: f64, reduced: bool) {
        match &mut self.door {
            Some(d) if d.group == group => d.set_target(angle, now, reduced),
            _ => {
                // First use: start from the angle the scene has (closed).
                let mut d = DoorAnim::at(group, 0.0);
                d.set_target(angle, now, reduced);
                self.door = Some(d);
            }
        }
    }

    /// Eases to a view that frames the cabinet with the hinge `group` turned
    /// to `angle` (radians, as `open_angle` gives it): for the moment the
    /// door is first opened, so the open leaf is not cut off by the view; a
    /// view that already shows it all stays as it is.
    pub fn fit_with_door(
        &mut self,
        scene: &Scene,
        group: GroupId,
        angle: f32,
        now: f64,
        reduced: bool,
    ) {
        let open = scene.bounds_with_group_angle(group, angle);
        // Left alone while the open door is already in view, below the toolbar.
        let bounds = scene.bounds();
        let inside = open.corners().iter().all(|c| {
            self.camera
                .project(*c, self.last_aspect, &bounds)
                .is_some_and(|(ndc, _)| {
                    ndc.x.abs() <= 1.0 && ndc.y >= -1.0 && ndc.y <= 1.0 - 2.0 * self.top_inset
                })
        });
        if inside {
            return;
        }
        let mut to = self.camera;
        to.fit_below(&open, self.last_aspect, self.top_inset);
        self.animate_to(to, now, reduced);
    }

    /// The door angle being shown (radians), if the view drives one.
    pub fn door_angle(&self, now: f64) -> Option<f32> {
        self.door.as_ref().map(|d| d.angle(now))
    }

    /// Hands the door back to the scene's own angle.
    pub fn release_door(&mut self) {
        self.door = None;
        self.door_scene = None;
    }

    /// The scene to draw: the given one, or a copy with the door at its
    /// animated angle.
    pub(super) fn with_door(
        &mut self,
        scene: &Arc<Scene>,
        now: f64,
        ctx: &egui::Context,
    ) -> Arc<Scene> {
        let Some(door) = self.door else {
            return scene.clone();
        };
        let angle = door.angle(now);
        if door.animating(now) {
            ctx.request_repaint();
        }
        if scene.group(door.group).is_none_or(|g| g.angle == angle) {
            return scene.clone();
        }
        let same_source = matches!(&self.door_scene, Some((src, _)) if Arc::ptr_eq(src, scene));
        if !same_source {
            self.door_scene = Some((scene.clone(), Arc::new((**scene).clone())));
        }
        let (_, adjusted) = self.door_scene.as_mut().expect("just set");
        Arc::make_mut(adjusted).set_group_angle(door.group, angle);
        adjusted.clone()
    }
}
