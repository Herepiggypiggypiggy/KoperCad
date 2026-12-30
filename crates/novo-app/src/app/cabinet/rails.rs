//! Rails and ducts by hand in the Cabinet: a list of every DIN rail and
//! duct on the plate where each can be added, moved, resized, turned and
//! deleted (every edit is one undo step), with the selected one outlined
//! on the plate. Place all adds rails and ducts by itself; this is for the
//! ones it does not know about and for tuning what it made.

use novo_theme::kit::DragUi as _;
use std::collections::HashMap;

use eframe::egui;
use novo_canvas::Viewport;
use novo_core::{Rail, RailId, RailKind, StructureId};
use novo_layout::rules::{DUCT_HEIGHT_MM, DUCT_WIDTH_MM};

/// A value of a rail the list edits.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub(in crate::app) enum Field {
    X,
    Y,
    Length,
    Width,
    Height,
}

/// What the list asked for.
#[derive(Debug, Clone, PartialEq)]
pub(in crate::app) enum RailAsk {
    Add {
        kind: RailKind,
        vertical: bool,
    },
    /// New position and size, as shown after the edit.
    Set(RailEdit),
    /// Turn a rail or duct a quarter turn about its start.
    Turn(u64),
    /// Dragged on the plate: the rail's new start.
    MoveTo(u64, f64, f64),
    /// An end dragged: the new start and length (the other end stays).
    Resize(u64, novo_layout::railedit::Edit),
    /// Cut back to the nearest rail or duct that crosses this end.
    Trim {
        id: u64,
        end: novo_layout::railedit::End,
    },
    /// Cut at a point along the run, the `end` side coming off.
    TrimAt {
        id: u64,
        end: novo_layout::railedit::End,
        at: f64,
    },
    /// A typed or stock length, the start staying.
    SetLength(u64, f64),
    Delete(u64),
    /// The slots of a duct, as typed: empty for anywhere along it, a pitch
    /// in mm, or `closed` for a duct a wire enters only at its ends.
    Slots(u64, String),
    /// The kinds of wire a duct is meant to carry, as typed (`power, supply`);
    /// empty for any. Only a preference of the router.
    Carries(u64, String),
    /// Put every DIN rail's line on the middle of its devices, which stay put.
    CentreRails,
    /// A busbar property typed in its card; `None` removes it.
    BusbarProp(u64, &'static str, Option<novo_core::Value>),
    /// The lesson chip: start or continue this lesson.
    Lesson(String),
}

/// A rail with all the values the list can change.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(in crate::app) struct RailEdit {
    pub(in crate::app) id: u64,
    pub(in crate::app) x: f64,
    pub(in crate::app) y: f64,
    pub(in crate::app) length: f64,
    pub(in crate::app) width: f64,
    pub(in crate::app) height: f64,
}

#[derive(Default)]
pub(in crate::app) struct RailsState {
    pub(in crate::app) open: bool,
    /// The rail or duct outlined on the plate; Delete removes it.
    pub(in crate::app) selected: Option<u64>,
    /// What the typed values of the 3D rail card would break, as the card last saw it.
    pub(in crate::app) typed_problems: Vec<String>,
    /// A typed value the 3D rail card refused (the rail, and why), shown until
    /// the next value is accepted.
    pub(in crate::app) refused: Option<(u64, String)>,
    /// Values being dragged or typed, not yet committed.
    pending: HashMap<(u64, Field), f64>,
    /// Slot texts being typed, not yet committed.
    slots_pending: HashMap<u64, String>,
    carries_pending: HashMap<u64, String>,
    /// A rail or duct being dragged across the plate.
    pub(in crate::app) drag: Option<RailDrag>,
    /// The rail or duct under the pointer, set by the canvas each frame.
    pub(in crate::app) hover: Option<u64>,
    /// An end of the selected rail or duct being dragged.
    pub(in crate::app) resize: Option<crate::app::cabinet::rail_ends::ResizeDrag>,
    /// "Trim at point" is on: a click on a rail or duct cuts it there.
    pub(in crate::app) trim: bool,
}

/// A rail or duct being dragged: where its start would land.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(in crate::app) struct RailDrag {
    pub(in crate::app) id: u64,
    /// The pointer's offset from the start of the rail, in mm.
    pub(in crate::app) grab: (f64, f64),
    pub(in crate::app) at: (f64, f64),
    /// What the move was pushed back from (it would have lain over it).
    pub(in crate::app) stop: Option<novo_layout::railedit::Stop>,
}

/// What the rail or duct `id` is called on screen: "Rail 2", "Duct 1", "Busbar 1", numbered per
/// kind from the top left, as the tree and the plate drawing number them (never the internal id).
pub(in crate::app) fn piece_name(
    project: &novo_core::Project,
    structure: StructureId,
    id: u64,
) -> String {
    novo_layout::marks::structure_names(project, structure)
        .remove(&id)
        .unwrap_or_else(|| "Rail".to_owned())
}

