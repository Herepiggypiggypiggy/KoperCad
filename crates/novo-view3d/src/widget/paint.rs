//! Part of the former single-file `widget.rs`; no behaviour change.

use super::*;

impl View3d {
    /// Tag label chips and mark glyphs over the image.
    pub(super) fn paint_overlay(
        &mut self,
        ui: &egui::Ui,
        rect: Rect,
        scene: &Scene,
        bounds: &crate::math::Aabb,
        look: &Look,
        (dt, reduced): (f32, bool),
    ) {
        let painter = ui.painter_at(rect);
        let ppp = ui.ctx().pixels_per_point();
        let aspect = rect.width() / rect.height().max(1.0);
        let vp = self.camera.view_proj(aspect, bounds);
        let eye = self.camera.eye();
        let mut frustum_ok = Vec::new();
        crate::cull::visible(scene, &self.state, &vp, &mut frustum_ok);

        struct Chip {
            id: ItemId,
            text: Arc<str>,
            centre: Pos2,
            size: Vec2,
            selected: bool,
            hovered: bool,
        }
        let mut chips: Vec<Chip> = Vec::new();
        let mut candidates: Vec<LabelCandidate> = Vec::new();
        // Tags are monospace 12 pt (3d-look.md section 5).
        let font = FontId::monospace(12.0);
        for i in frustum_ok {
            let item = &scene.items[i];
            let world = scene.world_matrix(item);
            let front = world.transform_point3(Vec3::new(0.0, 0.0, item.size.z));
            let dist = (front - eye).length();
            // Size of the item's narrower face edge on screen, in points.
            let size_pt = crate::cull::screen_size_px(
                &self.camera,
                item.size.x.min(item.size.y) * 0.5,
                dist,
                rect.height() * ppp,
            ) / ppp;
            let selected = self.state.selection.contains(&item.id);
            let hovered = self.state.hover == Some(item.id);
            // A chip that cannot show (too small on screen, neither selected
            // nor hovered) is not laid out, unless it is still fading out.
            let could_show = selected
                || hovered
                || size_pt >= labels::MIN_DEVICE_PX
                || self.label_fades.contains_key(&item.id);
            if let (true, true, Some(label)) = (self.state.display.labels, could_show, &item.label)
                && let Some(p) = self.project_in(rect, bounds, front)
            {
                let galley =
                    painter.layout_no_wrap(label.to_string(), font.clone(), Color32::PLACEHOLDER);
                #[cfg(test)]
                LAID_OUT.with(|c| c.set(c.get() + 1));
                let size = galley.size() + Vec2::new(8.0, 4.0);
                candidates.push(LabelCandidate {
                    id: chips.len() as u64,
                    rect: [p.x - size.x * 0.5, p.y - size.y * 0.5, size.x, size.y],
                    device_px: size_pt,
                    selected,
                    hovered,
                });
                chips.push(Chip {
                    id: item.id,
                    text: label.clone(),
                    centre: p,
                    size,
                    selected,
                    hovered,
                });
            }
            if item.mark != Mark::None && size_pt >= 12.0 {
                let style = look.mark(item.mark);
                if style.glyph == Glyph::DashedEdge && !badge_shown(&self.state, item.id) {
                    continue;
                }
                let text = match style.glyph {
                    Glyph::Cross => "\u{00d7}",
                    Glyph::Bang => "!",
                    Glyph::DashedEdge => "?",
                    Glyph::None => continue,
                };
                let top = world.transform_point3(Vec3::new(0.0, item.size.y * 0.5, item.size.z));
                if let Some(p) = self.project_in(rect, bounds, top) {
                    let c = style
                        .edge
                        .unwrap_or(look.overlay.chip_text[..3].try_into().unwrap());
                    let col = color3(c, 255);
                    painter.circle(p, 7.0, color(look.overlay.chip, 1.0), Stroke::new(1.5, col));
                    painter.text(
                        p,
                        Align2::CENTER_CENTER,
                        text,
                        FontId::proportional(11.0),
                        col,
                    );
                }
            }
        }

        // Label chips: which ones show, then fade them in and out.
        let shown: std::collections::HashSet<u64> =
            labels::visible_labels(&candidates).into_iter().collect();
        let mut touched: HashMap<ItemId, Fade> = HashMap::new();
        for (n, chip) in chips.iter().enumerate() {
            let on = shown.contains(&(n as u64));
            let mut fade = self
                .label_fades
                .get(&chip.id)
                .copied()
                .unwrap_or_else(Fade::label);
            fade.step(on, dt, reduced);
            if fade.value > 0.0 {
                let a = fade.value;
                let r = Rect::from_center_size(chip.centre, chip.size);
                painter.rect(
                    r,
                    3.0,
                    color(look.overlay.chip, a),
                    Stroke::new(1.0, chip_border(chip.selected, chip.hovered, look, a)),
                    egui::StrokeKind::Inside,
                );
                painter.text(
                    chip.centre,
                    Align2::CENTER_CENTER,
                    chip.text.as_ref(),
                    font.clone(),
                    color(look.overlay.chip_text, a),
                );
                if (fade.value < 1.0 && on) || (fade.value > 0.0 && !on) {
                    ui.ctx().request_repaint();
                }
                touched.insert(chip.id, fade);
            } else if on {
                ui.ctx().request_repaint();
                touched.insert(chip.id, fade);
            }
        }
        self.label_fades = touched;
        if self.state.display.dimensions {
            self.paint_dimensions(&painter, rect, scene, bounds, look);
        }
    }

