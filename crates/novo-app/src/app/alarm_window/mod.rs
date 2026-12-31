//! The Alarms window (`sim.alarms`, Simulate > Site > Alarms): the alarm lamps, horns and trip
//! contacts of the drawing as an operator reads them while the live view runs, with when each came,
//! went and was seen, which one came first, and what the circuit lets set it off
//! (`novo_checks::alarms`).

use eframe::egui;
use novo_checks::alarms::{AlarmLog, AlarmPoint, Class, Entry, alarm_points};
use novo_core::{Project, SymbolId};
use novo_reports::alarm_docs::causes_text;
use novo_xref::Place;

use super::NovoApp;
use super::live::LiveView;

#[cfg(test)]
mod tests;

/// The alarms of the live view. The log runs whether the window is open or not.
#[derive(Default)]
pub(crate) struct Alarms {
    open: bool,
    /// The points of the drawing at this revision.
    points: Option<(u64, Vec<AlarmPoint>)>,
    pub(in crate::app) log: AlarmLog,
}

impl Alarms {
    fn points(&mut self, project: &Project) -> &[AlarmPoint] {
        let revision = project.revision();
        if self.points.as_ref().is_none_or(|(r, _)| *r != revision) {
            self.points = Some((revision, alarm_points(project)));
        }
        self.points.as_ref().map_or(&[], |(_, p)| p)
    }

    /// Forgets what happened, as a reset of the plant does.
    pub(in crate::app) fn reset(&mut self) {
        self.log = AlarmLog::default();
    }
}

impl LiveView {
    /// Takes the last solution over into the alarm log, `dt` seconds after the one before.
    pub(in crate::app) fn log_alarms(&mut self, project: &Project, dt: f64) {
        if !self.on {
            return;
        }
        let mut alarms = std::mem::take(&mut self.alarms);
        alarms.points(project);
        if let Some((_, points)) = &alarms.points {
            alarms.log.step(dt, points, |p| match p.class {
                Class::Trip => self.is_closed_now(p.symbol),
                Class::Alarm | Class::Warning => self.is_fed(p.symbol, 0, 1),
            });
        }
        self.alarms = alarms;
    }
}

/// `1:02:07`, or `2:07` within the first hour.
fn time(s: f64) -> String {
    let s = s.max(0.0) as u64;
    let (h, m, s) = (s / 3600, s / 60 % 60, s % 60);
    if h > 0 {
        format!("{h}:{m:02}:{s:02}")
    } else {
        format!("{m}:{s:02}")
    }
}

/// `2 alarms stand, 1 not seen`.
fn summary(stands: usize, unseen: usize) -> String {
    let stand = match stands {
        0 => "No alarm stands".to_owned(),
        1 => "1 alarm stands".to_owned(),
        n => format!("{n} alarms stand"),
    };
    if unseen > 0 {
        format!("{stand}, {unseen} not seen")
    } else {
        stand
    }
}

/// What a press in the window asks for.
#[derive(Default)]
struct Asked {
    go: Option<SymbolId>,
    save: bool,
    live: bool,
}

impl NovoApp {
    /// `sim.alarms`: opens or closes the window.
    pub(in crate::app) fn toggle_alarms(&mut self) {
        self.wb.live.alarms.open ^= true;
    }

    pub(in crate::app) fn alarms_window(&mut self, ctx: &egui::Context) {
        if !self.wb.live.alarms.open {
            return;
        }
        let Some(doc) = self.backend.document() else {
            return;
        };
        let live = self.wb.live.on;
        let alarms = &mut self.wb.live.alarms;
        alarms.points(doc.project());
        let points = alarms.points.as_ref().map_or(&[][..], |(_, p)| p);
        let log = &mut alarms.log;
        let mut asked = Asked::default();
        let mut seen = None;
        let mut open = true;
        super::panel::dialog(ctx, "Alarms", [560.0, 460.0])
            // Above the running plant's own window, which would hide its rows.
            .order(egui::Order::Foreground)
            .open(super::panel::esc(ctx, &mut open))
            .show(ctx, |ui| {
                crate::app::window_help::add(
                    ui.ctx(),
                    "Red lamps and horns are alarms, amber and yellow lamps are warnings, and the \
trip contacts of breakers and overload relays are trips. The first one is the alarm that came while no other one \
stood: look there first. The times are those of the live view, so they run faster when it does.",
                );
                if points.is_empty() {
                    ui.weak(
                        "The drawing has no alarm: no red, amber or yellow lamp, horn or trip contact.",
                    );
                    return;
                }
                if live {
                    seen = Some(header(ui, log));
                    entries(ui, log, points, &mut asked);
                } else {
                    asked.live = ui.button("Start the live view").clicked();
                }
                egui::CollapsingHeader::new(format!("What sets them off ({})", points.len()))
                    .id_salt("alarms_points")
                    .default_open(!live)
                    .show(ui, |ui| list(ui, points, &mut asked));
            });
        alarms.open = open;
        let points = asked.save.then(|| points.to_vec());
        let place = asked
            .go
            .and_then(|id| doc.project().symbol(id))
            .map(|s| Place {
                page: s.page,
                symbol: Some(s.id),
            });
        if let Some(response) = seen {
            self.anchor_response("alarms.seen", &response, "Seen");
        }
        if let Some(place) = place {
            self.jump(place, true);
        }
        if asked.live {
            self.toggle_live();
        }
        if let Some(points) = points {
            let sheet = novo_reports::alarm_docs::alarm_sheet(&points);
            self.write_documents(&[sheet], "alarm list");
        }
    }
}