/// The duct or rail under a point of the plate (mm), ducts first as they
/// lie over the rails. `slack` widens thin strips so they are easy to hit.
pub(in crate::app) fn pick(
    project: &novo_core::Project,
    structure: StructureId,
    x: f64,
    y: f64,
    slack: f64,
) -> Option<u64> {
    let hit = |r: &Rail| {
        let (across, along) = (across_of(r), r.length);
        let (w, h) = if r.vertical {
            (across, along)
        } else {
            (along, across)
        };
        let (left, top) = if r.vertical {
            (r.x - across / 2.0, r.y)
        } else {
            (r.x, r.y - across / 2.0)
        };
        x >= left - slack && x <= left + w + slack && y >= top - slack && y <= top + h + slack
    };
    let mut hits: Vec<&Rail> = project
        .all::<Rail>()
        .filter(|r| r.structure == structure && hit(r))
        .collect();
    hits.sort_by_key(|r| (r.kind != RailKind::Duct, std::cmp::Reverse(r.id.raw())));
    hits.first().map(|r| r.id.raw())
}

/// The grip at the start of a rail or duct, in mm: a tab outside its start
/// that stays grabbable when devices cover the rail. `(left, top, right,
/// bottom)`.
pub(in crate::app) fn grip_of(r: &Rail, size: f64) -> (f64, f64, f64, f64) {
    let across = across_of(r).max(size);
    if r.vertical {
        (r.x - across / 2.0, r.y - size, r.x + across / 2.0, r.y)
    } else {
        (r.x - size, r.y - across / 2.0, r.x, r.y + across / 2.0)
    }
}

/// The rail or duct whose grip is under a point (mm); the grip wins over
/// devices on the rail.
pub(in crate::app) fn pick_grip(
    project: &novo_core::Project,
    structure: StructureId,
    x: f64,
    y: f64,
    slack: f64,
    size: f64,
) -> Option<u64> {
    project
        .all::<Rail>()
        .filter(|r| r.structure == structure)
        .filter(|r| {
            let (l, t, rt, b) = grip_of(r, size);
            x >= l - slack && x <= rt + slack && y >= t - slack && y <= b + slack
        })
        .max_by_key(|r| r.id.raw())
        .map(|r| r.id.raw())
}

/// Draws a grip on every rail and duct of the plate, brighter under the
/// pointer or when selected, and outlines the one under the pointer.
pub(in crate::app) fn draw_grips(
    painter: &egui::Painter,
    rect: egui::Rect,
    view: &Viewport,
    project: &novo_core::Project,
    structure: StructureId,
    (hover, selected): (Option<u64>, Option<u64>),
    (size, palette): (f64, &novo_theme::Palette),
) {
    let to_screen = |x: f64, y: f64| {
        let s = view.world_to_screen(novo_canvas::vec2(x as f32, y as f32));
        egui::pos2(rect.min.x + s.x, rect.min.y + s.y)
    };
    let accent = palette.accent;
    for r in project.all::<Rail>().filter(|r| r.structure == structure) {
        let id = r.id.raw();
        let (l, t, rt, b) = grip_of(r, size);
        let area = egui::Rect::from_two_pos(to_screen(l, t), to_screen(rt, b));
        let lit = hover == Some(id) || selected == Some(id);
        // Copper means "here": a grip is neutral until it is under the
        // pointer or selected; it is a handle, not a selection.
        let (fill, dots) = if lit {
            (accent, palette.on_accent)
        } else {
            (palette.border_strong, palette.text_tertiary)
        };
        painter.rect_filled(area, 2.0, fill);
        // Three dots say "grab here".
        let c = area.center();
        let step = if r.vertical {
            egui::vec2(3.5, 0.0)
        } else {
            egui::vec2(0.0, 3.5)
        };
        for k in [-1.0_f32, 0.0, 1.0] {
            painter.circle_filled(c + step * k, 1.0, dots);
        }
        if hover == Some(id) && selected != Some(id) {
            let across = across_of(r);
            let (w, h) = if r.vertical {
                (across, r.length)
            } else {
                (r.length, across)
            };
            let (x, y) = if r.vertical {
                (r.x - across / 2.0, r.y)
            } else {
                (r.x, r.y - across / 2.0)
            };
            painter.rect_stroke(
                egui::Rect::from_two_pos(to_screen(x, y), to_screen(x + w, y + h)).expand(1.0),
                0.0,
                egui::Stroke::new(1.0, accent),
                egui::StrokeKind::Outside,
            );
        }
    }
}

/// How wide a rail or duct lies on the plate, across its run.
pub(in crate::app) fn across_of(r: &Rail) -> f64 {
    match r.kind {
        RailKind::Duct if r.width > 0.0 => r.width,
        RailKind::Duct => novo_layout::DEFAULT_DUCT_MM,
        _ => 35.0,
    }
}

impl RailsState {
    /// A value typed or dragged in a field that is not committed yet.
    pub(in crate::app) fn typed(&self, id: u64, field: Field) -> Option<f64> {
        self.pending.get(&(id, field)).copied()
    }

    /// The selected rail or duct, if it still exists; Delete removes it.
    pub(in crate::app) fn deletable(&self, project: &novo_core::Project) -> Option<u64> {
        self.selected
            .filter(|&id| project.get::<Rail>(RailId::from(id)).is_some())
    }
}

