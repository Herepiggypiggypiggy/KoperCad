//! The gap line of the two-bridge runway in Hoist in 3D: the distance between the bridges, the
//! zone it lies in and what each crane's distance unit reads. A zone is information about the
//! picture, not a fault, so it is shown bold and never in the warning colour (that keeps the
//! view3d problem census down).

use eframe::egui;
use novo_view3d::crane_runway::{self, Zone, ZoneLayout};

/// The gap line: its text and whether it is shown bold (a zone other than clear).
#[derive(Debug, Clone, PartialEq)]
pub(in crate::app) struct GapLine {
    pub text: String,
    pub bold: bool,
}

/// The gap between the two bridges (their start distance minus one truck length) read against
/// the zones.
pub(in crate::app) fn gap_line(bridge_a_m: f32, bridge_b_m: f32, zones: &ZoneLayout) -> GapLine {
    let gap = (bridge_b_m - bridge_a_m).abs() - crane_runway::truck_len_m();
    let word = match crane_runway::zone_of(gap, zones) {
        Zone::Clear => "Clear",
        Zone::Slow => "Slow-down zone",
        Zone::Stop => "Stop zone",
    };
    GapLine {
        text: format!("Gap between the bridges {gap:.1} m (model, estimate): {word}"),
        bold: !matches!(crane_runway::zone_of(gap, zones), Zone::Clear),
    }
}

/// What one crane's distance unit reads, in words (`None`: the unit has no relays set or the
/// live view cannot read them).
pub(in crate::app) fn unit_word(reading: Option<Zone>) -> &'static str {
    match reading {
        None => "no reading",
        Some(Zone::Clear) => "clear",
        Some(Zone::Slow) => "slow-down: unit output open",
        Some(Zone::Stop) => "stop: unit outputs open",
    }
}

/// The line under the second-bridge checkbox: gap, unit readings (when any unit is read) and the
/// reminder that this is not a safety function.
pub(in crate::app) fn show(
    ui: &mut egui::Ui,
    bridge_a_m: f32,
    bridge_b_m: f32,
    zones: &ZoneLayout,
    units: &[Option<Zone>; 2],
) {
    let line = gap_line(bridge_a_m, bridge_b_m, zones);
    if line.bold {
        ui.strong(line.text);
    } else {
        ui.weak(line.text);
    }
    if units.iter().any(Option::is_some) {
        ui.label(format!(
            "Distance units (read from the schematic): crane 1 {}; crane 2 {}",
            unit_word(units[0]),
            unit_word(units[1])
        ))
        .on_hover_text(
            "From the relays of each distance unit in the live view; the strips are lit with the worse of the two.",
        );
    }
    ui.weak("Not a safety function").on_hover_text(
        "The zones are a picture of the distances you set. The distance unit and the safety circuit in the schematic decide; nothing here stops a crane.",
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    fn zones() -> ZoneLayout {
        ZoneLayout {
            slow_m: 6.0,
            stop_m: 3.0,
        }
    }

    #[test]
    fn a_clear_gap_is_weak_and_a_zone_is_bold() {
        let truck = crane_runway::truck_len_m();
        let clear = gap_line(0.0, 20.0 + truck, &zones());
        assert!(!clear.bold && clear.text.ends_with("Clear"));
        let slow = gap_line(0.0, 5.0 + truck, &zones());
        assert!(slow.bold && slow.text.ends_with("Slow-down zone"));
        let stop = gap_line(0.0, 1.0 + truck, &zones());
        assert!(stop.bold && stop.text.ends_with("Stop zone"));
    }

    #[test]
    fn the_unit_words_name_the_open_outputs() {
        assert_eq!(unit_word(None), "no reading");
        assert_eq!(unit_word(Some(Zone::Stop)), "stop: unit outputs open");
    }
}
