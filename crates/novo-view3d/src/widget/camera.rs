//! Part of the former single-file `widget.rs`; no behaviour change.

use super::*;

impl View3d {
    /// Whether the camera has been put somewhere on purpose (fitted when the
    /// view was first shown, or moved by a fit or a saved view) rather than
    /// still being the default.
    pub fn is_fitted(&self) -> bool {
        !self.needs_fit
    }

    /// Frames the whole scene on the next frame.
    pub fn request_fit(&mut self) {
        self.needs_fit = true;
    }

    /// Eases to a view cube face from where the camera is (`view.iso` and the cube).
    ///
    /// With something selected the view frames the selection, so "front" and
    /// "top" look at what you picked; with nothing selected it frames the
    /// whole scene.
    pub fn go_to(&mut self, preset: ViewPreset, scene: &Scene, now: f64, reduced: bool) {
        let mut to = self.camera;
        feel::enter_standard(&mut to, preset);
        to.fit_below(
            &self.framing_bounds(scene),
            self.last_aspect,
            self.top_inset,
        );
        self.auto_ortho = to.projection == Projection::Orthographic;
        self.animate_to(to, now, reduced);
    }

    /// A standard view framing `bounds` instead of the whole scene (a crane without its floor).
    pub fn go_to_bounds(
        &mut self,
        preset: ViewPreset,
        bounds: &crate::math::Aabb,
        now: f64,
        reduced: bool,
    ) {
        let mut to = self.camera;
        feel::enter_standard(&mut to, preset);
        to.fit_between(bounds, self.last_aspect, self.top_inset, self.bottom_inset);
        self.auto_ortho = to.projection == Projection::Orthographic;
        self.animate_to(to, now, reduced);
    }

    /// Eases the camera to `to` (a saved view).
    pub fn go_to_camera(&mut self, to: Camera, now: f64, reduced: bool) {
        self.auto_ortho = to.projection == Projection::Orthographic;
        self.animate_to(to, now, reduced);
    }

    /// `view.fit`: the selection, or everything when nothing is selected.
    pub fn fit(&mut self, scene: &Scene, now: f64, reduced: bool) {
        let b = self.framing_bounds(scene);
        let mut to = self.camera;
        to.fit_between(&b, self.last_aspect, self.top_inset, self.bottom_inset);
        self.animate_to(to, now, reduced);
    }

    /// The whole scene, whatever is selected: the view got another size (a panel docked
    /// beside it), so it is fitted again; picking a device must not zoom onto it.
    pub fn fit_scene(&mut self, scene: &Scene, now: f64, reduced: bool) {
        let mut to = self.camera;
        to.fit_between(
            &scene.bounds(),
            self.last_aspect,
            self.top_inset,
            self.bottom_inset,
        );
        self.animate_to(to, now, reduced);
    }

    /// Frames the selection with its surroundings: a fit, then backed off so
    /// the neighbouring parts stay in view (a part picked elsewhere is flown
    /// to, not zoomed onto). With nothing selected it is a plain fit.
    pub fn fly_to(&mut self, scene: &Scene, now: f64, reduced: bool) {
        let b = self.framing_bounds(scene);
        let mut to = self.camera;
        to.fit_below(&b, self.last_aspect, self.top_inset);
        if !self.state.selection.is_empty() {
            to.distance *= FLY_TO_CONTEXT;
        }
        self.animate_to(to, now, reduced);
    }

    /// Frames `bounds` (a wire's path, say) with some of what lies around it,
    /// keeping the top and the bottom strip's room clear.
    pub fn frame_bounds(&mut self, bounds: &crate::math::Aabb, now: f64, reduced: bool) {
        if bounds.is_empty() {
            return;
        }
        let mut to = self.camera;
        to.fit_between(bounds, self.last_aspect, self.top_inset, self.bottom_inset);
        to.distance *= FRAME_CONTEXT;
        self.animate_to(to, now, reduced);
    }