/// Why a duct cannot stand as given: it would lie over other ducts. `None`
/// for a rail, or when the place is clear. Ducts meet in a T or a corner by
/// one ending against the side of the other, never by crossing.
pub(in crate::app) fn duct_refusal(
    project: &novo_core::Project,
    structure: StructureId,
    rail: RailId,
    place: Option<(f64, f64, f64, f64, bool)>,
) -> Option<String> {
    let r = project
        .get::<Rail>(rail)
        .filter(|r| r.kind == RailKind::Duct)?;
    let (x, y, length, width, vertical) =
        place.unwrap_or((r.x, r.y, r.length, r.width, r.vertical));
    let duct = novo_layout::Duct {
        id: rail.raw(),
        x,
        y,
        length,
        width: if width > 0.0 {
            width
        } else {
            novo_layout::DEFAULT_DUCT_MM
        },
        vertical,
    };
    let clash = novo_layout::model::duct_clash(project, structure, &duct);
    (!clash.is_empty()).then(|| {
        format!(
            "A duct cannot lie over {}: move it clear, or end it against the side of the other duct for a T or a corner",
            if clash.len() == 1 {
                "another duct".to_string()
            } else {
                format!("{} other ducts", clash.len())
            }
        )
    })
}

/// Why a rail or duct may not stand as asked: it, or the devices riding on a
/// rail, would leave the usable plate. `place` is `(x, y, length, width,
/// vertical)` as in [`duct_refusal`]; `None` keeps what is stored.
pub(in crate::app) fn plate_refusal(
    project: &novo_core::Project,
    structure: StructureId,
    rail: RailId,
    place: Option<(f64, f64, f64, f64, bool)>,
    riders_follow: bool,
) -> Option<String> {
    let r = project.get::<Rail>(rail)?;
    let layout = novo_layout::model::load(project, structure)?;
    let usable = layout.plate.usable();
    let (x, y, length, width, vertical) =
        place.unwrap_or((r.x, r.y, r.length, r.width, r.vertical));
    let across = if r.kind == RailKind::Duct {
        if width > 0.0 {
            width
        } else {
            novo_layout::DEFAULT_DUCT_MM
        }
    } else {
        novo_layout::RAIL_BAND_MM
    };
    if !(length.is_finite() && length > 0.0 && x.is_finite() && y.is_finite()) {
        return Some("Rail values clash: the length must be more than 0".to_owned());
    }
    let (w, h) = if vertical {
        (across, length)
    } else {
        (length, across)
    };
    let (left, top) = if vertical {
        (x - across / 2.0, y)
    } else {
        (x, y - across / 2.0)
    };
    let me = novo_layout::Rect {
        x: left,
        y: top,
        w,
        h,
    };
    let word = if r.kind == RailKind::Duct {
        "Duct"
    } else {
        "Rail"
    };
    if !usable.contains(&me) {
        return Some(format!(
            "{word} values clash: it would leave the plate (it has to stay inside the margin, {:.0} to {:.0} mm across, {:.0} to {:.0} mm down)",
            usable.x,
            usable.right(),
            usable.y,
            usable.bottom()
        ));
    }
    if riders_follow {
        let (dx, dy) = (x - r.x, y - r.y);
        let leaves = layout
            .placements
            .iter()
            .filter(|p| p.rail == Some(rail.raw()))
            .any(|p| {
                let mut f = p.footprint();
                f.x += dx;
                f.y += dy;
                !usable.contains(&f)
            });
        if leaves {
            return Some(format!(
                "{word} values clash: the devices on it would leave the plate"
            ));
        }
    }
    None
}

