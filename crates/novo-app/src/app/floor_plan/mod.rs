//! The Floor plan panel (Draw > Floor plan): make a floor plan page, place
//! sockets, lights and switches on it, and say which circuit of the board
//! drawing feeds each of them. The model side is `novo_checks::plan`.

use eframe::egui;
use novo_checks::plan;
use novo_core::{AnyId, Command, DeviceId, PageId, SymbolId, Value};
use novo_interop::underlay as bg;

use super::{Level, NovoApp};

#[cfg(test)]
mod tests;

const NAME: &str = "floor_plan";
const WIDTH: f32 = 300.0;

/// The points offered as buttons; the rest are found with Place symbol.
const QUICK: [(&str, &str); 8] = [
    ("Socket", "iec/installation/socket_earthed"),
    ("Double socket", "iec/installation/socket_double_earthed"),
    ("Ceiling light", "iec/installation/light_ceiling"),
    ("Wall light", "iec/installation/light_wall"),
    ("Switch", "iec/installation/switch_single"),
    ("Two-way switch", "iec/installation/switch_two_way"),
    ("Junction box", "iec/installation/junction_box"),
    ("Smoke detector", "iec/installation/smoke_detector"),
];

/// What a click in the panel asks for; run after the panel is drawn.
enum Ask {
    NewPage,
    Scale(f64),
    Import,
    Place(&'static str),
    Choose(Option<DeviceId>),
    Assign(Vec<SymbolId>, Option<DeviceId>),
    Select(Vec<SymbolId>),
}

/// The panel's choice of circuit, kept while the app runs.
#[derive(Clone, Copy, Default)]
struct Chosen(Option<DeviceId>);

impl NovoApp {
    pub(super) fn floor_plan_panel(&mut self, ctx: &egui::Context, canvas: egui::Rect) {
        if super::panel::take_closed(ctx, NAME) {
            self.wb.floor_plan = false;
        }
        if !self.wb.floor_plan {
            return;
        }
        let Some(project) = self.backend.document().map(|d| d.project()) else {
            return;
        };
        let scale = self
            .current_page
            .and_then(|p| project.page(p))
            .and_then(plan::scale_of);
        let circuits = plan::circuits(project);
        let selected: Vec<SymbolId> = self
            .selection()
            .into_iter()
            .filter_map(|id| match id {
                AnyId::Symbol(s) => project
                    .symbol(s)
                    .filter(|s| plan::is_point(s))
                    .map(|s| s.id),
                _ => None,
            })
            .collect();
        let loose: Vec<SymbolId> = plan::points(project, self.current_page)
            .filter(|s| plan::circuit_of(project, s).is_none())
            .map(|s| s.id)
            .collect();

        let chosen_id = super::panel::id(NAME).with("circuit");
        let mut chosen = ctx
            .data(|d| d.get_temp::<Chosen>(chosen_id))
            .unwrap_or_default();
        if !circuits.iter().any(|c| Some(c.device) == chosen.0) {
            chosen.0 = circuits.first().map(|c| c.device);
        }
        let mut ask = None;
        super::panel::Panel::new(NAME, "Floor plan", canvas, super::panel::Side::Right, WIDTH)
            .closable()
            .dockable()
            .scrolls()
            .show(ctx, |ui| {
                super::window_help::add(
                    ui,
                    "Sockets, lights and switches on a floor plan page, and the circuit of the board that feeds each of them.",
                );
                let Some(scale) = scale else {
                    super::dialog_ui::help(
                        ui,
                        "A floor plan is a page of its own, drawn to scale. Its sockets, lights and switches belong to circuits of your board drawing.",
                    );
                    if ui.button("New floor plan page").clicked() {
                        ask = Some(Ask::NewPage);
                    }
                    return;
                };
                ui.horizontal_wrapped(|ui| {
                    ui.label("Scale 1:");
                    let mut value = scale;
                    let r = ui.add(
                        novo_theme::kit::NumberField::new(&mut value)
                            .range(1.0..=1000.0)
                            .decimals(0)
                            .width(64.0),
                    );
                    if novo_theme::kit::number_committed(ui, &r) && value != scale {
                        ask = Some(Ask::Scale(value));
                    }
                    let import = ui.button("Import drawing (DXF)");
                    if import.on_hover_text("The floor plan to draw on").clicked() {
                        ask = Some(Ask::Import);
                    }
                });

                super::dialog_ui::section(ui, "Place", false);
                ui.horizontal_wrapped(|ui| {
                    for (label, symbol) in QUICK {
                        let button = ui.button(label);
                        let button =
                            button.on_hover_text("More points: Place symbol, Installation");
                        if button.clicked() {
                            ask = Some(Ask::Place(symbol));
                        }
                    }
                });
                // One table to choose the circuit and to read the counts,
                // with its buttons under it, so that all of it stays in
                // sight on a small window.
                super::dialog_ui::section(ui, "Circuits", false);
                if circuits.is_empty() {
                    super::dialog_ui::hint(
                        ui,
                        "The project has no circuit breaker or fuse yet. Draw the board first.",
                    );
                } else {
                    egui::ScrollArea::vertical()
                        .id_salt("floor_plan_circuits_scroll")
                        .max_height(72.0)
                        .show(ui, |ui| {
                            egui::Grid::new("floor_plan_circuits")
                                .num_columns(4)
                                .striped(true)
                                .show(ui, |ui| {
                                    for head in ["Circuit", "Sockets", "Lights", "Switches"] {
                                        ui.strong(head);
                                    }
                                    ui.end_row();
                                    for c in &circuits {
                                        ui.horizontal(|ui| {
                                            let on = chosen.0 == Some(c.device);
                                            let name = circuit_name(&c.tag, &c.name);
                                            if ui.radio(on, "").on_hover_text(&name).clicked() {
                                                ask = Some(Ask::Choose(Some(c.device)));
                                            }
                                            if ui
                                                .link(c.tag.trim_start_matches('-'))
                                                .on_hover_text(format!(
                                                    "{name}: select its points here"
                                                ))
                                                .clicked()
                                            {
                                                ask = Some(Ask::Select(c.points.clone()));
                                            }
                                        });
                                        ui.label(c.sockets.to_string());
                                        ui.label(c.lights.to_string());
                                        ui.label(c.switches.to_string());
                                        ui.end_row();
                                    }
                                });
                        });
                    ui.horizontal_wrapped(|ui| {
                        let any = !selected.is_empty();
                        let put = ui.add_enabled(any, egui::Button::new("Put on circuit"));
                        if put.clicked() {
                            ask = Some(Ask::Assign(selected.clone(), chosen.0));
                        }
                        let take = ui.add_enabled(any, egui::Button::new("Take off"));
                        if take.clicked() {
                            ask = Some(Ask::Assign(selected.clone(), None));
                        }
                        ui.label(format!("{} selected", selected.len()));
                    });
                }
                if !loose.is_empty() {
                    ui.horizontal_wrapped(|ui| {
                        ui.label(count(loose.len(), "point without a circuit"));
                        if ui.button("Select them").clicked() {
                            ask = Some(Ask::Select(loose.clone()));
                        }
                    });
                }
            });

        if let Some(Ask::Choose(c)) = ask {
            chosen.0 = c;
            ask = None;
        }
        ctx.data_mut(|d| d.insert_temp(chosen_id, chosen));
        match ask {
            None | Some(Ask::Choose(_)) => {}
            Some(Ask::NewPage) => self.new_floor_plan_page(),
            Some(Ask::Scale(scale)) => self.set_floor_plan_scale(scale),
            Some(Ask::Import) => self.import_dxf_background(),
            Some(Ask::Place(symbol)) => self.begin_place(symbol, None),
            Some(Ask::Assign(points, circuit)) => self.assign_points(&points, circuit),
            Some(Ask::Select(points)) => self.select_points(&points),
        }
    }

