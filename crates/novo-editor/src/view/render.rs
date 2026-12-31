//! What the view paints over the page: tool preview, snap label, wire guide, refusal mark, proposals.

use super::*;

impl SchematicView {
    /// Draws the tool preview into the page scene, replacing last frame's.
    pub(super) fn update_preview(&mut self, document: &Document, page: PageId) {
        let Some(scene) = &mut self.scene else {
            return;
        };
        let layer = scene.layers().symbols;
        for id in self.previews.drain(..) {
            scene.scene_mut().remove(id);
        }
        let preview = self.editor.preview(document, page);
        self.free_pin_count = preview.free_pins.len();
        self.target_ring_px = preview.target.map(|_| PIN_TARGET_PX);
        self.snap_label = match (&preview.target, &preview.target_label) {
            (Some(at), Some(text)) if matches!(self.editor.tool(), crate::tool::Tool::Wire(_)) => {
                Some((*at, text.clone()))
            }
            _ => None,
        };
        let ghost_color = opacity(self.canvas.style.hover.color, GHOST_ALPHA);
        let ghost = Stroke::world(0.35, ghost_color);
        let mut items: Vec<Item> = Vec::new();
        for sym in &preview.symbols {
            let local = self
                .art
                .artwork(sym)
                .unwrap_or_else(|| PlaceholderArt::draw(sym, ghost));
            let place = model::placement(&sym.placement);
            let mut item = Item::new(layer).unselectable();
            item.primitives = local
                .iter()
                .map(|p| {
                    let mut p = p.transformed(&place);
                    p.stroke = p.stroke.map(|s| Stroke {
                        color: ghost_color,
                        ..s
                    });
                    p.fill = p.fill.map(|_| ghost_color);
                    p
                })
                .collect();
            items.push(item);
        }
        for (at, name) in &preview.names {
            // Above the feed's arrow, where the tag will stand (SO-24).
            let mut item = Item::new(layer).unselectable();
            item.labels.push(
                Label::new(model::vec(*at) + Vec2::new(0.0, -1.5), name.clone(), 2.5)
                    .anchored(Anchor::BottomCenter)
                    .colored(ghost_color),
            );
            items.push(item);
        }
        if let Some(drag) = &self.part_drag
            && let Some(w) = document.project().wire(drag.part.wire)
            && let (Some(a), Some(b)) = (
                document.project().endpoint_position(w.from),
                document.project().endpoint_position(w.to),
            )
        {
            let kind = part_kind(drag.part.kind);
            let delta = self
                .editor
                .part_delta(document, drag.part.wire, kind, drag.from, drag.to);
            let mut pts = vec![a];
            pts.extend(
                self.editor
                    .moved_route(document, drag.part.wire, kind, delta)
                    .unwrap_or_default(),
            );
            pts.push(b);
            items.push(Item::new(layer).unselectable().with(Primitive::stroked(
                Shape::polyline(pts.iter().map(|p| model::vec(*p)), false),
                ghost,
            )));
        }
        if let Some(drag) = &self.label_drag {
            let d = self.editor.label_delta(drag.from, drag.to);
            let mut label = drag.label.clone();
            label.pos += Vec2::new(d.x as f32, d.y as f32);
            label.color = ghost_color;
            items.push(
                Item::new(scene.layers().texts)
                    .unselectable()
                    .with_label(label),
            );
        }
        for path in preview.paths.iter().filter(|p| p.len() >= 2) {
            let pts = path.iter().map(|p| model::vec(*p));
            items.push(
                Item::new(layer)
                    .unselectable()
                    .with(Primitive::stroked(Shape::polyline(pts, false), ghost)),
            );
        }
        if preview.wire.len() >= 2 {
            let pts = preview.wire.iter().map(|p| model::vec(*p));
            items.push(
                Item::new(layer)
                    .unselectable()
                    .with(Primitive::stroked(Shape::polyline(pts, false), ghost)),
            );
        }
        if let Some(piece) = &preview.piece {
            // The corner or T the next click places: its arms as short
            // stubs and a handle dot, so the pointer shows what R flips.
            let at = model::vec(piece.at);
            for d in &piece.arms {
                let v = d.vector();
                let end = model::vec(Point::new(piece.at.x + v.x * 3.0, piece.at.y + v.y * 3.0));
                items.push(Item::new(layer).unselectable().with(Primitive::stroked(
                    Shape::polyline([at, end], false),
                    Stroke::screen(3.0, self.canvas.style.hover.color),
                )));
            }
            items.push(Item::new(layer).unselectable().with(Primitive::stroked(
                Shape::circle(at, 0.8),
                Stroke::screen(2.0, self.canvas.style.hover.color),
            )));
        }
        for guide in &preview.guides {
            let (a, b) = (model::vec(guide.from), model::vec(guide.to));
            let color = if guide.equal {
                self.canvas.style.hover.color
            } else {
                opacity(self.canvas.style.hover.color, GHOST_ALPHA)
            };
            let mut item = Item::new(layer).unselectable().with(Primitive::stroked(
                Shape::polyline([a, b], false),
                Stroke::screen(1.0, color),
            ));
            if let Some(gap) = guide.gap_mm {
                let gap = (gap * 10.0).round() / 10.0;
                let text = if guide.equal {
                    format!("= {gap} mm")
                } else {
                    format!("{gap} mm")
                };
                item.labels.push(
                    Label::new((a + b) * 0.5 - Vec2::new(0.0, 1.0), text, 2.5)
                        .anchored(Anchor::BottomCenter)
                        .colored(color),
                );
            }
            items.push(item);
        }
        if let Some((lo, hi)) = preview.refused {
            // The row stopped before this position: another device is in
            // the way. A red box with a cross where the next symbol would be.
            let red = Stroke::screen(2.0, self.canvas.style.error);
            let (a, b) = (model::vec(lo), model::vec(hi));
            let (c, d) = (Vec2::new(a.x, b.y), Vec2::new(b.x, a.y));
            for shape in [
                Shape::polyline([a, d, b, c, a], false),
                Shape::polyline([a, b], false),
                Shape::polyline([c, d], false),
            ] {
                items.push(
                    Item::new(layer)
                        .unselectable()
                        .with(Primitive::stroked(shape, red)),
                );
            }
        }
        if !preview.proposals.is_empty() {
            let zoom = self.canvas.viewport.zoom;
            items.push(proposal_item(
                layer,
                &preview.proposals,
                preview.current,
                zoom,
                self.canvas.style.proposal,
            ));
        }
        // Rings keep a size on the screen at any zoom: at 57 % the old fixed
        // millimetre radius was two pixels.
        let zoom = self.canvas.viewport.zoom.max(0.01);
        // While a wire is in progress these are the pins it can land on: lit
        // stronger than the rings that only show where a wire could start.
        let landing = self.editor.wire_step().is_some_and(|step| step >= 1);
        let (free_alpha, free_width) = if landing { (220, 2.0) } else { (140, 1.5) };
        for at in &preview.free_pins {
            // A ring on every pin that can still take a wire.
            items.push(Item::new(layer).unselectable().with(Primitive::stroked(
                Shape::circle(model::vec(*at), ring_mm(PIN_RING_PX, zoom, 0.9)),
                Stroke::screen(
                    free_width,
                    opacity(self.canvas.style.hover.color, free_alpha),
                ),
            )));
        }
        if let Some(t) = preview.target {
            // The pin (or wire, or junction) the pointer is on grows and fills.
            let radius = ring_mm(PIN_TARGET_PX, zoom, 1.2);
            items.push(Item::new(layer).unselectable().with(Primitive::stroked(
                Shape::circle(model::vec(t), radius),
                Stroke::screen(2.0, self.canvas.style.hover.color),
            )));
            let mut dot = Primitive::stroked(
                Shape::circle(model::vec(t), radius * 0.45),
                Stroke::screen(1.0, opacity(self.canvas.style.hover.color, 200)),
            );
            dot.fill = Some(opacity(self.canvas.style.hover.color, 120));
            items.push(Item::new(layer).unselectable().with(dot));
        }
        for (i, item) in items.into_iter().enumerate() {
            let id = ItemId(PREVIEW_BASE - i as u64);
            scene.scene_mut().insert(id, item);
            self.previews.push(id);
        }
    }

