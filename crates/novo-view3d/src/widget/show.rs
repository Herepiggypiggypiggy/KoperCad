//! Part of the former single-file `widget.rs`; no behaviour change.

use super::*;

impl View3d {
    /// Draws the view in the space `ui` has left and handles its input.
    pub fn show(
        &mut self,
        ui: &mut egui::Ui,
        scene: &Arc<Scene>,
        library: &Arc<MeshLibrary>,
        look: &Look,
        options: ViewOptions,
    ) -> View3dOutput {
        let size = ui.available_size().max(Vec2::splat(32.0));
        let (_, rect) = ui.allocate_space(size);
        // Named after the view, not its place among the widgets: a panel
        // that opens or closes during a drag must not lose the release.
        let id = egui::Id::new(("novo_view3d", self.id));
        let response = ui.interact(rect, id, Sense::click_and_drag());
        let mut out = View3dOutput::new(rect);
        if !is_installed() {
            ui.painter().text(
                rect.center(),
                Align2::CENTER_CENTER,
                "3D view needs a graphics adapter",
                FontId::proportional(14.0),
                ui.visuals().weak_text_color(),
            );
            return out;
        }
        let ctx = ui.ctx().clone();
        let now = ctx.input(|i| i.time);
        let shown = self.with_door(scene, now, &ctx);
        let scene = &shown;
        let dt = ctx.input(|i| i.stable_dt).clamp(0.0, 0.1);
        let reduced = options.reduced_motion;
        let aspect = rect.width() / rect.height().max(1.0);
        self.last_aspect = aspect;
        let before = self.camera;
        let bounds = scene.bounds();

        self.camera_step(&ctx, &response, &bounds, aspect, now, dt);

        let lines_pan = self.state.display.trackpad_pans;
        let (space, alt, (scroll, touch_pan), zoom, hover_pos) = ctx.input(|i| {
            (
                i.key_down(Key::Space),
                i.modifiers.alt,
                split_wheel(
                    i.events.iter().filter_map(|e| match e {
                        egui::Event::MouseWheel {
                            unit,
                            delta,
                            modifiers,
                            ..
                        } => Some((*unit, *delta, modifiers.command)),
                        _ => None,
                    }),
                    lines_pan,
                ),
                i.zoom_delta(),
                i.pointer.hover_pos(),
            )
        });

        let cube_rect =
            (rect.width() >= CUBE_MIN_VIEW && rect.height() >= CUBE_MIN_VIEW).then(|| {
                Rect::from_min_size(
                    Pos2::new(
                        rect.max.x - CUBE_MARGIN - CUBE_SIZE,
                        rect.min.y + CUBE_MARGIN,
                    ),
                    Vec2::splat(CUBE_SIZE),
                )
            });
        let cube_hover = hover_pos.and_then(|p| self.cube_at(cube_rect, p));
        let pointer_on_cube = response
            .interact_pointer_pos()
            .is_some_and(|p| self.cube_at(cube_rect, p).is_some());

        // A lifting finger takes the pointer away in the same frame as its
        // release: a drop or a box ends where it let go.
        let hover_pos = hover_pos.or_else(|| {
            response
                .drag_stopped()
                .then(|| response.interact_pointer_pos())
                .flatten()
        });

        // Two fingers on the view pan and pinch about their centre.
        let fingers = ctx.input(|i| i.multi_touch());
        let pinch = fingers.filter(|t| {
            rect.contains(t.start_pos) && ctx.layer_id_at(t.start_pos) == Some(response.layer_id)
        });
        let (touch_pan, zoom, hover_pos) = two_fingers(
            pinch.as_ref(),
            fingers.is_some(),
            (touch_pan, zoom, hover_pos),
        );

        // A second finger on the view ends what the first had begun, until
        // every finger has lifted.
        let any = ctx.input(|i| i.any_touches());
        self.two_fingers |= pinch.is_some();
        let gesture = self.two_fingers;
        self.two_fingers &= any;
        if gesture {
            self.marquee_from = None;
            self.item_grab = None;
            self.cube_drag = false;
            self.finger_orbit = false;
            self.orbited = false;
            self.inertia.stop();
        }

        let c = Input {
            ctx: &ctx,
            response: &response,
            scene,
            look,
            rect,
            aspect,
            now,
            dt,
            reduced,
            space,
            alt,
            hover_pos,
            cube_rect,
            cube_hover,
            pointer_on_cube,
            touch_pan,
            zoom,
            pinching: pinch.is_some(),
        };
        if !gesture {
            self.start_drag(&c);
            self.orbit_and_pan(&c);
        }
        self.trackpad_pan(&c);
        let scroll = self.wheel(&c, scroll);
        self.zoom_at_pointer(&c, scroll);
        if !gesture {
            self.marquee_and_grab(ui, &c, &mut out);
            self.hover(&c, &mut out);
            self.clicks(&c, &mut out);
        }
        self.keys(&c);
        self.finish(ui, &c, library, (before, bounds, scroll), &mut out);
        out
    }