/// Where a new rail or duct goes: below everything on the plate for a
/// horizontal one, along the left edge for a vertical duct, kept on the
/// usable area. Rounded to 5 mm.
pub(in crate::app) fn new_rail_at(
    project: &novo_core::Project,
    structure: StructureId,
    kind: RailKind,
    vertical: bool,
) -> Option<(f64, f64, f64, f64, f64)> {
    let layout = novo_layout::model::load(project, structure)?;
    let usable = layout.plate.usable();
    let round = |v: f64| (v / 5.0).round() * 5.0;
    let (width, height) = match kind {
        RailKind::Duct => (DUCT_WIDTH_MM, DUCT_HEIGHT_MM),
        RailKind::Busbar => (
            crate::app::heat::busbars::DEFAULT_WIDTH_MM,
            crate::app::heat::busbars::DEFAULT_THICKNESS_MM,
        ),
        RailKind::DinRail => (0.0, 0.0),
    };
    let clear = |x: f64, y: f64, length: f64| -> Option<(f64, f64, f64)> {
        if kind != RailKind::Duct {
            return Some((x, y, length));
        }
        // Never on top of another duct: the nearest free place.
        let duct = novo_layout::Duct {
            id: 0,
            x,
            y,
            length,
            width,
            vertical,
        };
        novo_layout::clear_duct_spot(&layout.ducts, &duct, &usable).map(|d| (d.x, d.y, d.length))
    };
    // Nothing may lie on a device, a rail or a duct: the first free place wins.
    let on_plate = layout.on_plate();
    let free = |r: novo_layout::Rect| -> bool {
        let band = novo_layout::RAIL_BAND_MM / 2.0;
        !on_plate.iter().any(|p| p.footprint().overlaps(&r))
            && !layout.ducts.iter().any(|d| d.footprint().overlaps(&r))
            && !layout.rails.iter().any(|x| {
                let b = if x.vertical {
                    novo_layout::Rect {
                        x: x.x - band,
                        y: x.y,
                        w: 2.0 * band,
                        h: x.length,
                    }
                } else {
                    novo_layout::Rect {
                        x: x.x,
                        y: x.y - band,
                        w: x.length,
                        h: 2.0 * band,
                    }
                };
                b.overlaps(&r)
            })
    };
    if vertical {
        let half = width.max(35.0) / 2.0;
        let first = round(usable.x + half);
        let mut x = first;
        while x + half <= usable.right() + 1e-9 {
            if let Some((cx, cy, length)) = clear(x, usable.y, usable.h) {
                let rect = novo_layout::Rect {
                    x: cx - half,
                    y: cy,
                    w: 2.0 * half,
                    h: length,
                };
                if free(rect) {
                    return Some((cx, cy, length, width, height));
                }
            }
            x += 5.0;
        }
        return None;
    }
    // Under the lowest device and rail, else the first free band from the top.
    let mut bottom = usable.y;
    for p in &layout.placements {
        bottom = bottom.max(p.footprint().bottom());
    }
    for r in &layout.rails {
        if !r.vertical {
            bottom = bottom.max(r.y + 17.5);
        }
    }
    for d in &layout.ducts {
        if !d.vertical {
            bottom = bottom.max(d.y + d.width / 2.0);
        }
    }
    let half = match kind {
        RailKind::Duct | RailKind::Busbar => width.max(10.0),
        RailKind::DinRail => 35.0,
    } / 2.0;
    let preferred = round(bottom + 10.0 + half);
    let lowest = usable.y + usable.h - half;
    let mut tries: Vec<f64> = Vec::new();
    if preferred <= lowest {
        tries.push(preferred);
    }
    let mut y = round(usable.y + half);
    while y <= lowest {
        tries.push(y);
        y += 5.0;
    }
    if kind == RailKind::Busbar {
        // A bar is not full width: the first free place for a run of up to 400 mm or half the plate width,
        // scanning the plate from the top left.
        let length = (usable.w / 2.0).clamp(50.0, 400.0);
        for y in tries {
            let mut x = usable.x;
            while x + length <= usable.right() + 1e-9 {
                let rect = novo_layout::Rect {
                    x,
                    y: y - half,
                    w: length,
                    h: 2.0 * half,
                };
                if free(rect) {
                    return Some((round(x), y, length, width, height));
                }
                x += 25.0;
            }
        }
        return None;
    }
    for y in tries {
        if let Some((cx, cy, length)) = clear(usable.x, y.max(usable.y + half), usable.w) {
            let rect = novo_layout::Rect {
                x: cx,
                y: cy - half,
                w: length,
                h: 2.0 * half,
            };
            if free(rect) {
                return Some((cx, cy, length, width, height));
            }
        }
    }
    None
}

/// How a duct's slots read in the list: empty for anywhere, `closed`, or the
/// pitch in mm.
fn slots_text(r: &Rail) -> String {
    use novo_core::Value;
    if matches!(
        r.properties.get(novo_routing::model::SLOTS),
        Some(Value::Text(t)) if t.trim().eq_ignore_ascii_case("closed")
    ) {
        return "closed".into();
    }
    match r.properties.get(novo_routing::model::SLOT_PITCH) {
        Some(Value::Float(p)) => format!("{p}"),
        Some(Value::Int(p)) => format!("{p}"),
        _ => String::new(),
    }
}

/// How a duct's carried kinds read in the list: empty for any wire.
fn carries_text(r: &Rail) -> String {
    novo_routing::model::duct_carries(&r.properties)
        .iter()
        .map(|c| c.word())
        .collect::<Vec<_>>()
        .join(", ")
}

/// What typed carries text means: the kinds named, or `None` when a word is
/// not a kind. Empty and `any` mean any wire (no category).
pub(in crate::app) fn parse_carries(text: &str) -> Option<Vec<novo_routing::model::RouteClass>> {
    use novo_routing::model::RouteClass;
    let t = text.trim();
    if t.is_empty() || t.eq_ignore_ascii_case("any") {
        return Some(Vec::new());
    }
    let mut out = Vec::new();
    for w in t.split([',', ' ', ';']).filter(|w| !w.is_empty()) {
        out.push(RouteClass::parse(w)?);
    }
    out.sort();
    out.dedup();
    Some(out)
}

/// What typed slots text means: `(closed, pitch)`. `None` when it is
/// neither empty, `any`, `closed` nor a positive number of mm.
pub(in crate::app) fn parse_slots(text: &str) -> Option<(bool, Option<f64>)> {
    let t = text.trim().to_ascii_lowercase();
    match t.as_str() {
        "" | "any" => Some((false, None)),
        "closed" => Some((true, None)),
        _ => {
            let pitch: f64 = t
                .trim_end_matches("mm")
                .trim()
                .replace(',', ".")
                .parse()
                .ok()?;
            (pitch.is_finite() && pitch > 0.0).then_some((false, Some(pitch)))
        }
    }
}

