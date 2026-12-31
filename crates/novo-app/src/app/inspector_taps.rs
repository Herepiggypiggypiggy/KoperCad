//! The Taps section of the inspector for a single-phase transformer: the
//! winding ends it has, each with its name and voltage. Every committed edit
//! gives back the whole new set of taps; the app applies it as one undo step
//! (`novo_editor::taps::apply`), which redraws the symbol and renames the
//! output nets.

use eframe::egui;
use novo_core::DeviceId;
use novo_editor::taps::{Tap, Taps};
use novo_theme::{icons, widgets};

use super::inspector::lost_focus_once;

const NAME_WIDTH: f32 = 52.0;
const VOLT_WIDTH: f32 = 72.0;

/// Which side of the transformer a row belongs to.
#[derive(Clone, Copy, PartialEq)]
enum Side {
    Primary,
    Secondary,
}

/// The voltage as typed text: whole numbers without a decimal point.
fn volts_text(v: Option<f64>) -> String {
    v.map(|v| format!("{v}")).unwrap_or_default()
}

/// Draws the section; the new taps when an edit was committed.
pub(super) fn section(ui: &mut egui::Ui, device: DeviceId, taps: &Taps) -> Option<Taps> {
    let summary = {
        let n = taps.primary.len().saturating_sub(1) + taps.secondary.len();
        if n == 0 {
            String::new()
        } else {
            format!("{n} extra")
        }
    };
    let mut next: Option<Taps> = None;
    widgets::collapsing_section(ui, "inspector_taps", "Taps", &summary, true, |ui| {
        end_row(ui, "1.1", "The primary common end");
        for (i, tap) in taps.primary.iter().enumerate() {
            if let Some(t) = tap_row(ui, device, taps, Side::Primary, i, tap) {
                next = Some(t);
            }
        }
        ui.add_space(4.0);
        end_row(ui, "L+", "The full secondary voltage (Calculation inputs)");
        for (i, tap) in taps.secondary.iter().enumerate() {
            if let Some(t) = tap_row(ui, device, taps, Side::Secondary, i, tap) {
                next = Some(t);
            }
        }
        end_row(
            ui,
            if taps.centre { "M" } else { "L-" },
            "The 0 V end: taps state their voltage to it",
        );
        ui.add_space(4.0);
        ui.horizontal(|ui| {
            if ui.button("+ Primary tap").clicked() {
                let mut t = taps.clone();
                let name = t.next_name(true);
                t.primary.push(Tap::new(&name, None));
                next = Some(t);
            }
            if ui.button("+ Secondary tap").clicked() {
                let mut t = taps.clone();
                let name = t.next_name(false);
                t.secondary.push(Tap::new(&name, None));
                next = Some(t);
            }
        });
        for (label, tip, on, set) in [
            (
                "Centre tap",
                "M half way on the secondary; L+ and L- carry half the voltage each",
                taps.centre,
                (|t: &mut Taps, v| t.centre = v) as fn(&mut Taps, bool),
            ),
            (
                "Screen",
                "A screen between the windings",
                taps.screen,
                |t: &mut Taps, v| {
                    t.screen = v;
                    if !v {
                        t.pe = false;
                    }
                },
            ),
            (
                "PE pin on the screen",
                "Bring the screen out as a PE pin",
                taps.pe,
                |t: &mut Taps, v| {
                    t.pe = v;
                    if v {
                        t.screen = true;
                    }
                },
            ),
        ] {
            let mut v = on;
            if ui.checkbox(&mut v, label).on_hover_text(tip).changed() {
                let mut t = taps.clone();
                set(&mut t, v);
                next = Some(t);
            }
        }
    });
    next
}

/// A fixed end: its name, what it is on hover.
fn end_row(ui: &mut egui::Ui, name: &str, what: &str) {
    ui.add_sized(
        [NAME_WIDTH, 20.0],
        egui::Label::new(egui::RichText::new(name).strong()),
    )
    .on_hover_text(what);
}

fn tap_row(
    ui: &mut egui::Ui,
    device: DeviceId,
    all: &Taps,
    side: Side,
    index: usize,
    tap: &Tap,
) -> Option<Taps> {
    let nominal = side == Side::Primary && tap.name == novo_editor::taps::NOMINAL;
    let mut out = None;
    let key = (device, tap.was.clone().unwrap_or_else(|| tap.name.clone()));
    ui.horizontal(|ui| {
        let name_id = egui::Id::new(("tap_name", &key));
        let mut name = field_text(ui, name_id, &tap.name);
        if nominal {
            ui.add_sized(
                [NAME_WIDTH, 20.0],
                egui::Label::new(egui::RichText::new(&tap.name).strong()),
            );
        } else {
            let r = ui.add(
                egui::TextEdit::singleline(&mut name)
                    .id(name_id)
                    .desired_width(NAME_WIDTH),
            );
            keep(ui, &r, name_id, &name);
            if lost_focus_once(ui, &r) {
                ui.data_mut(|d| d.remove::<String>(name_id));
                if name.trim() != tap.name {
                    let mut t = all.clone();
                    edit(&mut t, side, index).name = name.trim().to_owned();
                    out = Some(t);
                }
            }
        }
        let volt_id = egui::Id::new(("tap_volts", &key));
        let shown = volts_text(tap.voltage);
        let mut text = field_text(ui, volt_id, &shown);
        let r = ui.add(
            egui::TextEdit::singleline(&mut text)
                .id(volt_id)
                .hint_text("V")
                .desired_width(VOLT_WIDTH),
        );
        super::inspector::select_whole_value(ui, &r, &text);
        keep(ui, &r, volt_id, &text);
        if lost_focus_once(ui, &r) {
            ui.data_mut(|d| d.remove::<String>(volt_id));
            let t = text.trim();
            let parsed = if t.is_empty() {
                Some(None)
            } else {
                t.replace(',', ".").parse::<f64>().ok().map(Some)
            };
            if let Some(v) = parsed
                && v != tap.voltage
            {
                let mut t = all.clone();
                edit(&mut t, side, index).voltage = v;
                out = Some(t);
            }
        }
        if !nominal && widgets::icon_button(ui, icons::action::DELETE, "Remove this tap").clicked()
        {
            let mut t = all.clone();
            match side {
                Side::Primary => t.primary.remove(index),
                Side::Secondary => t.secondary.remove(index),
            };
            out = Some(t);
        }
    });
    out
}

fn edit(t: &mut Taps, side: Side, index: usize) -> &mut Tap {
    match side {
        Side::Primary => &mut t.primary[index],
        Side::Secondary => &mut t.secondary[index],
    }
}

/// The text a field shows: what is being typed, else the stored value.
fn field_text(ui: &egui::Ui, id: egui::Id, stored: &str) -> String {
    if super::inspector::still_typing(ui.ctx(), id) {
        ui.data(|d| d.get_temp::<String>(id))
            .unwrap_or_else(|| stored.to_owned())
    } else {
        stored.to_owned()
    }
}

fn keep(ui: &egui::Ui, r: &egui::Response, id: egui::Id, text: &str) {
    if r.has_focus() {
        ui.data_mut(|d| d.insert_temp(id, text.to_owned()));
    }
}
