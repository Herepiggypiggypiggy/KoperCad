//! Soft starters in the Live card: how far each voltage ramp has come.

use std::collections::BTreeMap;

use eframe::egui;
use novo_core::{Project, SymbolId};
use novo_sim::softstart::{SoftStart, rated_hz};

use super::symbol_name;

/// When mains reached each soft starter, on the bench clock.
#[derive(Debug, Default)]
pub(super) struct Ramps {
    since: BTreeMap<SymbolId, f64>,
}

impl Ramps {
    pub(super) fn clear(&mut self) {
        self.since.clear();
    }

    /// One line per powered soft starter and drive; `now` is the bench clock in seconds.
    pub(super) fn ui(
        &mut self,
        ui: &mut egui::Ui,
        project: &Project,
        powered: &[SymbolId],
        drives: &[SymbolId],
        standing: &[SymbolId],
        now: f64,
    ) {
        // A drive that stops starts its ramp again.
        self.since
            .retain(|s, _| powered.contains(s) || (drives.contains(s) && !standing.contains(s)));
        for &symbol in drives {
            if standing.contains(&symbol) {
                let name = symbol_name(project, symbol);
                ui.add(egui::Label::new(standing_line(&name)).wrap());
                continue;
            }
            let elapsed = now - *self.since.entry(symbol).or_insert(now);
            let ramp = SoftStart::of(project, symbol).ramp_s;
            let hz = rated_hz(project, symbol);
            let name = symbol_name(project, symbol);
            ui.add(egui::Label::new(drive_line(&name, hz, ramp, elapsed)).wrap())
                .on_hover_text(
                    "An estimate: a straight frequency ramp with the voltage following it (V/f). Set the ramp time in the Inspector. With no run input drawn, the start command is taken as given.",
                );
            if elapsed < ramp {
                // Every frame, so the bench clock gets real frame times.
                ui.ctx().request_repaint();
            }
        }
        for &symbol in powered {
            let elapsed = now - *self.since.entry(symbol).or_insert(now);
            let settings = SoftStart::of(project, symbol);
            ui.add(egui::Label::new(line(&symbol_name(project, symbol), settings, elapsed)).wrap())
                .on_hover_text(
                    "An estimate: a straight voltage ramp. Set the ramp time and start voltage in the Inspector.",
                );
            if elapsed < settings.ramp_s {
                // Every frame, so the bench clock gets real frame times.
                ui.ctx().request_repaint();
            }
        }
    }
}

fn line(name: &str, settings: SoftStart, elapsed: f64) -> String {
    let voltage = settings.voltage(elapsed);
    if elapsed >= settings.ramp_s {
        return format!("{name} at full voltage");
    }
    // Current follows the voltage near standstill and torque its square.
    format!(
        "{name} ramping: {:.0} % voltage, {elapsed:.0} of {:.0} s. Starting current about {:.0} % and torque {:.0} % of direct on line.",
        voltage * 100.0,
        settings.ramp_s,
        voltage * 100.0,
        voltage * voltage * 100.0
    )
}

fn standing_line(name: &str) -> String {
    format!("{name} stands: no run command, or the motor brake is shut")
}

fn drive_line(name: &str, rated_hz: f64, ramp_s: f64, elapsed: f64) -> String {
    if elapsed >= ramp_s {
        return format!("{name} at up to {rated_hz:.0} Hz (set speed not modelled)");
    }
    let share = elapsed.max(0.0) / ramp_s;
    format!(
        "{name} ramping: {:.0} of {rated_hz:.0} Hz, motor voltage about {:.0} % (V/f), {elapsed:.0} of {ramp_s:.0} s",
        share * rated_hz,
        share * 100.0
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_line_follows_the_ramp() {
        let s = SoftStart {
            ramp_s: 10.0,
            start: 0.4,
        };
        assert!(line("-T1", s, 0.0).contains("40 % voltage, 0 of 10 s"));
        assert!(line("-T1", s, 0.0).contains("torque 16 %"));
        assert!(line("-T1", s, 5.0).contains("70 % voltage"));
        assert_eq!(line("-T1", s, 12.0), "-T1 at full voltage");
    }

    #[test]
    fn a_drive_ramps_its_frequency_and_voltage_together() {
        let text = drive_line("-T2", 50.0, 10.0, 4.0);
        assert!(
            text.contains("20 of 50 Hz") && text.contains("40 % (V/f)"),
            "{text}"
        );
        assert_eq!(
            drive_line("-T2", 60.0, 10.0, 11.0),
            "-T2 at up to 60 Hz (set speed not modelled)"
        );
    }
}