    /// What a fit or a standard view frames: the selection, or the scene.
    pub(super) fn framing_bounds(&self, scene: &Scene) -> crate::math::Aabb {
        let mut b = crate::math::Aabb::EMPTY;
        for id in &self.state.selection {
            if let Some(item) = scene.get(*id) {
                b = b.union(&scene.world_bounds(item));
            }
        }
        if b.is_empty() { scene.bounds() } else { b }
    }

    pub(super) fn animate_to(&mut self, to: Camera, now: f64, reduced: bool) {
        // Moving the camera on purpose replaces the first-show fit.
        self.needs_fit = false;
        self.inertia.stop();
        let mut tr = Transition::new(self.camera, to, reduced);
        if tr.done() {
            self.camera = tr.step(0.0);
            self.transition = None;
        } else {
            self.transition = Some(tr);
        }
        self.last_activity = now;
    }

    /// A click on a view cube region: a face goes to its standard view, an
    /// edge or corner turns to that direction in perspective.
    pub(super) fn cube_go(&mut self, hit: CubeHit, scene: &Scene, now: f64, reduced: bool) {
        if let Some(preset) = cube::preset_of(&hit) {
            self.go_to(preset, scene, now, reduced);
        } else {
            let mut to = self.camera;
            feel::look_from(&mut to, hit.eye_dir());
            feel::leave_auto_ortho(&mut to);
            self.auto_ortho = false;
            self.animate_to(to, now, reduced);
        }
    }

    pub(super) fn cube_at(&self, cube_rect: Option<Rect>, p: Pos2) -> Option<CubeHit> {
        let r = cube_rect.filter(|r| r.contains(p))?;
        let half = CUBE_SIZE * 0.5;
        let c = r.center();
        cube::view_cube_hit(&self.camera, [(p.x - c.x) / half, -(p.y - c.y) / half])
    }

    /// Screen position of a world point inside `rect`.
    pub fn project(&self, rect: Rect, scene: &Scene, p: Vec3) -> Option<Pos2> {
        self.project_in(rect, &scene.bounds(), p)
    }

    /// [`project`](Self::project) with the scene bounds at hand: the bounds
    /// walk every item, so code that projects many points takes them once.
    pub(super) fn project_in(
        &self,
        rect: Rect,
        bounds: &crate::math::Aabb,
        p: Vec3,
    ) -> Option<Pos2> {
        let aspect = rect.width() / rect.height().max(1.0);
        let (ndc, _) = self.camera.project(p, aspect, bounds)?;
        Some(Pos2::new(
            rect.min.x + (ndc.x * 0.5 + 0.5) * rect.width(),
            rect.min.y + (0.5 - ndc.y * 0.5) * rect.height(),
        ))
    }

    /// Whether something opaque lies between the camera and the world point
    /// `p` (so a marker drawn there is behind a part). `own` is the item the
    /// point belongs to; it never hides its own point.
    pub fn hidden_behind(&self, rect: Rect, scene: &Scene, p: Vec3, own: Option<ItemId>) -> bool {
        let Some(at) = self.project(rect, scene, p) else {
            return true;
        };
        let aspect = rect.width() / rect.height().max(1.0);
        let ray = self.camera.ray(Self::ndc(rect, at), aspect);
        let reach = (p - ray.origin).dot(ray.dir);
        pick::pick_all(scene, &self.state, &ray)
            .iter()
            .any(|h| !h.translucent && Some(h.id) != own && h.t < reach - 3.0)
    }

    pub(super) fn ndc(rect: Rect, p: Pos2) -> glam::Vec2 {
        glam::Vec2::new(
            (p.x - rect.min.x) / rect.width() * 2.0 - 1.0,
            1.0 - (p.y - rect.min.y) / rect.height() * 2.0,
        )
    }

    pub(super) fn pick_at(&self, rect: Rect, scene: &Scene, p: Pos2) -> Option<Hit> {
        let aspect = rect.width() / rect.height().max(1.0);
        let ray = self.camera.ray(Self::ndc(rect, p), aspect);
        pick::pick(scene, &self.state, &ray, 0)
    }
}
