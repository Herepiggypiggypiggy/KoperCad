//! Soft starters in the Live card: how far each voltage ramp has come.

use std::collections::BTreeMap;

use eframe::egui;
use novo_core::{Project, SymbolId};
use novo_sim::softstart::SoftStart;

use super::symbol_name;

/// When mains reached each soft starter, on the frame clock.
#[derive(Debug, Default)]
pub(super) struct Ramps {
    since: BTreeMap<SymbolId, f64>,
}

impl Ramps {
    pub(super) fn clear(&mut self) {
        self.since.clear();
    }

    /// One line per powered soft starter; `now` is the frame clock in seconds.
    pub(super) fn ui(
        &mut self,
        ui: &mut egui::Ui,
        project: &Project,
        powered: &[SymbolId],
        now: f64,
    ) {
        self.since.retain(|s, _| powered.contains(s));
        for &symbol in powered {
            let elapsed = now - *self.since.entry(symbol).or_insert(now);
            let settings = SoftStart::of(project, symbol);
            ui.add(egui::Label::new(line(&symbol_name(project, symbol), settings, elapsed)).wrap())
                .on_hover_text(
                    "An estimate: a straight voltage ramp. Set the ramp time and start voltage in the Inspector.",
                );
            if elapsed < settings.ramp_s {
                ui.ctx()
                    .request_repaint_after(std::time::Duration::from_millis(100));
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
}