/// How many stand, and the buttons that work on all of them.
fn header(ui: &mut egui::Ui, log: &mut AlarmLog) -> egui::Response {
    let pal = crate::theme::ui_palette();
    let (stands, unseen) = log.counts();
    ui.horizontal_wrapped(|ui| {
        let words = summary(stands, unseen);
        if stands > 0 {
            ui.colored_label(pal.error, words);
        } else {
            ui.label(words);
        }
        let seen = ui
            .add_enabled(unseen > 0, egui::Button::new("Seen"))
            .on_hover_text("Notes that you have seen every alarm in the list");
        if seen.clicked() {
            log.see_all();
        }
        let past = log
            .entries()
            .iter()
            .any(|e| !e.stands() && e.seen_s.is_some());
        if ui
            .add_enabled(past, egui::Button::new("Clear past"))
            .on_hover_text("Takes away the alarms that are over and seen")
            .clicked()
        {
            log.clear_past();
        }
        ui.weak(format!("Time {}", time(log.now_s())));
        seen
    })
    .inner
}

/// The log, the newest on top.
fn entries(ui: &mut egui::Ui, log: &AlarmLog, points: &[AlarmPoint], asked: &mut Asked) {
    if log.entries().is_empty() {
        ui.weak("Nothing came yet");
        return;
    }
    egui::ScrollArea::vertical()
        .id_salt("alarms_log")
        .max_height(220.0)
        .show(ui, |ui| {
            egui::Grid::new("alarms_entries")
                .striped(true)
                .num_columns(6)
                .spacing([10.0, 4.0])
                .show(ui, |ui| {
                    for head in ["Came", "", "", "Alarm", "Went", "Seen"] {
                        ui.weak(head);
                    }
                    ui.end_row();
                    for entry in log.entries().iter().rev() {
                        let point = points.iter().find(|p| p.symbol == entry.symbol);
                        row(ui, entry, point, asked);
                    }
                });
        });
}

fn class_label(ui: &mut egui::Ui, class: Class, lit: bool) {
    let pal = crate::theme::ui_palette();
    let color = match class {
        Class::Warning => pal.warning,
        Class::Alarm | Class::Trip => pal.error,
    };
    if lit {
        ui.colored_label(color, class.name());
    } else {
        ui.weak(class.name());
    }
}

/// The short tag as a link to the symbol; the whole tag and what sets it off when pointed at.
fn tag_link(ui: &mut egui::Ui, tag: &str, hover: &str, symbol: SymbolId, asked: &mut Asked) {
    if ui
        .link(super::process_sim::short(tag))
        .on_hover_text(hover)
        .clicked()
    {
        asked.go = Some(symbol);
    }
}

fn row(ui: &mut egui::Ui, entry: &Entry, point: Option<&AlarmPoint>, asked: &mut Asked) {
    ui.label(time(entry.came_s));
    class_label(ui, entry.class, entry.stands());
    let hover = match point.filter(|p| !p.causes.is_empty()) {
        Some(p) => format!("{}, set off by {}", entry.tag, causes_text(&p.causes)),
        None => entry.tag.clone(),
    };
    tag_link(ui, &entry.tag, &hover, entry.symbol, asked);
    ui.horizontal(|ui| {
        ui.label(&entry.text);
        if entry.first {
            ui.strong("first")
                .on_hover_text("It came while no other alarm stood");
        }
        if entry.times > 1 {
            ui.weak(format!("{} times", entry.times));
        }
    });
    match entry.went_s {
        Some(s) => ui.label(time(s)),
        None => ui.weak("stands"),
    };
    match entry.seen_s {
        Some(s) => ui.label(time(s)),
        None => ui.weak("no"),
    };
    ui.end_row();
}

/// The alarms the drawing can give, with what the circuit lets set each of them off.
fn list(ui: &mut egui::Ui, points: &[AlarmPoint], asked: &mut Asked) {
    let room = (ui.available_width() - 130.0).clamp(140.0, 420.0);
    egui::Grid::new("alarms_list")
        .striped(true)
        .num_columns(3)
        .spacing([10.0, 4.0])
        .show(ui, |ui| {
            for p in points {
                class_label(ui, p.class, true);
                tag_link(ui, &p.tag, &p.tag, p.symbol, asked);
                ui.vertical(|ui| {
                    ui.set_max_width(room);
                    ui.add(egui::Label::new(&p.text).wrap());
                    if !p.causes.is_empty() {
                        ui.add(
                            egui::Label::new(egui::RichText::new(causes_text(&p.causes)).weak())
                                .wrap(),
                        );
                    }
                    if !p.through.is_empty() {
                        ui.weak(format!("through {}", p.through.join(", ")));
                    }
                });
                ui.end_row();
            }
        });
    asked.save = ui
        .button("Save as Excel")
        .on_hover_text("Writes this list as a workbook beside the project")
        .clicked();
}
