//! Which pane of the right-hand stack a lesson step works in, so the stack gives that pane its room
//! first and shrinks the others (never the Learn card). Taken from what the step already says: the
//! anchor it points at, else what it expects.

use eframe::egui;
use novo_learn::{Check, Step};

const DEFECTS: &str = "defects_card";
const LIVE: &str = "live_card";
const MEASURE: &str = "measure_card";
const PLC: &str = "window:PLC program";
pub(in crate::app) const OPTIONS: &str = "window:Project options and variants";
/// Windows a step works in: a lesson points at their tabs and controls, so the stack keeps room
/// for them under the card and scrolls the pointed control into view.
const CALCULATIONS: &str = "window:Calculations";
const SAFETY: &str = "window:Safety functions";
const ELECTRICAL: &str = "window:Electrical inputs";
const COOLING_WHATIF: &str = "window:Cooling what-if";
const PLACE_MACRO: &str = "window:Place macro";
/// A window with an id of its own is known to the pane stack by that id, not by its title
/// (`Dialog::id`).
static MACROS: std::sync::LazyLock<String> =
    std::sync::LazyLock::new(|| format!("window:{:?}", egui::Id::new("macro_browser")));
static MACRO_EDITOR: std::sync::LazyLock<String> =
    std::sync::LazyLock::new(|| format!("window:{:?}", egui::Id::new("macro_editor")));
const ASK_CLAUDE: &str = "window:Ask Claude";
/// The Heat panel (`cabinet_heat_panel` in the Cabinet, `view3d_heat_panel` in 3D): the stack
/// matches either.
pub(in crate::app) const HEAT: &str = "heat_panel";

fn pane_of_anchor(id: &str) -> Option<&'static str> {
    if id == "defects" || id.starts_with("defects.") {
        Some(DEFECTS)
    } else if id.starts_with("live.measure.") || id == "live.supply" {
        Some(MEASURE)
    } else if id == "live" || id.starts_with("live.") {
        Some(LIVE)
    } else if id.starts_with("filter_plant.") {
        Some("window:Filter plant")
    } else if id.starts_with("air_unit.") {
        Some("window:Air unit")
    } else if id.starts_with("pump_pit.") {
        Some("window:Pump pit")
    } else if id == "cabinet.rails" {
        Some("window:Rails and ducts")
    } else if id.starts_with("plc.") {
        Some(PLC)
    } else if id.starts_with("options.") || id.starts_with("variants.") {
        Some(OPTIONS)
    } else if id.starts_with("calc.") {
        Some(CALCULATIONS)
    } else if id.starts_with("safety.") {
        Some(SAFETY)
    } else if id.starts_with("electrical.") {
        Some(ELECTRICAL)
    } else if id == "assistant.window" {
        Some(ASK_CLAUDE)
    } else if id == "macro.place" || id == "macros.place_search" {
        Some(PLACE_MACRO)
    } else if id == "macros.editor_list" {
        Some(MACRO_EDITOR.as_str())
    } else if id == "macros.window" || id.starts_with("macros.") {
        Some(MACROS.as_str())
    } else if id.starts_with("heat.whatif.") {
        Some(COOLING_WHATIF)
    } else if id.starts_with("heat.") {
        Some(HEAT)
    } else {
        None
    }
}

fn pane_of_check(check: &Check) -> Option<&'static str> {
    match check {
        Check::Clicked(id) => pane_of_anchor(id),
        Check::Signal(s) if s.starts_with("plc_") => Some(PLC),
        Check::Signal(s) if s.starts_with("live_") => Some(LIVE),
        // Placing a saved macro is done in the Place macro window (its Takes line and Place button).
        Check::Signal(s) if s == "dol_starter_placed" => Some(PLACE_MACRO),
        Check::Command(c) if c == "sim.plc_program" => Some(PLC),
        // The step that opens the Safety functions window is worked in it: its Achieved PL stays in view.
        Check::Command(c) if c == "check.safety" => Some(SAFETY),
        // A step that works until the safety gate is met is worked in the Safety functions window.
        Check::Gate(g) if g == "safety" => Some(SAFETY),
        // Reading with the meter, and isolating for it, are done on the Measure card.
        Check::Measured(_) | Check::ProvedDead(_) | Check::SupplyOff(_) => Some(MEASURE),
        // The list it opens came folded to its title under the card (PC2-270).
        Check::Command(c) if c == "cabinet.rails" => Some("window:Rails and ducts"),
        Check::Lit(_) | Check::PoleClosed(_) | Check::CoilOn(_) => Some(LIVE),
        // Putting a fault in is done on the Defects card, though what it then does shows live.
        Check::Fault(_) | Check::FaultsLeft(_) => Some(DEFECTS),
        Check::Signal(s) if s.starts_with("walkthrough_") => Some(DEFECTS),
        Check::All(list) | Check::Any(list) => {
            let panes: Vec<_> = list.iter().filter_map(pane_of_check).collect();
            panes
                .iter()
                .find(|p| **p == DEFECTS)
                .or_else(|| panes.first())
                .copied()
        }
        Check::Not(inner) => pane_of_check(inner),
        // A device value is typed in the Inspector: it must not be a folded header under
        // another pane (PC2-298). Dotted names (PLC I/O, cogs) are set in their own windows.
        Check::Field(f) if !f.name.contains('.') => Some("inspector"),
        _ => None,
    }
}

/// The pane name (as the pane stack knows it) the step works in, if it works in one.
pub(in crate::app) fn pane_of_step(step: &Step) -> Option<&'static str> {
    step.point
        .as_ref()
        .and_then(|t| t.ui.as_ref())
        .and_then(|u| u.ids().into_iter().find_map(pane_of_anchor))
        .or_else(|| step.expect.as_ref().and_then(pane_of_check))
}

