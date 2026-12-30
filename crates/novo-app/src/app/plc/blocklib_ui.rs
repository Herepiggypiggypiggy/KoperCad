//! The "Standard blocks" section of the PLC program window: a library of ready-made function
//! blocks in Structured Text (`novo_sim::program::stdlib`). Adding one puts its text in front of
//! the program, where the user can read and change it.

use eframe::egui;
use novo_sim::program::stdlib::{self, ALL};
use novo_theme::widgets;

/// True when the program text already defines the block.
fn present(text: &str, name: &str) -> bool {
    stdlib::add_to(text, stdlib::find(name).unwrap_or(ALL[0])) == text
}

/// Draws the section; returns the new program text when a block was added.
pub(super) fn section(ui: &mut egui::Ui, text: &str) -> Option<String> {
    let have = ALL.iter().filter(|b| present(text, b.name)).count();
    let summary = format!("{} blocks, {} in the program", ALL.len(), have);
    let mut result = None;
    widgets::collapsing_section(ui, "plc_stdlib", "Standard blocks", &summary, false, |ui| {
        ui.weak(
            "Ready-made function blocks in plain text: hysteresis, scaling, blinker, debounce, lag, ramp, totalizer, PID with anti-windup and a motor starter with feedback monitoring. Adding one puts its text in front of your program; read it and change it as you like. Time-based blocks take the scan period as the input dt.",
        );
        for b in ALL {
            ui.horizontal_wrapped(|ui| {
                ui.strong(b.name);
                ui.weak(b.summary);
                if present(text, b.name) {
                    ui.weak("in the program");
                } else if ui.button(format!("Add {}", b.name)).clicked() {
                    result = Some(stdlib::add_to(text, b));
                }
            });
        }
    });
    result
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn presence_follows_the_definition_in_the_text() {
        assert!(!present("PROGRAM P\nEND_PROGRAM", "PID"));
        let t = stdlib::add_to("PROGRAM P\nEND_PROGRAM", stdlib::PID);
        assert!(present(&t, "PID"));
        assert!(!present(&t, "Ramp"));
    }
}
