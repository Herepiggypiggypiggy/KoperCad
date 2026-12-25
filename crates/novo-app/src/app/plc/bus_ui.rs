//! The "Bus timing" section of the PLC program window. The engine is `novo_sim::program::bus`;
//! the script is the user's until the project keeps a stored topology.

use eframe::egui;
use novo_sim::program::Controller;
use novo_sim::program::bus;
use novo_theme::widgets;

const EXAMPLE_BUS: &str = "\
BUS \"Line 1\" PROFIBUS 1500
    DEVICE \"ET200 rack\" IN 8 OUT 8
    DEVICE \"Drive\" IN 6 OUT 6
BUS \"Meters\" MODBUS 19.2
    DEVICE \"Energy meter\" IN 16
    DEVICE \"Flow meter\" IN 4
BUS \"Ring\" ETHERCAT
    DEVICE \"Coupler\" IN 16 OUT 16
";

#[derive(Default)]
pub(super) struct BusUi {
    script: String,
    /// The last frame showed the example lines, changed so that every pass fits the scan.
    fits: bool,
}

/// What the section drew, for lessons: the controls, and whether the learner has just made the
/// example lines fit the scan.
#[derive(Default)]
pub(super) struct Drawn {
    pub(super) spots: Vec<(&'static str, egui::Rect, &'static str, bool)>,
    pub(super) now_fits: bool,
}

/// The example lines, all still there with their devices and changed, with no finding left.
fn example_fits(script: &str, scan_us: f64) -> bool {
    let (Ok(mine), Ok(example)) = (bus::parse(script), bus::parse(EXAMPLE_BUS)) else {
        return false;
    };
    script.trim() != EXAMPLE_BUS.trim()
        && example.iter().all(|e| {
            mine.iter()
                .any(|m| m.name == e.name && m.kind == e.kind && m.devices.len() == e.devices.len())
        })
        && mine.iter().all(|m| m.against_scan(scan_us).is_empty())
}

/// The cycle of the CPU task in microseconds: the configured period, or `None` free running.
fn scan_us(ctrl: Option<&Controller>) -> Option<f64> {
    ctrl.and_then(|c| c.config().cycle_us).map(|us| us as f64)
}

pub(super) fn section(ui: &mut egui::Ui, st: &mut BusUi, ctrl: Option<&Controller>) -> Drawn {
    let mut drawn = Drawn::default();
    let fits = scan_us(ctrl).is_some_and(|s| example_fits(&st.script, s));
    drawn.now_fits = fits && !st.fits;
    st.fits = fits;
    let parsed = bus::parse(&st.script);
    let summary = match &parsed {
        Ok(b) if !b.is_empty() => format!("{} bus line(s)", b.len()),
        _ => String::new(),
    };
    widgets::collapsing_section(ui, "plc_bus", "Bus timing", &summary, false, |ui| {
        ui.weak(
            "How long one pass over the devices of a fieldbus takes, from frame arithmetic with stated defaults (estimate, not a measurement). A pass slower than the CPU scan means the program sees the same input on several scans.",
        );
        ui.horizontal(|ui| {
            let example = ui.button("Example buses");
            drawn.spots.push((
                "plc.bus.examples",
                example.rect,
                "Example buses",
                example.clicked(),
            ));
            if example.clicked() {
                st.script = EXAMPLE_BUS.to_owned();
            }
            if ui.button("Clear").clicked() {
                st.script.clear();
            }
        });
        let script = ui.add(
            egui::TextEdit::multiline(&mut st.script)
                .code_editor()
                .desired_rows(4)
                .desired_width(f32::INFINITY)
                .hint_text("BUS \"Line 1\" PROFIBUS 1500\n    DEVICE \"Rack\" IN 8 OUT 8"),
        );
        drawn.spots.push((
            "plc.bus.script",
            script.rect,
            "Bus script box",
            script.clicked(),
        ));
        let buses = match bus::parse(&st.script) {
            Ok(b) => b,
            Err(e) => {
                ui.colored_label(crate::theme::ui_palette().error, e);
                return;
            }
        };
        let scan = scan_us(ctrl);
        for b in &buses {
            let t = b.timing();
            ui.horizontal_wrapped(|ui| {
                ui.strong(&b.name);
                ui.label(format!(
                    "{}, {} kbit, {} device(s): a pass takes {} (estimate)",
                    t.kind.label(),
                    b.kbit,
                    b.devices.len(),
                    fmt_us(t.cycle_us)
                ));
            });
            let findings = match scan {
                Some(s) => b.against_scan(s),
                None => t.findings.clone(),
            };
            for f in findings {
                ui.colored_label(crate::theme::ui_palette().warning, f);
            }
        }
        if scan.is_none() && !buses.is_empty() {
            ui.weak("Start the program to compare the passes with the CPU scan.");
        }
    });
    drawn
}

fn fmt_us(us: f64) -> String {
    if us >= 1000.0 {
        format!("{:.1} ms", us / 1000.0)
    } else {
        format!("{us:.0} us")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_example_buses_parse_and_the_modbus_line_is_slower_than_a_10_ms_scan() {
        let buses = bus::parse(EXAMPLE_BUS).unwrap();
        assert_eq!(buses.len(), 3);
        assert_eq!(buses[1].against_scan(10_000.0).len(), 1);
        assert!(buses[0].against_scan(10_000.0).is_empty());
        assert_eq!(fmt_us(2500.0), "2.5 ms");
    }

    #[test]
    fn only_a_faster_meter_line_makes_the_example_fit_a_10_ms_scan() {
        assert!(!example_fits(EXAMPLE_BUS, 10_000.0));
        assert!(!example_fits(
            &EXAMPLE_BUS.replace("19.2", "57.6"),
            10_000.0
        ));
        assert!(example_fits(
            &EXAMPLE_BUS.replace("19.2", "115.2"),
            10_000.0
        ));
        // Deleting the slow line is not a repair.
        let without = EXAMPLE_BUS.split("BUS \"Meters\"").next().unwrap();
        assert!(!example_fits(without, 10_000.0));
    }
}