fn asks_a_question(check: &Check) -> bool {
    match check {
        Check::Predicted(_) | Check::PredictedRight(_) => true,
        Check::All(list) | Check::Any(list) => list.iter().any(asks_a_question),
        Check::Not(inner) => asks_a_question(inner),
        _ => false,
    }
}

/// The pane to give room to for this step: its own pane, or the Learn card for a step that asks a
/// question with answers to pick (they must not be cut at the card's foot).
pub(in crate::app) fn focus_of_step(step: &Step) -> Option<&'static str> {
    pane_of_step(step).or_else(|| {
        step.expect
            .as_ref()
            .is_some_and(asks_a_question)
            .then_some("lesson_card")
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_step_works_in_the_pane_of_its_anchor_or_of_what_it_expects() {
        assert_eq!(pane_of_anchor("plc.text"), Some(PLC));
        assert_eq!(pane_of_anchor("live.current_paths"), Some(LIVE));
        assert_eq!(pane_of_anchor("calc.tab.energy"), Some(CALCULATIONS));
        assert_eq!(pane_of_anchor("safety.duty.cycle"), Some(SAFETY));
        assert_eq!(pane_of_anchor("macro.place"), Some(PLACE_MACRO));
        assert_eq!(pane_of_anchor("assistant.window"), Some(ASK_CLAUDE));
        assert_eq!(pane_of_anchor("heat.whatif.go"), Some(COOLING_WHATIF));
        assert_eq!(pane_of_anchor("heat.cooling_whatif"), Some(HEAT));
        let elsewhere = "inspector.tag";
        assert_eq!(pane_of_anchor(elsewhere), None);
        let hold = Check::All(vec![
            Check::Lit("-H1:X1".into()),
            Check::Not(Box::new(Check::PoleClosed("-S1".into()))),
        ]);
        assert_eq!(pane_of_check(&hold), Some(LIVE));
        assert_eq!(
            pane_of_check(&Check::Signal("plc_program_run".into())),
            Some(PLC)
        );
        assert_eq!(pane_of_check(&Check::Page("x".into())), None);
        let field = |name: &str| {
            Check::Field(novo_learn::check::FieldCheck {
                device: "-M1".into(),
                name: name.into(),
                is_set: None,
                equals: None,
            })
        };
        assert_eq!(pane_of_check(&field("power_factor")), Some("inspector"));
        assert_eq!(pane_of_check(&field("plc.start.i")), None);
        let inject = Check::All(vec![
            Check::Not(Box::new(Check::CoilOn("-K1".into()))),
            Check::Fault("-K1".into()),
        ]);
        assert_eq!(pane_of_check(&inject), Some(DEFECTS));
    }

    /// Every anchor that names a window: open that window in the app and find the pane under
    /// the name `pane_of_anchor` gives, or the lesson can neither unfold it nor give it room.
    #[test]
    fn every_window_anchor_names_a_pane_the_app_has() {
        let opener = |name: &str| -> Option<&'static str> {
            [
                ("window:Filter plant", "sim.filter_plant"),
                ("window:Air unit", "sim.air_unit"),
                ("window:Pump pit", "sim.pit"),
                ("window:Rails and ducts", "cabinet.rails"),
                (PLC, "sim.plc_program"),
                (OPTIONS, "project.options"),
                (CALCULATIONS, "check.calculations"),
                (SAFETY, "check.safety"),
                (ELECTRICAL, "check.electrical_inputs"),
                (ASK_CLAUDE, "ai.assistant"),
                (PLACE_MACRO, "macro.place"),
                (MACROS.as_str(), "macro.browser"),
                (MACRO_EDITOR.as_str(), ""),
                (COOLING_WHATIF, "heat.cooling_whatif"),
            ]
            .into_iter()
            .find_map(|(pane, command)| (pane == name).then_some(command))
        };
        let mut windows: Vec<(&'static str, &str)> = Vec::new();
        for id in crate::app::learn::ANCHORS {
            if let Some(pane) = pane_of_anchor(id).filter(|p| p.starts_with("window:"))
                && !windows.iter().any(|(p, _)| *p == pane)
            {
                windows.push((pane, id));
            }
        }
        let mut missing = Vec::new();
        for (pane, anchor) in windows {
            let Some(command) = opener(pane) else {
                missing.push(format!("{anchor}: no way to open {pane} in this test"));
                continue;
            };
            let dir = tempfile::tempdir().unwrap();
            // A project with a cabinet: the cooling what-if opens over one.
            let mut d = crate::app::test_support::drive_with_cabinet(dir.path());
            let ctx = d.ctx.clone();
            // Windows float in a bare test context (and the wide ones in the app too, until
            // docked): dock this one under the name the anchor gives. A window of another name
            // is then not the one that shows there.
            crate::app::panel_dock::set_dialogs_dock_by_default(&ctx, true);
            crate::app::panel_dock::set(&ctx, pane, Some(crate::app::panel_dock::Slot::Right));
            if command.is_empty() {
                d.app.open_macro_editor(None);
            } else {
                d.app.run_command(&ctx, command, None);
            }
            for _ in 0..3 {
                d.frame();
            }
            let shown = crate::app::panel_dock::dump(&ctx).join(", ");
            if !shown.contains(&format!("{pane} ")) {
                missing.push(format!("{anchor}: {pane} is not shown ({shown})"));
            }
        }
        assert!(missing.is_empty(), "{}", missing.join("\n"));
    }
}
