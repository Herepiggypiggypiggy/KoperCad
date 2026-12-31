//! The Heat panel of the 3D view: Simulate, its progress and the choices
//! behind a run (quality, turbulence model, vents), with a plain statement of
//! what the result is and is not. The slice, shell and airflow controls of a
//! finished result stay in `view3d::heat_controls`.

use eframe::egui;
use novo_theme::kit::SimSection;
use novo_theme::tokens as t;

use crate::app::heat::settings::{LEVELS, MODELS};
use crate::app::heat::status::SimStatus;
use crate::app::heat::{self, HeatState};

/// Margin from the view's corner, in points.
const MARGIN: f32 = 12.0;
pub(in crate::app) const WIDTH: f32 = 330.0;
/// The view cube's size and margin (`novo-view3d::widget`); the panel starts
/// below it so the cube stays usable.
pub(in crate::app) const CUBE_SIZE: f32 = 88.0;
const CUBE_MARGIN: f32 = 12.0;
const GAP: f32 = 8.0;

/// Top right corner of the panel: under the cube, inside the view.
#[cfg(test)]
fn anchor(view: egui::Rect) -> egui::Pos2 {
    view.right_top() + egui::vec2(-MARGIN, CUBE_MARGIN + CUBE_SIZE + GAP)
}

/// Top left corner of the Cooling advice window in the 3D view: at the right
/// edge, left of the view cube and level with its top, so the cabinet in the
/// middle stays visible, the cube stays usable and the list gets the height.
pub(in crate::app) fn advice_pos(view: egui::Rect) -> egui::Pos2 {
    egui::pos2(
        view.max.x - crate::app::heat::sweep::WINDOW_WIDTH - CUBE_SIZE - 2.0 * CUBE_MARGIN,
        view.min.y + CUBE_MARGIN,
    )
}

/// Bottom left corner of the Cooling what-if window: the left edge of the
/// view, above the bottom. The Heat panel (Simulate and the other buttons)
/// sits on the right under the cube and the cabinet in the middle, so a window
/// there covered the panel it is opened from; here it only covers the Vents
/// and fans panel, which the window itself updates. The window hangs from this
/// corner, so it grows upwards and never past [`whatif_room`].
pub(in crate::app) fn whatif_pos(view: egui::Rect) -> egui::Pos2 {
    egui::pos2(view.min.x + MARGIN, view.max.y - MARGIN)
}

/// The height the what-if list may take so the whole window stays under the
/// toolbar (a strip above the view, the toolbar's two rows, a gap) and above
/// the bottom edge.
pub(in crate::app) fn whatif_room(view: egui::Rect) -> f32 {
    // The window grows up from the bottom left corner. `view` already starts
    // under the strip and the toolbar, so the list may take the whole height.
    // The old rule took 115 off it a second time and left a 165 px list at
    // 1366x768 (Copy the table out of reach).
    let free = view.height() - MARGIN;
    (free - crate::app::heat::whatif::CHROME).clamp(120.0, crate::app::heat::whatif::MAX_BODY)
}

/// The cube's rectangle, as `novo-view3d` draws it.
#[cfg(test)]
fn cube_rect(view: egui::Rect) -> egui::Rect {
    egui::Rect::from_min_size(
        egui::pos2(
            view.max.x - CUBE_MARGIN - CUBE_SIZE,
            view.min.y + CUBE_MARGIN,
        ),
        egui::Vec2::splat(CUBE_SIZE),
    )
}

/// What the panel says above its button, in words a first-time user reads.
pub(in crate::app) fn phase_line(
    running: bool,
    has_result: bool,
    stale: bool,
) -> (&'static str, bool) {
    match (running, has_result, stale) {
        (true, _, _) => (
            "Simulating: the picture improves as each level finishes.",
            false,
        ),
        (false, false, _) => (
            "No simulation yet. Simulate shows how heat and air move inside this cabinet.",
            false,
        ),
        (false, true, true) => (
            "Out of date: the layout or the vents and fans changed after this run. Simulate again.",
            true,
        ),
        (false, true, false) => (
            "Result for this layout. Quality, turbulence, vents and fans apply to the next run.",
            false,
        ),
    }
}

