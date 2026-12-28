//! A lesson card names a button by its label in `ANCHOR_LABELS`. These tests
//! tie each such name to the text the button is drawn with, so a renamed
//! button cannot leave the lessons behind.

use super::labels::{ANCHOR_LABELS, anchor_label};

/// Anchors named for what they do, not for text on screen: icon buttons and
/// rail entries.
const ICON_BUTTONS: &[&str] = &["dock.live", "help.button", "view3d.heat", "outline.toggle"];

/// `(anchor, source file, the string literal that draws the button)`.
const BUTTON_TEXT: &[(&str, &str, &str)] = &[
    (
        "live.protection.reset",
        include_str!("../protect_live/mod.rs"),
        "Reset",
    ),
    (
        "live.protection.test",
        include_str!("../protect_live/mod.rs"),
        "Test (hold)",
    ),
    (
        "live.protection.cool",
        include_str!("../protect_live/mod.rs"),
        "Let everything cool down",
    ),
    (
        "cable.add_shield",
        include_str!("../cable/controls.rs"),
        "Add shield",
    ),
    (
        "sizing.enclosures",
        include_str!("../sizing.rs"),
        "Enclosures...",
    ),
    (
        "numbering.apply",
        include_str!("../numbering/mod.rs"),
        "Number",
    ),
    (
        "renumber.devices_apply",
        include_str!("../device_renumber.rs"),
        "Renumber",
    ),
    (
        "terminal.renumber_apply",
        include_str!("../terminal_edit.rs"),
        "Renumber {}",
    ),
    (
        "macro.save_confirm",
        include_str!("../macros/actions.rs"),
        "Save",
    ),
    (
        "macro.place_button",
        include_str!("../macros/actions.rs"),
        "Place",
    ),
    (
        "heat.simulate",
        include_str!("../cabinet/menu.rs"),
        "Simulate heat",
    ),
    (
        "heat.cooler_layout",
        include_str!("../cabinet/menu.rs"),
        "Suggest a cooler layout",
    ),
    (
        "heat.cooling_advice",
        include_str!("../cabinet/menu.rs"),
        "Cooling advice…",
    ),
    (
        "heat.cooling_whatif",
        include_str!("../cabinet/menu.rs"),
        "Cooling what-if…",
    ),
    (
        "heat.layout.apply",
        include_str!("../heat/layout.rs"),
        "Apply the moves",
    ),
    (
        "heat.selection.add",
        include_str!("../view3d/vents.rs"),
        "Add {} to the cabinet",
    ),
    (
        "commissioning.redline_apply",
        include_str!("../commissioning/redlines.rs"),
        "Apply to drawing",
    ),
    (
        "commissioning.redline_add",
        include_str!("../commissioning/redlines.rs"),
        "Add redline",
    ),
    (
        "commissioning.photo",
        include_str!("../commissioning/mod.rs"),
        "Add photo",
    ),
    (
        "commissioning.sign",
        include_str!("../commissioning/mod.rs"),
        "Sign and verify",
    ),
    (
        "commissioning.next_open",
        include_str!("../commissioning/mod.rs"),
        "Next open",
    ),
    (
        "commissioning.pass",
        include_str!("../commissioning/mod.rs"),
        "Pass",
    ),
    (
        "commissioning.fail",
        include_str!("../commissioning/mod.rs"),
        "Fail",
    ),
    (
        "commissioning.resolve",
        include_str!("../commissioning/mod.rs"),
        "Verified",
    ),
    (
        "commissioning.punch_add",
        include_str!("../commissioning/mod.rs"),
        "Add",
    ),
    (
        "commissioning.test_record",
        include_str!("../commissioning/test.rs"),
        "Record",
    ),
    (
        "standards.inputs",
        include_str!("../standards/mod.rs"),
        "Electrical inputs...",
    ),
    (
        "standards.calculations",
        include_str!("../standards/mod.rs"),
        "Calculations...",
    ),
    (
        "kitting.export",
        include_str!("../kitting/mod.rs"),
        "Export kitting list (PDF)",
    ),
    (
        "drawer.terminals.accept",
        include_str!("../drawers.rs"),
        "Accept {proposed} proposed",
    ),
    (
        "drawer.cables.accept",
        include_str!("../drawers.rs"),
        "Accept {proposed} proposed",
    ),
    (
        "build.problem",
        include_str!("../build_mode/mod.rs"),
        "⚠  Problem…",
    ),
    (
        "build.raise",
        include_str!("../build_mode/mod.rs"),
        "Raise problem",
    ),
    (
        "autopilot.accept_all",
        include_str!("../autopilot/mod.rs"),
        "Accept all ({total})",
    ),
    (
        "heat.whatif.go",
        include_str!("../heat/whatif.rs"),
        "Try the fixes",
    ),
    (
        "build.done",
        include_str!("../build_mode/mod.rs"),
        "✔  Done",
    ),
    (
        "inspector.add_property",
        include_str!("../selection_sheet/mod.rs"),
        "Add",
    ),
];

/// The words of a button text: no leading icon, no trailing dots, and a
/// `{…}` placeholder written as `…`.
fn words(text: &str) -> String {
    let mut out = String::new();
    let mut inside = false;
    for c in text.chars() {
        match c {
            '{' => {
                inside = true;
                out.push('…');
            }
            '}' => inside = false,
            _ if !inside => out.push(c),
            _ => {}
        }
    }
    out.trim_start_matches(|c: char| !c.is_alphanumeric())
        .trim_end_matches(['.', '…'])
        .trim()
        .to_owned()
}

#[test]
fn every_button_label_reads_as_its_button() {
    for (anchor, source, text) in BUTTON_TEXT {
        assert!(
            source.contains(&format!("\"{text}\"")),
            "{anchor}: no button says {text:?} any more; rename the label too"
        );
        let label = anchor_label(anchor).expect("a label for every listed anchor");
        let name = label.strip_suffix(" button").unwrap_or(label);
        // "Verified" is the second of the two buttons the resolve anchor marks.
        let name = name.rsplit(" or ").next().unwrap_or(name);
        // "Accept all (3)" is called "Accept all".
        let drawn = words(text);
        let drawn_short = drawn.split(" (…").next().unwrap_or(&drawn);
        assert!(
            words(name) == drawn || words(name) == drawn_short,
            "{anchor}: the card says {label:?} but the button says {text:?}"
        );
    }
}

#[test]
fn every_label_that_says_button_is_checked() {
    for (anchor, label) in ANCHOR_LABELS {
        if label.ends_with(" button") && !ICON_BUTTONS.contains(anchor) {
            assert!(
                BUTTON_TEXT.iter().any(|(a, ..)| a == anchor),
                "{anchor}: add {label:?} to BUTTON_TEXT in label_text_tests.rs"
            );
        }
    }
}