    /// A ring that opens and fades where a wire has just been connected.
    pub(super) fn paint_connect_flash(&mut self, ui: &egui::Ui) {
        let Some((world, since)) = self.connect_flash else {
            return;
        };
        let t = since.elapsed().as_secs_f32() / CONNECT_FLASH.as_secs_f32();
        if t >= 1.0 {
            self.connect_flash = None;
            return;
        }
        let s = self.canvas.viewport.world_to_screen(world);
        let at = self.rect.min + egui::vec2(s.x, s.y);
        let [r, g, b, _] = self.canvas.style.hover.color.0;
        // Reduced motion: a ring that stays the same size and just goes.
        let (radius, alpha) = if self.reduce_motion {
            (PIN_TARGET_PX, 1.0 - t * t)
        } else {
            (PIN_TARGET_PX + 12.0 * t, 1.0 - t)
        };
        let tint = egui::Color32::from_rgba_unmultiplied(r, g, b, (alpha * 255.0) as u8);
        ui.painter_at(self.rect)
            .circle_stroke(at, radius, egui::Stroke::new(2.0, tint));
        ui.ctx().request_repaint();
    }

    /// What the wire tool would connect to, in small text beside the snap
    /// ring. Shown at once and gone when the pointer leaves: no animation.
    pub(super) fn paint_snap_label(&self, ui: &egui::Ui) {
        let Some((at, text)) = &self.snap_label else {
            return;
        };
        let s = self.canvas.viewport.world_to_screen(model::vec(*at));
        let pos = self.rect.min + egui::vec2(s.x, s.y) + egui::vec2(10.0, -22.0);
        let painter = ui.painter_at(self.rect);
        let visuals = ui.visuals();
        let galley = painter.layout_no_wrap(
            text.clone(),
            egui::FontId::proportional(12.0),
            visuals.text_color(),
        );
        let pad = egui::vec2(5.0, 2.0);
        let size = galley.size() + pad * 2.0;
        let x = pos
            .x
            .min(self.rect.right() - size.x - 4.0)
            .max(self.rect.left() + 4.0);
        let y = pos
            .y
            .min(self.rect.bottom() - size.y - 4.0)
            .max(self.rect.top() + 4.0);
        let frame = egui::Rect::from_min_size(egui::pos2(x, y), size);
        let [r, g, b, _] = self.canvas.style.hover.color.0;
        painter.rect(
            frame,
            3.0,
            visuals.window_fill,
            egui::Stroke::new(1.0, egui::Color32::from_rgb(r, g, b)),
            egui::StrokeKind::Inside,
        );
        painter.galley(frame.min + pad, galley, visuals.text_color());
    }