/// The panel, top right of the 3D view. `stale` is true when the shown result
/// was made for another layout.
#[allow(clippy::too_many_arguments)]
pub(in crate::app) fn show(
    ctx: &egui::Context,
    view: egui::Rect,
    state: &mut HeatState,
    stale: bool,
    tag_of: &dyn Fn(u64) -> String,
    enclosure: Option<&novo_thermal::model::Enclosure>,
    shown: &crate::app::view3d::vents::Shown,
    cabinet: bool,
) -> Option<u64> {
    let mut jump = None;
    // Beside the view cube, from the top of the view: the cube stays free and
    // the panel gets the room under it too (a short window needs it).
    // A narrow view has no room beside the cube (the left panels would meet
    // it): there the panel stays under the cube, as before.
    // The window's width decides, not the view's: the view narrows and widens with the
    // docked strip, and flipping between the two placements kept the old size.
    let roomy = !cabinet && ctx.content_rect().width() >= 1100.0;
    let beside = if roomy {
        egui::Rect::from_min_max(
            view.min,
            egui::pos2(view.max.x - CUBE_SIZE - 2.0 * CUBE_MARGIN, view.max.y),
        )
    } else {
        view
    };
    crate::app::panel::Panel::new(
        // The Cabinet has its own place for it: no view cube there, its own stored position.
        if cabinet {
            "cabinet_heat_panel"
        } else {
            "view3d_heat_panel"
        },
        "Heat",
        beside,
        crate::app::panel::Side::Right,
        WIDTH,
    )
    .top(if roomy || cabinet {
        CUBE_MARGIN
    } else {
        CUBE_MARGIN + CUBE_SIZE + GAP
    })
    // As tall as the view allows (the panel caps it to the canvas).
    .height(view.height())
    .above_card()
    .dockable()
    .dock_by_default()
    .own_scroll()
    .show(ctx, |ui| {
        // The same state the Cabinet strip reads: progress, stage, failure.
        let status = state.sim_status();
        ui.label(egui::RichText::new(status.text()).small().strong().color(
            if matches!(status, SimStatus::Failed(_) | SimStatus::OutOfDate) {
                t::WARNING
            } else {
                t::TEXT_MUTED
            },
        ));
        let (text, _) = phase_line(state.running(), state.solution().is_some(), stale);
        crate::app::window_help::add(ui.ctx(), text);
        let running = state.running();
        // Run comes first: Simulate and Quality are in reach at once, and Setup
        // (long) follows under them.
        let mut result_rect = egui::Rect::NOTHING;
        let mut proposal_rect = egui::Rect::NOTHING;
        let mut viewport = egui::Rect::NOTHING;
        let mut cooling_id = egui::Id::NULL;
        let mut setup_rect = egui::Rect::NOTHING;
        // Run stays pinned above the scrolling column, so Simulate and Quality are in
        // reach however far Setup is scrolled.
        ui.horizontal_wrapped(|ui| heat::run_bar(ui, state));
        // Quality is read when the next run starts, so it stays usable while one goes (the
        // heat lesson starts a run by itself on the very step that explains these buttons).
        quality_row(ui, state);
        // Closed while a run goes: the form below the fold only hid the
        // Cancel row and could not be used anyway.
        let mut next = egui::CollapsingHeader::new("Settings for the next run")
            .id_salt("view3d_heat_settings");
        if running {
            next = next.open(Some(false));
        }
        next.show(ui, |ui| {
            ui.add_enabled_ui(!running, |ui| turbulence_row(ui, state));
        });
        ui.separator();
        egui::ScrollArea::vertical()
            .auto_shrink([false, false])
            .show(ui, |ui| {
                viewport = ui.clip_rect();
                // What the run says stays under Run, as before the panels were one:
                // the verdict and the Cooling selection are seen while Setup is open.
                result_rect = ui
                    .scope(|ui| {
                        // The card's fold lives under this scope's id.
                        cooling_id = ui.make_persistent_id("heat_cooling");
                        if let Some(sol) = state.solution() {
                            jump = verdict_line(ui, &sol.snapshot, tag_of, stale, state.running());
                            let running = state.running();
                            // An opening larger than its wall is cut down for
                            // the run: said here, not behind the "?".
                            for m in sol
                                .messages
                                .iter()
                                .filter(|m| m.starts_with(crate::app::heat::settings::MISFIT))
                            {
                                ui.label(
                                    egui::RichText::new(m)
                                        .small()
                                        .color(crate::theme::ui_palette().warning),
                                );
                            }
                            // The proposal with its Add button comes first: opening the Cooling
                            // selection below it (a long section) must not push the button away
                            // (heat 1814 and 2536 at 1366x768).
                            let openings_before = state.settings.vents.len();
                            proposal_rect = ui
                                .scope(|ui| {
                                    crate::app::view3d::vents::proposal(
                                        ui,
                                        &mut state.settings,
                                        enclosure,
                                        shown.suggestion,
                                    )
                                })
                                .response
                                .rect;
                            if state.settings.vents.len() > openings_before {
                                // The proposal is taken: fold the Cooling selection so Run, the
                                // verdict and the new opening's form show together (2536).
                                let mut fold = egui::collapsing_header::CollapsingState::load_with_default_open(
                                    ui.ctx(),
                                    cooling_id,
                                    false,
                                );
                                fold.set_open(false);
                                fold.store(ui.ctx());
                            }
                            crate::app::heat::cooling::show(
                                ui,
                                &sol,
                                &mut state.cooling,
                                stale,
                                running,
                            );
                        } else if let Some(saved) = state.saved.clone() {
                            let out_of_date = state
                                .live
                                .current_scenario_key()
                                .is_some_and(|k| k != saved.scenario_key);
                            crate::app::heat::saved::show(ui, &saved, out_of_date);
                        }
                        // No result and nothing saved: the status line above
                        // already says "not simulated"; a second "No result yet"
                        // row only pushed the Result buttons off the pane.
                    })
                    .response
                    .rect;
                // Then the other sections of the simulation panel contract.
                // Setup is long: in the Cabinet's short pane it folds once a result is there, so the Result and
                // Display sections (flow lines, contours) are in reach without
                // scrolling a short pane. Its own id gives this state its own
                // default; opening it is kept.
                let ran = cabinet && state.solution().is_some();
                novo_theme::kit::sim_section(
                    ui,
                    if ran {
                        "view3d_heat_ran"
                    } else {
                        "view3d_heat"
                    },
                    SimSection::Setup,
                    !ran,
                    |ui| {
                        setup_rect = ui
                            .scope(|ui| {
                                // Close rows: the Result buttons under Setup stay
                                // inside the pane at 1366x768.
                                ui.spacing_mut().item_spacing.y = 2.0;
                                crate::app::view3d::vents::setup(
                                    ui,
                                    &mut state.settings,
                                    enclosure,
                                    shown,
                                )
                            })
                            .response
                            .rect;
                    },
                );
                sim_section(ui, SimSection::Result, true, |ui| {
                    ui.horizontal_wrapped(|ui| heat::result_actions(ui, state));
                    if let Some(sol) = state.solution() {
                        egui::CollapsingHeader::new("Wire heat in the ducts")
                            .id_salt("view3d_heat_wires")
                            .show(ui, |ui| {
                                for n in &wire_heat_notes(&sol.wire_notes) {
                                    ui.label(
                                        egui::RichText::new(n)
                                            .small()
                                            .color(crate::theme::ui_palette().text_secondary),
                                    );
                                }
                            });
                        egui::CollapsingHeader::new("Where each device's heat goes")
                            .id_salt("view3d_heat_paths")
                            .show(ui, |ui| {
                                let rows = crate::app::heat::modes::path_rows(&sol.snapshot);
                                crate::app::heat::modes::paths_table(ui, &rows, tag_of);
                            });
                    }
                    if let Some((sol, scn)) = state
                        .solution()
                        .and_then(|s| state.live.scenario_for(s.scenario_key).map(|c| (s, c)))
                    {
                        egui::CollapsingHeader::new("Cabinet shell")
                            .id_salt("view3d_heat_shell")
                            .show(ui, |ui| {
                                let report =
                                    novo_cfd::shell_view::shell_report(&scn, &sol.snapshot);
                                crate::app::heat::shell::result_block(ui, &report);
                            });
                    }
                });
                sim_section(ui, SimSection::Display, true, |ui| {
                    ui.horizontal_wrapped(|ui| heat::display_controls(ui, state));
                });
            });
        // Moving on closes the open opening's form: a click in this panel
        // on Result (not on a popup) puts the form away, so Result and the
        // sections below stay within reach.
        let panel = ui.max_rect();
        let click = ui.input(|i| {
            i.pointer
                .primary_clicked()
                .then(|| i.pointer.interact_pos())
                .flatten()
        });
        if let Some(at) = click
            && panel.contains(at)
            && result_rect.intersect(viewport).contains(at)
            && !proposal_rect.contains(at)
            && !crate::app::panel::popup_was_open_at_frame_start(ui.ctx())
        {
            state.settings.selected = None;
        }
        // Opening an opening's form folds the Cooling selection away, once, so the form gets
        // the room; the card can be opened again by hand.
        let seen_id = egui::Id::new("heat_panel_selected_opening");
        let before: Option<Option<usize>> = ui.ctx().data(|d| d.get_temp(seen_id));
        let now = state.settings.selected;
        if now.is_some() && before != Some(now) {
            let mut fold = egui::collapsing_header::CollapsingState::load_with_default_open(
                ui.ctx(),
                cooling_id,
                false,
            );
            fold.set_open(false);
            fold.store(ui.ctx());
        }
        ui.ctx().data_mut(|d| d.insert_temp(seen_id, now));
        crate::app::window_help::add(ui.ctx(), about(state));
    });
    jump
}

