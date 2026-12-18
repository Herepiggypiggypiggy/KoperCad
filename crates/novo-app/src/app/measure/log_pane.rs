//! The log pane: a lesson's attached log (fault history, PLC or drive event list) as a table the
//! learner reads and marks rows in.
//!
//! A lesson step opens it with `show_log`; a click on a row marks it (`log_marked` checks and the
//! `mark_log_row` solve op read the marks).

use eframe::egui;
use novo_learn::lesson::LogSpec;

use super::super::NovoApp;
use super::super::panel::{Panel, Side};

impl NovoApp {
    /// The log pane of the open lesson, when a step has shown a log.
    pub(in crate::app) fn lesson_log_pane(&mut self, ctx: &egui::Context, canvas: egui::Rect) {
        let Some(id) = self.learn.log_open.clone() else {
            return;
        };
        let Some(log): Option<LogSpec> = self
            .learn
            .run
            .as_ref()
            .and_then(|r| r.lesson().logs.iter().find(|l| l.id == id).cloned())
        else {
            return;
        };
        let lang = self.learn.lang;
        let marked = self.learn.log_marked.clone();
        let words = [
            self.learn.say("log_time"),
            self.learn.say("log_source"),
            self.learn.say("log_code"),
            self.learn.say("log_event"),
        ];
        let hint = self.learn.say("log_hint");
        let close = self.learn.say("log_close");
        let mut clicked: Option<String> = None;
        let mut closed = false;
        let shown = Panel::new("lesson_log", log.title(lang), canvas, Side::Right, 420.0)
            .top(10.0)
            .fixed_open()
            .fit()
            .dockable()
            .scrolls()
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    if ui.small_button(format!("✕ {close}")).clicked() {
                        closed = true;
                    }
                    ui.weak(&hint);
                });
                ui.separator();
                egui::Grid::new(("lesson_log_grid", &log.id))
                    .num_columns(4)
                    .striped(true)
                    .spacing([10.0, 4.0])
                    .show(ui, |ui| {
                        for word in &words {
                            ui.label(egui::RichText::new(word).strong());
                        }
                        ui.end_row();
                        for (n, row) in log.rows.iter().enumerate() {
                            let key = format!("{}/{}", log.id, row.key(n));
                            let colour = match row.level.as_str() {
                                "fault" => Some(ui.visuals().error_fg_color),
                                "warning" => Some(ui.visuals().warn_fg_color),
                                _ => None,
                            };
                            let plain = |text: &str| {
                                let t = egui::RichText::new(text).monospace().small();
                                match colour {
                                    Some(c) => t.color(c),
                                    None => t,
                                }
                            };
                            ui.label(plain(&row.time));
                            ui.label(plain(&row.source));
                            ui.label(plain(&row.code));
                            let on = marked.contains(&key);
                            let text = egui::RichText::new(row.text(lang));
                            let text = match colour {
                                Some(c) => text.color(c),
                                None => text,
                            };
                            if ui.selectable_label(on, text).clicked() {
                                clicked = Some(key);
                            }
                            ui.end_row();
                        }
                    });
            });
        if let Some(r) = shown {
            self.anchor("log.pane", r.response.rect, "Log pane");
        }
        if let Some(key) = clicked {
            if !self.learn.log_marked.remove(&key) {
                self.learn.log_marked.insert(key.clone());
            }
            self.learn.log_row = Some(key);
        }
        if closed {
            self.learn.log_open = None;
        }
    }
}