    /// Adds a floor plan page after the shown one and opens it.
    pub(super) fn new_floor_plan_page(&mut self) {
        let after = self.current_page;
        let Some(doc) = self.backend.document_mut() else {
            return;
        };
        let added = doc.transact("New floor plan page", |tx| {
            let (page, _) = novo_editor::pages::add_page(tx, after)?;
            tx.update::<novo_core::Page>(page, |p| p.title = "Floor plan".into())?;
            tx.set_property(
                page,
                plan::KEY_SCALE,
                Some(Value::Float(plan::DEFAULT_SCALE)),
            )?;
            Ok(page)
        });
        match added {
            Ok((page, changes)) => {
                self.changed_outside_canvas(&changes);
                self.show_page(page);
            }
            Err(e) => self.message(Level::Error, format!("Could not add the page: {e}")),
        }
    }

    /// Changes the scale of the shown plan page; its background drawing is
    /// scaled along, so the walls stay where the points are on them.
    pub(super) fn set_floor_plan_scale(&mut self, scale: f64) {
        let Some((page, old, background)) = self.current_plan() else {
            return;
        };
        let mut commands = vec![plan::set_scale(page, scale)];
        if let Some(shown) = background {
            commands.push(Command::SetProperty {
                target: page.into(),
                key: bg::KEY_SCALE.into(),
                value: Some(Value::Float(shown * old / scale)),
            });
        }
        self.plan_edit("Change floor plan scale", commands);
    }

