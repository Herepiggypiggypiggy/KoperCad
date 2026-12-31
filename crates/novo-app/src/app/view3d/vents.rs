//! The Vents and fans panel of the 3D view: add a grille, fan or filter fan
//! from a list of sensible places, then move and size it with millimetre
//! values while it is drawn in the cabinet. Everything is kept inside its
//! wall, so the opening drawn is the opening solved. Edits are project edits and undo with Edit > Undo.

use eframe::egui;
use novo_thermal::gaps::{self, Filter, FilterClass, IpClass};
use novo_thermal::model::Enclosure;

use crate::app::heat::openings::Role;
use crate::app::heat::settings::{HeatSettings, Kind, MIN_SIZE_MM, VentSpec, Wall};

const WIDTH: f32 = 316.0;

/// What the shown result says to the panel.
pub(in crate::app) struct Shown<'a> {
    /// Air measured through each opening of the shown result (empty without one).
    pub flows: &'a [Option<f64>],
    pub running: bool,
    /// There is a result and it is from before the last change.
    pub stale: bool,
    pub suggestion: Option<&'a Suggestion>,
}

/// The Setup section of the Heat panel: openings, door seal, fans inside and
/// the shell. `flows` is the air measured through each opening of the shown
/// result (empty without one). Edits are project edits (Edit > Undo).
pub(in crate::app) fn setup(
    ui: &mut egui::Ui,
    settings: &mut HeatSettings,
    enclosure: Option<&Enclosure>,
    shown: &Shown,
) {
    body(
        ui,
        settings,
        enclosure,
        shown.flows,
        shown.running,
        shown.stale,
    );
}

/// The Cooling selection's proposal (a fan or a filter fan) with its Add button; it sits
/// under the verdict so it stays reachable while Setup is long.
pub(in crate::app) fn proposal(
    ui: &mut egui::Ui,
    settings: &mut HeatSettings,
    enclosure: Option<&Enclosure>,
    suggestion: Option<&Suggestion>,
) {
    let (Some(e), Some(sg)) = (enclosure, suggestion) else {
        return;
    };
    let pal = crate::theme::ui_palette();
    let muted = |t: &str| {
        egui::RichText::new(t.to_owned())
            .small()
            .color(pal.text_secondary)
    };
    {
        ui.add_space(4.0);
        egui::Frame::group(ui.style()).show(ui, |ui| {
            let specs = sg.specs(e);
            let companion = sg.companion(e, settings);
            ui.label(muted(&sg.sentence(e, companion.as_ref())));
            let grilles = settings.vents.iter().filter(|v| v.kind == Kind::Grille).count();
            if companion.is_some() && grilles > 0 {
                ui.label(muted(if grilles == 1 {
                    "The grille already in the cabinet is too small for this flow, so this one comes on top of it."
                } else {
                    "The grilles already in the cabinet are too small for this flow together, so this one comes on top of them."
                }));
            }
            let added = sg.already_in(settings, specs.len());
            ui.add_enabled_ui(!added, |ui| {
                let label = if added {
                    "Already added".to_owned()
                } else {
                    format!(
                        "Add {} to the cabinet",
                        sg.button(specs.len(), companion.is_some())
                    )
                };
                let add = ui.button(label).on_hover_text(
                    "From the Cooling selection of the Heat panel. The 3D fan uses the planning \
                     shut-off pressure (60 Pa) and, for a filter fan, the flow after the mat.",
                );
                crate::app::cabinet::bar::note_ctx(
                    ui.ctx(),
                    "heat.selection.add",
                    "Add … to the cabinet button",
                    &add,
                );
                if add.clicked() {
                    for spec in specs.into_iter().chain(companion) {
                        settings.add(spec);
                    }
                }
            });
        });
    }
}

/// The "Add opening" menu: presets that work (air in low, out high).
fn add_menu(ui: &mut egui::Ui, settings: &mut HeatSettings, e: &Enclosure) {
    ui.menu_button("Add opening", |ui| {
        ui.set_min_width(250.0);
        for p in VentSpec::presets(e) {
            if ui.button(p.name).on_hover_text(p.hint).clicked() {
                settings.add(p.spec);
                ui.close();
            }
        }
    })
    .response
    .on_hover_text("Grilles and fans in places that work: air in low, out high");
}

