//! Typing a rail or duct's place and size in the 3D view: select one and a
//! card by the corner shows its Left, Top, Length (and for a duct Across and
//! Stands) in millimetres. A value commits when the field loses focus, as one
//! undo step through the Cabinet's own `RailAsk::Set` (the list's edit); a
//! rail that moves carries the devices mounted on it. While a value is being
//! typed the card says what the result would run into, the way a drag does.

use eframe::egui;
use novo_core::{Rail, RailId, RailKind};
use novo_layout::state::CabinetLayout;
use novo_layout::{DEFAULT_DUCT_MM, rail_used};

use crate::app::cabinet::rails::{Field, RailAsk, RailEdit, RailsState, value};

/// A DIN rail's drawn width across its run, mm.
const RAIL_ACROSS_MM: f64 = 35.0;

/// What a rail or duct is now, from the project.
pub(in crate::app) fn current(
    project: &novo_core::Project,
    id: u64,
) -> Option<(RailEdit, RailKind, bool)> {
    let r = project.get::<Rail>(RailId::from(id))?;
    Some((
        RailEdit {
            id,
            x: r.x,
            y: r.y,
            length: r.length,
            width: r.width,
            height: r.height,
        },
        r.kind,
        r.vertical,
    ))
}

/// The problem line for a value that would put the rail or duct off the
/// plate; the card refuses such a value.
pub(in crate::app) const LEAVES_PLATE: &str = "It would leave the plate";

/// Whether `edit` puts the rail or duct off the plate.
pub(in crate::app) fn leaves_plate(
    layout: &CabinetLayout,
    edit: &RailEdit,
    kind: RailKind,
    vertical: bool,
    tag_of: &dyn Fn(u64) -> String,
) -> bool {
    problems(layout, edit, kind, vertical, tag_of)
        .iter()
        .any(|p| p == LEAVES_PLATE)
}

/// A refusal shown on the card belongs to the rail it was typed on: another
/// selection, or none, drops it.
pub(in crate::app) fn forget_other_refusal(state: &mut RailsState, id: Option<u64>) {
    if state.refused.as_ref().is_some_and(|(r, _)| Some(*r) != id) {
        state.refused = None;
    }
}

/// What `edit` would run into, in words; empty when it is fine. Devices
/// mounted on the rail move with it, the others must stay clear.
pub(in crate::app) fn problems(
    layout: &CabinetLayout,
    edit: &RailEdit,
    kind: RailKind,
    vertical: bool,
    tag_of: &dyn Fn(u64) -> String,
) -> Vec<String> {
    let duct = kind == RailKind::Duct;
    let (old_x, old_y) = layout
        .rails
        .iter()
        .find(|r| r.id == edit.id)
        .map(|r| (r.x, r.y))
        .or_else(|| {
            layout
                .ducts
                .iter()
                .find(|d| d.id == edit.id)
                .map(|d| (d.x, d.y))
        })
        .unwrap_or((edit.x, edit.y));
    let across = match (duct, edit.width) {
        (true, w) if w > 0.0 => w,
        (true, _) => DEFAULT_DUCT_MM,
        _ => RAIL_ACROSS_MM,
    };
    let (w, h) = if vertical {
        (across, edit.length)
    } else {
        (edit.length, across)
    };
    let (left, top) = if vertical {
        (edit.x - across / 2.0, edit.y)
    } else {
        (edit.x, edit.y - across / 2.0)
    };
    let rect = novo_layout::Rect {
        x: left,
        y: top,
        w,
        h,
    };
    let (dx, dy) = (edit.x - old_x, edit.y - old_y);
    let mut moved = layout.clone();
    if let Some(r) = moved.rails.iter_mut().find(|r| r.id == edit.id) {
        (r.x, r.y, r.length) = (edit.x, edit.y, edit.length);
    }
    if let Some(d) = moved.ducts.iter_mut().find(|d| d.id == edit.id) {
        (d.x, d.y, d.length, d.width) = (edit.x, edit.y, edit.length, across);
    }
    let mut riders = Vec::new();
    for p in &mut moved.placements {
        if p.rail == Some(edit.id) {
            riders.push(p.id);
            p.x += dx;
            p.y += dy;
        }
    }
    let mut out = Vec::new();
    if rect.x < 0.0
        || rect.y < 0.0
        || rect.right() > layout.plate.width
        || rect.bottom() > layout.plate.height
    {
        out.push(LEAVES_PLATE.to_owned());
    }
    if !duct && let Some(rail) = moved.rails.iter().find(|r| r.id == edit.id) {
        let on: Vec<_> = moved
            .placements
            .iter()
            .filter(|p| riders.contains(&p.id))
            .cloned()
            .collect();
        let used = rail_used(rail, &on);
        if used > edit.length + 1e-6 {
            out.push(format!(
                "Its devices need {used:.0} mm, the rail would be {:.0} mm",
                edit.length
            ));
        }
    }
    let mut tags: Vec<String> = moved
        .placements
        .iter()
        .filter(|p| !riders.contains(&p.id) && p.footprint().overlaps(&rect))
        .map(|p| tag_of(p.id))
        .map(|t| if t.is_empty() { "a device".into() } else { t })
        .collect();
    tags.sort();
    tags.dedup();
    if !tags.is_empty() {
        out.push(format!("It would run into {}", tags.join(", ")));
    }
    let report = moved.report();
    let hit = |id: u64| riders.contains(&id);
    if report.collisions.iter().any(|(a, b)| hit(*a) || hit(*b))
        || report.outside.iter().any(|d| hit(*d))
        || report.too_close.iter().any(|(a, b, _)| hit(*a) || hit(*b))
    {
        out.push("A device on it would collide, leave the plate or crowd a neighbour".to_owned());
    }
    out
}