/// A typed length: a decimal comma works like a point, a trailing "mm" is
/// ignored.
pub(in crate::app) fn comma_number(text: &str) -> Option<f64> {
    text.trim()
        .trim_end_matches("mm")
        .trim()
        .replace(',', ".")
        .parse()
        .ok()
}

pub(in crate::app) fn value(
    ui: &mut egui::Ui,
    state: &mut RailsState,
    id: u64,
    field: Field,
    current: f64,
    min: f64,
) -> Option<f64> {
    let mut v = state.pending.get(&(id, field)).copied().unwrap_or(current);
    let r = ui.add_drag(
        egui::DragValue::new(&mut v)
            .speed(1.0)
            .range(min..=5000.0)
            .max_decimals(1)
            .suffix(" mm")
            .custom_parser(comma_number),
    );
    if r.changed() {
        state.pending.insert((id, field), v);
    }
    // A drag commits when it ends; typing when the field loses focus.
    if r.drag_stopped() || r.lost_focus() {
        state.pending.remove(&(id, field));
        if (v - current).abs() > 1e-9 {
            return Some(v);
        }
    }
    None
}

/// The floating "Rails and ducts" list.
pub(in crate::app) fn show_window(
    ctx: &egui::Context,
    state: &mut RailsState,
    project: &novo_core::Project,
    structure: Option<StructureId>,
    chip: Option<&(String, String)>,
) -> Option<RailAsk> {
    if !state.open {
        return None;
    }
    let mut open = true;
    let mut ask = None;
    let window = crate::app::panel::dialog(ctx, "Rails and ducts", [560.0, 0.0])
        .open(crate::app::panel::esc(ctx, &mut open))
        .show(ctx, |ui| {
            let Some(structure) = structure else {
                crate::app::window_help::add(ui.ctx(), "This panel has no cabinet yet.");
                return;
            };
            if novo_layout::model::load(project, structure).is_none() {
                crate::app::window_help::add(ui.ctx(), "Set the mounting plate first.");
                return;
            }
            // Docked, the pane scrolls sideways and offers unlimited width:
            // hold the buttons and the card to what is visible so they wrap,
            // and let only the table scroll sideways.
            ui.set_max_width(ui.clip_rect().width().max(240.0));
            ui.horizontal_wrapped(|ui| {
                if let Some(id) = crate::app::learn::ui::chip_button(ui, chip) {
                    ask = Some(RailAsk::Lesson(id));
                }
                if ui.button("Add DIN rail").clicked() {
                    ask = Some(RailAsk::Add {
                        kind: RailKind::DinRail,
                        vertical: false,
                    });
                }
                if ui
                    .button("Add busbar")
                    .on_hover_text("A copper or aluminium bar; its losses go into Check > Calculations > Assembly heat")
                    .clicked()
                {
                    ask = Some(RailAsk::Add {
                        kind: RailKind::Busbar,
                        vertical: false,
                    });
                }
                if ui.button("Add duct").clicked() {
                    ask = Some(RailAsk::Add {
                        kind: RailKind::Duct,
                        vertical: false,
                    });
                }
                if ui
                    .button("Add vertical duct")
                    .on_hover_text("A trunk that joins the ducts between the rows")
                    .clicked()
                {
                    ask = Some(RailAsk::Add {
                        kind: RailKind::Duct,
                        vertical: true,
                    });
                }
                if ui
                    .button("Centre rails on devices")
                    .on_hover_text(
                        "Moves each DIN rail onto the middle of its devices; the devices \
                         stay where they are. A rail with devices of different heights \
                         follows the tallest, and a rail that would then run under a duct \
                         is left alone. One undo step.",
                    )
                    .clicked()
                {
                    ask = Some(RailAsk::CentreRails);
                }
            });
            crate::app::window_help::add(
                ui.ctx(),
                "Edit a value to move or resize, or drag the selected one on the plate: \
                 its body to move, either end handle to cut it shorter or longer. \
                 Delete removes it. Ctrl+Z undoes each step.",
            );
            if let Some(a) =
                crate::app::cabinet::rail_ends::selected_card(ui, state, project, structure)
            {
                ask = Some(a);
            }
            if let Some(a) = crate::app::cabinet::busbar_card::card(ui, project, state.selected) {
                ask = Some(a);
            }
            let mut rails: Vec<&Rail> = project
                .all::<Rail>()
                .filter(|r| r.structure == structure)
                .collect();
            rails.sort_by(|a, b| {
                (a.kind != RailKind::DinRail)
                    .cmp(&(b.kind != RailKind::DinRail))
                    .then(a.y.total_cmp(&b.y))
                    .then(a.x.total_cmp(&b.x))
            });
            if rails.is_empty() {
                ui.add_space(6.0);
                crate::app::window_help::add(
                    ui.ctx(),
                    "No rails or ducts yet. Place all adds them, or add one above.",
                );
                return;
            }
            egui::ScrollArea::horizontal()
                .id_salt("cabinet_rails_table")
                .auto_shrink([false, true])
                .show(ui, |ui| {
                    // Tight cells: a docked pane shows Left to Across without
                    // scrolling (PW-C-087).
                    ui.spacing_mut().button_padding.x = 1.0;
                    ui.spacing_mut().interact_size.x = 32.0;
                    let gap = ui.spacing().item_spacing.y;
                    egui::Grid::new("cabinet_rails_grid")
                        .striped(true)
                        .spacing([3.0, gap])
                        .num_columns(10)
                        .show(ui, |ui| {
                            for h in [
                                "", "Left", "Top", "Length", "Across", "Stands", "Slots",
                                "Carries", "", "",
                            ] {
                                ui.weak(h);
                            }
                            ui.end_row();
                            for (n, r) in rails.into_iter().enumerate() {
                                let id = r.id.raw();
                                let duct = r.kind == RailKind::Duct;
                                let busbar = r.kind == RailKind::Busbar;
                                let label = format!(
                                    "{}{}",
                                    piece_name(project, structure, id),
                                    if r.vertical { " |" } else { "" }
                                );
                                let row = ui.selectable_label(state.selected == Some(id), label);
                                // A lesson rings the first row; a click on any row counts.
                                if n == 0 || row.clicked() {
                                    crate::app::cabinet::bar::note_rect_in(
                                        ui,
                                        "cabinet.rails.row",
                                        "Rail or duct row",
                                        row.rect,
                                        row.clicked(),
                                    );
                                }
                                if row.clicked() {
                                    state.selected = (state.selected != Some(id)).then_some(id);
                                }
                                let mut edit = RailEdit {
                                    id,
                                    x: r.x,
                                    y: r.y,
                                    length: r.length,
                                    width: r.width,
                                    height: r.height,
                                };
                                let mut changed = false;
                                for (field, current, min) in [
                                    (Field::X, r.x, -5000.0),
                                    (Field::Y, r.y, -5000.0),
                                    (Field::Length, r.length, 1.0),
                                ] {
                                    if let Some(v) = value(ui, state, id, field, current, min) {
                                        changed = true;
                                        match field {
                                            Field::X => edit.x = v,
                                            Field::Y => edit.y = v,
                                            _ => edit.length = v,
                                        }
                                    }
                                }
                                if duct {
                                    for (field, current) in
                                        [(Field::Width, r.width), (Field::Height, r.height)]
                                    {
                                        if let Some(v) = value(ui, state, id, field, current, 5.0) {
                                            changed = true;
                                            if field == Field::Width {
                                                edit.width = v;
                                            } else {
                                                edit.height = v;
                                            }
                                        }
                                    }
                                    let shown = state
                                        .slots_pending
                                        .entry(id)
                                        .or_insert_with(|| slots_text(r));
                                    let edit_box = ui
                                .add(
                                    egui::TextEdit::singleline(shown)
                                        .desired_width(56.0)
                                        .hint_text("any"),
                                )
                                .on_hover_text(
                                    "Where a wire can enter the duct: empty for anywhere along \
                                     it, a slot pitch in mm (the wire enters at the nearest \
                                     slot), or closed for a duct without side slots, entered \
                                     at its ends only.",
                                );
                                    if edit_box.lost_focus() {
                                        let typed =
                                            state.slots_pending.remove(&id).unwrap_or_default();
                                        if typed.trim() != slots_text(r) {
                                            ask = Some(RailAsk::Slots(id, typed));
                                        }
                                    } else if !edit_box.has_focus() {
                                        state.slots_pending.remove(&id);
                                    }
                                    let shown = state
                                        .carries_pending
                                        .entry(id)
                                        .or_insert_with(|| carries_text(r));
                                    let carries_box = ui
                                        .add(
                                            egui::TextEdit::singleline(shown)
                                                .desired_width(90.0)
                                                .hint_text("any"),
                                        )
                                        .on_hover_text(
                                            "Optional. Which wires this duct is meant for: power, \
                                     supply, signal, earth, or several separated by commas. \
                                     Empty means any wire. The router prefers a duct that \
                                     suits the wire and still uses any duct when there is \
                                     no other way; nothing is ever refused.",
                                        );
                                    if carries_box.lost_focus() {
                                        let typed =
                                            state.carries_pending.remove(&id).unwrap_or_default();
                                        if typed.trim() != carries_text(r) && ask.is_none() {
                                            ask = Some(RailAsk::Carries(id, typed));
                                        }
                                    } else if !carries_box.has_focus() {
                                        state.carries_pending.remove(&id);
                                    }
                                } else if busbar {
                                    for (field, current) in
                                        [(Field::Width, r.width), (Field::Height, r.height)]
                                    {
                                        if let Some(v) = value(ui, state, id, field, current, 1.0) {
                                            changed = true;
                                            if field == Field::Width {
                                                edit.width = v;
                                            } else {
                                                edit.height = v;
                                            }
                                        }
                                    }
                                    ui.label("");
                                    ui.label("");
                                } else {
                                    ui.weak("35 mm");
                                    ui.label("");
                                    ui.label("");
                                    ui.label("");
                                }
                                if ui
                                    .small_button("Turn")
                                    .on_hover_text("Swap between along and down the plate")
                                    .clicked()
                                {
                                    ask = Some(RailAsk::Turn(id));
                                }
                                if ui.small_button("Delete").clicked() {
                                    ask = Some(RailAsk::Delete(id));
                                }
                                if changed {
                                    ask = Some(RailAsk::Set(edit));
                                }
                                ui.end_row();
                            }
                        });
                });
        });
    if let Some(w) = window {
        crate::app::cabinet::bar::note_rect(
            ctx,
            "cabinet.rails",
            "Rails and ducts",
            w.response.rect,
            false,
        );
    }
    state.open = open;
    ask
}