    /// The shown plan page: id, scale, and its background's scale if it has
    /// a drawing.
    fn current_plan(&self) -> Option<(PageId, f64, Option<f64>)> {
        let id = self.current_page?;
        let page = self.backend.document()?.project().page(id)?;
        let scale = plan::scale_of(page)?;
        let background = bg::stored_text(&page.properties)
            .map(|_| super::background_panel::Placement::of(&page.properties).percent / 100.0);
        Some((id, scale, background))
    }

    pub(super) fn assign_points(&mut self, points: &[SymbolId], circuit: Option<DeviceId>) {
        let label = if circuit.is_some() {
            "Put points on circuit"
        } else {
            "Take points off circuit"
        };
        self.plan_edit(label, plan::assign(points, circuit));
    }

    fn plan_edit(&mut self, label: &str, commands: Vec<Command>) {
        if commands.is_empty() {
            return;
        }
        if let Some(Err(e)) = self.execute(Command::Batch {
            label: label.into(),
            commands,
        }) {
            self.message(Level::Error, format!("{label} failed: {e}"));
        }
    }

    /// Selects those of `points` that are on the shown page.
    fn select_points(&mut self, points: &[SymbolId]) {
        let Some(page) = self.current_page else {
            return;
        };
        let Some(doc) = self.backend.document() else {
            return;
        };
        let ids: Vec<AnyId> = points
            .iter()
            .filter(|&&s| doc.project().symbol(s).is_some_and(|s| s.page == page))
            .map(|&s| AnyId::Symbol(s))
            .collect();
        if ids.is_empty() {
            self.message(Level::Info, "Those points are on another floor plan page");
        }
        if let Some(view) = self.canvas.schematic() {
            view.select_ids(&ids);
        }
    }
}

/// `F3 Kitchen`, or just the tag of a breaker without a description.
fn circuit_name(tag: &str, name: &str) -> String {
    format!("{} {name}", tag.trim_start_matches('-'))
        .trim_end()
        .to_owned()
}

/// `1 point without a circuit`, `3 points without a circuit`.
fn count(n: usize, what: &str) -> String {
    match what.split_once(' ') {
        Some((noun, rest)) if n != 1 => format!("{n} {noun}s {rest}"),
        _ => format!("{n} {what}"),
    }
}