fn body(
    ui: &mut egui::Ui,
    settings: &mut HeatSettings,
    enclosure: Option<&Enclosure>,
    flows: &[Option<f64>],
    running: bool,
    stale: bool,
) {
    // Long notes wrap inside the panel instead of stretching it.
    ui.set_max_width(WIDTH - 24.0);
    let pal = crate::theme::ui_palette();
    let muted = |t: &str| {
        egui::RichText::new(t.to_owned())
            .small()
            .color(pal.text_secondary)
    };
    let Some(e) = enclosure else {
        ui.label(muted("Enclosure size not set"));
        crate::app::window_help::add(
            ui.ctx(),
            "Set the enclosure size first (Cabinet, Size enclosure): the openings sit in its walls.",
        );
        return;
    };
    crate::app::window_help::add(
        ui.ctx(),
        "Where air gets in (blue) and out (orange). Grey: the direction is known after a run.\n\
         Motion is only an illustration of direction; its speed is not the air speed.",
    );
    if running {
        ui.label(
            egui::RichText::new("Run in progress")
                .small()
                .color(pal.warning),
        );
        crate::app::window_help::add(
            ui.ctx(),
            "A run is going on the openings as they were. A change here marks its result out of date; with auto re-solve on it restarts.",
        );
    }
    if let Some(k) = settings.requested.take()
        && let Some(p) = VentSpec::presets(e).get(k)
    {
        settings.add(p.spec);
    }
    crate::app::heat::setup_group(ui, "Vents and fans", None, |ui| {
        if settings.selected.is_none() {
            add_menu(ui, settings, e);
        }
    });
    if stale {
        ui.add_space(4.0);
        ui.colored_label(pal.warning, "Result out of date");
        crate::app::window_help::add(
            ui.ctx(),
            "The result shown is from before your last change: run Simulate again.",
        );
    }
    if settings.vents.is_empty() {
        ui.add_space(4.0);
        ui.label(muted(if settings.seal.is_some() {
            "No openings: only the door seal leaks"
        } else {
            "None: the enclosure is sealed"
        }));
        crate::app::window_help::add(
            ui.ctx(),
            "Add a grille low and another high, or a filter fan and an exhaust grille.",
        );
    }
    let mut remove = None;
    settings.hovered = None;
    for i in 0..settings.vents.len() {
        let spec = settings.vents[i];
        let flow = flows.get(i).copied().flatten();
        let role = crate::app::heat::openings::role_of(&spec, flow);
        let open = settings.selected == Some(i);
        ui.add_space(2.0);
        let block_top = ui.cursor().top();
        ui.horizontal_wrapped(|ui| {
            let c = role.rgb();
            // ui-lint: allow colour-literal (a colour computed from the heat ramp or a result value)
            ui.label(egui::RichText::new("●").color(egui::Color32::from_rgb(c[0], c[1], c[2])));
            let title = format!(
                "{}  {}, {}",
                i + 1,
                spec.kind.label(),
                crate::app::heat::openings::wall_phrase(spec.wall)
            );
            // No tooltip: it would sit on the row that is being pointed at.
            let row = ui.selectable_label(open, title);
            if row.hovered() {
                settings.hovered = Some(i);
            }
            if row.clicked() {
                settings.selected = if open { None } else { Some(i) };
            }
            let tag = match (role, flow) {
                (Role::In, Some(q)) => format!("air in {:.0} m³/h (model)", q.abs()),
                (Role::Out, Some(q)) => format!("air out {:.0} m³/h (model)", q.abs()),
                (Role::In, None) => "air in".into(),
                (Role::Out, None) => "air out".into(),
                (Role::Open, _) => "direction after a run".into(),
            };
            // Its own line: the note is long and wrapped around the Add opening button.
            ui.end_row();
            ui.label(muted(&tag));
            if open {
                // The top button is hidden while a form is open, so it stays in reach here.
                add_menu(ui, settings, e);
            }
            if spec.is_thin_fan() {
                ui.colored_label(crate::theme::ui_palette().warning, "⚠ thin fan");
            }
        });
        if open {
            let mut edited = spec;
            ui.scope(|ui| {
                egui::Frame::group(ui.style()).show(ui, |ui| {
                    editor(ui, &mut edited, i, e);
                    if ui.button("Remove").clicked() {
                        remove = Some(i);
                    }
                });
            });
            if spec.is_thin_fan() {
                ui.add(
                    egui::Label::new(
                        egui::RichText::new(format!(
                            "Opening {}: fan only {:.0} mm across",
                            i + 1,
                            spec.width_mm.min(spec.height_mm)
                        ))
                        .color(crate::theme::ui_palette().warning),
                    )
                    .wrap(),
                );
                crate::app::window_help::add(
                    ui.ctx(),
                    "A fan this small is below the cut-out of the smallest common cabinet fans (about 38 mm). Check its size and datasheet flow.",
                );
            }
            if let Some(line) = operating_point(&spec, flow) {
                let (shown, why) = line.split_once(" against").unwrap_or((&line, ""));
                ui.label(muted(&format!("{shown} (model)")));
                if !why.is_empty() {
                    crate::app::window_help::add(
                        ui.ctx(),
                        format!("Operating point: this run moves the air{why}"),
                    );
                }
            }
            let edited = edited.fitted(e);
            if edited != spec && remove.is_none() {
                settings.begin_edit();
                settings.vents[i] = edited;
            }
            // Just opened: bring the row and its form into view, the row at the top. The
            // card above folds with an animation, so keep asking for a few frames.
            let seen_id = egui::Id::new("vents_form_scrolled_to");
            let (seen, frames): (usize, u8) = ui
                .ctx()
                .data(|d| d.get_temp(seen_id))
                .filter(|(n, _)| *n == i)
                .unwrap_or((i, 0));
            if frames < 20 {
                let top = block_top;
                let bottom = ui.cursor().top();
                let r = egui::Rect::from_min_max(
                    egui::pos2(ui.max_rect().left(), top),
                    egui::pos2(ui.max_rect().right(), bottom),
                );
                ui.scroll_to_rect(r, Some(egui::Align::TOP));
                ui.ctx()
                    .data_mut(|d| d.insert_temp(seen_id, (seen, frames + 1)));
                ui.ctx().request_repaint();
            }
        } else if settings.selected.is_none() {
            let seen_id = egui::Id::new("vents_form_scrolled_to");
            if ui
                .ctx()
                .data(|d| d.get_temp::<(usize, u8)>(seen_id))
                .is_some()
            {
                ui.ctx().data_mut(|d| d.remove_temp::<(usize, u8)>(seen_id));
            }
        }
    }
    if let Some(i) = remove {
        settings.remove(i);
    }
    for (a, b) in settings.overlapping(e) {
        ui.add_space(4.0);
        ui.colored_label(
            crate::theme::ui_palette().warning,
            format!(
                "Openings {} and {} cover the same part of a wall; their flow would be counted twice. \
                 Move one.",
                a + 1,
                b + 1
            ),
        );
    }
    seal_row(ui, settings, e);
    if let Some(line) = balance_line(flows, settings, running) {
        ui.add_space(4.0);
        // The numbers stay; the sentence that explains them is behind the "?".
        let (shown, why) = match line.find(". ") {
            Some(at) => (&line[..=at - 1], &line[at + 2..]),
            None => (line.as_str(), ""),
        };
        ui.label(muted(shown));
        if !why.is_empty() {
            crate::app::window_help::add(ui.ctx(), why);
        }
    }
    crate::app::heat::inside_fans::section(ui, settings, e);
    crate::app::heat::shell::section(ui, settings, e);
    crate::app::window_help::add(
        ui.ctx(),
        "Walls are named as seen from the front of the cabinet; the one you pick is tinted. \
         Openings are kept inside their wall and saved with the project. They apply to the \
         next run. A grille's flow is read from the solved air speed next to it: a model \
         value, not a measurement. Drag an opening's label in the cabinet to slide it.",
    );
}

