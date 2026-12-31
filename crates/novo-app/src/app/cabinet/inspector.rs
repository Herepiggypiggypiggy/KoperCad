//! The Cabinet inspector: a side panel with the facts of what is selected on
//! the plate (the device, its part, its place and what is wrong with it), or
//! the panel's plate when nothing is. Edits go back to the Cabinet as asks,
//! so they stay one undo step each.

use eframe::egui;
use novo_core::{Device, DeviceId, MountingPlate, Part, Project, StructureId};
use novo_layout::state::CabinetLayout;

use novo_theme::widgets;

use crate::app::cabinet::Ask;
use crate::app::cabinet::door::DoorState;
use crate::app::cabinet::flags::DeviceFlag;
/// The inspector's width, the same as the schematic's.
/// Roomier than the schematic inspector: it holds the plate and door forms.
const WIDTH: f32 = 320.0;
/// Tall enough for the plate form and the door form without scrolling much.
const HEIGHT: f32 = 620.0;

/// The widest a plate dimension can be set to, in mm.
const MAX_MM: f64 = 5000.0;

/// What the inspector shows for one placed device.
pub(in crate::app) struct DeviceFacts {
    pub id: u64,
    pub tag: String,
    pub description: String,
    pub part: Option<String>,
    pub size: String,
    pub guessed: bool,
    pub position: String,
    pub rotated: bool,
    pub rail: Option<String>,
    pub problems: Vec<DeviceFlag>,
    /// The place rule that applies to the device, as written in the rule file.
    pub rule: Option<String>,
    /// Why the last `Place all` put the device where it is.
    pub why: Option<String>,
    /// The surfaces the device can be put on; `None` for a plate-only cabinet.
    pub surface: Option<crate::app::cabinet::surface_move::SurfaceChoice>,
    /// Where the device is mounted: the cabinet, its door or the field.
    pub site: novo_layout::site::Site,
}

/// What the inspector shows: the selected devices, or the plate.
pub(in crate::app) enum Facts {
    Devices(Vec<DeviceFacts>),
    Plate {
        structure: StructureId,
        plate: MountingPlate,
        used_percent: f64,
        placed: usize,
    },
    /// The shown surface other than the plate, when nothing is selected.
    Surface(crate::app::cabinet::surface_size::SurfaceCard),
}

/// Collects what the inspector shows for the layout as drawn (`shown`).
pub(in crate::app) fn gather(
    project: &Project,
    structure: StructureId,
    stored: &CabinetLayout,
    shown: &CabinetLayout,
    selected: &[u64],
    flags: &dyn Fn(u64) -> Vec<DeviceFlag>,
) -> Facts {
    let name = |id: u64| {
        project
            .get::<Device>(DeviceId::from(id))
            .map(|d| d.tag.to_string())
            .unwrap_or_default()
    };
    let rail_marks = novo_layout::marks::rail_marks(&shown.rails);
    let devices: Vec<DeviceFacts> = shown
        .placements
        .iter()
        .filter(|p| selected.contains(&p.id))
        .map(|p| {
            let device = project.get::<Device>(DeviceId::from(p.id));
            let part = device.and_then(|d| d.parts.first()).and_then(|part| {
                project.get::<Part>(*part).map(|part| {
                    format!(
                        "{} {}",
                        part.manufacturer,
                        if part.type_number.is_empty() {
                            &part.order_number
                        } else {
                            &part.type_number
                        }
                    )
                })
            });
            let f = p.footprint();
            let problems = flags(p.id);
            DeviceFacts {
                id: p.id,
                tag: name(p.id),
                description: device.map(|d| d.description.clone()).unwrap_or_default(),
                part,
                size: format!("{} mm", super::mm_pair(f.w, f.h)),
                guessed: p.size.guessed,
                position: format!("{:.0}, {:.0} mm", f.x, f.y),
                rotated: p.rotated,
                rail: p
                    .rail
                    .filter(|_| !shown.off_plate.contains_key(&p.id))
                    .map(|r| match rail_marks.get(&r) {
                        Some(m) => m.clone(),
                        None => "A DIN rail".to_owned(),
                    }),
                problems,
                rule: None,
                why: None,
                surface: None,
                site: device.map_or(novo_layout::site::Site::Plate, |d| {
                    novo_layout::site::site_of(project, d).0
                }),
            }
        })
        .collect();
    if !devices.is_empty() {
        return Facts::Devices(devices);
    }
    let usable = stored.plate.usable().area();
    let used: f64 = stored.placements.iter().map(|p| p.footprint().area()).sum();
    Facts::Plate {
        structure,
        plate: MountingPlate {
            width: stored.plate.width,
            height: stored.plate.height,
            margin: stored.plate.margin,
        },
        used_percent: if usable > 0.0 {
            100.0 * used / usable
        } else {
            0.0
        },
        placed: stored.placements.len(),
    }
}