impl crate::app::NovoApp {
    /// Opens or closes the rails and ducts list in the Cabinet.
    pub(in crate::app) fn toggle_cabinet_rails(&mut self) {
        if self.backend.document().is_none() {
            return;
        }
        if self.workspace() != crate::app::workspace::Workspace::Cabinet {
            self.switch_workspace(crate::app::workspace::Workspace::Cabinet);
            self.cabinet.table = false;
            self.cabinet.rails.open = true;
        } else {
            self.cabinet.rails.open ^= true;
        }
    }

    /// Opens the plate card with its "Inside and door" section in view (the
    /// command `cabinet.door`; the only other way is Plate setup and a scroll).
    pub(in crate::app) fn open_cabinet_door(&mut self) {
        if self.backend.document().is_none() {
            return;
        }
        if self.workspace() != crate::app::workspace::Workspace::Cabinet {
            self.switch_workspace(crate::app::workspace::Workspace::Cabinet);
        }
        self.cabinet.table = false;
        self.cabinet.plate_card = true;
        self.cabinet.maker_plates.reset();
        self.cabinet.view.selection.clear();
        self.cabinet.door.reveal = Some("cabinet.door");
    }

    /// Applies what the list asked for as one undo step.
    pub(in crate::app) fn cabinet_rail_ask(
        &mut self,
        structure: Option<StructureId>,
        ask: RailAsk,
    ) {
        if let RailAsk::Lesson(id) = ask {
            self.learn_run_command_lesson(&id);
            return;
        }
        let Some(structure) = structure else {
            return;
        };
        match ask {
            RailAsk::Add { kind, vertical } => {
                let Some(doc) = self.backend.document() else {
                    return;
                };
                let Some((x, y, length, width, height)) =
                    new_rail_at(doc.project(), structure, kind, vertical)
                else {
                    self.message(
                        crate::app::Level::Warning,
                        "No room for another duct or rail on the plate: it would lie on a device, a rail or a duct",
                    );
                    return;
                };
                let label = match kind {
                    RailKind::Duct => "Add duct",
                    RailKind::Busbar => "Add busbar",
                    RailKind::DinRail => "Add DIN rail",
                };
                let mut created = None;
                self.cabinet_edit(label, |tx| {
                    let out = tx.execute(novo_core::Command::AddRail {
                        structure,
                        x,
                        y,
                        length,
                        kind,
                        vertical,
                        width,
                        height,
                    })?;
                    if let Some(novo_core::AnyId::Rail(id)) = out.first() {
                        created = Some(id.raw());
                    }
                    Ok(())
                });
                if let Some(id) = created {
                    self.cabinet.rails.selected = Some(id);
                }
            }
            RailAsk::Resize(id, edit) => self.cabinet_rail_resize(structure, id, edit),
            RailAsk::Trim { .. } | RailAsk::TrimAt { .. } | RailAsk::SetLength(..) => {
                self.cabinet_rail_cut(structure, &ask)
            }
            // Only the length typed: the same limits as a drag, so the
            // number typed is the number cut and ducts do not overlap.
            RailAsk::Set(e)
                if self.backend.document().is_some_and(|d| {
                    d.project()
                        .get::<Rail>(RailId::from(e.id))
                        .is_some_and(|r| {
                            (r.x, r.y, r.width, r.height) == (e.x, e.y, e.width, e.height)
                                && r.length != e.length
                        })
                }) =>
            {
                self.cabinet_rail_cut(structure, &RailAsk::SetLength(e.id, e.length))
            }
            RailAsk::Set(e) => {
                let rail = RailId::from(e.id);
                let refused = self.backend.document().and_then(|d| {
                    let vertical = d.project().get::<Rail>(rail)?.vertical;
                    let place = Some((e.x, e.y, e.length, e.width, vertical));
                    duct_refusal(d.project(), structure, rail, place)
                        .or_else(|| plate_refusal(d.project(), structure, rail, place, true))
                });
                if let Some(why) = refused {
                    self.message(crate::app::Level::Warning, why);
                    return;
                }
                self.cabinet_edit("Edit rail", move |tx| {
                    let Some(r) = tx.project().get::<Rail>(rail) else {
                        return Ok(());
                    };
                    let moved = (r.x, r.y) != (e.x, e.y);
                    let sized = (r.length, r.width, r.height) != (e.length, e.width, e.height);
                    if moved {
                        tx.execute(novo_core::Command::MoveRail {
                            rail,
                            x: e.x,
                            y: e.y,
                        })?;
                    }
                    if sized {
                        tx.execute(novo_core::Command::SetRailSize {
                            rail,
                            length: e.length,
                            width: e.width,
                            height: e.height,
                        })?;
                    }
                    Ok(())
                });
            }
            RailAsk::MoveTo(id, x, y) => {
                let rail = RailId::from(id);
                let unchanged = self
                    .backend
                    .document()
                    .and_then(|d| d.project().get::<Rail>(rail).map(|r| (r.x, r.y) == (x, y)))
                    .unwrap_or(true);
                let refused = self.backend.document().and_then(|d| {
                    let r = d.project().get::<Rail>(rail)?;
                    let place = Some((x, y, r.length, r.width, r.vertical));
                    duct_refusal(d.project(), structure, rail, place)
                        .or_else(|| plate_refusal(d.project(), structure, rail, place, true))
                });
                if let Some(why) = refused.filter(|_| !unchanged) {
                    self.message(crate::app::Level::Warning, why);
                    return;
                }
                if !unchanged {
                    self.cabinet_edit("Move rail", move |tx| {
                        tx.execute(novo_core::Command::MoveRail { rail, x, y })
                            .map(|_| ())
                    });
                }
            }
            RailAsk::Turn(id) => {
                let rail = RailId::from(id);
                let refused = self.backend.document().and_then(|d| {
                    let r = d.project().get::<Rail>(rail)?;
                    let place = Some((r.x, r.y, r.length, r.width, !r.vertical));
                    duct_refusal(d.project(), structure, rail, place)
                        .or_else(|| plate_refusal(d.project(), structure, rail, place, false))
                });
                if let Some(why) = refused {
                    self.message(crate::app::Level::Warning, why);
                    return;
                }
                self.cabinet_edit("Turn rail", move |tx| {
                    tx.update::<Rail>(rail, |r| r.vertical = !r.vertical)
                        .map(|_| ())
                });
            }
            RailAsk::Slots(id, text) => {
                let Some((closed, pitch)) = parse_slots(&text) else {
                    return;
                };
                let rail = RailId::from(id);
                self.cabinet_edit("Set duct slots", move |tx| {
                    use novo_core::Value;
                    tx.set_property(
                        rail,
                        novo_routing::model::SLOTS,
                        closed.then(|| Value::Text("closed".into())),
                    )?;
                    tx.set_property(
                        rail,
                        novo_routing::model::SLOT_PITCH,
                        pitch.map(Value::Float),
                    )
                });
            }
            RailAsk::Carries(id, text) => {
                let Some(kinds) = parse_carries(&text) else {
                    return;
                };
                let rail = RailId::from(id);
                self.cabinet_edit("Set what a duct carries", move |tx| {
                    tx.set_property(
                        rail,
                        novo_routing::model::DUCT_CARRIES,
                        (!kinds.is_empty()).then(|| {
                            novo_core::Value::Text(
                                kinds.iter().map(|c| c.word()).collect::<Vec<_>>().join(","),
                            )
                        }),
                    )
                });
            }
            RailAsk::BusbarProp(id, key, value) => {
                let rail = RailId::from(id);
                self.cabinet_edit("Edit busbar", move |tx| tx.set_property(rail, key, value));
            }
            RailAsk::CentreRails => self.centre_cabinet_rails(structure),
            // Handled before the match.
            RailAsk::Lesson(_) => {}
            RailAsk::Delete(id) => {
                let rail = RailId::from(id);
                self.cabinet_edit("Delete rail", move |tx| {
                    tx.execute(novo_core::Command::DeleteRail { rail })
                        .map(|_| ())
                });
                if self.cabinet.rails.selected == Some(id) {
                    self.cabinet.rails.selected = None;
                }
            }
        }
    }