/// Small secondary text.
fn muted(t: &str) -> egui::RichText {
    egui::RichText::new(t.to_owned())
        .small()
        .color(crate::theme::ui_palette().text_secondary)
}

/// Explanation goes behind the window's one "?" (see `window_help`).
fn help(ui: &mut egui::Ui, text: &str) {
    crate::app::window_help::add(ui.ctx(), text);
}

/// The door seal and cable entries: air that gets through a closed cabinet.
fn seal_row(ui: &mut egui::Ui, settings: &mut HeatSettings, e: &Enclosure) {
    let mut on = settings.seal.is_some();
    let mut seal = settings.seal.unwrap_or_default();
    let before = (on, seal);
    ui.add_space(8.0);
    ui.horizontal(|ui| {
        crate::app::heat::setup_label(ui, "Door seal");
        ui.checkbox(&mut on, "Leaks");
        ui.add_enabled_ui(on, |ui| {
            let ips: Vec<_> = IpClass::ALL.iter().map(|ip| (*ip, ip.label())).collect();
            crate::app::heat::pick::pick(ui, "seal_ip", &mut seal.ip, &ips);
        });
        help(
            ui,
            "Off: the cabinet is sealed, as before. On: the door seal and the cable glands pass \
             a little air (more for a lower IP class), in low and out high. Model: typical \
             leakage per metre of seal, not measured; IEC 60529 does not give an air rate.",
        );
    });
    ui.add_enabled_ui(on, |ui| {
        ui.horizontal(|ui| {
            crate::app::heat::setup_label(ui, "Cable glands");
            novo_theme::kit::integer_field(ui, &mut seal.glands, "", 0..=200);
        });
    });
    if (on, seal) != before {
        settings.begin_edit();
        settings.seal = on.then_some(seal);
    }
    if let Some(seal) = settings.seal {
        let q = gaps::total_leak_m3h(e, &seal, 4.0);
        ui.label(muted(&format!("Leaks about {q:.1} m³/h at 4 Pa (model)")));
    }
}