/// What the inspector's "Inside and door" section needs: its form state, the
/// layout as drawn and the tag names.
pub(in crate::app) struct DoorView<'a, F> {
    pub state: &'a mut DoorState,
    pub layout: &'a CabinetLayout,
    pub tag_of: &'a F,
    /// The maker plates of the catalog for the plate card.
    pub plates: &'a mut crate::app::cabinet::maker_plate::MakerPlates,
}

/// Where the inspector starts when other panels share the canvas edge: how far
/// below the top (None: under the top bar) and how much of the bottom stays
/// free.
#[derive(Clone, Copy, Default)]
pub(in crate::app) struct Room {
    /// The side away from the selection: the left edge.
    pub left: bool,
    pub top: Option<f32>,
    pub bottom: f32,
}

/// Draws the inspector; returns what the user asked for.
/// The inspector as an overlay on the canvas (DESIGN.md section 3), on the
/// side away from the selection so it never hides it.
pub(in crate::app) fn overlay(
    ctx: &egui::Context,
    canvas: egui::Rect,
    room: Room,
    facts: &Facts,
    project: &Project,
    fields: &mut crate::app::cabinet::panel::PanelFields,
    door: DoorView<'_, impl Fn(u64) -> String>,
) -> Option<Ask> {
    let side = if room.left {
        crate::app::panel::Side::Left
    } else {
        crate::app::panel::Side::Right
    };
    let mut panel =
        crate::app::panel::Panel::new("cabinet_inspector", "Inspector", canvas, side, WIDTH)
            .dockable()
            .fixed_open()
            .scroll_bar_always()
            .height(HEIGHT)
            .bottom_room(room.bottom);
    // The surface card belongs to the shown surface and goes with it; the
    // plate card and a device's card have the window's close button.
    if !matches!(facts, Facts::Surface(_)) {
        panel = panel.closable();
    }
    if let Some(top) = room.top {
        panel = panel.top(top);
    }
    let shown = panel.show(ctx, |ui| show(ui, facts, project, fields, door));
    if crate::app::panel::take_closed(ctx, "cabinet_inspector") {
        return Some(Ask::CloseInspector);
    }
    crate::app::cabinet::bar::note_rect(
        ctx,
        "cabinet.inspector",
        "Inspector",
        shown
            .as_ref()
            .map_or(egui::Rect::NOTHING, |r| r.response.rect),
        false,
    );
    shown.and_then(|r| r.inner).flatten()
}