/// The card for the one selected rail or duct; returns the edit to run when a
/// value was committed, or a turn.
pub(in crate::app) fn card(
    ctx: &egui::Context,
    (view_rect, bottom_room): (egui::Rect, f32),
    state: &mut RailsState,
    project: &novo_core::Project,
    layout: &CabinetLayout,
    id: u64,
    tag_of: &dyn Fn(u64) -> String,
) -> Option<RailAsk> {
    let (now, kind, vertical) = current(project, id)?;
    forget_other_refusal(state, Some(id));
    let duct = kind == RailKind::Duct;
    let mut ask = None;
    // Left, under the toolbar, like the Inspector it stands in for (a rail
    // has none): the right edge is the view cube and the Heat panel, the
    // bottom left the statistics.
    // What rides on it moves with it; said in the title to keep the card
    // short enough to sit above the statistics on a small window.
    let on = layout
        .placements
        .iter()
        .filter(|p| p.rail == Some(id))
        .count();
    // The name Duct runs and the drawings give it ("Duct 2"), not its internal number.
    let name = project
        .all::<novo_core::Rail>()
        .find(|r| r.id.raw() == id)
        .and_then(|r| novo_layout::marks::structure_names(project, r.structure).remove(&id))
        .unwrap_or_default();
    let title = format!(
        "{name}{}{}",
        if vertical { " (down)" } else { "" },
        match on {
            0 => String::new(),
            1 => ", carries 1 device".to_owned(),
            n => format!(", carries {n} devices"),
        }
    );
    crate::app::panel::Panel::new(
        "view3d_rail",
        title,
        view_rect,
        crate::app::panel::Side::Left,
        240.0,
    )
    .fit()
    .dockable()
    .fixed_open()
    .top(crate::app::view3d::controls::below(ctx))
    .bottom_room(bottom_room)
    .show(ctx, |ui| {
        // Rows close together: the card has to fit above the statistics.
        ui.spacing_mut().item_spacing.y = 1.0;
        ui.spacing_mut().interact_size.y = 16.0;
        ui.spacing_mut().button_padding.y = 1.0;
        let mut edit = now;
        let mut changed = false;
        // Two values to a row keep the card short enough to sit above the
        // statistics on a small window.
        let mut fields = vec![
            ("Left", Field::X, now.x, -5000.0),
            ("Top", Field::Y, now.y, -5000.0),
            ("Length", Field::Length, now.length, 1.0),
        ];
        if duct {
            fields.push(("Across", Field::Width, now.width, 5.0));
            fields.push(("Stands", Field::Height, now.height, 5.0));
        }
        egui::Grid::new("view3d_rail_grid")
            .num_columns(4)
            .spacing([8.0, 1.0])
            .show(ui, |ui| {
                for (i, (label, field, current, min)) in fields.into_iter().enumerate() {
                    ui.label(label);
                    if let Some(v) = value(ui, state, id, field, current, min) {
                        changed = true;
                        match field {
                            Field::X => edit.x = v,
                            Field::Y => edit.y = v,
                            Field::Length => edit.length = v,
                            Field::Width => edit.width = v,
                            Field::Height => edit.height = v,
                        }
                    }
                    if i % 2 == 1 {
                        ui.end_row();
                    }
                }
                if ui
                    .small_button("Turn")
                    .on_hover_text(crate::app::tips::hover(
                        ui.ctx(),
                        "Swap between along and down the plate",
                        "edit.rotate",
                    ))
                    .clicked()
                {
                    ask = Some(RailAsk::Turn(id));
                }
            });
        // What the typed (not yet committed) values would do.
        let typed = RailEdit {
            id,
            x: state.typed(id, Field::X).unwrap_or(now.x),
            y: state.typed(id, Field::Y).unwrap_or(now.y),
            length: state.typed(id, Field::Length).unwrap_or(now.length),
            width: state.typed(id, Field::Width).unwrap_or(now.width),
            height: state.typed(id, Field::Height).unwrap_or(now.height),
        };
        // Only a value being typed can be a problem; the stored ones are fine.
        let any_typed = [
            Field::X,
            Field::Y,
            Field::Length,
            Field::Width,
            Field::Height,
        ]
        .iter()
        .any(|f| state.typed(id, *f).is_some());
        if any_typed {
            // No sentence in the card: the problem is a triangle on the rail in
            // the 3D view (and here, with the lines on hover).
            state.typed_problems = problems(layout, &typed, kind, vertical, tag_of);
            if !state.typed_problems.is_empty() {
                let (slot, response) =
                    ui.allocate_exact_size(egui::vec2(20.0, 20.0), egui::Sense::hover());
                novo_theme::widgets::flag_triangle(
                    ui.painter(),
                    slot.center(),
                    crate::app::view3d::flags::SIZE,
                    false,
                    false,
                    crate::theme::ui_palette(),
                );
                response.on_hover_text(state.typed_problems.join("\n"));
            }
        }
        if changed {
            // Like the Position box: a value that would put the rail or duct
            // off the plate is not taken, and the card says so.
            if leaves_plate(layout, &edit, kind, vertical, tag_of) {
                state.refused = Some((id, "Off the plate: not changed".to_owned()));
            } else {
                state.refused = None;
                ask = Some(RailAsk::Set(edit));
            }
        }
        if let Some((rail, why)) = &state.refused
            && *rail == id
        {
            ui.label(why.as_str());
        }
    });
    ask
}