/// Where the shown run puts a fan against its datasheet: the flow the run
/// moves through it against the flow at free air that was entered.
fn operating_point(spec: &VentSpec, measured: Option<f64>) -> Option<String> {
    if spec.kind == Kind::Grille {
        return None;
    }
    let q = measured?.abs();
    let rated = spec.flow_m3h;
    if !(q.is_finite() && rated.is_finite() && rated > 0.0) {
        return None;
    }
    let filter = if spec.kind == Kind::FilterFan {
        " The flow entered is the one with the filter fitted, so the filter's loss is already in it."
    } else {
        ""
    };
    Some(format!(
        "Datasheet {rated:.0} m³/h at free air; this run moves about {q:.0} m³/h ({:.0} %) against \
         the cabinet's resistance (model; the fan curve is a straight line down to {:.0} Pa).{filter}",
        100.0 * q / rated,
        spec.pressure_pa
    ))
}

/// One line on how much air comes in and goes out of the shown result, so a
/// gap between the two is explained instead of left to the reader.
fn balance_line(flows: &[Option<f64>], settings: &HeatSettings, running: bool) -> Option<String> {
    let (mut inflow, mut outflow) = (0.0_f64, 0.0_f64);
    let mut any = false;
    for (v, q) in settings.vents.iter().zip(flows) {
        let Some(q) = q else { continue };
        any = true;
        match crate::app::heat::openings::role_of(v, Some(*q)) {
            Role::In => inflow += q.abs(),
            Role::Out => outflow += q.abs(),
            Role::Open => {}
        }
    }
    if !any {
        return None;
    }
    if !running && inflow + outflow < NO_FLOW_M3H {
        // Not a reading to compare: nothing moves, and the usual reason is a
        // fan with no opening on the other side of the cabinet.
        return Some(
            "No air moves through the openings in this run. A fan alone cannot push air through a \
             closed cabinet: add a grille on the other side (an exhaust grille high up for an \
             inlet fan, an inlet grille low down for an exhaust fan), then run again."
                .to_owned(),
        );
    }
    let gap = (inflow - outflow).abs();
    let larger = inflow.max(outflow).max(1e-9);
    let why = if running {
        "The run is still preliminary: the speeds beside the openings are still settling, so in and out \
         do not match yet."
    } else {
        "Each opening's flow is the solver's own face flux where the result has it (older results read it \
         from the air speed next to the opening, which can differ by some percent); the solver \
         conserves the air, so a closed cabinet balances."
    };
    Some(format!(
        "Air in {inflow:.0}, out {outflow:.0} m³/h (model); {gap:.0} m³/h ({:.0} %) apart. {why}",
        100.0 * gap / larger
    ))
}

/// Centre of `wall` along its first axis, mm.
fn middle(wall: Wall, e: &Enclosure) -> f64 {
    match wall {
        Wall::Left | Wall::Right => 0.5 * e.interior_height_mm(),
        _ => 0.5 * e.interior_width_mm(),
    }
}