/// What the "Wire heat in the ducts" fold says: the notes of the result, or
/// why there are none.
pub(in crate::app) fn wire_heat_notes(notes: &[String]) -> Vec<String> {
    if notes.is_empty() {
        vec![String::from(
            "No wire heat is counted in this result: either no wires are routed through the ducts, \
             or none of those has a known current and cross-section. If the wires are not routed \
             yet, route them first (Cabinet > Route all), then Simulate again.",
        )]
    } else {
        notes.to_vec()
    }
}

/// The verdict sentence of the shown result, its device name a button that
/// selects the device in the view. While a run is under way there is no verdict,
/// only "Preliminary": a coarse first answer can read Fine and the next one Tight
/// (B7 walk, build 8). A finished result made for another layout is greyed as out of date.
/// Returns the device picked.
fn verdict_line(
    ui: &mut egui::Ui,
    snap: &novo_cfd::CfdSnapshot,
    tag_of: &dyn Fn(u64) -> String,
    stale: bool,
    running: bool,
) -> Option<u64> {
    use crate::app::heat::verdict::{Tone, verdict};
    let dim = stale || running;
    let v = verdict(snap, tag_of)?;
    let pal = crate::theme::ui_palette();
    let colour = if running || !v.firm {
        pal.warning
    } else if dim {
        pal.text_secondary
    } else {
        match v.tone {
            Tone::Fine => pal.success,
            Tone::Tight => pal.warning,
            Tone::TooHot => pal.error,
            Tone::Unknown => pal.text_secondary,
        }
    };
    let mut jump = None;
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing.x = 0.0;
        if running {
            ui.label(egui::RichText::new("Preliminary: ").strong().color(colour));
            ui.label(
                egui::RichText::new("no verdict until the result has settled.").color(colour),
            );
            return;
        }
        ui.label(egui::RichText::new(&v.lead).strong().color(colour));
        if let Some((id, tag)) = &v.device {
            let resp = ui.add(
                egui::Button::new(egui::RichText::new(tag).strong().color(colour)).frame(false),
            );
            if resp.hovered() {
                // Underline on hover marks the name as a button.
                let y = resp.rect.bottom() - 2.0;
                ui.painter().hline(
                    resp.rect.x_range(),
                    y,
                    egui::Stroke::new(1.0, colour),
                );
            }
            if resp
                .on_hover_text("Select the device and bring it into view")
                .clicked()
            {
                jump = Some(*id);
            }
        }
        ui.label(egui::RichText::new(&v.tail).strong().color(colour));
    })
    .response
    .on_hover_text(
        "From the solver's per-device margins. A model estimate, not a measurement: limits come from the parts data.",
    );
    // The short qualifier stays on screen; the wording is behind the "?".
    ui.label(
        egui::RichText::new(if stale {
            "Out of date · model estimate"
        } else {
            "Model estimate"
        })
        .small()
        .color(pal.text_secondary),
    );
    if !running
        && !stale
        && let Some(line) = super::heat::balance_line(snap)
    {
        ui.label(egui::RichText::new(line).small().color(pal.text_secondary))
            .on_hover_text(
                "How far heat in and heat out of the cabinet are apart at the end of the run",
            );
    }
    crate::app::window_help::add(
        ui.ctx(),
        if running {
            "Still running: this reading can change until the run finishes. Model estimate, not a measurement."
        } else if stale {
            "Out of date: this result was made for another layout. Model estimate, not a measurement."
        } else {
            "Model estimate, not a measurement: limits come from the parts data."
        },
    );
    if !dim
        && crate::app::assistant::claude_is_on(ui.ctx())
        && ui
            .small_button("Describe with Claude")
            .on_hover_text(
                "Sends the verdict and hot-spot lines shown here to Claude (your own API \
                 key, whatever data scope you chose) and shows a short paragraph for a \
                 report in Ask Claude. It is Claude's reading of a model estimate. Check it before you use it.",
            )
            .clicked()
    {
        crate::app::assistant::ask_claude_later(ui.ctx(), describe_question(snap, tag_of, &v));
    }
    jump
}

