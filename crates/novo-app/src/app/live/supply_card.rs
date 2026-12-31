//! DC power supplies in the Live card: what they deliver and whether that is too much.

use eframe::egui;
use novo_core::Project;
use novo_sim::psu::SupplyLoad;

use super::symbol_name;

/// One line per powered supply.
pub(super) fn ui(ui: &mut egui::Ui, project: &Project, loads: &[SupplyLoad]) {
    for load in loads {
        let text = line(&symbol_name(project, load.symbol), load);
        let shown = if load.overloaded() {
            egui::RichText::new(text).color(crate::theme::ui_palette().warning)
        } else {
            egui::RichText::new(text)
        };
        ui.add(egui::Label::new(shown).wrap()).on_hover_text(
            "An estimate from the drawn loads. The rating is the supply's rated output current.",
        );
    }
}

fn line(name: &str, load: &SupplyLoad) -> String {
    if !load.powered {
        return format!("{name} has no mains and delivers nothing.");
    }
    let Some(current) = load.current else {
        return format!("{name} is powered. Give the potentials voltages to see what it delivers.");
    };
    // Loads that state no power count as nothing, so a tiny sum is not a measurement.
    if current < 0.05 {
        let rated = load
            .rating
            .map_or_else(String::new, |r| format!(" (rated {r:.1} A)"));
        return format!("{name} is powered{rated}. Under 0.1 A from the loads that state a power.");
    }
    match load.rating {
        None => format!("{name} delivers {current:.1} A (no rating stated)"),
        Some(rating) if load.overloaded() => format!(
            "{name} overloaded: {current:.1} A of {rating:.1} A. A real supply limits the current or shuts down."
        ),
        Some(rating) => format!(
            "{name} delivers {current:.1} A of {rating:.1} A ({:.0} %)",
            current / rating * 100.0
        ),
    }
}

#[cfg(test)]
mod tests {
    use novo_core::SymbolId;

    use super::*;

    #[test]
    fn an_overload_is_said() {
        let mut load = SupplyLoad {
            symbol: SymbolId(1),
            current: Some(1.0),
            rating: Some(2.5),
            powered: true,
        };
        assert_eq!(line("-G1", &load), "-G1 delivers 1.0 A of 2.5 A (40 %)");
        load.current = Some(3.2);
        assert!(line("-G1", &load).starts_with("-G1 overloaded: 3.2 A of 2.5 A"));
        load.current = Some(0.000_05);
        assert_eq!(
            line("-G1", &load),
            "-G1 is powered (rated 2.5 A). Under 0.1 A from the loads that state a power."
        );
        load.current = None;
        assert!(line("-G1", &load).contains("Give the potentials voltages"));
        load.powered = false;
        assert_eq!(line("-G1", &load), "-G1 has no mains and delivers nothing.");
    }
}