fn editor(ui: &mut egui::Ui, v: &mut VentSpec, i: usize, e: &Enclosure) {
    let (w, h, d) = (
        e.interior_width_mm(),
        e.interior_height_mm(),
        e.interior_depth_mm(),
    );
    egui::Grid::new(("vent_editor", i))
        .num_columns(2)
        .spacing([8.0, 4.0])
        .show(ui, |ui| {
            ui.label("Type");
            let kinds: Vec<_> = Kind::ALL.iter().map(|k| (*k, k.label())).collect();
            crate::app::heat::pick::pick(ui, ("vent_kind", i), &mut v.kind, &kinds);
            ui.end_row();
            ui.label("Where");
            let before = v.wall;
            let walls: Vec<_> = Wall::ALL.iter().map(|w| (*w, w.label())).collect();
            crate::app::heat::pick::pick(ui, ("vent_wall", i), &mut v.wall, &walls);
            ui.end_row();
            if v.wall != before {
                // A new wall starts centred, low for the door and side walls.
                v.u_mm = middle(v.wall, e);
                v.v_mm = 0.5 * h;
            }
            if v.kind.is_fan() {
                ui.label("Blows");
                crate::app::heat::pick::segment(
                    ui,
                    &mut v.exhaust,
                    &[(false, "in"), (true, "out")],
                );
                ui.end_row();
            }
            let across_label = match v.wall {
                Wall::Left | Wall::Right => "Height above floor",
                _ => "From the left",
            };
            ui.label(across_label);
            ui.horizontal(|ui| {
                match v.wall {
                    Wall::Left | Wall::Right => {
                        let mut up = v.height_above_floor_mm(e);
                        let r = ui
                            .add(
                                novo_theme::kit::NumberField::new(&mut up)
                                    .range(0.0..=h)
                                    .step(2.0)
                                    .decimals(0)
                                    .unit("mm")
                                    .width(44.0),
                            )
                            .on_hover_text("Centre of the opening above the cabinet floor");
                        if r.changed() {
                            v.set_height_above_floor(up, e);
                        }
                    }
                    _ => {
                        ui.add(
                            novo_theme::kit::NumberField::new(&mut v.u_mm)
                                .range(0.0..=w)
                                .step(2.0)
                                .decimals(0)
                                .unit("mm")
                                .width(44.0),
                        )
                        .on_hover_text("Centre of the opening from the left edge of the inside");
                    }
                }
                if ui
                    .small_button("Centre")
                    .on_hover_text("Put it in the middle of the wall")
                    .clicked()
                {
                    v.u_mm = middle(v.wall, e);
                }
            });
            ui.end_row();
            if v.wall == Wall::Door {
                ui.label("Height above floor");
                let mut up = v.height_above_floor_mm(e);
                let r = ui
                    .add(
                        novo_theme::kit::NumberField::new(&mut up)
                            .range(0.0..=h)
                            .step(2.0)
                            .decimals(0)
                            .unit("mm")
                            .width(44.0),
                    )
                    .on_hover_text("Centre of the opening above the cabinet floor");
                if r.changed() {
                    v.set_height_above_floor(up, e);
                }
                ui.end_row();
            }
            let (along_max, across_max, along_label, across_label) = match v.wall {
                Wall::Top | Wall::Bottom => (w, d, "Width", "Front to back"),
                Wall::Left | Wall::Right => (h, d, "Height", "Front to back"),
                Wall::Door => (w, h, "Width", "Height"),
            };
            ui.label(along_label);
            ui.add(
                novo_theme::kit::NumberField::new(&mut v.width_mm)
                    .range(MIN_SIZE_MM..=along_max)
                    .step(2.0)
                    .decimals(0)
                    .unit("mm")
                    .width(44.0),
            )
            .on_hover_text("Size along the wall, mm");
            ui.end_row();
            ui.label(across_label);
            ui.add(
                novo_theme::kit::NumberField::new(&mut v.height_mm)
                    .range(MIN_SIZE_MM..=across_max)
                    .step(2.0)
                    .decimals(0)
                    .unit("mm")
                    .width(44.0),
            )
            .on_hover_text("Size the other way, mm");
            ui.end_row();
            if v.kind.is_fan() {
                ui.label("Flow");
                ui.add(
                    novo_theme::kit::NumberField::new(&mut v.flow_m3h)
                        .range(1.0..=5000.0)
                        .step(1.0)
                        .decimals(1)
                        .unit("m³/h")
                        .width(44.0),
                )
                .on_hover_text("Flow at free air (no back pressure), from the maker's datasheet");
                ui.end_row();
                ui.label("Pressure");
                ui.add(
                    novo_theme::kit::NumberField::new(&mut v.pressure_pa)
                        .range(1.0..=2000.0)
                        .step(1.0)
                        .decimals(0)
                        .unit("Pa")
                        .width(44.0),
                )
                .on_hover_text("Maximum pressure: where the fan delivers nothing (shut-off)");
                ui.end_row();
            } else {
                ui.label("Free area");
                let mut pct = (v.free_fraction * 100.0).round();
                let r = ui
                    .add(
                        novo_theme::kit::NumberField::new(&mut pct)
                            .range(5.0..=100.0)
                            .step(1.0)
                            .decimals(0)
                            .unit("%")
                            .width(44.0),
                    )
                    .on_hover_text("Free share of the opening: a louvred grille is 50 to 70 %");
                if r.changed() {
                    v.free_fraction = pct / 100.0;
                }
                ui.end_row();
            }
            if v.kind != Kind::FilterFan {
                ui.label("Filter mat");
                ui.horizontal(|ui| {
                    let mut mats = vec![(None, "None")];
                    mats.extend(FilterClass::ALL.iter().map(|c| (Some(*c), c.label())));
                    crate::app::heat::pick::pick(ui, ("vent_filter", i), &mut v.filter, &mats);
                    help(
                        ui,
                        "A mat in front of the opening. Its pressure drop rises with dust, \
                         so a clogged mat passes less air (model: typical mat values, not a \
                         maker's curve; the grille sees it at about 4 Pa).",
                    );
                });
                ui.end_row();
                if let Some(c) = v.filter {
                    ui.label("Dust on it");
                    ui.horizontal(|ui| {
                        let mut pct = (v.filter_load * 100.0).round();
                        if ui
                            .add(
                                novo_theme::kit::NumberField::new(&mut pct)
                                    .range(0.0..=150.0)
                                    .step(1.0)
                                    .decimals(0)
                                    .unit("%")
                                    .width(44.0),
                            )
                            .on_hover_text("0 % is a new mat, 100 % is when to change it")
                            .changed()
                        {
                            v.filter_load = pct / 100.0;
                        }
                        let dp = Filter::from_class(c).with_loading(v.filter_load).dp_pa(1.5);
                        ui.label(muted(&format!(
                            "{} · {dp:.0} Pa at 1.5 m/s",
                            gaps::loading_word(v.filter_load)
                        )));
                    });
                    ui.end_row();
                }
            }
        });
    // Notes go under the grid: a grid cell does not wrap and would stretch
    // the panel.
    let note = match v.kind {
        Kind::FilterFan => Some(
            "Enter the datasheet values with the filter fitted: the filter mat is not modelled \
             apart from them.",
        ),
        Kind::Fan => Some("Starts at a planning size: enter the datasheet values of the fan."),
        Kind::Grille => None,
    };
    // The note is behind the window's "?", not on the card.
    if let Some(note) = note {
        crate::app::window_help::add(ui.ctx(), note);
    }
}