/// The question sent for "Describe with Claude": only the text the panel shows.
fn describe_question(
    snap: &novo_cfd::CfdSnapshot,
    tag_of: &dyn Fn(u64) -> String,
    v: &crate::app::heat::verdict::Verdict,
) -> String {
    let mut q = String::from(
        "Write a short paragraph (3 to 5 sentences, plain words) for the thermal section of a \
         design report, describing this enclosure heat result. Say that it is a model \
         estimate, not a measurement. Use only the numbers below.\n\nVerdict: ",
    );
    q.push_str(&v.lead);
    if let Some((_, tag)) = &v.device {
        q.push_str(tag);
    }
    q.push_str(&v.tail);
    q.push_str("\nHottest devices:\n");
    for r in crate::app::heat::spots::rows(snap, tag_of, 8) {
        q.push_str(&format!("- {}\n", r.text()));
    }
    q
}

/// A labelled choice of two to four options in a pill track, each with its hint on hover.
fn choice_row<T: PartialEq + Copy>(
    ui: &mut egui::Ui,
    label: &str,
    current: &mut T,
    options: &[(T, &str, &str)],
    indented: bool,
) {
    ui.horizontal_wrapped(|ui| {
        // The label column of Setup. Quality stands outside a fold, so it adds the fold's
        // indent; its control then starts at the same x as the fields below.
        let width = if indented { 0.0 } else { ui.spacing().indent };
        ui.allocate_ui_with_layout(
            egui::vec2(
                crate::app::heat::SETUP_LABEL_W + width,
                // As tall as the pill track beside it, so the name sits level with its choices.
                ui.spacing().interact_size.y + 6.0,
            ),
            egui::Layout::left_to_right(egui::Align::Center),
            |ui| {
                ui.set_min_width(crate::app::heat::SETUP_LABEL_W + width);
                ui.label(label);
            },
        );
        let names: Vec<&str> = options.iter().map(|o| o.1).collect();
        let mut index = options.iter().position(|o| o.0 == *current).unwrap_or(0);
        let (_, rects) = novo_theme::widgets::segmented_with_rects(ui, &mut index, &names);
        for ((rect, _), option) in rects.iter().zip(options) {
            ui.interact(*rect, ui.id().with((label, option.1)), egui::Sense::hover())
                .on_hover_text(option.2);
        }
        *current = options[index].0;
    });
}