    /// The first fit, the camera transition and the orbit momentum.
    fn camera_step(
        &mut self,
        ctx: &egui::Context,
        response: &egui::Response,
        bounds: &crate::math::Aabb,
        aspect: f32,
        now: f64,
        dt: f32,
    ) {
        if self.needs_fit && !bounds.is_empty() {
            self.camera
                .fit_between(bounds, aspect, self.top_inset, self.bottom_inset);
            self.needs_fit = false;
            self.transition = None;
            self.last_activity = now;
        }

        // Camera transition and orbit momentum.
        if let Some(tr) = &mut self.transition {
            self.camera = tr.step(dt);
            if tr.done() {
                self.transition = None;
            } else {
                ctx.request_repaint();
            }
            self.last_activity = now;
        }
        if response.is_pointer_button_down_on() {
            self.inertia.stop();
        } else if self.inertia.active() {
            self.inertia.step(&mut self.camera, dt);
            ctx.request_repaint();
            self.last_activity = now;
        }
    }

    /// The drag a press starts: on the cube, or a new orbit.
    fn start_drag(&mut self, c: &Input<'_>) {
        let Input {
            ctx,
            response,
            scene,
            rect,
            space,
            alt,
            cube_rect,
            ..
        } = *c;
        if response.drag_started_by(PointerButton::Primary) {
            let origin = ctx.input(|i| i.pointer.press_origin());
            self.cube_drag = origin.is_some_and(|p| self.cube_at(cube_rect, p).is_some());
            // A finger has no right button: its drag turns the view. Only an
            // item it can move (the move tool) is dragged instead.
            self.finger_orbit = ctx.input(|i| i.any_touches())
                && !self.cube_drag
                && !space
                && !alt
                && origin.is_some_and(|p| self.movable_at(rect, scene, p).is_none());
        }
        if response.drag_started_by(PointerButton::Secondary) {
            self.orbit_travel = 0.0;
        }
    }

    /// Orbit and pan from the drag of this frame.
    fn orbit_and_pan(&mut self, c: &Input<'_>) {
        let Input {
            ctx,
            response,
            rect,
            reduced,
            space,
            alt,
            ..
        } = *c;
        // Orbit and pan.
        let drag = response.drag_delta();
        if drag != Vec2::ZERO {
            let secondary = response.dragged_by(PointerButton::Secondary);
            let orbit = secondary
                || self.cube_drag
                || self.finger_orbit
                || (response.dragged_by(PointerButton::Primary) && alt && !space);
            let pan = response.dragged_by(PointerButton::Middle)
                || (response.dragged_by(PointerButton::Primary) && space && !self.cube_drag);
            if orbit {
                self.transition = None;
                // A short right drag is a click for the context menu.
                self.orbit_travel += drag.length();
                if !secondary || self.orbit_travel >= feel::DRAG_THRESHOLD_PX {
                    if self.auto_ortho {
                        feel::leave_auto_ortho(&mut self.camera);
                        self.auto_ortho = false;
                    }
                    let (dyaw, dpitch) = feel::orbit_delta(drag.x, drag.y);
                    self.camera.orbit(dyaw, dpitch);
                    self.orbited = true;
                }
            } else if pan {
                self.transition = None;
                self.camera.pan(drag.x, drag.y, rect.height());
            }
        }
        if response.drag_stopped() {
            if self.orbited {
                let v = ctx.input(|i| i.pointer.velocity());
                self.inertia = Inertia::release(v.x, v.y, reduced);
            }
            self.orbited = false;
            self.cube_drag = false;
            self.finger_orbit = false;
        }
    }

    /// The item under `p` that a left drag would move.
    fn movable_at(&self, rect: Rect, scene: &Scene, p: Pos2) -> Option<Hit> {
        self.drag_items
            .then(|| self.pick_at(rect, scene, p))
            .flatten()
            .filter(|h| {
                matches!(
                    h.id.kind,
                    ItemKind::Device | ItemKind::Rail | ItemKind::Duct
                )
            })
    }