/// A fan the Cooling selection proposes, ready to place: its sentence, the
/// button text and the openings that would be added.
pub(in crate::app) struct Suggestion {
    name: String,
    /// Installed flow of all the proposed fans, m³/h.
    total_m3h: f64,
    kind: Kind,
    count: usize,
    flow_m3h: f64,
}

#[cfg(test)]
impl Suggestion {
    pub(in crate::app) fn for_test(kind: Kind, count: usize, flow_m3h: f64) -> Suggestion {
        Suggestion {
            name: "test fan".into(),
            total_m3h: flow_m3h * count as f64,
            kind,
            count,
            flow_m3h,
        }
    }

    pub(in crate::app) fn already_in_for_test(&self, settings: &HeatSettings, n: usize) -> bool {
        self.already_in(settings, n)
    }

    pub(in crate::app) fn specs_for_test(&self, e: &Enclosure) -> Vec<VentSpec> {
        self.specs(e)
    }

    pub(in crate::app) fn sentence_for_test(&self, e: &Enclosure) -> String {
        self.sentence(e, None)
    }

    pub(in crate::app) fn sentence_with_companion_for_test(
        &self,
        e: &Enclosure,
        companion: &VentSpec,
    ) -> String {
        self.sentence(e, Some(companion))
    }

    pub(in crate::app) fn companion_for_test(
        &self,
        e: &Enclosure,
        settings: &HeatSettings,
    ) -> Option<VentSpec> {
        self.companion(e, settings)
    }
}