    /// The three steps of a wire in words, over the top of the drawing while
    /// the wire tool is on, with the step the person is at lit. The keys
    /// stay in the status bar; this says what to do.
    pub(super) fn paint_wire_guide(&mut self, ui: &egui::Ui) {
        let Some(step) = self.editor.wire_step() else {
            self.guide_pill = None;
            return;
        };
        let (current, other) = match self.editor.wire_mode() {
            crate::tool::WiringMode::Corners => ("Corners", "Lines"),
            crate::tool::WiringMode::Lines => ("Lines", "Corners"),
        };
        let pins = match self.free_pin_count {
            0 => "no free pins".to_owned(),
            1 => "1 free pin (ringed)".to_owned(),
            n => format!("{n} free pins (ringed)"),
        };
        let steps = [
            "1  Click a pin to start".to_owned(),
            "2  Click empty space to turn".to_owned(),
            "3  Click a pin to finish".to_owned(),
            pins,
            format!("Shape: {current} · click for {other}"),
        ];
        let painter = ui.painter_at(self.rect);
        let visuals = ui.visuals();
        let [r, g, b, _] = self.canvas.style.hover.color.0;
        let accent = egui::Color32::from_rgb(r, g, b);
        let font = egui::FontId::proportional(13.0);
        let galleys: Vec<_> = steps
            .iter()
            .enumerate()
            .map(|(i, t)| {
                let color = if i == step {
                    accent
                } else {
                    visuals.weak_text_color()
                };
                // The step you are at is marked with an arrow, not only lit.
                let text = if i == step {
                    format!("→ {t}")
                } else {
                    t.clone()
                };
                painter.layout_no_wrap(text, font.clone(), color)
            })
            .collect();
        let gap = 18.0;
        let pad = egui::vec2(12.0, 6.0);
        let height = galleys.iter().map(|g| g.size().y).fold(0.0, f32::max);
        // A narrow drawing (beside a docked card) wraps the steps onto more rows: one row was
        // cut off at both ends (PC2-312).
        let room = self.rect.width() - 16.0 - 2.0 * pad.x;
        let widths: Vec<f32> = galleys.iter().map(|g| g.size().x).collect();
        let (spots, width) = wrap_row(&widths, gap, room);
        let line = height + 6.0;
        let rows = spots.last().map_or(1, |&(row, _)| row + 1);
        let size = egui::vec2(width, line * rows as f32 - 6.0) + pad * 2.0;
        let frame = egui::Rect::from_min_size(
            egui::pos2(
                self.rect.center().x - size.x / 2.0,
                self.rect.bottom() - size.y - 12.0,
            ),
            size,
        );
        painter.rect(
            frame,
            6.0,
            visuals.window_fill,
            egui::Stroke::new(1.0, visuals.window_stroke.color),
            egui::StrokeKind::Inside,
        );
        let last = galleys.len() - 1;
        for (i, g) in galleys.into_iter().enumerate() {
            let (row, x) = spots[i];
            let at = frame.min + egui::vec2(pad.x + x, pad.y + line * row as f32);
            if i == last {
                // The switch: a framed word, so it reads as a button.
                let pill = egui::Rect::from_min_size(
                    at + egui::vec2(-6.0, 3.0 - pad.y),
                    egui::vec2(g.size().x + 12.0, height + 2.0 * pad.y - 6.0),
                );
                let over = ui
                    .input(|i| i.pointer.hover_pos())
                    .is_some_and(|p| pill.contains(p));
                painter.rect(
                    pill,
                    4.0,
                    if over {
                        visuals.widgets.hovered.weak_bg_fill
                    } else {
                        egui::Color32::TRANSPARENT
                    },
                    egui::Stroke::new(1.0, accent),
                    egui::StrokeKind::Inside,
                );
                if over {
                    ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                }
                self.guide_pill = Some(pill);
            }
            painter.galley(at, g, visuals.text_color());
        }
    }