    /// Two fingers on a trackpad pan.
    fn trackpad_pan(&mut self, c: &Input<'_>) {
        let Input {
            response,
            scene,
            rect,
            touch_pan,
            pinching,
            ..
        } = *c;
        // Two fingers on a trackpad pan (a pinch zooms, below); a mouse wheel
        // zooms.
        if (response.hovered() || pinching) && touch_pan != Vec2::ZERO {
            self.transition = None;
            self.inertia.stop();
            self.camera.pan(touch_pan.x, touch_pan.y, rect.height());
            // A pan never carries the whole scene out of the view.
            let bounds = scene.bounds();
            if !bounds.is_empty() {
                self.camera.target = self.camera.target.clamp(bounds.min, bounds.max);
            }
        }
    }

    /// A mouse wheel notch spread over a few frames; returns the scroll of this frame.
    fn wheel(&mut self, c: &Input<'_>, scroll: f32) -> f32 {
        let Input {
            ctx, response, dt, ..
        } = *c;
        // A notch is spread over a few frames, as egui does for scrolling.
        let scroll = if response.hovered() {
            smooth_wheel(&mut self.wheel_pending, scroll, dt)
        } else {
            self.wheel_pending = 0.0;
            0.0
        };
        if self.wheel_pending != 0.0 {
            ctx.request_repaint();
        }
        scroll
    }

    /// Zoom towards the pointer.
    fn zoom_at_pointer(&mut self, c: &Input<'_>, scroll: f32) {
        let Input {
            response,
            scene,
            rect,
            aspect,
            hover_pos,
            zoom,
            pinching,
            ..
        } = *c;
        // Zoom towards the pointer.
        if (response.hovered() || pinching) && (scroll != 0.0 || zoom != 1.0) {
            let factor = feel::zoom_factor(scroll / POINTS_PER_NOTCH) / zoom;
            let pointer = hover_pos.unwrap_or(rect.center());
            let anchor = self.pick_at(rect, scene, pointer).map(|h| h.point);
            self.transition = None;
            self.inertia.stop();
            // The scene stays within ten times its diagonal, and zooming out
            // never slides its middle off the view.
            let bounds = scene.bounds();
            let farthest = if bounds.is_empty() {
                crate::camera::MAX_DISTANCE
            } else {
                (bounds.max - bounds.min).length() * 10.0
            };
            self.camera
                .zoom_at_within(factor, Self::ndc(rect, pointer), aspect, anchor, farthest);
            if !bounds.is_empty() && factor > 1.0 {
                self.camera.target = self.camera.target.clamp(bounds.min, bounds.max);
            }
        }
    }