impl Suggestion {
    fn base(&self, e: &Enclosure) -> VentSpec {
        let presets = VentSpec::presets(e);
        let mut v = match self.kind {
            Kind::FilterFan => presets[2].spec,
            _ => presets[4].spec,
        };
        v.flow_m3h = self.flow_m3h;
        v
    }

    /// How many fit side by side in the wall the fans go in.
    fn room(&self, e: &Enclosure) -> usize {
        let base = self.base(e);
        let (along, _) = VentSpec::wall_len(base.wall, e);
        let pitch = base.width_mm + 20.0;
        (((along + 20.0) / pitch).floor() as usize).max(1)
    }

    /// The cabinet already holds the `n` proposed fans: the same kind, each at least as
    /// strong. A smaller fan of that kind does not count.
    fn already_in(&self, settings: &HeatSettings, n: usize) -> bool {
        let strong = settings
            .vents
            .iter()
            .filter(|v| v.kind == self.kind && v.flow_m3h >= self.flow_m3h - 0.5);
        strong.count() >= n
    }

    /// The openings to add: as many as were proposed, as many as fit in a row.
    fn specs(&self, e: &Enclosure) -> Vec<VentSpec> {
        let base = self.base(e);
        let n = self.count.clamp(1, self.room(e));
        (0..n)
            .map(|i| {
                let mut v = base;
                v.u_mm = 0.5 * VentSpec::wall_len(base.wall, e).0
                    + (i as f64 - 0.5 * (n as f64 - 1.0)) * (v.width_mm + 20.0);
                v.fitted(e)
            })
            .collect()
    }

    /// The opening that lets the air through the other way: a fan alone moves
    /// no air in a closed cabinet, so a filter fan comes with an exhaust grille
    /// and an exhaust fan with an inlet grille. `None` when the cabinet has
    /// one already (a grille, or a fan the other way).
    fn companion(&self, e: &Enclosure, settings: &HeatSettings) -> Option<VentSpec> {
        let exhaust_fan = self.kind != Kind::FilterFan;
        // Free area the flow needs, mm²; grilles together under half of it are
        // no way out for this fan.
        let need_mm2 = self.total_m3h / 3600.0 / GRILLE_SPEED_M_S * 1e6;
        let grille_mm2: f64 = settings
            .vents
            .iter()
            .filter(|v| v.kind == Kind::Grille)
            .map(|v| v.width_mm * v.height_mm * v.free_fraction)
            .sum();
        let has_other_side = grille_mm2 >= 0.5 * need_mm2
            || settings
                .vents
                .iter()
                .any(|v| v.kind != Kind::Grille && v.exhaust != exhaust_fan);
        if has_other_side {
            return None;
        }
        let presets = VentSpec::presets(e);
        let mut grille = if exhaust_fan {
            presets[0].spec
        } else {
            presets[1].spec
        };
        // Free area for the proposed flow at about 1.5 m/s through the slots.
        let free_m2 = self.total_m3h / 3600.0 / GRILLE_SPEED_M_S;
        let gross_mm2 = free_m2 * 1e6 / grille.free_fraction.max(0.05);
        let side = gross_mm2.sqrt();
        grille.width_mm = side.clamp(100.0, 400.0);
        grille.height_mm = side.clamp(100.0, 400.0);
        let mut grille = grille.fitted(e);
        // A big flow or a shallow wall leaves the square short: widen it
        // along the wall, as far as the wall goes.
        if grille.width_mm * grille.height_mm < gross_mm2 {
            grille.width_mm = gross_mm2 / grille.height_mm;
            grille = grille.fitted(e);
        }
        Some(grille)
    }

    /// True when the grille offered is as big as its wall allows and still
    /// under what the flow needs.
    fn companion_is_short(&self, g: &VentSpec) -> bool {
        let need_mm2 = self.total_m3h / 3600.0 / GRILLE_SPEED_M_S * 1e6;
        g.width_mm * g.height_mm * g.free_fraction < 0.95 * need_mm2
    }

    fn button(&self, placed: usize, with_grille: bool) -> String {
        let fans = if placed > 1 {
            format!("{placed} openings")
        } else if self.kind == Kind::FilterFan {
            "the filter fan".into()
        } else {
            "the fan".into()
        };
        if with_grille {
            format!("{fans} and a grille")
        } else {
            fans
        }
    }