/// The quality levels on one row under the Simulate buttons.
fn quality_row(ui: &mut egui::Ui, state: &mut HeatState) {
    choice_row(ui, "Quality", &mut state.settings.top, &LEVELS, false);
}

fn turbulence_row(ui: &mut egui::Ui, state: &mut HeatState) {
    choice_row(
        ui,
        "Turbulence",
        &mut state.settings.turbulence,
        &MODELS,
        true,
    );
}

/// One section of the panel under the shared simulation header.
fn sim_section(
    ui: &mut egui::Ui,
    section: SimSection,
    default_open: bool,
    body: impl FnOnce(&mut egui::Ui),
) {
    novo_theme::kit::sim_section(ui, "view3d_heat", section, default_open, body);
}

/// What the Heat panel's "?" says: the old "What is this?" fold, as text.
fn about(state: &HeatState) -> String {
    let mut out = String::from(
        "Simulate solves the air flow and temperatures inside the cabinet from the \
         power loss of the placed devices. The quality levels run one after the other, so \
         a rough picture appears first and sharpens; Cancel keeps the latest one.\n\n\
         Before any run, the Cabinet's Heat view shows a quick estimate, not a simulation.",
    );
    match state.solution() {
        Some(sol) => {
            let acc = &sol.snapshot.accuracy;
            out.push_str(if acc.validated {
                "\n\nChecked against benchmarks."
            } else {
                "\n\nNot validated: treat it as a model, not a measurement."
            });
            out.push_str(&format!("\n{}", acc.headline));
            for l in &acc.limits {
                out.push_str(&format!("\n• {l}"));
            }
            for n in &sol.snapshot.notes {
                out.push_str(&format!("\n• {n}"));
            }
            if !sol.messages.is_empty() {
                out.push_str("\n\nMissing or assumed:");
                for m in &sol.messages {
                    out.push_str(&format!("\n• {m}"));
                }
            }
        }
        None => out.push_str(
            "\n\nNot validated: results are a model, not a measurement. The accuracy \
             statement and its limits appear here after a run.",
        ),
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_empty_wire_heat_fold_says_why() {
        let none = wire_heat_notes(&[]);
        assert_eq!(none.len(), 1);
        assert!(none[0].contains("route them first"));
        let some = vec![String::from("Wires in ducts add 3.0 W (4 wires).")];
        assert_eq!(wire_heat_notes(&some), some);
    }

    #[test]
    fn each_state_has_its_own_plain_line() {
        let a = phase_line(false, false, false).0;
        let b = phase_line(true, false, false).0;
        let c = phase_line(false, true, false).0;
        let d = phase_line(false, true, true);
        assert!(a.starts_with("No simulation"));
        assert!(b.starts_with("Simulating"));
        assert!(c.starts_with("Result"));
        assert!(d.0.starts_with("Out of date") && d.1);
    }

    #[test]
    fn the_panel_clears_the_view_cube_at_small_sizes() {
        for (w, h) in [(1366.0, 768.0), (900.0, 600.0)] {
            let view = egui::Rect::from_min_size(egui::pos2(200.0, 40.0), egui::vec2(w, h));
            let panel = egui::Rect::from_min_max(
                egui::pos2(anchor(view).x - WIDTH, anchor(view).y),
                anchor(view) + egui::vec2(0.0, 100.0),
            );
            assert!(!panel.intersects(cube_rect(view)), "{w} x {h}");
            assert!(panel.min.y > cube_rect(view).max.y);
        }
    }

    #[test]
    fn the_advice_window_clears_the_view_cube() {
        for (w, h) in [(1366.0, 768.0), (900.0, 600.0), (1920.0, 1080.0)] {
            let view = egui::Rect::from_min_size(egui::pos2(0.0, 150.0), egui::vec2(w, h));
            let at = advice_pos(view);
            let window = egui::Rect::from_min_size(
                at,
                egui::vec2(crate::app::heat::sweep::WINDOW_WIDTH, h - 40.0),
            );
            assert!(!window.intersects(cube_rect(view)), "{w} x {h}");
            assert!(window.max.x <= view.max.x);
        }
    }

    #[test]
    fn the_whatif_window_leaves_the_heat_panel_the_cube_and_the_toolbar_free() {
        // The Heat panel is about 330 wide at the right edge under the cube.
        const HEAT_PANEL: f32 = 340.0;
        // `view` starts under the strip and the toolbar.
        for (w, h) in [(1366.0, 650.0), (900.0, 500.0), (1920.0, 1040.0)] {
            let view = egui::Rect::from_min_size(egui::pos2(0.0, 117.0), egui::vec2(w, h));
            let corner = whatif_pos(view);
            let height = whatif_room(view) + crate::app::heat::whatif::CHROME;
            let window = egui::Rect::from_min_max(
                egui::pos2(corner.x, corner.y - height),
                egui::pos2(corner.x + crate::app::heat::whatif::WINDOW_WIDTH, corner.y),
            );
            assert!(!window.intersects(cube_rect(view)), "{w} x {h}");
            if w > 1000.0 {
                assert!(window.max.x <= view.max.x - HEAT_PANEL, "{w} x {h}");
            }
            assert!(
                window.min.y >= view.min.y - 1.0 || height <= 120.0 + 285.0,
                "{w} x {h}: {window:?}"
            );
            assert!(window.min.x >= view.min.x && window.max.y <= view.max.y);
        }
    }

    #[test]
    fn a_running_simulation_wins_over_an_old_result() {
        assert!(phase_line(true, true, true).0.starts_with("Simulating"));
    }

    /// The verdict line of a finished result, then of the same result while it still runs.
    #[test]
    fn a_running_simulation_shows_preliminary_and_no_verdict() {
        let mut snap = crate::app::heat::three_d_tests::snapshot();
        snap.devices = vec![novo_thermal::DeviceResult {
            id: 7,
            footprint: novo_layout::Rect {
                x: 0.0,
                y: 0.0,
                w: 10.0,
                h: 10.0,
            },
            loss_w: 5.0,
            surface_c: 50.0,
            air_c: 40.0,
            h_w_m2k: 8.0,
            plate_share: 0.0,
            surface_band_c: (50.0, 50.0),
            air_band_c: (40.0, 40.0),
            rated_max_ambient_c: Some(60.0),
            rated_max_surface_c: None,
            margin_k: Some(20.0),
            margin_pessimistic_k: Some(20.0),
            status: novo_thermal::Status::Ok,
        }];
        let lead = crate::app::heat::verdict::verdict(&snap, &|_| "-U1".to_owned())
            .expect("a verdict")
            .lead;
        let painted = |running: bool| {
            let ctx = egui::Context::default();
            let mut out = ctx.run_ui(
                egui::RawInput {
                    screen_rect: Some(egui::Rect::from_min_size(
                        egui::Pos2::ZERO,
                        egui::vec2(900.0, 400.0),
                    )),
                    ..Default::default()
                },
                |ui| {
                    verdict_line(ui, &snap, &|_| "-U1".to_owned(), false, running);
                },
            );
            out.textures_delta.clear();
            out.shapes
                .iter()
                .filter_map(|c| match &c.shape {
                    egui::Shape::Text(t) => Some(t.galley.text().to_owned()),
                    _ => None,
                })
                .collect::<Vec<_>>()
                .join("|")
        };
        let done = painted(false);
        assert!(done.contains(lead.trim()), "{done}");
        let running = painted(true);
        assert!(running.contains("Preliminary:"), "{running}");
        assert!(!running.contains(lead.trim()), "{running}");
    }
}