    /// "Centre rails on devices": every DIN rail's line goes to the middle of
    /// its devices as one undo step. Only the rails move; the devices stay.
    fn centre_cabinet_rails(&mut self, structure: StructureId) {
        let Some(layout) = self
            .backend
            .document()
            .and_then(|d| novo_layout::model::load(d.project(), structure))
        else {
            return;
        };
        let done =
            novo_layout::centre_rails_checked(&layout.rails, &layout.ducts, &layout.placements);
        if done.shifts.is_empty() && done.skipped.is_empty() && done.still_off == 0 {
            self.message(
                crate::app::Level::Info,
                "Every rail already runs through the middle of its devices".to_string(),
            );
            return;
        }
        let count = done.shifts.len();
        let largest = done.largest();
        let shifts = done.shifts.clone();
        let moved = count == 0
            || self.cabinet_edit("Centre rails on devices", move |tx| {
                for s in &shifts {
                    // Not `MoveRail`: it carries the devices along.
                    tx.update::<Rail>(RailId::from(s.rail), |r| {
                        r.x = s.x;
                        r.y = s.y;
                    })?;
                }
                Ok(())
            });
        if !moved {
            return;
        }
        let mut text = match count {
            0 => "No rail moved".to_string(),
            1 => format!("Centred 1 rail ({largest:.0} mm), devices unmoved"),
            n => format!("Centred {n} rails (most {largest:.0} mm), devices unmoved"),
        };
        if !done.skipped.is_empty() {
            text.push_str(&format!(
                "; {} left alone: it would run under a duct",
                done.skipped.len()
            ));
        }
        if done.still_off > 0 {
            text.push_str(&format!(
                "; {} off the middle: not the tallest on its rail",
                done.still_off
            ));
        }
        self.message(crate::app::Level::Info, text);
    }
}