    fn sentence(&self, e: &Enclosure, companion: Option<&VentSpec>) -> String {
        let placed = self.room(e).min(self.count);
        let mut text = format!(
            "Cooling selection proposes {} × {} ({:.0} m³/h installed, model estimate).",
            self.count, self.name, self.total_m3h
        );
        if placed < self.count {
            text.push_str(&format!(
                " Room for {placed} side by side; add the other {} by hand.",
                self.count - placed
            ));
        }
        if let Some(g) = companion {
            text.push_str(&format!(
                " A grille of about {:.0} × {:.0} mm goes with it: a fan alone moves no air in a closed cabinet.",
                g.width_mm, g.height_mm
            ));
            if self.companion_is_short(g) {
                text.push_str(" That is as big as the wall allows and still short of this flow: add a second grille by hand.");
            }
        }
        text
    }
}

/// Below this total through-flow a result counts as "nothing moves", m³/h.
const NO_FLOW_M3H: f64 = 1.0;

/// Air speed through the free area of the grille that goes with a proposed
/// fan, m/s: a planning value that keeps the grille's own resistance small.
const GRILLE_SPEED_M_S: f64 = 1.5;

/// The proposal of the Cooling selection when it is a fan or a filter fan.
pub(in crate::app) fn suggestion(
    sol: &crate::app::heat::run::Solution,
    cooling: &mut crate::app::heat::cooling::CoolingSettings,
) -> Option<Suggestion> {
    use novo_thermal::cooling::Kind as Cool;
    let (_, selection) = crate::app::heat::cooling::selection_for(sol, cooling)?;
    let choice = selection.proposal()?;
    let kind = match choice.product.kind {
        Cool::Fan => Kind::Fan,
        Cool::FilterFan => Kind::FilterFan,
        Cool::CoolingUnit => return None,
    };
    Some(Suggestion {
        name: choice.product.name.clone(),
        total_m3h: choice.total,
        kind,
        count: choice.count,
        flow_m3h: planned_flow(kind, &choice.product),
    })
}

/// What the selection counted for one product: a filter fan after its mat, a
/// fan free-blowing.
fn planned_flow(kind: Kind, product: &novo_thermal::cooling::Product) -> f64 {
    if kind == Kind::FilterFan {
        product.installed_flow()
    } else {
        product.airflow_m3h
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use novo_thermal::cooling::{Kind as Cool, Product, Source};

    #[test]
    fn a_fan_with_no_way_out_says_so_instead_of_comparing_zeros() {
        let mut fan = VentSpec::new(Wall::Door);
        fan.kind = Kind::FilterFan;
        let mut set = HeatSettings::default();
        set.add(fan);
        let line = balance_line(&[Some(0.0)], &set, false).unwrap();
        assert!(
            line.starts_with("No air moves") && line.contains("grille"),
            "{line}"
        );
        // Still running: the usual preliminary text, not a verdict.
        assert!(
            balance_line(&[Some(0.0)], &set, true)
                .unwrap()
                .contains("preliminary")
        );
        // A real flow keeps the comparison.
        assert!(
            balance_line(&[Some(56.0)], &set, false)
                .unwrap()
                .contains("apart")
        );
    }

    #[test]
    fn a_filter_fan_gets_the_flow_after_its_mat_and_a_fan_the_free_flow() {
        let p = |kind| Product {
            name: "x".into(),
            kind,
            airflow_m3h: 400.0,
            cooling_w: 0.0,
            source: Source::Planning,
        };
        assert!((planned_flow(Kind::FilterFan, &p(Cool::FilterFan)) - 280.0).abs() < 1e-9);
        assert_eq!(planned_flow(Kind::Fan, &p(Cool::Fan)), 400.0);
    }

    #[test]
    fn the_operating_point_compares_the_run_with_the_datasheet_and_skips_odd_values() {
        let mut fan = VentSpec::new(Wall::Door);
        fan.kind = Kind::FilterFan;
        fan.flow_m3h = 100.0;
        let line = operating_point(&fan, Some(-83.0)).unwrap();
        assert!(
            line.contains("100 m³/h") && line.contains("83 m³/h") && line.contains("83 %"),
            "{line}"
        );
        assert!(operating_point(&fan, None).is_none());
        assert!(operating_point(&fan, Some(f64::NAN)).is_none());
        fan.flow_m3h = 0.0;
        assert!(
            operating_point(&fan, Some(50.0)).is_none(),
            "no zero datasheet value"
        );
        let grille = VentSpec::new(Wall::Left);
        assert!(operating_point(&grille, Some(50.0)).is_none());
    }
}