    /// A thin cross where the last click was refused and the reason beside
    /// it. Quiet on purpose: no motion, and gone after a moment or at the
    /// next click.
    pub(super) fn paint_refusal(&mut self, ui: &egui::Ui) -> Option<super::ClashFix> {
        if self.refusal.as_ref().is_some_and(|m| m.clash.is_some()) {
            return self.paint_clash(ui);
        }
        let Some(mark) = &self.refusal else {
            return None;
        };
        let age = mark.since.elapsed();
        let alpha = refusal_alpha(age, self.reduce_motion);
        if alpha <= 0.0 {
            self.refusal = None;
            return None;
        }
        let s = self.canvas.viewport.world_to_screen(mark.at);
        let at = self.rect.min + egui::vec2(s.x, s.y);
        let painter = ui.painter_at(self.rect);
        let [r, g, b, _] = self.canvas.style.warning.0;
        let tint = egui::Color32::from_rgba_unmultiplied(r, g, b, (alpha * 255.0) as u8);
        let stroke = egui::Stroke::new(1.5, tint);
        let h = 5.0;
        painter.line_segment([at + egui::vec2(-h, -h), at + egui::vec2(h, h)], stroke);
        painter.line_segment([at + egui::vec2(-h, h), at + egui::vec2(h, -h)], stroke);
        let mut text: String = mark.reason.chars().take(90).collect();
        if mark.reason.chars().count() > 90 {
            text.push('…');
        }
        let visuals = ui.visuals();
        let fade = |c: egui::Color32| c.gamma_multiply(alpha);
        let galley = painter.layout_no_wrap(
            text,
            egui::FontId::proportional(12.5),
            fade(visuals.text_color()),
        );
        let pad = egui::vec2(6.0, 3.0);
        let mut pos = at + egui::vec2(10.0, 8.0);
        // Keep the whole note inside the drawing.
        let size = galley.size() + pad * 2.0;
        pos.x = pos
            .x
            .min(self.rect.right() - size.x - 4.0)
            .max(self.rect.left() + 4.0);
        pos.y = pos
            .y
            .min(self.rect.bottom() - size.y - 4.0)
            .max(self.rect.top() + 4.0);
        let frame = egui::Rect::from_min_size(pos, size);
        painter.rect(
            frame,
            3.0,
            fade(visuals.window_fill),
            egui::Stroke::new(1.0, tint),
            egui::StrokeKind::Inside,
        );
        painter.galley(pos + pad, galley, visuals.text_color());
        // Repaint only when something changes: at the fade, then at the end.
        let fade_at = REFUSAL_SHOWN - REFUSAL_FADE;
        let wait = if self.reduce_motion {
            REFUSAL_SHOWN - age
        } else if age < fade_at {
            fade_at - age
        } else {
            Duration::from_millis(16)
        };
        ui.ctx()
            .request_repaint_after(wait.max(Duration::from_millis(1)));
        None
    }