    /// The space a selected device asks for around it, as a dashed outline on
    /// the surface it stands on: anything inside it is too close.
    pub(super) fn paint_clearance_zones(
        &self,
        painter: &egui::Painter,
        rect: Rect,
        scene: &Scene,
        bounds: &crate::math::Aabb,
        look: &Look,
    ) {
        let stroke = Stroke::new(1.5, color3(look.selection.edge, 230));
        for zone in dimension::clearance_zones(scene, &self.state.selection) {
            let pts: Option<Vec<Pos2>> = zone
                .iter()
                .map(|c| self.project_in(rect, bounds, *c))
                .collect();
            let Some(mut pts) = pts else { continue };
            pts.push(pts[0]);
            painter.extend(egui::Shape::dashed_line(&pts, stroke, 5.0, 4.0));
        }
    }

    /// Measuring lines with end ticks and the length on a chip (see
    /// `dimension`). Lines too short on screen to carry their text are left
    /// out; zoom in and they appear. Gaps with a clearance verdict are the
    /// exception: they are always drawn.
    pub(super) fn paint_dimensions(
        &self,
        painter: &egui::Painter,
        rect: Rect,
        scene: &Scene,
        bounds: &crate::math::Aabb,
        look: &Look,
    ) {
        self.paint_clearance_zones(painter, rect, scene, bounds, look);
        let font = FontId::monospace(11.0);
        for d in dimension::dimensions_in(scene, &self.state.selection, self.state.display.unit) {
            let (Some(a), Some(b)) = (
                self.project_in(rect, bounds, d.a),
                self.project_in(rect, bounds, d.b),
            ) else {
                continue;
            };
            let galley = painter.layout_no_wrap(d.text.clone(), font.clone(), Color32::PLACEHOLDER);
            let chip = galley.size() + Vec2::new(8.0, 4.0);
            let along = b - a;
            let len = along.length();
            // A gap with a clearance verdict is drawn however short: a part
            // that is too close is exactly the one whose line is short.
            if len <= f32::EPSILON || (d.required.is_none() && len < chip.x.max(MIN_DIMENSION_PX)) {
                continue;
            }
            let col = match d.role {
                Role::Overall => color(look.overlay.chip_text, 0.7),
                Role::Size => color(look.overlay.chip_text, 1.0),
                Role::Gap | Role::Edge => match d.clearance_ok() {
                    Some(false) => color3(MARK_ERROR, 255),
                    Some(true) => color3(MARK_OK, 255),
                    None => color3(look.selection.edge, 255),
                },
            };
            let stroke = Stroke::new(1.0, col);
            painter.line_segment([a, b], stroke);
            let n = Vec2::new(-along.y, along.x) / len * 4.0;
            for p in [a, b] {
                painter.line_segment([p - n, p + n], stroke);
            }
            let mid = a + along * 0.5;
            painter.rect(
                Rect::from_center_size(mid, chip),
                3.0,
                color(look.overlay.chip, 1.0),
                Stroke::new(1.0, col),
                egui::StrokeKind::Inside,
            );
            painter.text(mid, Align2::CENTER_CENTER, &d.text, font.clone(), col);
        }
    }

    /// The view cube (3d-look.md section 6): nine regions per visible face,
    /// the one under the pointer in steel blue.
    pub(super) fn paint_cube(
        &self,
        painter: &egui::Painter,
        cube_rect: Rect,
        hover: Option<CubeHit>,
        look: &Look,
    ) {
        let half = CUBE_SIZE * 0.5;
        let c = cube_rect.center();
        let to_screen = |q: [f32; 2]| Pos2::new(c.x + q[0] * half, c.y - q[1] * half);
        let chip: [u8; 3] = [
            look.overlay.chip[0],
            look.overlay.chip[1],
            look.overlay.chip[2],
        ];
        let text: [u8; 3] = [
            look.overlay.chip_text[0],
            look.overlay.chip_text[1],
            look.overlay.chip_text[2],
        ];
        let border = Stroke::new(1.0, color(look.overlay.chip_border, 1.0));
        for cell in cube::visible_cells(&self.camera) {
            let mut pts: Vec<Pos2> = cell.quad.iter().map(|q| to_screen(*q)).collect();
            // Screen y points down, so a counter clockwise quad can come out
            // clockwise; the tessellator wants one winding.
            let area: f32 = (0..4)
                .map(|i| {
                    let (a, b) = (pts[i], pts[(i + 1) % 4]);
                    a.x * b.y - b.x * a.y
                })
                .sum();
            if area < 0.0 {
                pts.reverse();
            }
            let base = look::mix(chip, text, 0.06 + 0.14 * cell.facing);
            let fill = if hover.is_some_and(|h| h.dir == cell.dir) {
                look::mix(base, look.hover.edge, 0.65)
            } else {
                base
            };
            painter.add(egui::Shape::convex_polygon(pts, color3(fill, 235), border));
        }
        // Names go on after every cell, so no neighbouring cell paints over
        // them, and are laid on the face so they turn with it.
        for label in cube::visible_labels(&self.camera) {
            let Some(name) = cube::face_name(label.dir) else {
                continue;
            };
            let fade = ((label.facing - 0.15) / 0.45).clamp(0.0, 1.0);
            if fade <= 0.0 {
                continue;
            }
            paint_face_label(
                painter,
                name,
                label,
                c,
                half,
                color3(text, (255.0 * fade) as u8),
            );
        }
    }
}