    /// The marquee, and an item grabbed to be dragged across the plate.
    fn marquee_and_grab(&mut self, ui: &mut egui::Ui, c: &Input<'_>, out: &mut View3dOutput) {
        let Input {
            ctx,
            response,
            scene,
            look,
            rect,
            aspect,
            space,
            alt,
            hover_pos,
            ..
        } = *c;
        // Marquee: a plain left drag.
        let plain_left = response.dragged_by(PointerButton::Primary)
            && !alt
            && !space
            && !self.cube_drag
            && !self.finger_orbit;
        if response.drag_started_by(PointerButton::Primary)
            && !alt
            && !space
            && !self.cube_drag
            && !self.finger_orbit
        {
            let press = ctx.input(|i| i.pointer.press_origin());
            let grabbed = press.and_then(|p| self.movable_at(rect, scene, p).map(|h| (p, h)));
            match grabbed {
                Some((p, hit)) => {
                    let ray = self.camera.ray(Self::ndc(rect, p), aspect);
                    let plane = scene.get(hit.id).and_then(|i| i.drag_plane);
                    let start = crate::drag_plane::drag_point(&ray, plane.as_ref(), &scene.frame);
                    self.item_grab = start.map(|s| (hit.id, s, plane));
                }
                None => self.marquee_from = press,
            }
        }
        // Escape drops the item: nothing moves, and the rest of the drag does
        // nothing (it does not turn into a marquee).
        if self.item_grab.is_some() && ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
            self.item_grab = None;
        }
        if let Some((id, start, plane)) = self.item_grab {
            let released = response.drag_stopped_by(PointerButton::Primary);
            let now = hover_pos
                .or_else(|| ctx.input(|i| i.pointer.latest_pos()))
                .and_then(|p| {
                    let ray = self.camera.ray(Self::ndc(rect, p), aspect);
                    crate::drag_plane::drag_point(&ray, plane.as_ref(), &scene.frame)
                });
            if let Some(now) = now {
                out.item_drag = Some(ItemDrag {
                    id,
                    delta: (now.0 - start.0, now.1 - start.1),
                    done: released,
                });
            }
            if released || !response.dragged() {
                self.item_grab = None;
            }
        }
        if let (true, Some(from), Some(to)) = (
            plain_left && self.item_grab.is_none(),
            self.marquee_from,
            hover_pos,
        ) {
            let band = Rect::from_two_pos(from, to);
            let edge = look.selection.edge;
            ui.painter().rect(
                band,
                0.0,
                color3(edge, 28),
                Stroke::new(1.0, color3(edge, 255)),
                egui::StrokeKind::Inside,
            );
        }
        if response.drag_stopped_by(PointerButton::Primary)
            && let (Some(from), Some(to)) = (self.marquee_from.take(), hover_pos)
            && (to - from).length() > feel::DRAG_THRESHOLD_PX
        {
            out.marquee = Some(pick::marquee(
                scene,
                &self.state,
                &self.camera,
                aspect,
                Self::ndc(rect, from),
                Self::ndc(rect, to),
            ));
        }
    }

    /// What is under the pointer: the hover and the plate point.
    fn hover(&mut self, c: &Input<'_>, out: &mut View3dOutput) {
        let Input {
            response,
            scene,
            rect,
            aspect,
            hover_pos,
            cube_hover,
            ..
        } = *c;
        // Hover, plate point.
        let hovering = response.hovered() && !response.dragged() && cube_hover.is_none();
        let hit = hover_pos
            .filter(|p| rect.contains(*p))
            .and_then(|p| self.pick_at(rect, scene, p));
        let new_hover = if hovering { hit.map(|h| h.id) } else { None };
        if self.state.hover != new_hover {
            self.state.hover = new_hover;
        }
        out.hover = new_hover;
        // A window or panel over the view hides what is under it: the pointer on
        // a window reads nothing from the picture behind (the readout line would
        // otherwise grow the strip and move the windows under the pointer).
        let over_view = response.hovered() || response.dragged();
        if let Some(p) = hover_pos.filter(|p| over_view && rect.contains(*p)) {
            let ray = self.camera.ray(Self::ndc(rect, p), aspect);
            out.hover_ray = Some(ray);
            out.plate_point = ray
                .plane_hit(Vec3::ZERO, Vec3::Z)
                .map(|t| scene.frame.plate(ray.at(t)));
        }
    }

    /// Clicks, double clicks and the context click.
    fn clicks(&mut self, c: &Input<'_>, out: &mut View3dOutput) {
        let Input {
            ctx,
            response,
            scene,
            rect,
            aspect,
            now,
            reduced,
            alt,
            cube_rect,
            pointer_on_cube,
            ..
        } = *c;
        // Clicks.
        let modifiers = ctx.input(|i| i.modifiers);
        if response.clicked_by(PointerButton::Primary)
            && let Some(p) = response.interact_pointer_pos()
        {
            if let Some(h) = self.cube_at(cube_rect, p) {
                self.cube_go(h, scene, now, reduced);
            } else {
                let ray = self.camera.ray(Self::ndc(rect, p), aspect);
                if alt {
                    let k = match self.alt_cycle {
                        Some((at, k)) if (at - p).length() < 4.0 => k + 1,
                        _ => 0,
                    };
                    self.alt_cycle = Some((p, k));
                    let hit = pick::pick_from_back(scene, &self.state, &ray, k);
                    out.clicked = Some(Click {
                        id: hit.map(|h| h.id),
                        modifiers,
                        deepest: true,
                        point: hit.map(|h| h.point),
                        ray,
                    });
                } else {
                    self.alt_cycle = None;
                    let hit = self.pick_at(rect, scene, p);
                    out.clicked = Some(Click {
                        id: hit.map(|h| h.id),
                        modifiers,
                        deepest: false,
                        point: hit.map(|h| h.point),
                        ray,
                    });
                }
            }
        }
        if response.double_clicked_by(PointerButton::Primary)
            && !pointer_on_cube
            && let Some(p) = response.interact_pointer_pos()
            && let Some(hit) = self.pick_at(rect, scene, p)
        {
            out.double_clicked = Some(hit.id);
            if let Some(item) = scene.get(hit.id) {
                let mut to = self.camera;
                to.fit(&scene.world_bounds(item), aspect);
                self.animate_to(to, now, reduced);
            }
        }
        if response.secondary_clicked()
            && !pointer_on_cube
            && let Some(p) = response.interact_pointer_pos()
        {
            out.context = Some((p, self.pick_at(rect, scene, p).map(|h| h.id)));
        }
    }

    /// Keys: only while the pointer is over the view and no text field has the keyboard.
    fn keys(&mut self, c: &Input<'_>) {
        let Input {
            ctx,
            response,
            scene,
            now,
            reduced,
            ..
        } = *c;
        // Keys: only while the pointer is over the view and no text field has the keyboard.
        if response.hovered() && !ctx.egui_wants_keyboard_input() {
            let (fit, esc) = ctx.input(|i| {
                (
                    i.key_pressed(Key::F) || i.key_pressed(Key::Home),
                    i.key_pressed(Key::Escape),
                )
            });
            if fit {
                self.fit(scene, now, reduced);
            }
            if esc {
                // The ladder: a gesture in progress, then the selection. The
                // host closes its own popups before this view sees the key.
                if self.marquee_from.take().is_some() {
                    // nothing else
                } else if !self.state.selection.is_empty() {
                    self.state.selection.clear();
                }
            }
        }
    }

    /// Quality, the paint callback and what is drawn over it.
    fn finish(
        &mut self,
        ui: &mut egui::Ui,
        c: &Input<'_>,
        library: &Arc<MeshLibrary>,
        state: (Camera, crate::math::Aabb, f32),
        out: &mut View3dOutput,
    ) {
        let (before, bounds, scroll) = state;
        let Input {
            ctx,
            response,
            scene,
            look,
            rect,
            now,
            dt,
            reduced,
            cube_rect,
            cube_hover,
            ..
        } = *c;
        let moved = self.camera != before;
        out.camera_changed = moved;
        if moved || response.dragged() || scroll != 0.0 {
            self.last_activity = now;
        }

        // Quality: sharp once the camera has been still for a moment.
        let idle = now - self.last_activity;
        let mode = if idle < SETTLE_AFTER {
            ctx.request_repaint_after(Duration::from_secs_f64(SETTLE_AFTER - idle + 0.01));
            Mode::Interactive
        } else {
            Mode::Settled
        };

        // Frame governor: only frames of a moving view count (an idle view
        // repaints rarely, which is not slowness).
        let governed = self.govern(ctx, idle <= f64::EPSILON);
        let ssao = self.occlusion_now();

        let ppp = ctx.pixels_per_point();
        let size_px = (
            (rect.width() * ppp).round().max(1.0) as u32,
            (rect.height() * ppp).round().max(1.0) as u32,
        );
        let key = frame_key(
            scene,
            library,
            &self.camera,
            &self.state,
            size_px,
            (mode, governed, ssao),
            self.overlay_revision,
        );
        ui.painter().add(egui_wgpu::Callback::new_paint_callback(
            rect,
            Callback {
                id: self.id,
                scene: scene.clone(),
                library: library.clone(),
                camera: self.camera,
                state: self.state.clone(),
                look: *look,
                size_px,
                mode,
                governed,
                ssao,
                overlays: self.overlays.clone(),
                overlay_revision: self.overlay_revision,
                key,
            },
        ));

        self.paint_overlay(ui, rect, scene, &bounds, look, (dt, reduced));
        if let Some(cr) = cube_rect {
            self.paint_cube(&ui.painter_at(rect), cr, cube_hover, look);
        }
    }
}

/// What one frame of input and layout gives every stage.
#[derive(Clone, Copy)]
struct Input<'a> {
    ctx: &'a egui::Context,
    response: &'a egui::Response,
    scene: &'a Arc<Scene>,
    look: &'a Look,
    rect: Rect,
    aspect: f32,
    now: f64,
    dt: f32,
    reduced: bool,
    space: bool,
    alt: bool,
    hover_pos: Option<Pos2>,
    cube_rect: Option<Rect>,
    cube_hover: Option<CubeHit>,
    pointer_on_cube: bool,
    touch_pan: Vec2,
    zoom: f32,
    pinching: bool,
}