fn show(
    ui: &mut egui::Ui,
    facts: &Facts,
    project: &Project,
    fields: &mut crate::app::cabinet::panel::PanelFields,
    door: DoorView<'_, impl Fn(u64) -> String>,
) -> Option<Ask> {
    let mut ask = None;
    match facts {
        Facts::Devices(devices) => {
            for d in devices {
                ui.strong(&d.tag);
                if !d.description.is_empty() {
                    ui.weak(&d.description);
                }
                ui.horizontal(|ui| {
                    if ui.button("Rotate").clicked() {
                        ask = Some(Ask::Rotate(vec![d.id]));
                    }
                    if ui.button("Remove from plate").clicked() {
                        ask = Some(Ask::Remove(vec![d.id]));
                    }
                });
                ui.add_space(4.0);
                widgets::field(ui, "Part", d.part.as_deref().unwrap_or("none assigned"));
                widgets::field(
                    ui,
                    "Size",
                    &if d.guessed {
                        format!("{} (guessed)", d.size)
                    } else {
                        d.size.clone()
                    },
                );
                widgets::field(ui, "Position", &d.position);
                if let Some(site) = crate::app::cabinet::surface_move::show_site(ui, d) {
                    ask = Some(Ask::SetSite(d.id, site));
                }
                if let Some(name) = crate::app::cabinet::surface_move::show(ui, d) {
                    ask = Some(Ask::SetSurface(d.id, name));
                }
                // How it is held on the plate: closed until asked for, since
                // the position and size above are what is usually wanted.
                let held = u32::from(d.rotated)
                    + u32::from(d.rail.is_some())
                    + u32::from(d.rule.is_some());
                if held > 0 || d.why.is_some() {
                    let top = ui.cursor().min;
                    let width = ui.available_width();
                    let open = widgets::collapsing_section(
                        ui,
                        ("cabinet_inspector_placement", d.id),
                        "Placement",
                        &if held > 0 {
                            held.to_string()
                        } else {
                            String::new()
                        },
                        d.why.is_some(),
                        |ui| {
                            if d.rotated {
                                widgets::field(ui, "Rotated", "90 degrees");
                            }
                            if let Some(rail) = &d.rail {
                                widgets::field(ui, "Mounted on", rail);
                            }
                            if let Some(rule) = &d.rule {
                                // The rule text can be long: wrap it inside the panel.
                                ui.horizontal_top(|ui| {
                                    ui.add_sized(
                                        [84.0, 0.0],
                                        egui::Label::new(
                                            egui::RichText::new("Place rule")
                                                .color(crate::theme::ui_palette().text_secondary),
                                        ),
                                    );
                                    ui.add(
                                        egui::Label::new(
                                            egui::RichText::new(rule)
                                                .color(crate::theme::ui_palette().text_primary),
                                        )
                                        .wrap(),
                                    );
                                });
                            }
                            if let Some(why) = &d.why {
                                ui.weak(why);
                            }
                        },
                    );
                    // The header, for the lesson that asks for it to be unfolded (B7-478).
                    let header = egui::Rect::from_min_size(
                        top + egui::vec2(0.0, novo_theme::space::S),
                        egui::vec2(width, ui.spacing().interact_size.y + 2.0),
                    );
                    let clicked = ui.rect_contains_pointer(header)
                        && ui.input(|i| i.pointer.primary_clicked());
                    crate::app::cabinet::bar::note_rect_in(
                        ui,
                        "cabinet.placement",
                        "Placement",
                        header,
                        clicked,
                    );
                    if open.is_some() {
                        crate::app::cabinet::bar::note_rect(
                            ui.ctx(),
                            "cabinet.placement.open",
                            "Placement",
                            header,
                            false,
                        );
                    }
                }
                // One device only: the text buffers are shared, and bulk edits
                // belong to the property sheet.
                if devices.len() == 1
                    && let Some(edit) = crate::app::cabinet::panel::show(ui, fields, project, d.id)
                {
                    ask = Some(Ask::SetPanelValue(edit));
                }
                if !d.problems.is_empty() {
                    widgets::collapsing_section(
                        ui,
                        ("cabinet_inspector_problems", d.id),
                        "Problems",
                        &d.problems.len().to_string(),
                        true,
                        |ui| {
                            for p in &d.problems {
                                ui.horizontal_top(|ui| {
                                    let (slot, _) = ui.allocate_exact_size(
                                        egui::vec2(20.0, 20.0),
                                        egui::Sense::hover(),
                                    );
                                    widgets::flag_triangle(
                                        ui.painter(),
                                        slot.center(),
                                        14.0,
                                        p.red,
                                        p.unchecked,
                                        novo_theme::Palette::of(ui),
                                    );
                                    ui.add(
                                        egui::Label::new(format!("{}: {}", p.title, p.detail))
                                            .wrap(),
                                    );
                                });
                            }
                        },
                    );
                }
                ui.separator();
            }
        }
        Facts::Surface(card) => {
            if let Some(a) = crate::app::cabinet::surface_size::show(ui, card) {
                ask = Some(a);
            }
        }
        Facts::Plate {
            structure,
            plate,
            used_percent,
            placed,
        } => {
            crate::app::panel_dock::ask_room(ui.ctx(), "cabinet_inspector");
            widgets::section_label(ui, "Mounting plate (mm)");
            ui.weak("Select a device to see its data");
            ui.add_space(6.0);
            let mut p = *plate;
            let mut changed = false;
            let mut limited: Vec<String> = Vec::new();
            for (label, value, lo, max) in [
                ("Width", &mut p.width, 100.0, MAX_MM),
                ("Height", &mut p.height, 100.0, MAX_MM),
                ("Margin", &mut p.margin, 0.0, 200.0),
            ] {
                let row = ui.horizontal(|ui| {
                    ui.label(label);
                    changed |= crate::app::cabinet::surface_size::bounded_value(
                        ui,
                        egui::Id::new(("plate_limit", *structure, label)),
                        label,
                        value,
                        (lo, max),
                        &mut limited,
                    );
                });
                let anchor = match label {
                    "Width" => Some(("cabinet.plate_width", "Plate width")),
                    "Height" => Some(("cabinet.plate_height", "Plate height")),
                    _ => None,
                };
                if let Some((id, name)) = anchor {
                    crate::app::cabinet::bar::note_rect_in(ui, id, name, row.response.rect, false);
                }
            }
            for note in &limited {
                ui.weak(note);
            }
            // A drag value that only clamped or rounded what it was given has
            // not been edited: showing the card must never change the plate.
            let moved = |a: f64, b: f64| (a - b).abs() > 1e-6;
            let differs = moved(p.width, plate.width)
                || moved(p.height, plate.height)
                || moved(p.margin, plate.margin);
            if changed && differs {
                ask = Some(Ask::SetPlateSize(*structure, p));
            }
            ui.add_space(6.0);
            widgets::field(ui, "Placed", &placed.to_string());
            let top = ui.cursor().min;
            widgets::field(
                ui,
                "Plate used",
                &format!("{:.0} %", (used_percent.max(0.0) + 0.0)),
            );
            // The number is on screen, for the lesson that asks to read it.
            crate::app::cabinet::bar::note_rect(
                ui.ctx(),
                "cabinet.plate.open",
                "Plate used",
                egui::Rect::from_min_max(top, ui.min_rect().right_bottom()),
                false,
            );
            if let Some(stock) = novo_layout::model::load(project, *structure)
                .and_then(|l| l.enclosure)
                .and_then(|e| {
                    novo_layout::sizing::stock_box_for(plate.width, plate.height, e.width, e.height)
                })
            {
                ui.weak(format!(
                    "Plate {:.0} x {:.0} mm in a {:.0} x {:.0} x {:.0} cabinet",
                    plate.width, plate.height, stock.width, stock.height, stock.depth
                ));
            }
            ui.add_space(6.0);
            door.plates.ensure();
            let current = project
                .get::<novo_core::Structure>(*structure)
                .and_then(|s| match s.properties.get(novo_layout::model::PLATE_PART) {
                    Some(novo_core::Value::Text(t)) => Some(t.clone()),
                    _ => None,
                });
            if let Some(a) = crate::app::cabinet::maker_plate::show(
                ui,
                door.plates,
                *structure,
                current.as_deref(),
            ) {
                ask = Some(a);
            }
            // Inside size, door and depth checks (open by default: this is
            // where they are edited).
            widgets::collapsing_section(
                ui,
                "cabinet_inside_and_door",
                "Inside and door",
                "",
                true,
                |ui| {
                    if let Some(a) = door.state.show(ui, door.layout, door.tag_of) {
                        ask = Some(a);
                    }
                },
            );
        }
    }
    ask
}