#[cfg(test)]
mod tests {
    use super::*;
    use novo_layout::{Plate, state::CabinetLayout};

    fn edit(x: f64, y: f64, length: f64) -> RailEdit {
        RailEdit {
            id: 1,
            x,
            y,
            length,
            width: 0.0,
            height: 0.0,
        }
    }

    #[test]
    fn left_top_and_length_that_leave_the_plate_are_refused() {
        let l = CabinetLayout::new(Plate {
            width: 600.0,
            height: 800.0,
            margin: 10.0,
        });
        let tag = |_: u64| String::new();
        let fine = edit(100.0, 100.0, 200.0);
        assert!(!leaves_plate(&l, &fine, RailKind::DinRail, false, &tag));
        // Left past the left edge, Top past the bottom, Length past the right.
        for bad in [
            edit(-100.0, 100.0, 200.0),
            edit(100.0, 900.0, 200.0),
            edit(100.0, 100.0, 700.0),
        ] {
            assert!(
                leaves_plate(&l, &bad, RailKind::DinRail, false, &tag),
                "{bad:?}"
            );
            assert!(
                leaves_plate(&l, &bad, RailKind::Duct, false, &tag),
                "{bad:?}"
            );
        }
    }

    #[test]
    fn a_refusal_goes_when_another_rail_or_none_is_selected() {
        let mut state = RailsState::default();
        state.refused = Some((85, "Off the plate: not changed".into()));
        forget_other_refusal(&mut state, Some(85));
        assert!(state.refused.is_some(), "the same rail keeps it");
        forget_other_refusal(&mut state, Some(86));
        assert!(state.refused.is_none(), "another rail drops it");
        state.refused = Some((85, "x".into()));
        forget_other_refusal(&mut state, None);
        assert!(state.refused.is_none(), "no selection drops it");
    }
}