    /// The note of a wire refused for two potentials: the whole text,
    /// wrapped, with one button per fix. It stays until a click elsewhere.
    fn paint_clash(&mut self, ui: &egui::Ui) -> Option<super::ClashFix> {
        let mark = self.refusal.as_ref()?;
        if mark.since.elapsed() >= super::CLASH_SHOWN {
            self.refusal = None;
            return None;
        }
        let clash = mark.clash.clone()?;
        let s = self.canvas.viewport.world_to_screen(mark.at);
        let at = self.rect.min + egui::vec2(s.x, s.y);
        let [r, g, b, _] = self.canvas.style.warning.0;
        let tint = egui::Color32::from_rgb(r, g, b);
        let reason = mark.reason.clone();
        let mut fix = None;
        let mut pos = at + egui::vec2(10.0, 8.0);
        let width = 340.0_f32.min(self.rect.width() - 8.0);
        pos.x = pos
            .x
            .min(self.rect.right() - width - 12.0)
            .max(self.rect.left() + 4.0);
        pos.y = pos
            .y
            .min(self.rect.bottom() - 120.0)
            .max(self.rect.top() + 4.0);
        egui::Area::new(egui::Id::new("potential_clash_note"))
            .order(egui::Order::Foreground)
            .fixed_pos(pos)
            .show(ui.ctx(), |ui| {
                egui::Frame::popup(ui.style())
                    .stroke(egui::Stroke::new(1.0, tint))
                    .show(ui, |ui| {
                        ui.set_max_width(width);
                        ui.add(egui::Label::new(reason).wrap());
                        ui.add_space(4.0);
                        ui.horizontal_wrapped(|ui| {
                            if let Some((from, into)) = clash.merge_direction()
                                && ui
                                    .button(format!("Merge {} into {}", from.name, into.name))
                                    .clicked()
                            {
                                fix = Some(super::ClashFix::Merge {
                                    from: from.potential,
                                    into: into.potential,
                                });
                            }
                            for side in [&clash.a, &clash.b] {
                                if let Some(by) = side.by
                                    && matches!(by, AnyId::Symbol(_) | AnyId::Wire(_))
                                    && ui.button(format!("Select {} source", side.name)).clicked()
                                {
                                    fix = Some(super::ClashFix::Show(by));
                                }
                            }
                        });
                    });
            });
        ui.ctx().request_repaint_after(Duration::from_secs(1));
        fix
    }
}

/// `color` at `alpha`.
pub(super) fn opacity(color: Color, alpha: u8) -> Color {
    let [r, g, b, _] = color.0;
    Color::rgba(r, g, b, alpha)
}

/// Proposal marks (DESIGN.md §5), in the canvas style's proposal colour:
/// dashed at that strength (about 55%) and 1 px; the highlighted one, which
/// Enter takes, dashed at full strength and 2 px with the
/// "↵ accept · Tab next" hint. Never solid, so none reads as a drawn wire.
pub(super) fn proposal_item(
    layer: novo_canvas::LayerId,
    proposals: &[(Point, Point)],
    current: Option<usize>,
    zoom: f32,
    color: Color,
) -> Item {
    let mut item = Item::new(layer).unselectable();
    let strong = opacity(color, 255);
    for (i, &(a, b)) in proposals.iter().enumerate() {
        let line = Shape::line(model::vec(a), model::vec(b));
        let stroke = if current == Some(i) {
            let gap = 4.0 / zoom;
            let mid = model::vec(a).lerp(model::vec(b), 0.5);
            item.labels.push(
                Label::new(mid + Vec2::new(gap, -gap), PROPOSAL_HINT, HINT_PX / zoom)
                    .anchored(Anchor::BottomLeft)
                    .colored(strong),
            );
            Stroke::screen(2.0, strong)
        } else {
            Stroke::screen(1.0, color)
        };
        item.primitives.extend(
            crate::art::dashes(&line)
                .into_iter()
                .map(|dash| Primitive::stroked(dash, stroke)),
        );
    }
    item
}

/// Lays items of the given widths left to right, starting a new row when the next one would pass
/// `room`. Returns each item's (row, x) and the width of the widest row.
fn wrap_row(widths: &[f32], gap: f32, room: f32) -> (Vec<(usize, f32)>, f32) {
    let mut spots = Vec::with_capacity(widths.len());
    let (mut row, mut x, mut widest) = (0, 0.0_f32, 0.0_f32);
    for &w in widths {
        if x > 0.0 && x + w > room {
            row += 1;
            x = 0.0;
        }
        spots.push((row, x));
        widest = widest.max(x + w);
        x += w + gap;
    }
    (spots, widest)
}

#[cfg(test)]
mod wrap_row_tests {
    use super::wrap_row;

    #[test]
    fn steps_wrap_when_the_drawing_is_narrow() {
        assert_eq!(
            wrap_row(&[100.0, 100.0], 10.0, 300.0),
            (vec![(0, 0.0), (0, 110.0)], 210.0)
        );
        assert_eq!(
            wrap_row(&[100.0, 100.0, 40.0], 10.0, 160.0),
            (vec![(0, 0.0), (1, 0.0), (1, 110.0)], 150.0)
        );
    }
}
